use std::time::Duration;

use serde_json::{json, Value};
use sqlx::PgPool;

use super::dispatch::Scope;
use crate::routes::webhooks::apply_financial_webhook;

pub(crate) struct Worker {
    member: String,
    secret: String,
    base: reqwest::Url,
    client: reqwest::Client,
}

impl Worker {
    pub(crate) fn from_env() -> anyhow::Result<Self> {
        let member = std::env::var("TOKOVOUCHER_SETTLEMENT_MEMBER")?;
        let secret = std::env::var("TOKOVOUCHER_SETTLEMENT_SECRET")?;
        anyhow::ensure!(
            !member.trim().is_empty() && !secret.trim().is_empty(),
            "Toko Voucher account not configured"
        );
        let base = match std::env::var("PROVIDER_MODE").as_deref() {
            Ok("live") => reqwest::Url::parse("https://api.tokovoucher.net/")?,
            Ok("sandbox") => {
                let url =
                    reqwest::Url::parse(&std::env::var("PROVIDER_SANDBOX_TOKOVOUCHER_BASE_URL")?)?;
                anyhow::ensure!(
                    url.host_str() == Some("127.0.0.1"),
                    "Toko Voucher sandbox must use loopback"
                );
                url
            }
            _ => anyhow::bail!("Toko Voucher dispatch requires explicit live or sandbox mode"),
        };
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(5))
            .build()?;
        Ok(Self {
            member,
            secret,
            base,
            client,
        })
    }

    pub(crate) async fn run(&self, pool: &PgPool, scope: Scope) {
        let mut ticks = tokio::time::interval(Duration::from_secs(1));
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        tracing::info!("Toko Voucher CEKFF web wallet dispatch ready");
        loop {
            ticks.tick().await;
            if let Err(error) = self.dispatch_one(pool, scope).await {
                tracing::warn!(%error, "Toko Voucher outbox operation failed");
            }
        }
    }

    async fn dispatch_one(&self, pool: &PgPool, scope: Scope) -> Result<(), sqlx::Error> {
        let job = sqlx::query_as::<_, (String, String)>(
            "WITH next AS (
                SELECT o.ref_id,t.target FROM provider_outbox o
                JOIN financial_transactions t ON t.reference_id=o.ref_id
                JOIN products p ON p.id=t.product_id
                WHERE o.state='pending' AND t.kind='member' AND t.status='pending' AND NOT t.refunded
                  AND t.source='web' AND o.payload->>'source'='web' AND t.amount>=5
                  AND o.lease_generation=0 AND o.provider_result IS NULL
                  AND lower(trim(o.payload->>'provider'))='tokovoucher'
                  AND o.payload->>'productCode'='CEKFF' AND o.payload->>'sku'='CEKFF'
                  AND t.snapshot #>> '{product,code}'='CEKFF' AND t.snapshot #>> '{product,vendorSku}'='CEKFF'
                  AND lower(trim(t.snapshot #>> '{product,vendorName}'))='tokovoucher'
                  AND p.status AND p.code='CEKFF' AND p.vendor_sku='CEKFF' AND p.cost_price=5
                  AND lower(trim(p.vendor_name))='tokovoucher' AND t.server_id=''
                  AND t.target<>'' AND t.target=o.payload->>'target'
                ORDER BY o.created_at,o.id LIMIT 1 FOR UPDATE OF t,o SKIP LOCKED
             ) UPDATE provider_outbox o SET state='sending',lease_generation=lease_generation+1
               FROM next WHERE o.ref_id=next.ref_id RETURNING o.ref_id,next.target",
        ).fetch_optional(pool).await?;
        let (outbox_ref, reference, target) = if let Some((reference, target)) = job {
            (reference.clone(), reference, target)
        } else if scope == Scope::Members {
            return Ok(());
        } else if let Some(job) = Self::claim_guest(pool).await? {
            job
        } else {
            return Ok(());
        };
        if self.quote().await != Some(true) {
            tracing::warn!(%reference, "CEKFF quote unavailable or changed; purchase not submitted");
            if apply_financial_webhook(
                pool,
                "tokovoucher",
                &reference,
                "failed",
                b"CEKFF quote rejected before purchase",
                "internal-dispatch",
                None,
            )
            .await
            .is_ok()
            {
                return Ok(());
            }
        } else if let Some(receipt) = self.submit(&reference, &target).await {
            match receipt["status"].as_str() {
                Some("pending") => {
                    sqlx::query("UPDATE provider_outbox SET state='sent',provider_result='pending' WHERE ref_id=$1 AND state='sending'")
                        .bind(&outbox_ref).execute(pool).await?;
                    return Ok(());
                }
                Some(status @ ("sukses" | "gagal")) => {
                    let status = if status == "sukses" {
                        "success"
                    } else {
                        "failed"
                    };
                    let sn = receipt["sn"]
                        .as_str()
                        .filter(|s| !s.is_empty() && s.len() <= 512);
                    if apply_financial_webhook(
                        pool,
                        "tokovoucher",
                        &reference,
                        status,
                        receipt.to_string().as_bytes(),
                        "internal-dispatch",
                        sn,
                    )
                    .await
                    .is_ok()
                    {
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        let changed = sqlx::query(
            "UPDATE provider_outbox SET state='ambiguous' WHERE ref_id=$1 AND state='sending'",
        )
        .bind(&outbox_ref)
        .execute(pool)
        .await?;
        if changed.rows_affected() != 0 {
            tracing::warn!(%reference, "Toko Voucher order needs reconciliation; purchase will not be retried");
        }
        Ok(())
    }

    async fn claim_guest(pool: &PgPool) -> Result<Option<(String, String, String)>, sqlx::Error> {
        let mut tx = pool.begin().await?;
        let row = sqlx::query_as::<_, (uuid::Uuid, String, String, String)>(
            "SELECT g.id,o.ref_id,g.provider_ref,g.target FROM guest_transactions g
             JOIN provider_outbox o ON o.ref_id=g.invoice_number
             WHERE g.payment_status='paid' AND g.transaction_status='processing' AND g.provider_ref IS NOT NULL
               AND o.state='pending' AND o.payload->>'source'='guest' AND o.payload->>'guestTransactionId'=g.id::text
               AND o.payload->>'provider'='tokovoucher' AND o.payload->>'productCode'='CEKFF'
               AND o.payload->>'sku'='CEKFF' AND o.payload->>'target'=g.target AND g.amount=10000
             ORDER BY o.created_at,o.id LIMIT 1 FOR UPDATE OF g,o SKIP LOCKED",
        ).fetch_optional(&mut *tx).await?;
        let Some((id, outbox, reference, target)) = row else {
            return Ok(None);
        };
        sqlx::query("UPDATE guest_transactions SET snapshot=jsonb_set(snapshot,'{dispatchProvider}',to_jsonb('tokovoucher'::text)) WHERE id=$1")
            .bind(id).execute(&mut *tx).await?;
        sqlx::query("UPDATE provider_outbox SET state='sending',lease_generation=lease_generation+1 WHERE ref_id=$1")
            .bind(&outbox).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(Some((outbox, reference, target)))
    }

    async fn quote(&self) -> Option<bool> {
        let signature = format!(
            "{:x}",
            md5::compute(format!("{}:{}", self.member, self.secret))
        );
        let body: Value = self
            .client
            .get(self.base.join("produk/code").ok()?)
            .query(&[
                ("member_code", self.member.as_str()),
                ("signature", signature.as_str()),
                ("kode", "CEKFF"),
            ])
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let data = body.get("data")?;
        let product = if let Some(list) = data.as_array() {
            let mut matches = list.iter().filter(|item| item["code"] == "CEKFF");
            let product = matches.next()?;
            if matches.next().is_some() {
                return Some(false);
            }
            product
        } else {
            data
        };
        Some(
            product["code"] == "CEKFF"
                && matches!(product["status"].as_i64(), Some(1))
                && matches!(product["price"].as_i64(), Some(5)),
        )
    }

    async fn submit(&self, reference: &str, target: &str) -> Option<Value> {
        let signature = format!(
            "{:x}",
            md5::compute(format!("{}:{}:{reference}", self.member, self.secret))
        );
        let receipt: Value = self.client.post(self.base.join("v1/transaksi").ok()?).json(&json!({"ref_id":reference,"produk":"CEKFF","tujuan":target,"member_code":self.member,"signature":signature})).send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
        (receipt["ref_id"] == reference).then_some(receipt)
    }
}
