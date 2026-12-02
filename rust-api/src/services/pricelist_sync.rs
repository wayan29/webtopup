//! Durable, fenced Digiflazz snapshot synchronization. Never updates selling prices.
use std::{collections::HashSet, time::Duration};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, Row};
use uuid::Uuid;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const OPERATION_TIMEOUT: Duration = Duration::from_secs(90);
// Longer than the entire bounded operation; an expired owner cannot publish a snapshot.
const LEASE_SECONDS: i32 = 120;
const COOLDOWN_SECONDS: i32 = 300;
const FAILED: &str = "Gagal mengambil pricelist dari Digiflazz";
const INTERRUPTED: &str =
    "Sinkronisasi sebelumnya terhenti. Silakan coba lagi setelah jeda selesai";

#[derive(Debug, Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SyncSettings {
    pub enabled: bool,
    pub interval_minutes: i32,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
    pub next_run_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub running: bool,
    pub cooldown_until: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsInput {
    pub enabled: bool,
    pub interval_minutes: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SyncError {
    Running,
    Cooldown,
    NotDue,
    Provider,
    Storage,
}
impl SyncError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Running => "Sinkronisasi pricelist sedang berjalan",
            Self::Cooldown => "Mohon tunggu jeda pembaruan pricelist selesai",
            Self::NotDue => "Sinkronisasi otomatis belum dijadwalkan",
            Self::Provider => FAILED,
            Self::Storage => "Penyimpanan sinkronisasi pricelist tidak tersedia",
        }
    }
}
impl From<sqlx::Error> for SyncError {
    fn from(_: sqlx::Error) -> Self {
        Self::Storage
    }
}

pub async fn settings(pool: &PgPool) -> Result<SyncSettings, sqlx::Error> {
    sqlx::query_as("SELECT enabled, interval_minutes, last_attempt_at, last_success_at, next_run_at, CASE WHEN lease_token IS NOT NULL AND lease_until <= now() THEN $1 ELSE last_error END AS last_error, coalesce(lease_until > now(), false) AS running, cooldown_until FROM provider_pricelist_sync WHERE provider='digiflazz'")
        .bind(INTERRUPTED).fetch_one(pool).await
}

pub async fn save_settings(
    pool: &PgPool,
    input: &SettingsInput,
) -> Result<SyncSettings, sqlx::Error> {
    sqlx::query("UPDATE provider_pricelist_sync SET enabled=$1, interval_minutes=$2, next_run_at=CASE WHEN $1 THEN now()+make_interval(mins => $2) ELSE NULL END WHERE provider='digiflazz'")
        .bind(input.enabled).bind(input.interval_minutes).execute(pool).await?;
    settings(pool).await
}

async fn claim(pool: &PgPool, scheduled: bool) -> Result<Uuid, SyncError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET LOCAL statement_timeout='10s'")
        .execute(&mut *tx)
        .await?;
    let row = sqlx::query("SELECT enabled, coalesce(next_run_at<=now(),false) AS due, coalesce(lease_until>now(),false) AS running, coalesce(cooldown_until>now(),false) AS cooling FROM provider_pricelist_sync WHERE provider='digiflazz' FOR UPDATE")
        .fetch_one(&mut *tx).await?;
    if scheduled && (!row.get::<bool, _>("enabled") || !row.get::<bool, _>("due")) {
        return Err(SyncError::NotDue);
    }
    if row.get::<bool, _>("running") {
        return Err(SyncError::Running);
    }
    if row.get::<bool, _>("cooling") {
        return Err(SyncError::Cooldown);
    }
    let token = Uuid::new_v4();
    // Persist cooldown before sending anything, including unsuccessful attempts and crashes.
    sqlx::query("UPDATE provider_pricelist_sync SET lease_token=$1, lease_until=now()+make_interval(secs => $2::integer::double precision), last_attempt_at=now(), cooldown_until=now()+make_interval(secs => $3::integer::double precision), last_error=NULL, next_run_at=CASE WHEN enabled THEN now()+make_interval(mins => interval_minutes) ELSE NULL END WHERE provider='digiflazz'")
        .bind(token).bind(LEASE_SECONDS).bind(COOLDOWN_SECONDS).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(token)
}

async fn fetch(username: &str, secret: &str, base_url: &str) -> Result<Vec<Value>, SyncError> {
    if username.is_empty() || secret.is_empty() {
        return Err(SyncError::Provider);
    }
    let signature = format!("{:x}", md5::compute(format!("{username}{secret}pricelist")));
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|_| SyncError::Provider)?;
    let response = client
        .post(format!("{}/price-list", base_url.trim_end_matches('/')))
        .json(&serde_json::json!({"cmd":"prepaid","username":username,"sign":signature}))
        .send()
        .await
        .map_err(|_| SyncError::Provider)?;
    if !response.status().is_success() {
        return Err(SyncError::Provider);
    }
    let mut body: Value = response.json().await.map_err(|_| SyncError::Provider)?;
    let Value::Array(items) = body.get_mut("data").map(Value::take).unwrap_or(Value::Null) else {
        return Err(SyncError::Provider);
    };
    if items.is_empty() {
        return Err(SyncError::Provider);
    }
    let mut skus = HashSet::with_capacity(items.len());
    for item in &items {
        let sku = item
            .get("buyer_sku_code")
            .and_then(Value::as_str)
            .filter(|sku| !sku.trim().is_empty())
            .ok_or(SyncError::Provider)?;
        if !skus.insert(sku) {
            return Err(SyncError::Provider);
        }
    }
    Ok(items)
}

async fn publish(pool: &PgPool, token: Uuid, items: &[Value]) -> Result<(), SyncError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET LOCAL statement_timeout='10s'")
        .execute(&mut *tx)
        .await?;
    let owns = sqlx::query_scalar::<_, bool>("SELECT lease_token=$1 AND lease_until>now() FROM provider_pricelist_sync WHERE provider='digiflazz' FOR UPDATE")
        .bind(token).fetch_one(&mut *tx).await?;
    if !owns {
        return Err(SyncError::Storage);
    }
    sqlx::query("DELETE FROM provider_pricelist WHERE provider='digiflazz'")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO provider_pricelist(provider,sku,data) SELECT 'digiflazz',item->>'buyer_sku_code',item FROM jsonb_array_elements($1::jsonb) item")
        .bind(sqlx::types::Json(items)).execute(&mut *tx).await?;
    sqlx::query("UPDATE provider_pricelist_sync SET last_success_at=now(),last_error=NULL,lease_token=NULL,lease_until=NULL WHERE provider='digiflazz' AND lease_token=$1")
        .bind(token).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

/// All remote pricelist requests, including explicit selling-price sync, enter here.
/// The lease is durable and bounded; publication is fenced by its unique token.
pub async fn run(
    pool: &PgPool,
    username: &str,
    secret: &str,
    base_url: &str,
    scheduled: bool,
) -> Result<Vec<Value>, SyncError> {
    let token = claim(pool, scheduled).await?;
    let operation = async {
        let items = fetch(username, secret, base_url).await?;
        publish(pool, token, &items).await?;
        Ok(items)
    };
    let result = tokio::time::timeout(OPERATION_TIMEOUT, operation)
        .await
        .unwrap_or(Err(SyncError::Provider));
    if let Err(error) = &result {
        // Fencing prevents a stale task from clearing a newer task's lease or status.
        sqlx::query("UPDATE provider_pricelist_sync SET last_error=$2,lease_token=NULL,lease_until=NULL WHERE provider='digiflazz' AND lease_token=$1")
            .bind(token).bind(error.message()).execute(pool).await?;
    }
    result
}
