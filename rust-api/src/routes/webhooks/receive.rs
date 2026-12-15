use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{OriginalUri, State},
    http::HeaderMap,
    response::IntoResponse,
};
use hmac::{Hmac, Mac};
use sha1::Sha1;

use crate::state::AppState;

use super::{responses::status_message, store::setting_string, utils::has_whitelist};

pub async fn receive(
    State(state): State<Arc<AppState>>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let provider = uri.path().rsplit('/').next().unwrap_or("");
    if !matches!(provider, "digiflazz" | "tokovoucher") {
        return status_message(
            axum::http::StatusCode::NOT_FOUND,
            "Webhook provider not found",
        );
    }
    if let Err(response) = crate::security::require_proxy_context(&headers, &state) {
        return response;
    }
    let whitelist_key = if provider == "digiflazz" {
        "digiflazzWhitelistIP"
    } else {
        "tokovoucherWhitelistIP"
    };
    let Ok(whitelist) = setting_string(&state.pg_pool, whitelist_key).await else {
        return status_message(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "Webhook store unavailable",
        );
    };
    let whitelist = if whitelist.is_empty() {
        std::env::var(format!("{}_ALLOWLIST", provider.to_ascii_uppercase())).unwrap_or_default()
    } else {
        whitelist
    };
    if provider == "tokovoucher" && !has_whitelist(&whitelist) {
        return status_message(
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "Webhook protection is not configured",
        );
    }
    let request_ip = client_ip(&headers);
    if has_whitelist(&whitelist)
        && !whitelist
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .any(|rule| ip_matches_rule(&request_ip, rule))
    {
        return status_message(axum::http::StatusCode::FORBIDDEN, "IP not allowed");
    }
    let single_header = |name: &str| {
        let mut values = headers.get_all(name).iter();
        let value = values.next()?.to_str().ok()?;
        values.next().is_none().then_some(value)
    };
    if provider == "digiflazz" {
        let secret = if let Ok(relay_secret) = std::env::var("DIGIFLAZZ_RELAY_SECRET") {
            relay_secret
        } else {
            let Ok(stored) = setting_string(&state.pg_pool, "digiflazzWebhookSecret").await else {
                return status_message(
                    axum::http::StatusCode::SERVICE_UNAVAILABLE,
                    "Webhook store unavailable",
                );
            };
            if stored.is_empty() {
                std::env::var("WEBHOOK_SHARED_SECRET").unwrap_or_default()
            } else {
                stored
            }
        };
        if secret.trim().is_empty() {
            return status_message(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "Webhook protection is not configured",
            );
        }
        if !single_header("x-hub-signature")
            .is_some_and(|value| signature_matches(secret.as_bytes(), &body, value))
        {
            return status_message(axum::http::StatusCode::UNAUTHORIZED, "Invalid signature");
        }
    }
    let payload: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(payload) => payload,
        Err(_) => {
            return status_message(
                axum::http::StatusCode::BAD_REQUEST,
                "Invalid webhook payload",
            )
        }
    };
    let data = if provider == "digiflazz" {
        &payload["data"]
    } else {
        &payload
    };
    let Some(ref_id) = data["ref_id"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 128)
    else {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            "Invalid webhook payload",
        );
    };
    let verified_data;
    let data = if provider == "tokovoucher" {
        let dedicated = std::env::var("TOKOVOUCHER_SETTLEMENT_MEMBER")
            .ok()
            .zip(std::env::var("TOKOVOUCHER_SETTLEMENT_SECRET").ok());
        let dedicated_receiver = dedicated.is_some();
        let (member, secret, base_url) = if let Some((member, secret)) = dedicated {
            (member, secret, "https://api.tokovoucher.net".into())
        } else {
            match super::store::tokovoucher_credentials(&state.pg_pool).await {
                Ok(credentials) => credentials,
                Err(_) => {
                    return status_message(
                        axum::http::StatusCode::SERVICE_UNAVAILABLE,
                        "Webhook store unavailable",
                    )
                }
            }
        };
        if member.is_empty() || secret.is_empty() {
            return status_message(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "Webhook protection is not configured",
            );
        }
        let expected = format!("{:x}", md5::compute(format!("{member}:{secret}:{ref_id}")));
        if !single_header("x-tokovoucher-authorization").is_some_and(|value| {
            bool::from(subtle::ConstantTimeEq::ct_eq(
                value.as_bytes(),
                expected.as_bytes(),
            ))
        }) {
            return status_message(axum::http::StatusCode::UNAUTHORIZED, "Invalid signature");
        }
        if dedicated_receiver {
            let bound = sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM guest_transactions WHERE provider_ref=$1 AND payment_status='paid' AND snapshot->>'dispatchProvider'='tokovoucher') OR EXISTS(SELECT 1 FROM financial_transactions t JOIN provider_outbox o ON o.ref_id=t.reference_id WHERE t.reference_id=$1 AND t.kind='member' AND o.state IN ('sending','ambiguous','sent') AND lower(trim(o.payload->>'provider'))='tokovoucher')")
                .bind(ref_id).fetch_one(&state.pg_pool).await;
            match bound {
                Ok(true) => {}
                Ok(false) => return axum::http::StatusCode::NO_CONTENT.into_response(),
                Err(_) => {
                    return status_message(
                        axum::http::StatusCode::SERVICE_UNAVAILABLE,
                        "Webhook store unavailable",
                    )
                }
            }
        }
        // The authorization header authenticates the reference, not the callback body.
        // Settle only from the provider's authenticated status endpoint.
        let base_url = if std::env::var("PROVIDER_MODE").as_deref() == Ok("sandbox") {
            std::env::var("PROVIDER_SANDBOX_TOKOVOUCHER_BASE_URL").unwrap_or_default()
        } else if base_url.trim().is_empty() {
            "https://api.tokovoucher.net".into()
        } else {
            base_url
        };
        let result = async {
            let url = reqwest::Url::parse(&format!(
                "{}/v1/transaksi/status",
                base_url.trim().trim_end_matches('/')
            ))
            .ok()?;
            if url.scheme() != "https"
                && !(std::env::var("PROVIDER_MODE").as_deref() == Ok("sandbox")
                    && url.host_str() == Some("127.0.0.1"))
            {
                return None;
            }
            let response = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .ok()?
                .post(url)
                .json(
                    &serde_json::json!({"ref_id":ref_id,"member_code":member,"signature":expected}),
                )
                .send()
                .await
                .ok()?
                .error_for_status()
                .ok()?;
            let data: serde_json::Value = response.json().await.ok()?;
            (data["ref_id"].as_str() == Some(ref_id)).then_some(data)
        }
        .await;
        let Some(result) = result else {
            return status_message(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "Provider status unavailable",
            );
        };
        verified_data = result;
        &verified_data
    } else {
        data
    };
    let status = match data["status"]
        .as_str()
        .map(|status| status.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("sukses") => "success",
        Some("gagal") => "failed",
        Some("pending") => {
            return axum::Json(serde_json::json!({"status":"pending","provider":provider}))
                .into_response()
        }
        _ => {
            return status_message(
                axum::http::StatusCode::BAD_REQUEST,
                "Invalid webhook payload",
            )
        }
    };
    let sn = data["sn"]
        .as_str()
        .filter(|sn| sn.len() <= 512 && !sn.is_empty());
    match apply_financial_webhook(
        &state.pg_pool,
        provider,
        ref_id,
        status,
        &body,
        &request_ip,
        sn,
    )
    .await
    {
        Ok(result) => {
            axum::Json(serde_json::json!({"status":result,"provider":provider})).into_response()
        }
        Err(()) => status_message(
            axum::http::StatusCode::CONFLICT,
            "Webhook transition rejected",
        ),
    }
}

pub(in crate::routes) async fn apply_financial_webhook(
    pool: &sqlx::PgPool,
    provider: &str,
    ref_id: &str,
    status: &str,
    body: &[u8],
    request_ip: &str,
    sn: Option<&str>,
) -> Result<&'static str, ()> {
    use sha2::{Digest, Sha256};
    let digest = format!("{:x}", Sha256::digest(body));
    let mut tx = pool.begin().await.map_err(|_| ())?;
    // A member callback requires the outbox dispatch claim. A guest uses the separate
    // provider reference recorded by payment confirmation, not the unpaid invoice number.
    let order = sqlx::query_as::<_, (uuid::Uuid, Option<uuid::Uuid>, i64, String, bool, serde_json::Value)>(
        // Only a member checkout has a wallet debit that this callback can reverse.
        "SELECT id,user_id,amount,status,refunded,snapshot FROM financial_transactions WHERE reference_id=$1 AND kind='member' FOR UPDATE")
        .bind(ref_id).fetch_optional(&mut *tx).await.map_err(|_| ())?;
    let Some((order_id, user_id, amount, current_status, refunded, snapshot)) = order else {
        return apply_guest_webhook(tx, provider, ref_id, status, &digest, request_ip, sn).await;
    };
    let owner = user_id.ok_or(())?;
    let dispatch: Option<String> = sqlx::query_scalar("SELECT payload->>'provider' FROM provider_outbox WHERE ref_id=$1 AND state IN ('sending','ambiguous','sent') AND payload->>'provider' IS NOT NULL FOR UPDATE")
        .bind(ref_id).fetch_optional(&mut *tx).await.map_err(|_| ())?;
    let order_provider = dispatch.as_deref().map(str::trim).ok_or(())?;
    if crate::routes::transactions::provider::dispatch_provider(order_provider) != Some(provider)
        || amount <= 0
        || snapshot
            .get("userId")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| value != owner.to_string())
    {
        return Err(());
    }
    let event = sqlx::query_as::<_, (String, bool)>(
        "SELECT status,refunded FROM webhook_events WHERE provider=$1 AND ref_id=$2 FOR UPDATE",
    )
    .bind(provider)
    .bind(ref_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ())?;
    if let Some((old, _)) = &event {
        if old == status {
            return Ok("replay");
        }
    }
    if status == "failed" {
        if event.is_some() || current_status == "success" {
            return Err(());
        }
        if current_status == "failed" {
            return Ok("replay");
        }
        let direction: i16 = 1;
        let kind = "refund";
        let balance: i64 = sqlx::query_scalar("SELECT balance FROM users WHERE id=$1 FOR UPDATE")
            .bind(owner)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| ())?
            .ok_or(())?;
        let next = balance
            .checked_add(i64::from(direction).checked_mul(amount).ok_or(())?)
            .ok_or(())?;
        if next < 0 {
            return Err(());
        }
        sqlx::query("INSERT INTO ledger_entries(user_id,source,kind,direction,amount,balance_after) VALUES($1,$2,$3,$4,$5,$6)").bind(owner).bind(format!("webhook-{}:{provider}:{ref_id}", if direction < 0 { "correction" } else { "refund" })).bind(kind).bind(direction).bind(amount).bind(next).execute(&mut *tx).await.map_err(|_| ())?;
        sqlx::query("UPDATE users SET balance=$2,updated_at=now() WHERE id=$1")
            .bind(owner)
            .bind(next)
            .execute(&mut *tx)
            .await
            .map_err(|_| ())?;
        let now_refunded = direction > 0;
        sqlx::query("UPDATE financial_transactions SET status='failed',refunded=$2,sn=COALESCE($3,sn),updated_at=now() WHERE id=$1").bind(order_id).bind(now_refunded).bind(sn).execute(&mut *tx).await.map_err(|_| ())?;
    } else {
        if current_status == "failed" || refunded {
            if !event
                .as_ref()
                .is_some_and(|(old, was_refunded)| old == "failed" && *was_refunded)
            {
                return Err(());
            }
            let balance: i64 =
                sqlx::query_scalar("SELECT balance FROM users WHERE id=$1 FOR UPDATE")
                    .bind(owner)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|_| ())?
                    .ok_or(())?;
            let next = balance
                .checked_sub(amount)
                .filter(|value| *value >= 0)
                .ok_or(())?;
            sqlx::query("INSERT INTO ledger_entries(user_id,source,kind,direction,amount,balance_after) VALUES($1,$2,'debit',-1,$3,$4)").bind(owner).bind(format!("webhook-correction:{provider}:{ref_id}")).bind(amount).bind(next).execute(&mut *tx).await.map_err(|_| ())?;
            sqlx::query("UPDATE users SET balance=$2,updated_at=now() WHERE id=$1")
                .bind(owner)
                .bind(next)
                .execute(&mut *tx)
                .await
                .map_err(|_| ())?;
        }
        sqlx::query("UPDATE financial_transactions SET status='success',refunded=false,sn=COALESCE($2,sn),updated_at=now() WHERE id=$1").bind(order_id).bind(sn).execute(&mut *tx).await.map_err(|_| ())?;
    }
    sqlx::query("INSERT INTO webhook_events(provider,ref_id,status,payload_digest,refunded) VALUES($1,$2,$3,$4,$5) ON CONFLICT(provider,ref_id) DO UPDATE SET status=EXCLUDED.status,payload_digest=EXCLUDED.payload_digest,refunded=EXCLUDED.refunded")
        .bind(provider).bind(ref_id).bind(status).bind(digest).bind(status == "failed").execute(&mut *tx).await.map_err(|_| ())?;
    sqlx::query(
        "INSERT INTO financial_status_events(transaction_id,status,payload) VALUES($1,$2,$3)",
    )
    .bind(order_id)
    .bind(status)
    .bind(serde_json::json!({"provider":provider,"referenceId":ref_id,"requestIp":request_ip}))
    .execute(&mut *tx)
    .await
    .map_err(|_| ())?;
    sqlx::query("INSERT INTO webhook_event_logs(provider,event,reference_id,status,message,verified,request_ip) VALUES($1,'financial_callback',$2,$3,'applied',true,$4)").bind(provider).bind(ref_id).bind(status).bind(request_ip).execute(&mut *tx).await.map_err(|_| ())?;
    sqlx::query("UPDATE provider_outbox SET state='sent', provider_result=$2 WHERE ref_id=$1")
        .bind(ref_id)
        .bind(status)
        .execute(&mut *tx)
        .await
        .map_err(|_| ())?;
    tx.commit().await.map_err(|_| ())?;
    Ok("applied")
}

async fn apply_guest_webhook(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    provider: &str,
    ref_id: &str,
    status: &str,
    digest: &str,
    request_ip: &str,
    sn: Option<&str>,
) -> Result<&'static str, ()> {
    let rows: Vec<(uuid::Uuid, String, String)> = sqlx::query_as("SELECT id,transaction_status,invoice_number FROM guest_transactions WHERE provider_ref=$1 AND payment_status='paid' AND snapshot->>'dispatchProvider'=$2 LIMIT 2 FOR UPDATE")
        .bind(ref_id).bind(provider).fetch_all(&mut *tx).await.map_err(|_| ())?;
    let [(id, current, invoice)] = rows.as_slice() else {
        return Err(());
    };
    if current == status {
        return Ok("replay");
    }
    if !matches!(current.as_str(), "pending" | "processing") {
        return Err(());
    }
    sqlx::query("UPDATE guest_transactions SET transaction_status=$2,sn=COALESCE($3,sn),status_updated_at=now(),updated_at=now() WHERE id=$1")
        .bind(id).bind(status).bind(sn).execute(&mut *tx).await.map_err(|_| ())?;
    sqlx::query("INSERT INTO webhook_events(provider,ref_id,status,payload_digest,refunded) VALUES($1,$2,$3,$4,false)")
        .bind(provider).bind(ref_id).bind(status).bind(digest).execute(&mut *tx).await.map_err(|_| ())?;
    let payload =
        serde_json::json!({"provider":provider,"referenceId":ref_id,"requestIp":request_ip});
    sqlx::query("INSERT INTO guest_transaction_status_events(transaction_id,status,payload) VALUES($1,$2,$3)")
        .bind(id).bind(status).bind(payload).execute(&mut *tx).await.map_err(|_| ())?;
    sqlx::query("INSERT INTO webhook_event_logs(provider,event,reference_id,status,message,verified,request_ip) VALUES($1,'guest_callback',$2,$3,'applied',true,$4)").bind(provider).bind(ref_id).bind(status).bind(request_ip).execute(&mut *tx).await.map_err(|_| ())?;
    sqlx::query("UPDATE provider_outbox SET state='sent',provider_result=$2 WHERE ref_id=$1 AND payload->>'guestTransactionId'=$3")
        .bind(invoice).bind(status).bind(id.to_string()).execute(&mut *tx).await.map_err(|_| ())?;
    tx.commit().await.map_err(|_| ())?;
    Ok("applied")
}

fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next_back())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            headers
                .get("x-real-ip")
                .and_then(|value| value.to_str().ok())
                .map(str::trim)
        })
        .filter(|value| !value.is_empty())
        .unwrap_or("unknown")
        .to_string()
}
fn ip_matches_rule(client_ip: &str, rule: &str) -> bool {
    if client_ip == rule {
        return true;
    }
    let Some((range_ip, prefix)) = rule.split_once('/') else {
        return false;
    };
    let (Ok(client), Ok(range), Ok(prefix)) = (
        client_ip.parse::<std::net::Ipv4Addr>(),
        range_ip.parse::<std::net::Ipv4Addr>(),
        prefix.parse::<u8>(),
    ) else {
        return false;
    };
    if prefix > 32 {
        return false;
    }
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    (u32::from(client) & mask) == (u32::from(range) & mask)
}

fn signature_matches(secret: &[u8], body: &[u8], signature: &str) -> bool {
    let Ok(mut mac) = <Hmac<Sha1> as Mac>::new_from_slice(secret) else {
        return false;
    };
    mac.update(body);
    let expected = format!("sha1={}", hex(mac.finalize().into_bytes().as_slice()));
    signature.len() == expected.len()
        && subtle::ConstantTimeEq::ct_eq(signature.as_bytes(), expected.as_bytes()).into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::{hex, signature_matches};
    use hmac::{Hmac, Mac};
    use sha1::Sha1;

    #[test]
    fn accepts_exact_raw_body_and_rejects_reordered_json() {
        let secret = b"webhook-secret";
        let raw = br#"{"ref_id":"REF-1","status":"failed"}"#;
        let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(secret).expect("key");
        mac.update(raw);
        let signature = format!("sha1={}", hex(mac.finalize().into_bytes().as_slice()));
        assert!(signature_matches(secret, raw, &signature));
        assert!(!signature_matches(
            secret,
            br#"{"status":"failed","ref_id":"REF-1"}"#,
            &signature
        ));
        assert!(!signature_matches(secret, raw, "sha1=00"));
    }
}
