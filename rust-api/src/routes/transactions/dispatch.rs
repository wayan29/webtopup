use std::time::Duration;

use super::tokovoucher_dispatch;
use crate::routes::webhooks::apply_financial_webhook;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Scope {
    Members,
    MembersAndGuests,
}

// Embedded dispatch must never claim paid guest jobs or bypass dedicated price checks.
pub(crate) fn start_members(pool: sqlx::PgPool) -> anyhow::Result<tokio::task::JoinHandle<()>> {
    let digiflazz = (std::env::var_os("DIGIFLAZZ_USERNAME").is_some()
        || std::env::var_os("DIGIFLAZZ_API_KEY").is_some())
    .then(Digiflazz::from_env)
    .transpose()?;
    let toko = (std::env::var_os("TOKOVOUCHER_SETTLEMENT_MEMBER").is_some()
        || std::env::var_os("TOKOVOUCHER_SETTLEMENT_SECRET").is_some())
    .then(tokovoucher_dispatch::Worker::from_env)
    .transpose()?;
    anyhow::ensure!(
        digiflazz.is_some() || toko.is_some(),
        "Embedded dispatch requires dedicated provider credentials"
    );
    Ok(tokio::spawn(async move {
        let dg = async {
            if let Some(worker) = digiflazz {
                worker.run(&pool, Scope::Members).await;
            }
        };
        let tv = async {
            if let Some(worker) = toko {
                worker.run(&pool, Scope::Members).await;
            }
        };
        tokio::join!(dg, tv);
    }))
}

pub(crate) struct Digiflazz {
    username: String,
    key: String,
    client: reqwest::Client,
    endpoint: reqwest::Url,
    callback: Option<&'static str>,
}

impl Digiflazz {
    pub(crate) fn from_env() -> anyhow::Result<Self> {
        let username = std::env::var("DIGIFLAZZ_USERNAME")?;
        let key = std::env::var("DIGIFLAZZ_API_KEY")?;
        anyhow::ensure!(
            !username.trim().is_empty() && !key.trim().is_empty(),
            "Digiflazz credentials are empty"
        );
        let (endpoint, callback) = match std::env::var("PROVIDER_MODE").as_deref() {
            Ok("sandbox") => {
                let base = std::env::var("PROVIDER_SANDBOX_DIGIFLAZZ_BASE_URL")?;
                let url =
                    reqwest::Url::parse(&format!("{}/transaction", base.trim_end_matches('/')))?;
                anyhow::ensure!(
                    url.host_str() == Some("127.0.0.1"),
                    "Digiflazz dispatch sandbox must use loopback"
                );
                (url, None)
            }
            Ok("live") => (
                reqwest::Url::parse("https://api.digiflazz.com/v1/transaction")?,
                Some("https://danayasastore.my.id/dg/index.php"),
            ),
            _ => anyhow::bail!("Digiflazz dispatch requires explicit live or sandbox mode"),
        };
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()?;
        Ok(Self {
            username,
            key,
            client,
            endpoint,
            callback,
        })
    }

    pub(crate) async fn run(&self, pool: &sqlx::PgPool, scope: Scope) {
        let mut ticks = tokio::time::interval(Duration::from_secs(1));
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        tracing::info!("Digiflazz wallet and paid guest dispatch ready");
        loop {
            ticks.tick().await;
            if let Err(error) = self.dispatch_one(pool, scope).await {
                tracing::warn!(%error, "Digiflazz dispatch database operation failed");
            }
        }
    }

    async fn dispatch_one(&self, pool: &sqlx::PgPool, scope: Scope) -> Result<(), sqlx::Error> {
        let job = sqlx::query_as::<_, (String, String, String, i64)>(
            "WITH next AS (
                SELECT o.ref_id, p.cost_price::bigint AS cost
                FROM provider_outbox o JOIN financial_transactions t ON t.reference_id=o.ref_id
                JOIN products p ON p.id=t.product_id
                WHERE o.state='pending' AND t.kind='member' AND t.status='pending' AND NOT t.refunded
                  AND t.source='web' AND o.payload->>'source'='web'
                  AND o.lease_generation=0 AND o.provider_result IS NULL AND p.code<>'chgs'
                  AND lower(trim(t.snapshot #>> '{product,vendorName}'))='digiflazz'
                  AND lower(trim(o.payload->>'provider'))='digiflazz'
                  AND p.code=o.payload->>'productCode' AND p.code=t.snapshot #>> '{product,code}'
                  AND p.status AND lower(trim(p.vendor_name))='digiflazz'
                  AND p.vendor_sku<>'' AND p.vendor_sku=o.payload->>'sku'
                  AND p.vendor_sku=t.snapshot #>> '{product,vendorSku}'
                  AND t.target<>'' AND t.target=o.payload->>'target'
                  AND t.server_id='' AND p.cost_price BETWEEN 1 AND LEAST(t.amount, 2147483647)
                  AND p.cost_price=trunc(p.cost_price)
                ORDER BY o.created_at,o.id LIMIT 1 FOR UPDATE OF t,o SKIP LOCKED
             ) UPDATE provider_outbox o SET state='sending',lease_generation=lease_generation+1,
                   payload=jsonb_set(o.payload,'{provider}','\"digiflazz\"'::jsonb)
               FROM next WHERE o.ref_id=next.ref_id
               RETURNING o.ref_id,o.payload->>'sku',o.payload->>'target',next.cost",
        ).fetch_optional(pool).await?;
        let (outbox_ref, reference, sku, target, cap) =
            if let Some((reference, sku, target, cap)) = job {
                (reference.clone(), reference, sku, target, cap)
            } else if scope == Scope::Members {
                return Ok(());
            } else if let Some(job) = Self::claim_guest(pool).await? {
                job
            } else {
                return Ok(());
            };
        let receipt = self.submit(&reference, &sku, &target, cap).await;
        let status = match receipt.as_ref().and_then(|data| data["status"].as_str()) {
            Some("Sukses") => "success",
            Some("Gagal") => "failed",
            Some("Pending") => "pending",
            _ => "ambiguous",
        };
        if status == "success" || status == "failed" {
            let data = receipt.expect("terminal status came from receipt");
            let sn = data["sn"]
                .as_str()
                .filter(|sn| !sn.is_empty() && sn.len() <= 512);
            let bytes = data.to_string();
            if apply_financial_webhook(
                pool,
                "digiflazz",
                &reference,
                status,
                bytes.as_bytes(),
                "internal-dispatch",
                sn,
            )
            .await
            .is_ok()
            {
                return Ok(());
            }
        }
        if status == "pending" {
            sqlx::query("UPDATE provider_outbox SET state='sent',provider_result='pending' WHERE ref_id=$1 AND state='sending'")
                .bind(&outbox_ref).execute(pool).await?;
        } else {
            let changed = sqlx::query(
                "UPDATE provider_outbox SET state='ambiguous' WHERE ref_id=$1 AND state='sending'",
            )
            .bind(&outbox_ref)
            .execute(pool)
            .await?;
            if changed.rows_affected() != 0 {
                tracing::warn!(%reference, "Digiflazz delivery requires reconciliation; it will not be resubmitted");
            }
        }
        Ok(())
    }

    async fn claim_guest(
        pool: &sqlx::PgPool,
    ) -> Result<Option<(String, String, String, String, i64)>, sqlx::Error> {
        let mut tx = pool.begin().await?;
        let next = sqlx::query_as::<_, (uuid::Uuid, String, String, String, String, i64)>(
            "SELECT g.id,o.ref_id,g.provider_ref,o.payload->>'sku',g.target,(o.payload->>'digiflazzMaxPrice')::bigint
             FROM guest_transactions g JOIN provider_outbox o ON o.ref_id=g.invoice_number
             WHERE g.payment_status='paid' AND g.transaction_status='processing' AND g.provider_ref IS NOT NULL
               AND o.state='pending' AND o.payload->>'source'='guest' AND o.payload->>'guestTransactionId'=g.id::text
               AND o.payload->>'productCode' IN ('s100','s120','s14','chgs')
               AND o.payload->>'sku'=o.payload->>'productCode' AND o.payload->>'target'=g.target
               AND o.payload ? 'digiflazzMaxPrice'
             ORDER BY o.created_at,o.id LIMIT 1 FOR UPDATE OF g,o SKIP LOCKED",
        ).fetch_optional(&mut *tx).await?;
        let Some((id, outbox_ref, reference, sku, target, cap)) = next else {
            return Ok(None);
        };
        sqlx::query("UPDATE guest_transactions SET snapshot=jsonb_set(snapshot,'{dispatchProvider}','\"digiflazz\"'::jsonb) WHERE id=$1")
            .bind(id).execute(&mut *tx).await?;
        sqlx::query("UPDATE provider_outbox SET state='sending',lease_generation=lease_generation+1 WHERE ref_id=$1")
            .bind(&outbox_ref).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(Some((outbox_ref, reference, sku, target, cap)))
    }

    async fn submit(
        &self,
        reference: &str,
        sku: &str,
        target: &str,
        cap: i64,
    ) -> Option<serde_json::Value> {
        let sign = format!(
            "{:x}",
            md5::compute(format!("{}{key}{reference}", self.username, key = self.key))
        );
        let mut request = serde_json::json!({
            "username": self.username, "buyer_sku_code": sku, "customer_no": target,
            "ref_id": reference, "max_price": cap, "sign": sign,
        });
        if let Some(callback) = self.callback {
            request["cb_url"] = serde_json::Value::String(callback.into());
        }
        let mut body = self
            .client
            .post(self.endpoint.clone())
            .json(&request)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json::<serde_json::Value>()
            .await
            .ok()?;
        let data = body.get_mut("data")?;
        if data["ref_id"].as_str() != Some(reference) {
            return None;
        }
        Some(data.take())
    }
}
