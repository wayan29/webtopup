mod checkout_fixture;
#[path = "postgres_auth.rs"]
mod postgres_auth;
mod routes;
mod security;
mod services;
mod sql_auth;
mod state;
mod telemetry;
mod utils;
#[path = "wallet_store.rs"]
mod wallet_store;

use std::{env, net::SocketAddr, sync::Arc};

use anyhow::Context;
use routes::transactions::dispatch::Scope;
use tracing::info;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if env::args().nth(1).as_deref() == Some("checkout-preview") {
        return routes::guest_transactions::run_checkout_preview().await;
    }
    dotenvy::dotenv().ok();
    let telemetry = telemetry::init_tracing()?;

    let host = env::var("API_V2_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("API_V2_PORT").unwrap_or_else(|_| "9010".to_string());
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .context("API_V2_HOST/API_V2_PORT must form a valid socket address")?;

    let mut state = state::AppState::from_env().await?;
    verify_sql_schema(&state.pg_pool).await?;
    if env::args().nth(1).as_deref() == Some("tokovoucher-dispatch") {
        let worker = routes::transactions::tokovoucher_dispatch::Worker::from_env()?;
        tokio::select! {
            _ = worker.run(&state.pg_pool, Scope::MembersAndGuests) => {},
            _ = shutdown_signal() => {},
        }
        telemetry.shutdown();
        return Ok(());
    }
    if env::args().nth(1).as_deref() == Some("digiflazz-dispatch") {
        let worker = routes::transactions::dispatch::Digiflazz::from_env()?;
        let work = worker.run(&state.pg_pool, Scope::MembersAndGuests);
        tokio::pin!(work);
        tokio::select! {
            _ = &mut work => {},
            _ = shutdown_signal() => {},
        }
        telemetry.shutdown();
        return Ok(());
    }
    if let Some(provider) = match env::args().nth(1).as_deref() {
        Some("digiflazz-settlement") => Some("digiflazz"),
        Some("tokovoucher-settlement") => Some("tokovoucher"),
        _ => None,
    } {
        if !addr.ip().is_loopback() {
            anyhow::bail!("Provider settlement must listen on loopback");
        }
        if provider == "digiflazz" {
            anyhow::ensure!(
                env::var("DIGIFLAZZ_RELAY_SECRET").is_ok_and(|v| v.trim().len() >= 32),
                "Digiflazz relay secret must be configured"
            );
        } else {
            for key in [
                "TOKOVOUCHER_SETTLEMENT_MEMBER",
                "TOKOVOUCHER_SETTLEMENT_SECRET",
            ] {
                anyhow::ensure!(
                    env::var(key).is_ok_and(|v| !v.trim().is_empty()),
                    "{key} must be configured"
                );
            }
        }
        let app = axum::Router::new()
            .route(
                &format!("/v2/webhook/{provider}"),
                axum::routing::post(routes::webhooks::receive),
            )
            .layer(axum::extract::DefaultBodyLimit::max(16 * 1024))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind(addr).await?;
        info!(%addr, provider, "Provider settlement listening");
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        telemetry.shutdown();
        return Ok(());
    }

    routes::settings::ensure_site_config_foundation_indexes(&state.pg_pool)
        .await
        .map_err(|error| {
            anyhow::anyhow!(
                "site config foundation indexes failed before listener readiness: {error:?}"
            )
        })?;
    // Pending publish/delete journal operations must finish (or fail closed) before any
    // upload/delete request can race recovery against a live publisher.
    crate::services::managed_asset_registry::recover_pending(
        &state.pg_pool,
        &routes::uploads::upload_root(),
    )
    .await
    .map_err(|error| {
        anyhow::anyhow!(
            "managed asset journal recovery failed before listener readiness: {error:?}"
        )
    })?;
    let readiness =
        crate::services::slider_readiness::probe(&state.pg_pool, &routes::uploads::upload_root())
            .await
            .context("PostgreSQL slider readiness probe failed before listener readiness")?;
    Arc::get_mut(&mut state)
        .expect("application state has not been shared before readiness")
        .slider_mutation_readiness = readiness;
    // Build the login timing material before the listener accepts traffic, so the first rejected
    // login does not pay an extra bcrypt hash and stand out from every later attempt.
    crate::sql_auth::warm_login_timing_material();
    let app = routes::app(Arc::clone(&state));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("failed to bind API v2 on {addr}"))?;
    let scheduler_pool = state.pg_pool.clone();
    let scheduler = tokio::spawn(async move {
        use crate::services::pricelist_sync::SyncError;
        let mut ticks = tokio::time::interval(std::time::Duration::from_secs(30));
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticks.tick().await;
            match routes::vendors::run_digiflazz_pricelist_sync(&scheduler_pool, true).await {
                Ok(_) | Err(SyncError::NotDue | SyncError::Running | SyncError::Cooldown) => {}
                Err(_) => tracing::warn!("Digiflazz pricelist scheduled sync failed"),
            }
        }
    });
    let dispatch = (env::var("PROVIDER_OUTBOX_ENABLED").as_deref() == Ok("true"))
        .then(|| routes::transactions::dispatch::start_members(state.pg_pool.clone()))
        .transpose()?;

    info!(%addr, "API v2 listening");
    let result = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await;
    scheduler.abort();
    if let Some(dispatch) = dispatch {
        dispatch.abort();
    }
    result.context("API v2 server failed")?;

    telemetry.shutdown();
    Ok(())
}

const EXPECTED_MIGRATIONS: i64 = 51;
const EXPECTED_HEAD: &str = "0060_guest_refund_transfer_proofs.sql";

fn schema_migration_matches(applied: i64, head: Option<&str>) -> bool {
    applied == EXPECTED_MIGRATIONS && head == Some(EXPECTED_HEAD)
}

async fn verify_sql_schema(pool: &sqlx::PgPool) -> anyhow::Result<()> {
    use sqlx::Row;
    let row = sqlx::query(
        "SELECT count(*)::BIGINT AS applied, max(version) AS head FROM schema_migrations",
    )
    .fetch_one(pool)
    .await
    .context("PostgreSQL migration ledger unavailable before listener readiness")?;
    let applied: i64 = row
        .try_get("applied")
        .context("PostgreSQL migration count missing")?;
    let head: Option<String> = row
        .try_get("head")
        .context("PostgreSQL migration head missing")?;
    if !schema_migration_matches(applied, head.as_deref()) {
        anyhow::bail!("PostgreSQL schema is not at the application migration head");
    }
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[cfg(test)]
mod migration_head_tests {
    use super::{schema_migration_matches, EXPECTED_HEAD, EXPECTED_MIGRATIONS};

    #[test]
    fn schema_migration_contract_matches_checked_in_migrations() {
        let migration_directory =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
        let mut migrations = std::fs::read_dir(migration_directory)
            .expect("migration directory should be readable")
            .map(|entry| {
                entry
                    .expect("migration entry should be readable")
                    .file_name()
            })
            .filter(|name| name.to_string_lossy().ends_with(".sql"))
            .map(|name| name.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        migrations.sort();

        assert_eq!(migrations.len() as i64, EXPECTED_MIGRATIONS);
        assert_eq!(migrations.last().map(String::as_str), Some(EXPECTED_HEAD));
    }

    #[test]
    fn schema_migration_guard_requires_exact_count_and_head() {
        assert!(schema_migration_matches(
            EXPECTED_MIGRATIONS,
            Some(EXPECTED_HEAD)
        ));
        assert!(!schema_migration_matches(
            EXPECTED_MIGRATIONS - 1,
            Some("0059_digiflazz_pricelist_sync.sql")
        ));
        assert!(!schema_migration_matches(
            EXPECTED_MIGRATIONS,
            Some("0059_digiflazz_pricelist_sync.sql")
        ));
        assert!(!schema_migration_matches(EXPECTED_MIGRATIONS, None));
    }
}
