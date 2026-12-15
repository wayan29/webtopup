mod conversion;
mod defaults;
mod idempotency;
mod mutation;
mod policy;
mod responses;
mod snapshot;
mod store;
mod types;
mod validation;

pub use idempotency::ensure_site_config_foundation_indexes;
pub use mutation::execute_site_config_mutation;

use std::{env, sync::Arc};

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};

use crate::{
    security::require_sql_permission, services::bot_protection::kill_switch_enabled,
    state::AppState,
};

use defaults::default_site_settings;
use responses::{internal_error, status_message};
use snapshot::{
    apply_public_bot_protection, load_consistent_snapshot, matches_site_settings_etag,
    site_settings_etag, with_admin_bot_protection_metadata, with_revision_field, SnapshotError,
    SITE_CONFIG_REVISION_KEY,
};

pub async fn admin_all(
    headers: axum::http::HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    let defaults = default_site_settings();
    let keys = defaults.keys().map(String::as_str).collect::<Vec<_>>();
    let snapshot = match load_consistent_snapshot(&state.pg_pool, &keys).await {
        Ok(snapshot) => snapshot,
        Err(error) => return snapshot_error_response(error),
    };
    let kill_switch = kill_switch_enabled(env::var("TURNSTILE_DISABLED").ok().as_deref());
    Json(Value::Object(with_admin_bot_protection_metadata(
        snapshot.settings,
        snapshot.revision,
        kill_switch,
    )))
    .into_response()
}

pub async fn public_settings(headers: HeaderMap, State(state): State<Arc<AppState>>) -> Response {
    let mut snapshot = match load_consistent_snapshot(
        &state.pg_pool,
        defaults::public_site_setting_keys(),
    )
    .await
    {
        Ok(snapshot) => snapshot,
        Err(error) => return snapshot_error_response(error),
    };
    apply_public_bot_protection(
        &mut snapshot.settings,
        kill_switch_enabled(env::var("TURNSTILE_DISABLED").ok().as_deref()),
    );
    let etag = site_settings_etag(snapshot.revision);
    if matches_site_settings_etag(headers.get(header::IF_NONE_MATCH), snapshot.revision) {
        return (
            StatusCode::NOT_MODIFIED,
            [
                (header::CACHE_CONTROL, "no-cache".to_string()),
                (header::ETAG, etag),
            ],
        )
            .into_response();
    }
    (
        StatusCode::OK,
        [
            (header::CACHE_CONTROL, "no-cache".to_string()),
            (header::ETAG, etag),
        ],
        Json(Value::Object(with_revision_field(
            snapshot.settings,
            snapshot.revision,
        ))),
    )
        .into_response()
}

pub async fn admin_detail(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(key): Path<String>,
) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    if key == SITE_CONFIG_REVISION_KEY {
        return status_message(StatusCode::NOT_FOUND, "Setting not found");
    }
    let defaults = default_site_settings();
    if !defaults.contains_key(&key) {
        return status_message(StatusCode::NOT_FOUND, "Setting not found");
    }
    let snapshot = match load_consistent_snapshot(&state.pg_pool, &[key.as_str()]).await {
        Ok(snapshot) => snapshot,
        Err(error) => return snapshot_error_response(error),
    };
    let value = snapshot
        .settings
        .get(&key)
        .cloned()
        .unwrap_or_else(|| defaults.get(&key).cloned().unwrap_or(Value::Null));
    Json(json!({"key":key,"value":value,"revision":snapshot.revision})).into_response()
}

fn snapshot_error_response(_error: SnapshotError) -> Response {
    internal_error()
}

pub async fn admin_update(
    headers: axum::http::HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<Value>,
) -> Response {
    execute_site_config_mutation(state, headers, payload).await
}
pub async fn admin_single_update_disabled(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    single_update_disabled_response()
}

fn single_update_disabled_response() -> Response {
    let message = "Mutasi single-setting dinonaktifkan; gunakan bulk update ber-revisi";
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({
            "message": message,
            "error": {
                "code": "SETTINGS_SINGLE_MUTATION_DISABLED",
                "message": message
            }
        })),
    )
        .into_response()
}

#[cfg(test)]
mod single_update_tests {
    use super::*;

    #[tokio::test]
    async fn disabled_single_setting_update_preserves_405_contract() {
        let response = single_update_disabled_response();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({
                "message": "Mutasi single-setting dinonaktifkan; gunakan bulk update ber-revisi",
                "error": {
                    "code": "SETTINGS_SINGLE_MUTATION_DISABLED",
                    "message": "Mutasi single-setting dinonaktifkan; gunakan bulk update ber-revisi"
                }
            })
        );
    }

    #[tokio::test]
    async fn disabled_single_setting_route_requires_trusted_proxy_and_staff_auth() {
        let state = crate::security::test_app_state_with_proxy_secret(
            "settings-single-update-rust-secret-for-test",
        );
        let untrusted = admin_single_update_disabled(HeaderMap::new(), State(state.clone())).await;
        assert_eq!(untrusted.status(), StatusCode::FORBIDDEN);

        let mut headers = HeaderMap::new();
        headers.insert(
            "x-api-v2-proxy-secret",
            "settings-single-update-rust-secret-for-test"
                .parse()
                .unwrap(),
        );
        let anonymous = admin_single_update_disabled(headers, State(state)).await;
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    }
}
