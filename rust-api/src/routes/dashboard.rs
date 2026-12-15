mod queries;
mod types;

use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, response::Response, Json};

use crate::{
    security::{require_permission, require_proxy_context},
    state::AppState,
    utils::dates::timestamp_now,
};

use queries::ops_snapshot_queries;
use types::OpsSnapshotResponse;

pub async fn ops_snapshot(
    headers: axum::http::HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(response) = require_permission(&headers, &state, "viewDashboard").await {
        return response;
    }
    let proxy_context = match require_proxy_context(&headers, &state) {
        Ok(context) => context,
        Err(response) => return response,
    };
    let (transactions_today, deposits, vendors, stuck, promo, provider_outbox) =
        ops_snapshot_queries(&state.pg_pool).await;
    Json(OpsSnapshotResponse {
        ok: true,
        service: "webtopup-api-v2",
        api_prefix: "/v2",
        generated_at: timestamp_now(),
        source: "postgresql-snapshot",
        user: proxy_context.into_response(),
        transactions_today,
        deposits,
        vendors,
        stuck,
        promo,
        provider_outbox,
    })
    .into_response()
}

#[cfg(test)]
mod proxy_guard_tests {
    use super::*;
    use axum::http::StatusCode;
    use chrono::{Duration, Utc};
    use jsonwebtoken::{EncodingKey, Header};
    use serde_json::Value;
    use uuid::Uuid;

    #[tokio::test]
    async fn validly_signed_bearer_without_proxy_secret_is_rejected_before_database_access() {
        let state = crate::security::test_app_state_with_proxy_secret(
            "dashboard-proxy-secret-for-unit-tests-32chars",
        );
        let now = Utc::now();
        let claims = crate::sql_auth::AccessClaims {
            sub: Uuid::new_v4().to_string(),
            sid: Uuid::new_v4().to_string(),
            session_version: 1,
            role: "owner".into(),
            iat: now.timestamp(),
            exp: (now + Duration::minutes(5)).timestamp(),
            jti: Uuid::new_v4().to_string(),
            token_type: "access".into(),
        };
        let token = jsonwebtoken::encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
        )
        .expect("valid signed access token");
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {token}")
                .parse()
                .expect("authorization header"),
        );

        let response = ops_snapshot(headers, State(state)).await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body");
        let payload: Value = serde_json::from_slice(&body).expect("JSON error response");
        assert_eq!(payload["error"]["code"], "AUTH_TOKEN_INVALID");
    }
}
