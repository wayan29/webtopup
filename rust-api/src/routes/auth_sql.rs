#[path = "auth/access_session.rs"]
pub mod access_session;
pub(crate) use access_session::resolve_optional_member_access;

use axum::{
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

const REFRESH_COOKIE_PRESENT_HEADER: &str = "x-webtopup-refresh-cookie-present";
const RECOVERY_COOKIE_PRESENT_HEADER: &str = "x-webtopup-recovery-cookie-present";

fn marker_is_present(headers: &HeaderMap, name: &str) -> bool {
    let mut values = headers.get_all(name).iter();
    let Some(value) = values.next() else {
        return false;
    };
    value.as_bytes() == b"1" && values.next().is_none()
}

fn has_session_cookie_pair(headers: &HeaderMap) -> bool {
    marker_is_present(headers, REFRESH_COOKIE_PRESENT_HEADER)
        && marker_is_present(headers, RECOVERY_COOKIE_PRESENT_HEADER)
}

pub async fn session_presence(
    axum::extract::State(state): axum::extract::State<std::sync::Arc<crate::state::AppState>>,
    headers: HeaderMap,
) -> Response {
    let response = match crate::security::require_proxy_context(&headers, &state) {
        Err(response) => response,
        Ok(_)
            if headers
                .get_all("sec-fetch-site")
                .iter()
                .any(|value| value.as_bytes() == b"cross-site") =>
        {
            (
                axum::http::StatusCode::FORBIDDEN,
                Json(json!({"message":"Forbidden origin"})),
            )
                .into_response()
        }
        Ok(_) => Json(json!({"hasSession":has_session_cookie_pair(&headers)})).into_response(),
    };
    let mut response = response;
    for name in [
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderName::from_static("cdn-cache-control"),
        axum::http::HeaderName::from_static("surrogate-control"),
    ] {
        response
            .headers_mut()
            .insert(name, axum::http::HeaderValue::from_static("no-store"));
    }
    response
}
const ACTION_GROUPS: &[&str] = &[
    "finance.adjust_balance",
    "finance.refund",
    "finance.deposit_approval",
    "transactions.manual",
    "integrations.credentials",
    "team.manage_privileged",
    "team.reset_2fa",
    "security.sessions_all",
    "exports.sensitive",
    "security.password",
];

/// Accept only the gateway-stamped group header; the SQL auth verifier also validates its signed
/// grant against the authenticated user/session on handlers that have an actor context.
pub fn require_trusted_step_up_group(
    headers: &HeaderMap,
    expected_group: &str,
) -> Result<(), Response> {
    if ACTION_GROUPS.contains(&expected_group)
        && headers
            .get("x-webtopup-step-up-group")
            .and_then(|value| value.to_str().ok())
            == Some(expected_group)
    {
        return Ok(());
    }
    Err((
        axum::http::StatusCode::FORBIDDEN,
        Json(json!({"error":{"code":"AUTH_STEP_UP_REQUIRED","actionGroup":expected_group,"message":"Verifikasi ulang diperlukan untuk aksi sensitif"}})),
    )
        .into_response())
}

#[cfg(test)]
mod session_presence_tests {
    use super::*;
    use axum::http::{header, HeaderValue};

    const PROXY_SECRET: &str = "session-presence-proxy-secret-for-test";

    fn headers(
        refresh: Option<&str>,
        recovery: Option<&str>,
        fetch_site: Option<&str>,
    ) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-api-v2-proxy-secret",
            HeaderValue::from_static(PROXY_SECRET),
        );
        if let Some(refresh) = refresh {
            headers.insert(
                REFRESH_COOKIE_PRESENT_HEADER,
                HeaderValue::from_str(refresh).unwrap(),
            );
        }
        if let Some(recovery) = recovery {
            headers.insert(
                RECOVERY_COOKIE_PRESENT_HEADER,
                HeaderValue::from_str(recovery).unwrap(),
            );
        }
        if let Some(fetch_site) = fetch_site {
            headers.insert("sec-fetch-site", HeaderValue::from_str(fetch_site).unwrap());
        }
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("wb_refresh=raw-secret; wb_rotation_recovery=raw-secret"),
        );
        headers
    }

    #[test]
    fn session_presence_requires_both_exact_gateway_markers() {
        for (refresh, recovery, expected) in [
            (None, None, false),
            (Some("1"), None, false),
            (None, Some("1"), false),
            (Some("0"), Some("1"), false),
            (Some("1"), Some("1"), true),
        ] {
            assert_eq!(
                has_session_cookie_pair(&headers(refresh, recovery, None)),
                expected,
            );
        }
    }

    #[tokio::test]
    async fn session_presence_requires_proxy_context_and_rejects_cross_site_fetches() {
        let state = crate::security::test_app_state_with_proxy_secret(PROXY_SECRET);
        let unauthorized =
            session_presence(axum::extract::State(state.clone()), HeaderMap::new()).await;
        assert_eq!(unauthorized.status(), axum::http::StatusCode::FORBIDDEN);
        assert_eq!(unauthorized.headers()[header::CACHE_CONTROL], "no-store");

        let cross_site = session_presence(
            axum::extract::State(state.clone()),
            headers(Some("1"), Some("1"), Some("cross-site")),
        )
        .await;
        assert_eq!(cross_site.status(), axum::http::StatusCode::FORBIDDEN);
        assert_eq!(cross_site.headers()[header::CACHE_CONTROL], "no-store");

        let accepted = session_presence(
            axum::extract::State(state),
            headers(Some("1"), Some("1"), Some("same-origin")),
        )
        .await;
        assert_eq!(accepted.status(), axum::http::StatusCode::OK);
        assert_eq!(accepted.headers()[header::CACHE_CONTROL], "no-store");
        let body = axum::body::to_bytes(accepted.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            json!({"hasSession":true})
        );
    }
}
