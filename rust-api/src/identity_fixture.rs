//! Disposable, synthetic-only identity data for local previews and integration tests.
//!
//! Call `cleanup().await` after stopping request producers (including on test errors).
//! Drop is a cancellation safety net, not a substitute for awaited cleanup: process
//! termination or a stopped Tokio runtime cannot run asynchronous destruction.

use std::{
    net::IpAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use anyhow::{bail, Context};
use axum::{extract::State, http::HeaderMap, Json};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, RngCore};
use sqlx::{postgres::PgPoolOptions, PgPool};
use tokio::sync::Mutex;
use url::Url;
use uuid::Uuid;

use crate::state::{AppState, RecoveryEncryptionKeyRing, RotationKeyRing};

const DATABASE_PREFIX: &str = "webtopup_ci_identity_";
const REDIS_PREFIX: &str = "webtopup:ci:identity:";
const KEY_ID: &str = "fixture";

// Explicit filenames avoid migration-version collisions (there are two 0014s),
// filesystem ordering differences, and the sqlx migrate feature/dependency.
const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_identity.sql",
        include_str!("../migrations/0001_identity.sql"),
    ),
    (
        "0002_auth_sessions.sql",
        include_str!("../migrations/0002_auth_sessions.sql"),
    ),
    (
        "0003_refresh_rotation.sql",
        include_str!("../migrations/0003_refresh_rotation.sql"),
    ),
    (
        "0004_security_controls.sql",
        include_str!("../migrations/0004_security_controls.sql"),
    ),
    (
        "0005_two_factor.sql",
        include_str!("../migrations/0005_two_factor.sql"),
    ),
    (
        "0006_idle_lock.sql",
        include_str!("../migrations/0006_idle_lock.sql"),
    ),
    (
        "0007_catalog.sql",
        include_str!("../migrations/0007_catalog.sql"),
    ),
    (
        "0008_vendor_pricing.sql",
        include_str!("../migrations/0008_vendor_pricing.sql"),
    ),
    (
        "0009_payment_references.sql",
        include_str!("../migrations/0009_payment_references.sql"),
    ),
    (
        "0010_wallet_ledger.sql",
        include_str!("../migrations/0010_wallet_ledger.sql"),
    ),
    (
        "0011_idempotency.sql",
        include_str!("../migrations/0011_idempotency.sql"),
    ),
    (
        "0012_provider_outbox.sql",
        include_str!("../migrations/0012_provider_outbox.sql"),
    ),
    (
        "0013_orders.sql",
        include_str!("../migrations/0013_orders.sql"),
    ),
    (
        "0014_deposit_actions.sql",
        include_str!("../migrations/0014_deposit_actions.sql"),
    ),
    (
        "0014_user_security_generation.sql",
        include_str!("../migrations/0014_user_security_generation.sql"),
    ),
    (
        "0015_guest_checkout.sql",
        include_str!("../migrations/0015_guest_checkout.sql"),
    ),
    (
        "0016_financial_webhooks.sql",
        include_str!("../migrations/0016_financial_webhooks.sql"),
    ),
    (
        "0017_webhook_refunds.sql",
        include_str!("../migrations/0017_webhook_refunds.sql"),
    ),
    (
        "0018_seller_callbacks.sql",
        include_str!("../migrations/0018_seller_callbacks.sql"),
    ),
    (
        "0019_managed_assets.sql",
        include_str!("../migrations/0019_managed_assets.sql"),
    ),
    (
        "0020_site_settings.sql",
        include_str!("../migrations/0020_site_settings.sql"),
    ),
    (
        "0021_sliders.sql",
        include_str!("../migrations/0021_sliders.sql"),
    ),
    (
        "0022_rewards.sql",
        include_str!("../migrations/0022_rewards.sql"),
    ),
    (
        "0023_open_api_credentials.sql",
        include_str!("../migrations/0023_open_api_credentials.sql"),
    ),
    (
        "0024_reward_claim_scope.sql",
        include_str!("../migrations/0024_reward_claim_scope.sql"),
    ),
    (
        "0025_audit_notifications.sql",
        include_str!("../migrations/0025_audit_notifications.sql"),
    ),
    (
        "0026_report_snapshots.sql",
        include_str!("../migrations/0026_report_snapshots.sql"),
    ),
    (
        "0027_catalog_contract.sql",
        include_str!("../migrations/0027_catalog_contract.sql"),
    ),
    (
        "0029_content_contract.sql",
        include_str!("../migrations/0029_content_contract.sql"),
    ),
    (
        "0030_assets_contract.sql",
        include_str!("../migrations/0030_assets_contract.sql"),
    ),
    (
        "0032_products_contract.sql",
        include_str!("../migrations/0032_products_contract.sql"),
    ),
    (
        "0033_financial_contract.sql",
        include_str!("../migrations/0033_financial_contract.sql"),
    ),
    (
        "0034_seller_webhook_contract.sql",
        include_str!("../migrations/0034_seller_webhook_contract.sql"),
    ),
    (
        "0041_vendors_contract.sql",
        include_str!("../migrations/0041_vendors_contract.sql"),
    ),
    (
        "0042_rewards_contract.sql",
        include_str!("../migrations/0042_rewards_contract.sql"),
    ),
    (
        "0043_slider_runtime_contract.sql",
        include_str!("../migrations/0043_slider_runtime_contract.sql"),
    ),
    (
        "0044_sql_auth_runtime_contract.sql",
        include_str!("../migrations/0044_sql_auth_runtime_contract.sql"),
    ),
    (
        "0045_payment_methods_contract.sql",
        include_str!("../migrations/0045_payment_methods_contract.sql"),
    ),
    (
        "0046_open_api_secret_envelope.sql",
        include_str!("../migrations/0046_open_api_secret_envelope.sql"),
    ),
    (
        "0047_guest_runtime_contract.sql",
        include_str!("../migrations/0047_guest_runtime_contract.sql"),
    ),
    (
        "0048_deposit_runtime_contract.sql",
        include_str!("../migrations/0048_deposit_runtime_contract.sql"),
    ),
    (
        "0049_transaction_runtime_contract.sql",
        include_str!("../migrations/0049_transaction_runtime_contract.sql"),
    ),
    (
        "0050_open_api_runtime_contract.sql",
        include_str!("../migrations/0050_open_api_runtime_contract.sql"),
    ),
    (
        "0053_transaction_admin_audit.sql",
        include_str!("../migrations/0053_transaction_admin_audit.sql"),
    ),
    (
        "0054_vouchers_sql_runtime_contract.sql",
        include_str!("../migrations/0054_vouchers_sql_runtime_contract.sql"),
    ),
    (
        "0055_seller_sql_runtime_fields.sql",
        include_str!("../migrations/0055_seller_sql_runtime_fields.sql"),
    ),
    (
        "0056_notification_state_sql.sql",
        include_str!("../migrations/0056_notification_state_sql.sql"),
    ),
    (
        "0057_balance_adjustments.sql",
        include_str!("../migrations/0057_balance_adjustments.sql"),
    ),
    (
        "0058_giveaway_campaigns.sql",
        include_str!("../migrations/0058_giveaway_campaigns.sql"),
    ),
    (
        "0059_digiflazz_pricelist_sync.sql",
        include_str!("../migrations/0059_digiflazz_pricelist_sync.sql"),
    ),
    (
        "0060_guest_refund_transfer_proofs.sql",
        include_str!("../migrations/0060_guest_refund_transfer_proofs.sql"),
    ),
];

/// Deliberately has no Debug implementation: passwords must not enter logs.
#[derive(serde::Serialize)]
pub struct MemberCredentials {
    pub id: Uuid,
    pub email: String,
    pub password: String,
}

/// All public values are fixture-local. Do not print this object's secrets or URLs.
/// The private ownership record is authoritative for cleanup, not mutable fields.
/// Disposable catalog-only database. It has no account/session seed and no auth credentials.
pub struct CatalogFixture {
    pub database_url: String,
    pub database_name: String,
    pub redis_url: String,
    pub redis_namespace: String,
    pub pool: PgPool,
    owner: Arc<Ownership>,
}

impl CatalogFixture {
    pub async fn create(admin_url: &str, redis_url: &str) -> anyhow::Result<Self> {
        let admin_url = loopback_url(admin_url, &["postgres", "postgresql"])?;
        let redis_url = loopback_url(redis_url, &["redis", "rediss"])?;
        let redis = redis::Client::open(redis_url.as_str())
            .map_err(|_| anyhow::anyhow!("invalid fixture Redis configuration"))?;
        let mut con = redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|_| anyhow::anyhow!("fixture Redis connection failed"))?;
        let _: String = redis::cmd("PING")
            .query_async(&mut con)
            .await
            .map_err(|_| anyhow::anyhow!("fixture Redis ping failed"))?;
        let admin_pool = connect(admin_url.as_str()).await?;
        let id = Uuid::new_v4();
        let database_name = format!("{DATABASE_PREFIX}{}", id.simple());
        let redis_namespace = format!("{REDIS_PREFIX}{}:", id.simple());
        let mut database_url = admin_url.clone();
        database_url.set_path(&format!("/{database_name}"));
        let pool = PgPoolOptions::new()
            .max_connections(3)
            .acquire_timeout(Duration::from_secs(5))
            .connect_lazy(database_url.as_str())
            .map_err(|_| anyhow::anyhow!("invalid fixture database configuration"))?;
        let owner = Arc::new(Ownership {
            id,
            database_name: database_name.clone(),
            redis_namespace: redis_namespace.clone(),
            admin_pool,
            redis,
            pool: pool.clone(),
            cleanup_lock: Mutex::new(false),
            database_created: AtomicBool::new(false),
        });
        let fixture = Self {
            database_url: database_url.to_string(),
            database_name,
            redis_url: redis_url.to_string(),
            redis_namespace,
            pool,
            owner,
        };
        if let Err(error) = fixture.initialize().await {
            return match fixture.cleanup().await {
                Ok(()) => Err(error),
                Err(_) => Err(error.context("catalog fixture cleanup also failed")),
            };
        }
        Ok(fixture)
    }

    async fn initialize(&self) -> anyhow::Result<()> {
        let owner = self.owner.clone();
        tokio::spawn(async move {
            let guard = owner.cleanup_lock.lock().await;
            if *guard {
                bail!("fixture cancelled before create");
            }
            sqlx::query(&format!(
                "CREATE DATABASE \"{}\" TEMPLATE template0",
                owner.database_name
            ))
            .execute(&owner.admin_pool)
            .await
            .map_err(|_| anyhow::anyhow!("could not create isolated fixture database"))?;
            owner.database_created.store(true, Ordering::Release);
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("catalog database creation task failed")??;
        let actual: String = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&self.pool)
            .await?;
        if actual != self.database_name {
            bail!("catalog preview fixture target mismatch");
        }
        for &(name, sql) in MIGRATIONS {
            let mut tx = self.pool.begin().await?;
            sqlx::raw_sql(sql)
                .execute(&mut *tx)
                .await
                .with_context(|| format!("apply catalog fixture migration {name}"))?;
            tx.commit().await?;
        }
        Ok(())
    }

    pub async fn cleanup(&self) -> anyhow::Result<()> {
        if self.database_name != self.owner.database_name
            || self.redis_namespace != self.owner.redis_namespace
        {
            bail!("catalog fixture cleanup refused mismatched target");
        }
        self.owner.cleanup().await
    }
}

impl Drop for CatalogFixture {
    fn drop(&mut self) {
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let owner = self.owner.clone();
            runtime.spawn(async move {
                let _ = owner.cleanup().await;
            });
        }
    }
}

pub struct Fixture {
    pub database_url: String,
    pub database_name: String,
    pub redis_url: String,
    /// Includes a trailing colon; every adapter key must start with this prefix.
    pub redis_namespace: String,
    pub pool: PgPool,
    pub proxy_secret: String,
    pub jwt_secret: String,
    pub session_token_hash_secret: String,
    pub rotation_keys: RotationKeyRing,
    pub recovery_encryption_keys: RecoveryEncryptionKeyRing,
    pub normal: MemberCredentials,
    pub disabled: MemberCredentials,
    pub staff: MemberCredentials,
    pub otp: MemberCredentials,
    pub full_slots: MemberCredentials,
    /// Random raw TOTP bytes for the synthetic OTP member only, never a customer seed.
    pub otp_seed: [u8; 20],
    ownership: Arc<Ownership>,
}

struct Ownership {
    id: Uuid,
    database_name: String,
    redis_namespace: String,
    admin_pool: PgPool,
    redis: redis::Client,
    pool: PgPool,
    cleanup_lock: Mutex<bool>,
    database_created: AtomicBool,
}

impl Fixture {
    pub async fn create(admin_url: &str, redis_url: &str) -> anyhow::Result<Self> {
        let admin_url = loopback_url(admin_url, &["postgres", "postgresql"])?;
        let redis_url = loopback_url(redis_url, &["redis", "rediss"])?;
        let redis = redis::Client::open(redis_url.as_str())
            .map_err(|_| anyhow::anyhow!("invalid fixture Redis configuration"))?;
        // Establish availability before creating anything in PostgreSQL.
        let mut redis_connection = redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|_| anyhow::anyhow!("fixture Redis connection failed"))?;
        let _: String = redis::cmd("PING")
            .query_async(&mut redis_connection)
            .await
            .map_err(|_| anyhow::anyhow!("fixture Redis ping failed"))?;
        let admin_pool = connect(admin_url.as_str()).await?;
        let id = Uuid::new_v4();
        let database_name = format!("{DATABASE_PREFIX}{}", id.simple());
        let redis_namespace = format!("{REDIS_PREFIX}{}:", id.simple());
        let mut database_url = admin_url.clone();
        database_url.set_path(&format!("/{database_name}"));
        // Lazy pool lets the ownership guard exist before CREATE DATABASE finishes.
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .connect_lazy(database_url.as_str())
            .map_err(|_| anyhow::anyhow!("invalid fixture database configuration"))?;
        let ownership = Arc::new(Ownership {
            id,
            database_name: database_name.clone(),
            redis_namespace: redis_namespace.clone(),
            admin_pool,
            redis,
            pool: pool.clone(),
            cleanup_lock: Mutex::new(false),
            database_created: AtomicBool::new(false),
        });
        let recovery_key = random_bytes::<32>();
        let recovery_encryption_keys = RecoveryEncryptionKeyRing::parse(
            KEY_ID,
            &format!("{KEY_ID}:{}", URL_SAFE_NO_PAD.encode(recovery_key)),
        )?;
        let rotation_keys = RotationKeyRing::parse(
            KEY_ID,
            &format!("{KEY_ID}:{}", URL_SAFE_NO_PAD.encode(random_bytes::<32>())),
        )?;
        let fixture = Self {
            database_url: database_url.to_string(),
            database_name,
            redis_url: redis_url.to_string(),
            redis_namespace,
            pool,
            proxy_secret: secret(),
            jwt_secret: secret(),
            session_token_hash_secret: secret(),
            rotation_keys,
            recovery_encryption_keys,
            normal: credentials("normal"),
            disabled: credentials("disabled"),
            staff: credentials("staff"),
            otp: credentials("otp"),
            full_slots: credentials("full-slots"),
            otp_seed: random_bytes(),
            ownership,
        };
        // CREATE never copies a deployment's template1 data or queries customer rows.
        // A random exact name is held privately before the first database write.
        let result = fixture.initialize().await;
        if let Err(error) = result {
            return match fixture.cleanup().await {
                Ok(()) => Err(error),
                Err(_) => Err(error
                    .context("fixture initialization failed; owned-resource cleanup also failed")),
            };
        }
        Ok(fixture)
    }

    /// Build application state without mutating process environment variables.
    pub fn app_state(&self) -> Arc<AppState> {
        Arc::new(AppState {
            pg_pool: self.pool.clone(),
            proxy_secret: self.proxy_secret.clone(),
            jwt_secret: self.jwt_secret.clone(),
            session_token_hash_secret: self.session_token_hash_secret.clone(),
            rotation_keys: self.rotation_keys.clone(),
            recovery_encryption_keys: self.recovery_encryption_keys.clone(),
            slider_mutation_readiness: Default::default(),
        })
    }

    async fn initialize(&self) -> anyhow::Result<()> {
        // Keep CREATE and ownership publication alive if the caller is cancelled.
        // Cleanup takes the same lock, so it cannot race an in-flight CREATE.
        let ownership = self.ownership.clone();
        tokio::spawn(async move {
            let guard = ownership.cleanup_lock.lock().await;
            if *guard {
                bail!("fixture creation cancelled before database creation");
            }
            sqlx::query(&format!(
                "CREATE DATABASE \"{}\" TEMPLATE template0",
                ownership.database_name
            ))
            .execute(&ownership.admin_pool)
            .await
            .map_err(|_| anyhow::anyhow!("could not create isolated fixture database"))?;
            ownership.database_created.store(true, Ordering::Release);
            Ok::<(), anyhow::Error>(())
        })
        .await
        .context("fixture database creation worker failed")??;
        let actual: String = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&self.pool)
            .await
            .context("connect fresh fixture database")?;
        if actual != self.ownership.database_name {
            bail!("fixture connection does not match owned database");
        }
        for &(name, sql) in MIGRATIONS {
            let mut tx = self.pool.begin().await.context("begin fixture migration")?;
            sqlx::raw_sql(sql)
                .execute(&mut *tx)
                .await
                .with_context(|| format!("apply fixture migration {name}"))?;
            tx.commit()
                .await
                .with_context(|| format!("commit fixture migration {name}"))?;
        }
        sqlx::query(
            "INSERT INTO site_settings(key,value) VALUES ('botProtectionEnabled','false'::jsonb)",
        )
        .execute(&self.pool)
        .await
        .context("seed disabled fixture bot protection")?;
        for (member, role, active) in [
            (&self.normal, "member", true),
            (&self.disabled, "member", false),
            (&self.staff, "admin", true),
            (&self.otp, "member", true),
            (&self.full_slots, "member", true),
        ] {
            let password = member.password.clone();
            let hash = tokio::task::spawn_blocking(move || bcrypt::hash(password, 12))
                .await
                .context("fixture password worker failed")?
                .context("hash fixture password")?;
            sqlx::query("INSERT INTO users(id,email,password_hash,name,role,active,role_updated_at,policy_updated_at) VALUES($1,$2,$3,$4,$5,$6,now(),now())")
                .bind(member.id).bind(&member.email).bind(hash)
                .bind(format!("Synthetic {}", member.email.split('@').next().unwrap_or("member")))
                .bind(role).bind(active).execute(&self.pool).await.context("insert synthetic fixture member")?;
        }
        let encrypted = encrypt_otp(&self.recovery_encryption_keys, self.otp.id, &self.otp_seed)?;
        sqlx::query("UPDATE users SET two_factor_enabled=true,two_factor_secret=$2,two_factor_enrollment_completed_at=now() WHERE id=$1")
            .bind(self.otp.id).bind(encrypted).execute(&self.pool).await.context("configure synthetic OTP member")?;
        // Exercise the existing password verification and issuance implementation;
        // never invent auth_sessions rows or credential digests in fixture code.
        let state = self.app_state();
        for slot in 0..5 {
            let payload = serde_json::from_value(serde_json::json!({
                "email": self.full_slots.email, "password": self.full_slots.password,
                "deviceName": format!("Synthetic fixture device {}", slot + 1),
                "rememberMe": false,
            }))?;
            let mut headers = HeaderMap::new();
            headers.insert("x-api-v2-proxy-secret", self.proxy_secret.parse()?);
            let response =
                crate::sql_auth::member_login(State(state.clone()), headers, Json(payload)).await;
            if !response.status().is_success() {
                bail!("synthetic full-slot session issuance failed");
            }
        }
        let slots: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM auth_sessions WHERE user_id=$1 AND owns_slot AND state='active'",
        )
        .bind(self.full_slots.id)
        .fetch_one(&self.pool)
        .await
        .context("count synthetic fixture sessions")?;
        if slots != 5 {
            bail!("synthetic member did not acquire five device slots");
        }
        Ok(())
    }

    /// Idempotently close the fixture pool, remove only its Redis prefix and drop
    /// only its exact private database name. Stop the preview before calling this.
    pub async fn cleanup(&self) -> anyhow::Result<()> {
        if self.database_name != self.ownership.database_name
            || self.redis_namespace != self.ownership.redis_namespace
        {
            bail!("fixture cleanup refused mismatched public identifiers");
        }
        self.ownership.cleanup().await
    }
}

impl Ownership {
    async fn cleanup(&self) -> anyhow::Result<()> {
        let mut cleaned = self.cleanup_lock.lock().await;
        if *cleaned {
            return Ok(());
        }
        if self.database_name != format!("{DATABASE_PREFIX}{}", self.id.simple())
            || self.redis_namespace != format!("{REDIS_PREFIX}{}:", self.id.simple())
        {
            bail!("fixture cleanup refused invalid ownership identifiers");
        }
        self.pool.close().await;
        // Try both stores even when one is unavailable. Returning an error leaves
        // cleanup retryable; no FLUSHDB/FLUSHALL or unscoped key deletion is used.
        let redis_result = self.cleanup_redis().await;
        let database_result = if self.database_created.load(Ordering::Acquire) {
            sqlx::query(&format!(
                "DROP DATABASE IF EXISTS \"{}\" WITH (FORCE)",
                self.database_name
            ))
            .execute(&self.admin_pool)
            .await
            .map(|_| ())
            .map_err(|_| anyhow::anyhow!("could not drop owned fixture database"))
        } else {
            Ok(())
        };
        database_result?;
        redis_result?;
        *cleaned = true;
        self.admin_pool.close().await;
        Ok(())
    }

    async fn cleanup_redis(&self) -> anyhow::Result<()> {
        let mut connection = self
            .redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|_| anyhow::anyhow!("fixture Redis cleanup connection failed"))?;
        let pattern = format!("{}*", self.redis_namespace);
        let mut cursor = 0_u64;
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(100)
                .query_async(&mut connection)
                .await
                .map_err(|_| anyhow::anyhow!("fixture Redis cleanup scan failed"))?;
            if keys
                .iter()
                .any(|key| !key.starts_with(&self.redis_namespace))
            {
                bail!("fixture Redis cleanup refused an unowned key");
            }
            if !keys.is_empty() {
                let _: usize = redis::cmd("DEL")
                    .arg(&keys)
                    .query_async(&mut connection)
                    .await
                    .map_err(|_| anyhow::anyhow!("fixture Redis cleanup deletion failed"))?;
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        Ok(())
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let ownership = self.ownership.clone();
            runtime.spawn(async move {
                let _ = ownership.cleanup().await;
            });
        }
    }
}

async fn connect(url: &str) -> anyhow::Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .connect(url)
        .await
        .map_err(|_| anyhow::anyhow!("fixture PostgreSQL connection failed"))
}

fn loopback_url(raw: &str, schemes: &[&str]) -> anyhow::Result<Url> {
    let mut url = Url::parse(raw).map_err(|_| anyhow::anyhow!("invalid fixture service URL"))?;
    if !schemes.contains(&url.scheme()) || url.fragment().is_some() {
        bail!("fixture service URL has unsupported scheme or fragment");
    }
    let host = url
        .host_str()
        .context("fixture service URL requires a loopback host")?;
    if host == "localhost" {
        // Pin localhost rather than trusting system DNS resolution after validation.
        url.set_host(Some("127.0.0.1"))
            .map_err(|_| anyhow::anyhow!("invalid loopback host"))?;
    } else if !host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback())
    {
        bail!("fixture service URL must use a literal loopback address or localhost");
    }
    // SQLx accepts query-parameter connection overrides. Do not let host/dbname/
    // options parameters circumvent the host or selected-database boundary.
    for (key, _) in url.query_pairs() {
        if !matches!(
            key.as_ref(),
            "sslmode" | "connect_timeout" | "application_name"
        ) {
            bail!("fixture service URL contains an unsupported connection option");
        }
    }
    Ok(url)
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

fn secret() -> String {
    URL_SAFE_NO_PAD.encode(random_bytes::<32>())
}

fn credentials(label: &str) -> MemberCredentials {
    MemberCredentials {
        id: Uuid::new_v4(),
        email: format!("{label}@identity.invalid"),
        password: secret(),
    }
}

// Same version/key-id/24-byte nonce/AEAD encoding and active-seed AAD as
// sql_auth::{crypto::seal,factors::seed_aad}; plaintext is raw TOTP seed bytes.
fn encrypt_otp(
    keys: &RecoveryEncryptionKeyRing,
    user: Uuid,
    seed: &[u8],
) -> anyhow::Result<Vec<u8>> {
    let (id, key) = keys.active();
    let nonce = random_bytes::<24>();
    let cipher = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| anyhow::anyhow!("fixture OTP encryption key invalid"))?;
    let aad = format!("auth-totp/v1/{user}/active");
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: seed,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| anyhow::anyhow!("fixture OTP encryption failed"))?;
    let mut record = Vec::with_capacity(2 + id.len() + nonce.len() + ciphertext.len());
    record.extend_from_slice(&[1, id.len() as u8]);
    record.extend_from_slice(id.as_bytes());
    record.extend_from_slice(&nonce);
    record.extend_from_slice(&ciphertext);
    Ok(record)
}

#[cfg(test)]
mod migration_tests {
    use super::MIGRATIONS;

    #[test]
    fn identity_fixture_migrations_match_checked_in_sql() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let mut checked_in = std::fs::read_dir(&directory)
            .expect("migration directory should be readable")
            .map(|entry| {
                entry
                    .expect("migration entry should be readable")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name.ends_with(".sql"))
            .collect::<Vec<_>>();
        checked_in.sort();

        let mut fixture = MIGRATIONS.iter().map(|(name, _)| *name).collect::<Vec<_>>();
        fixture.sort_unstable();
        assert_eq!(fixture, checked_in);

        for (name, sql) in MIGRATIONS {
            let checked_in_sql = std::fs::read_to_string(directory.join(name))
                .expect("fixture migration should exist on disk");
            assert_eq!(*sql, checked_in_sql, "fixture migration differs: {name}");
        }
    }
}
