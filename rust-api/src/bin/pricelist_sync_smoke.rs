//! Explicit disposable-database exercise; never contacts a real provider.
#[path = "../services/pricelist_sync.rs"]
mod pricelist_sync;

use axum::{extract::State, routing::post, Json, Router};
use pricelist_sync::{SettingsInput, SyncError};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

#[derive(Clone)]
struct Mock {
    calls: Arc<AtomicUsize>,
    mode: Arc<AtomicUsize>,
}
async fn provider(State(mock): State<Mock>) -> (axum::http::StatusCode, Json<Value>) {
    mock.calls.fetch_add(1, Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    match mock.mode.load(Ordering::SeqCst) {
        1 => (
            axum::http::StatusCode::BAD_GATEWAY,
            Json(json!({"data":[]})),
        ),
        2 => (
            axum::http::StatusCode::OK,
            Json(json!({"data":[{"buyer_sku_code":"invalid"},{}]})),
        ),
        _ => (
            axum::http::StatusCode::OK,
            Json(json!({"data":[{"buyer_sku_code":"NEW","product_name":"New","price":1000}]})),
        ),
    }
}
async fn reset_attempt(pool: &sqlx::PgPool) -> anyhow::Result<()> {
    sqlx::query("UPDATE provider_pricelist_sync SET cooldown_until=NULL,lease_token=NULL,lease_until=NULL WHERE provider='digiflazz'").execute(pool).await?;
    Ok(())
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Never use the application's DATABASE_URL. Require a dedicated local fixture.
    const FIXTURE_DB: &str = "webtopup_ci_pricelist_smoke";
    let database = std::env::var("PRICELIST_SMOKE_DATABASE_URL")?;
    let parsed = url::Url::parse(&database)?;
    anyhow::ensure!(
        matches!(parsed.scheme(), "postgres" | "postgresql")
            && parsed.host_str() == Some("127.0.0.1")
            && parsed.path().strip_prefix('/') == Some(FIXTURE_DB)
            && parsed.query().is_none()
            && parsed.fragment().is_none(),
        "requires the dedicated loopback database {FIXTURE_DB}"
    );
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&database)
        .await?;
    let actual: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&pool)
        .await?;
    anyhow::ensure!(
        actual == FIXTURE_DB,
        "connected database does not match fixture"
    );
    let initial = pricelist_sync::settings(&pool).await?;
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_pricelist")
        .fetch_one(&pool)
        .await?;
    anyhow::ensure!(
        rows == 0
            && !initial.enabled
            && initial.interval_minutes == 30
            && initial.next_run_at.is_none()
            && initial.last_attempt_at.is_none()
            && initial.last_success_at.is_none()
            && !initial.running,
        "requires a freshly migrated fixture database"
    );
    sqlx::query("INSERT INTO provider_pricelist(provider,sku,data) VALUES('digiflazz','OLD','{\"buyer_sku_code\":\"OLD\"}')").execute(&pool).await?;
    for minutes in [15, 30, 60] {
        let saved = pricelist_sync::save_settings(
            &pool,
            &SettingsInput {
                enabled: true,
                interval_minutes: minutes,
            },
        )
        .await?;
        assert!(saved.enabled && saved.interval_minutes == minutes && saved.next_run_at.is_some());
    }
    assert!(serde_json::from_value::<SettingsInput>(
        json!({"enabled":true,"intervalMinutes":"15"})
    )
    .is_err());
    assert!(
        sqlx::query("UPDATE provider_pricelist_sync SET interval_minutes=7")
            .execute(&pool)
            .await
            .is_err()
    );
    let disabled = pricelist_sync::save_settings(
        &pool,
        &SettingsInput {
            enabled: false,
            interval_minutes: 15,
        },
    )
    .await?;
    assert!(!disabled.enabled && disabled.next_run_at.is_none());
    let second_pool = sqlx::PgPool::connect(&database).await?;
    assert!(!pricelist_sync::settings(&second_pool).await?.enabled);
    second_pool.close().await;
    let mock = Mock {
        calls: Arc::new(AtomicUsize::new(0)),
        mode: Arc::new(AtomicUsize::new(0)),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base_url = format!("http://{}", listener.local_addr()?);
    let app = Router::new()
        .route("/price-list", post(provider))
        .with_state(mock.clone());
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    assert_eq!(
        pricelist_sync::run(&pool, "test", "test", &base_url, true)
            .await
            .unwrap_err(),
        SyncError::NotDue
    );
    let (a, b) = tokio::join!(
        pricelist_sync::run(&pool, "test", "test", &base_url, false),
        pricelist_sync::run(&pool, "test", "test", &base_url, false)
    );
    assert!(matches!(
        (&a, &b),
        (Ok(_), Err(SyncError::Running)) | (Err(SyncError::Running), Ok(_))
    ));
    assert_eq!(mock.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        pricelist_sync::run(&pool, "test", "test", &base_url, false)
            .await
            .unwrap_err(),
        SyncError::Cooldown
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM provider_pricelist WHERE provider='digiflazz' AND sku='OLD'"
        )
        .fetch_one(&pool)
        .await?,
        0
    );
    for mode in [1, 2] {
        reset_attempt(&pool).await?;
        mock.mode.store(mode, Ordering::SeqCst);
        assert_eq!(
            pricelist_sync::run(&pool, "test", "test", &base_url, false)
                .await
                .unwrap_err(),
            SyncError::Provider
        );
        let status = pricelist_sync::settings(&pool).await?;
        assert!(!status.running && status.last_error.is_some() && status.last_success_at.is_some());
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM provider_pricelist WHERE provider='digiflazz' AND sku='NEW'"
            )
            .fetch_one(&pool)
            .await?,
            1
        );
    }
    reset_attempt(&pool).await?;
    mock.mode.store(0, Ordering::SeqCst);
    pricelist_sync::save_settings(
        &pool,
        &SettingsInput {
            enabled: true,
            interval_minutes: 15,
        },
    )
    .await?;
    assert_eq!(
        pricelist_sync::run(&pool, "test", "test", &base_url, true)
            .await
            .unwrap_err(),
        SyncError::NotDue
    );
    sqlx::query("UPDATE provider_pricelist_sync SET next_run_at=now()-interval '1 minute'")
        .execute(&pool)
        .await?;
    pricelist_sync::run(&pool, "test", "test", &base_url, true)
        .await
        .unwrap();
    let status = pricelist_sync::settings(&pool).await?;
    assert!(
        status.enabled
            && !status.running
            && status.last_error.is_none()
            && status.next_run_at.unwrap() > chrono::Utc::now()
    );
    // Simulated abandoned owner: status recovers and the expired lease cannot block work forever.
    sqlx::query("UPDATE provider_pricelist_sync SET lease_token=$1,lease_until=now()-interval '1 second',cooldown_until=NULL").bind(uuid::Uuid::new_v4()).execute(&pool).await?;
    assert!(!pricelist_sync::settings(&pool).await?.running);
    assert!(pricelist_sync::settings(&pool).await?.last_error.is_some());
    pricelist_sync::run(&pool, "test", "test", &base_url, false)
        .await
        .unwrap();
    server.abort();
    pool.close().await;
    println!("pricelist_sync_smoke: defaults/settings persistence, disabled manual, exclusion/cooldown, snapshot failure safety, scheduler due, crash recovery passed");
    Ok(())
}
