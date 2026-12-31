use std::{net::SocketAddr, time::Duration};

use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde_json::json;
use uuid::Uuid;

const ROUTES: &[(&str, &str, bool)] = &[
    ("/health", "/health", false),
    ("/ping", "/v2/ping", false),
    ("/categories", "/v2/categories", true),
    ("/operators", "/v2/operators", true),
    ("/product-types", "/v2/product-types", true),
    ("/products", "/v2/products", true),
    ("/articles", "/v2/articles", true),
    ("/payment-methods", "/v2/payment-methods", true),
    ("/payment-categories", "/v2/payment-categories", true),
    ("/flash-sales/active", "/v2/flash-sales/active", true),
    ("/rewards", "/v2/rewards", true),
    ("/settings/public", "/v2/settings/public", true),
    ("/sliders", "/v2/sliders", true),
    ("/leaderboard", "/v2/leaderboard", true),
];
const DETAIL_ROUTES: &[(&str, &str)] = &[
    ("/categories/{id}", "/v2/categories"),
    ("/operators/{id}", "/v2/operators"),
    ("/product-types/{id}", "/v2/product-types"),
    ("/products/{id}", "/v2/products"),
    ("/articles/{slug}", "/v2/articles"),
    ("/flash-sales/price/{id}", "/v2/flash-sales/price"),
    ("/rewards/{id}", "/v2/rewards"),
];
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub(super) struct Upstream {
    client: reqwest::Client,
    origin: SocketAddr,
    secret: HeaderValue,
}

impl Upstream {
    pub(super) fn new(origin: &str, secret: &str) -> anyhow::Result<Self> {
        let origin: SocketAddr = origin
            .strip_prefix("http://")
            .and_then(|value| value.trim_end_matches('/').parse().ok())
            .ok_or_else(|| {
                anyhow::anyhow!("API_V2_UPSTREAM_URL must be an HTTP loopback socket address")
            })?;
        anyhow::ensure!(
            origin.ip().is_loopback() && origin.port() != 0,
            "API_V2_UPSTREAM_URL must be an HTTP loopback socket address"
        );
        let secret = secret.trim();
        anyhow::ensure!(
            secret.len() >= 32,
            "API_V2_PROXY_SECRET requires at least 32 characters"
        );
        let mut secret = HeaderValue::from_str(secret)?;
        secret.set_sensitive(true);
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            client,
            origin,
            secret,
        })
    }

    pub(super) fn request(
        &self,
        method: Method,
        path: &str,
        trace: &HeaderValue,
    ) -> reqwest::RequestBuilder {
        self.client
            .request(method, format!("http://{}{path}", self.origin))
            .header("x-api-v2-proxy-secret", self.secret.clone())
            .header("x-webtopup-correlation-id", trace)
    }

    pub(super) fn secret(&self) -> &[u8] {
        self.secret.as_bytes()
    }
}

pub(super) fn router(upstream: Upstream, account_routes: bool) -> Router {
    let mut router = Router::new();
    for (path, target) in [
        ("/api/categories", "/v2/api/categories"),
        ("/api/operators", "/v2/api/operators"),
        ("/api/product-types", "/v2/api/product-types"),
        ("/api/products", "/v2/api/products"),
        ("/api/profile", "/v2/api/profile"),
        ("/api/transactions", "/v2/api/transactions"),
        ("/api/transaction/check", "/v2/api/transaction/check"),
    ] {
        router = router.route(
            path,
            get(move |State(upstream): State<Upstream>, request: Request| {
                forward(upstream, request, target, None, false, false, true)
            }),
        );
    }
    // Report-only deployments rely on the API's bearer permission checks.
    // In combined gateways the account router owns the two overlapping GETs.
    for (path, target) in [
        ("/reports/dashboard", "/v2/reports/dashboard"),
        ("/reports/sales", "/v2/reports/sales"),
        ("/reports/sales/summary", "/v2/reports/sales/summary"),
        ("/reports/promo", "/v2/reports/promo"),
        ("/reports/promo/export", "/v2/reports/promo/export"),
        ("/vouchers/export", "/v2/vouchers/export"),
        ("/vouchers", "/v2/vouchers"),
        ("/dashboard/ops-snapshot", "/v2/dashboard/ops-snapshot"),
    ] {
        if account_routes
            && matches!(
                path,
                "/vouchers" | "/dashboard/ops-snapshot" | "/reports/promo"
            )
        {
            continue;
        }
        router = router.route(
            path,
            get(move |State(upstream): State<Upstream>, request: Request| {
                forward(upstream, request, target, None, false, true, false)
            }),
        );
    }
    for &(path, target, cacheable) in ROUTES {
        router = router.route(
            path,
            get(move |State(upstream): State<Upstream>, request: Request| {
                forward(
                    upstream,
                    request,
                    target,
                    None,
                    cacheable,
                    path == "/leaderboard",
                    false,
                )
            }),
        );
    }
    for &(path, target) in DETAIL_ROUTES {
        router = router.route(
            path,
            get(
                move |State(upstream): State<Upstream>,
                      Path(segment): Path<String>,
                      request: Request| async move {
                    if matches!(segment.as_str(), "." | "..")
                        || segment.contains(['/', '\\', '%'])
                        || segment.chars().any(char::is_control)
                    {
                        return super::api_not_found().await;
                    }
                    forward(
                        upstream,
                        request,
                        target,
                        Some(&segment),
                        true,
                        false,
                        false,
                    )
                    .await
                },
            ),
        );
    }
    router.with_state(upstream)
}

async fn forward(
    upstream: Upstream,
    request: Request,
    target: &'static str,
    segment: Option<&str>,
    cacheable: bool,
    forward_authorization: bool,
    forward_open_api_credentials: bool,
) -> Response {
    let (request, _) = request.into_parts();
    let trace = HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).expect("hex trace ID");
    let mut response = match fetch(
        &upstream,
        &request,
        target,
        segment,
        &trace,
        forward_authorization,
        forward_open_api_credentials,
    )
    .await
    {
        Ok(response) => response,
        Err(error) => {
            tracing::warn!(route = target, %error, "public API upstream failed");
            (
                StatusCode::BAD_GATEWAY,
                Json(json!({"message": "API v2 upstream unavailable"})),
            )
                .into_response()
        }
    };
    if matches!(target, "/v2/settings/public" | "/v2/sliders") {
        response
            .headers_mut()
            .entry(header::CACHE_CONTROL)
            .or_insert(HeaderValue::from_static("no-cache"));
    }
    if !cacheable
        || response.status().is_client_error()
        || response.status().is_server_error()
        || request.headers.contains_key(header::AUTHORIZATION)
        || request
            .headers
            .get_all(header::COOKIE)
            .iter()
            .any(has_session_cookie)
    {
        prevent_caching(response.headers_mut());
    }
    response.headers_mut().insert("x-trace-id", trace);
    response
}

fn prevent_caching(headers: &mut HeaderMap) {
    for name in ["cache-control", "cdn-cache-control", "surrogate-control"] {
        headers.insert(name, HeaderValue::from_static("no-store"));
    }
    for name in [header::ETAG, header::LAST_MODIFIED, header::EXPIRES] {
        headers.remove(name);
    }
}

fn has_session_cookie(value: &HeaderValue) -> bool {
    value.to_str().ok().is_some_and(|cookies| {
        cookies.split(';').any(|pair| {
            pair.trim().split_once('=').is_some_and(|(name, _)| {
                matches!(
                    name,
                    "wb_refresh"
                        | "wb_rotation_recovery"
                        | "__Secure-wb_refresh"
                        | "__Secure-wb_rotation_recovery"
                )
            })
        })
    })
}

async fn fetch(
    upstream: &Upstream,
    request: &axum::http::request::Parts,
    target: &str,
    segment: Option<&str>,
    trace: &HeaderValue,
    forward_authorization: bool,
    forward_open_api_credentials: bool,
) -> anyhow::Result<Response> {
    // The registered route, not client path or forwarding headers, selects the target.
    let mut url = reqwest::Url::parse(&format!("http://{}{target}", upstream.origin))?;
    if let Some(segment) = segment {
        url.path_segments_mut()
            .expect("HTTP URL supports path segments")
            .push(segment);
    }
    url.set_query(request.uri.query());
    let mut outbound = upstream
        .client
        .request(request.method.clone(), url)
        .header("x-api-v2-proxy-secret", upstream.secret.clone())
        .header("x-webtopup-correlation-id", trace);
    for name in [
        header::ACCEPT,
        header::IF_NONE_MATCH,
        header::IF_MODIFIED_SINCE,
    ] {
        for value in request.headers.get_all(&name) {
            outbound = outbound.header(&name, value);
        }
    }
    if forward_authorization {
        for value in request.headers.get_all(header::AUTHORIZATION) {
            outbound = outbound.header(header::AUTHORIZATION, value);
        }
    }
    if forward_open_api_credentials {
        for name in [
            "x-open-api-member_id",
            "x-open-api-api_key",
            "x-open-api-signature",
            "x-open-api-ref_id",
        ] {
            for value in request.headers.get_all(name) {
                outbound = outbound.header(name, value);
            }
        }
    }
    let mut incoming = outbound.send().await?;
    let status = incoming.status();
    if matches!(target, "/health" | "/v2/ping") && status == StatusCode::OK {
        let payload = if target == "/health" {
            json!({"status":"ok"})
        } else {
            json!({"ok":true})
        };
        return Ok(if request.method == Method::HEAD {
            ([(header::CONTENT_TYPE, "application/json")], Body::empty()).into_response()
        } else {
            Json(payload).into_response()
        });
    }
    let mut headers = filtered_headers(incoming.headers());
    if incoming.headers().contains_key(header::SET_COOKIE)
        || incoming.headers().contains_key("set-cookie2")
    {
        prevent_caching(&mut headers);
    }
    if matches!(status.as_u16(), 400 | 413 | 415 | 422)
        && !headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.to_ascii_lowercase().starts_with("application/json"))
    {
        return Ok((status, Json(json!({"message": "Invalid request"}))).into_response());
    }
    let body = if request.method == Method::HEAD || status == StatusCode::NOT_MODIFIED {
        Body::empty()
    } else if let Some(first) = incoming.chunk().await? {
        anyhow::ensure!(
            first.len() <= MAX_RESPONSE_BYTES,
            "public response exceeds size limit"
        );
        if let Some(second) = incoming.chunk().await? {
            let mut data = Vec::from(first.as_ref());
            let mut chunk = Some(second);
            while let Some(bytes) = chunk {
                anyhow::ensure!(
                    bytes.len() <= MAX_RESPONSE_BYTES - data.len(),
                    "public response exceeds size limit"
                );
                data.extend_from_slice(&bytes);
                chunk = incoming.chunk().await?;
            }
            Body::from(data)
        } else {
            Body::from(first)
        }
    } else {
        Body::empty()
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    *response.headers_mut() = headers;
    Ok(response)
}

fn filtered_headers(source: &HeaderMap) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for name in [
        "content-type",
        "cache-control",
        "cdn-cache-control",
        "surrogate-control",
        "etag",
        "last-modified",
        "expires",
        "vary",
    ] {
        for value in source.get_all(name) {
            headers.append(name, value.clone());
        }
    }
    headers
}
