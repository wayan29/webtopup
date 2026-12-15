//! Public and administrative slider reads. Mutations live in `slider_mutation`.

use std::sync::Arc;

use axum::{
    extract::State,
    http::{header, HeaderMap, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

use crate::{security::require_sql_permission, state::AppState};

use super::{
    load_archived_snapshot, load_current_snapshot, load_public_snapshot, matches_slider_etag,
    slider_capability_marker, slider_etag, SliderSnapshotError, SLIDER_MUTATION_CONTRACT,
};

fn snapshot_error(error: SliderSnapshotError) -> Response {
    let status = match error {
        SliderSnapshotError::Unstable => StatusCode::SERVICE_UNAVAILABLE,
        SliderSnapshotError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    };
    (status, Json(json!({"message": if error == SliderSnapshotError::Unstable { "Snapshot slider tidak stabil" } else { "Slider tidak tersedia" }, "error": {"code": error.code(), "message": "Slider tidak tersedia"}}))).into_response()
}

pub async fn sliders_admin_all(
    headers: HeaderMap,
    method: Method,
    uri: Uri,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    match load_current_snapshot(&state.pg_pool).await {
        Ok(mut snapshot) => {
            if slider_capability_marker(&headers, &state, &method, &uri) {
                snapshot.mutation_contract = Some(SLIDER_MUTATION_CONTRACT.to_string());
            }
            Json(snapshot).into_response()
        }
        Err(error) => snapshot_error(error),
    }
}

pub async fn sliders_admin_archived(
    headers: HeaderMap,
    method: Method,
    uri: Uri,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    match load_archived_snapshot(&state.pg_pool).await {
        Ok(mut snapshot) => {
            if slider_capability_marker(&headers, &state, &method, &uri) {
                snapshot.mutation_contract = Some(SLIDER_MUTATION_CONTRACT.to_string());
            }
            Json(snapshot).into_response()
        }
        Err(error) => snapshot_error(error),
    }
}

pub async fn sliders_public(headers: HeaderMap, State(state): State<Arc<AppState>>) -> Response {
    let (revision, sliders) = match load_public_snapshot(&state.pg_pool).await {
        Ok(value) => value,
        Err(error) => return snapshot_error(error),
    };
    let etag = slider_etag(revision);
    if matches_slider_etag(headers.get(header::IF_NONE_MATCH), revision) {
        return (
            StatusCode::NOT_MODIFIED,
            [
                (header::CACHE_CONTROL, "no-cache"),
                (header::ETAG, etag.as_str()),
            ],
        )
            .into_response();
    }
    (
        StatusCode::OK,
        [
            (header::CACHE_CONTROL, "no-cache"),
            (header::ETAG, etag.as_str()),
        ],
        Json(sliders),
    )
        .into_response()
}

pub async fn sliders_update_sort_order(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    legacy_reorder_disabled_response()
}

fn legacy_reorder_disabled_response() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({
            "message": "Urutan slider lama tidak tersedia",
            "error": {
                "code": "SLIDER_LEGACY_REORDER_DISABLED",
                "message": "Urutan slider lama tidak tersedia"
            }
        })),
    )
        .into_response()
}

#[cfg(test)]
mod legacy_reorder_tests {
    use super::*;

    #[tokio::test]
    async fn legacy_reorder_preserves_response_and_requires_proxy_staff_auth() {
        let state = crate::security::test_app_state_with_proxy_secret(
            "legacy-slider-reorder-rust-secret-for-test",
        );

        let response = sliders_update_sort_order(HeaderMap::new(), State(state.clone())).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        let mut headers = HeaderMap::new();
        headers.insert(
            "x-api-v2-proxy-secret",
            "legacy-slider-reorder-rust-secret-for-test"
                .parse()
                .unwrap(),
        );
        let response = sliders_update_sort_order(headers.clone(), State(state.clone())).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

        headers.insert(
            header::AUTHORIZATION,
            "Bearer invalid-test-token".parse().unwrap(),
        );
        let response = sliders_update_sort_order(headers, State(state)).await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn legacy_reorder_disabled_response_keeps_405_contract() {
        let response = legacy_reorder_disabled_response();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            json!({
                "message": "Urutan slider lama tidak tersedia",
                "error": {
                    "code": "SLIDER_LEGACY_REORDER_DISABLED",
                    "message": "Urutan slider lama tidak tersedia"
                }
            })
        );
    }
}

pub async fn slider_delete(headers: HeaderMap, State(state): State<Arc<AppState>>) -> Response {
    if let Err(response) = require_sql_permission(&headers, &state, "manageSettings").await {
        return response;
    }
    slider_hard_delete_disabled_response()
}

fn slider_hard_delete_disabled_response() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({
            "message": "Penghapusan permanen slider tidak tersedia",
            "error": {
                "code": "SLIDER_HARD_DELETE_DISABLED",
                "message": "Penghapusan permanen slider tidak tersedia"
            }
        })),
    )
        .into_response()
}

#[cfg(test)]
mod hard_delete_tests {
    use super::*;

    #[tokio::test]
    async fn hard_delete_requires_proxy_and_staff_authorization() {
        let state = crate::security::test_app_state_with_proxy_secret(
            "slider-hard-delete-rust-secret-for-test",
        );
        let untrusted = slider_delete(HeaderMap::new(), State(state.clone())).await;
        assert_eq!(untrusted.status(), StatusCode::FORBIDDEN);

        let mut headers = HeaderMap::new();
        headers.insert(
            "x-api-v2-proxy-secret",
            "slider-hard-delete-rust-secret-for-test".parse().unwrap(),
        );
        let anonymous = slider_delete(headers, State(state)).await;
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn hard_delete_preserves_405_response_contract() {
        let response = slider_hard_delete_disabled_response();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            json!({
                "message": "Penghapusan permanen slider tidak tersedia",
                "error": {
                    "code": "SLIDER_HARD_DELETE_DISABLED",
                    "message": "Penghapusan permanen slider tidak tersedia"
                }
            })
        );
    }
}
