use std::{env, net::Ipv4Addr, path::PathBuf, sync::OnceLock};

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    Json, Router,
};
use regex::RegexSet;
use serde_json::json;
use tower_http::services::{ServeDir, ServeFile};

#[path = "document_gateway/auth.rs"]
mod auth;
#[path = "document_gateway/public_api.rs"]
mod public_api;

const CSP: &str = concat!(
    "default-src 'self';style-src 'self' 'unsafe-inline';",
    "script-src 'self' https://challenges.cloudflare.com https://static.cloudflareinsights.com/beacon.min.js https://static.cloudflareinsights.com/beacon.min.js/;",
    "frame-src 'self' https://challenges.cloudflare.com;",
    "connect-src 'self' https://challenges.cloudflare.com https://cloudflareinsights.com;",
    "img-src 'self' data:;font-src 'self';base-uri 'self';form-action 'self';frame-ancestors 'self';object-src 'none'"
);

fn known_document(path: &str) -> bool {
    static ROUTES: OnceLock<RegexSet> = OnceLock::new();
    // Keep this contract aligned with client/src/App.tsx and the Bun gateway during migration.
    ROUTES.get_or_init(|| RegexSet::new([
        r"^/$", r"^/products/?$", r"^/order(?:/[^/]+){0,2}/?$", r"^/check-transaction/?$",
        r"^/leaderboard/?$", r"^/articles(?:/[^/]+)?/?$",
        r"^/(?:login|staff/login|register)/?$",
        r"^/(?:deposit|redeem-voucher|credits|transactions|mutations|reports|settings|account|security/sessions)/?$",
        r"^/dashboard(?:/(?:history|mutation|report|deposit|check-transaction))?/?$",
        r"^/admin(?:/(?:dashboard|sales-report|promo-report|notifications|vendors|vendor-health|rewards|deposits|products|catalog-audit|product-categories|product-operators(?:/(?:create|edit/[^/]+))?|product-types(?:/(?:create|edit/[^/]+))?|payment-categories|payment-methods|sliders|addons(?:/(?:digiflazz|digiflazz-seller-center|digiflazz-seller|irs-seller|tokovoucher))?|margins|site-config|transactions(?:/(?:manual|guest))?|users|vouchers|teams|audit-logs|security(?:/sessions)?|profile|validation|flash-sales))?/?$",
    ]).expect("valid SPA route patterns")).is_match(path)
}

async fn document(State(mut index): State<ServeFile>, mut request: Request) -> Response {
    let path = request.uri().path();
    let known = known_document(path);
    if !known && path.contains('.') {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    }

    if !known {
        // A missing document must remain a 404 even when the browser cached the SPA shell.
        for name in [
            header::RANGE,
            header::IF_MATCH,
            header::IF_NONE_MATCH,
            header::IF_MODIFIED_SINCE,
            header::IF_UNMODIFIED_SINCE,
        ] {
            request.headers_mut().remove(name);
        }
    }
    if request.method() != Method::HEAD {
        *request.method_mut() = Method::GET;
    }
    let Ok(mut response) = index.try_call(request).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if response.status() == StatusCode::OK {
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        );
        if !known {
            *response.status_mut() = StatusCode::NOT_FOUND;
        }
    }
    response.into_response()
}

async fn api_not_found() -> Response {
    let mut response = (
        StatusCode::NOT_FOUND,
        [
            (header::CACHE_CONTROL, "no-store"),
            (
                header::HeaderName::from_static("cdn-cache-control"),
                "no-store",
            ),
            (
                header::HeaderName::from_static("surrogate-control"),
                "no-store",
            ),
        ],
        Json(json!({"message": "API route not found"})),
    )
        .into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    response
}

async fn missing_asset() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, "Not found")
}

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    for (name, value) in [
        ("content-security-policy", CSP),
        ("cross-origin-opener-policy", "same-origin"),
        ("cross-origin-resource-policy", "same-origin"),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=(), payment=(self)",
        ),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "SAMEORIGIN"),
    ] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    response
}

fn router(
    client_dist: PathBuf,
    uploads: PathBuf,
    upstream: public_api::Upstream,
    auth: Option<auth::Config>,
) -> Router {
    let index = ServeFile::new(client_dist.join("index.html"));
    let document_fallback = Router::new().fallback(document).with_state(index);
    let asset_fallback: Router = Router::new().fallback(missing_asset);
    let api: Router = Router::new().fallback(api_not_found);
    let mut public_api = public_api::router(upstream, auth.is_some());
    if let Some(auth) = auth {
        public_api = public_api.merge(auth::router(auth));
    }
    let public_api = public_api
        .method_not_allowed_fallback(api_not_found)
        .fallback(api_not_found);
    Router::new()
        // Reserve both namespaces rather than forwarding arbitrary paths to the private Rust API.
        .nest("/api", api.clone())
        .nest("/api/v2", public_api)
        .nest("/v1", api)
        .nest_service(
            "/uploads",
            ServeDir::new(uploads)
                .append_index_html_on_directories(false)
                .fallback(asset_fallback),
        )
        .fallback_service(
            ServeDir::new(client_dist)
                .append_index_html_on_directories(false)
                .fallback(document_fallback)
                .call_fallback_on_method_not_allowed(true),
        )
        .layer(middleware::from_fn(security_headers))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dist = PathBuf::from(
        env::var_os("GATEWAY_CLIENT_DIST")
            .ok_or_else(|| anyhow::anyhow!("GATEWAY_CLIENT_DIST is required"))?,
    );
    let uploads = PathBuf::from(
        env::var_os("GATEWAY_UPLOAD_DIR")
            .ok_or_else(|| anyhow::anyhow!("GATEWAY_UPLOAD_DIR is required"))?,
    );
    anyhow::ensure!(
        dist.join("index.html").is_file(),
        "GATEWAY_CLIENT_DIST must contain index.html"
    );
    anyhow::ensure!(uploads.is_dir(), "GATEWAY_UPLOAD_DIR must be a directory");
    let upstream = public_api::Upstream::new(
        &env::var("API_V2_UPSTREAM_URL")?,
        &env::var("API_V2_PROXY_SECRET")?,
    )?;
    let port = env::var("GATEWAY_DOCUMENT_PORT")
        .unwrap_or_else(|_| "19013".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    eprintln!(
        "Axum document gateway listening on http://{}",
        listener.local_addr()?
    );
    let auth = auth::Config::from_env(upstream.clone())?;
    let app = router(dist, uploads, upstream, auth);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::get;

    async fn bind() -> tokio::net::TcpListener {
        tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn catalog_and_content_reads_preserve_paths_and_revalidation() {
        let source = bind().await;
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new().fallback(|request: Request| async move {
            let uri = request.uri();
            let etag = [("etag", "\"public-v2\"")];
            if request
                .headers()
                .get(header::IF_NONE_MATCH)
                .is_some_and(|value| value == "\"public-v2\"")
            {
                return (StatusCode::NOT_MODIFIED, etag).into_response();
            }
            (etag, Json(json!({"target": uri.to_string()}))).into_response()
        });
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let edge = bind().await;
        let base = format!("http://{}/api/v2", edge.local_addr().unwrap());
        let app = router(
            PathBuf::new(),
            PathBuf::new(),
            public_api::Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            None,
        );
        let edge_task = tokio::spawn(async move { axum::serve(edge, app).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for path in [
            "categories/fixture",
            "operators/fixture",
            "product-types/fixture",
            "products/fixture",
            "products?search=a%2Bb",
            "articles",
            "articles/panduan-%E2%98%95?lang=id",
            "payment-methods",
            "payment-categories",
            "flash-sales/active",
            "flash-sales/price/fixture",
            "rewards",
            "rewards/fixture",
            "settings/public",
            "sliders",
            "leaderboard?period=monthly",
        ] {
            let response = client.get(format!("{base}/{path}")).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(
                response.json::<serde_json::Value>().await.unwrap(),
                json!({"target": format!("/v2/{path}")})
            );
        }
        for path in ["settings/public", "sliders"] {
            let response = client
                .get(format!("{base}/{path}"))
                .header(header::IF_NONE_MATCH, "\"public-v2\"")
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
            assert_eq!(response.headers()[header::ETAG], "\"public-v2\"");
            assert!(response.bytes().await.unwrap().is_empty());
        }
        for (method, path) in [
            (Method::POST, "articles"),
            (Method::PUT, "products/fixture"),
            (Method::GET, "products/admin/all"),
            (Method::POST, "leaderboard"),
            (Method::GET, "leaderboard/other"),
            (Method::GET, "articles/one%2Ftwo"),
            (Method::GET, "articles/one%252Ftwo"),
        ] {
            let response = client
                .request(method, format!("{base}/{path}"))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        }
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn open_api_signed_reads_preserve_existing_routes_and_check_transaction() {
        const SECRET: &str = "fixture-secret-only-for-local-tests";
        const API_HEADERS: [(&str, &str); 4] = [
            ("x-open-api-member_id", "fixture-member"),
            ("x-open-api-api_key", "fixture-api-key"),
            ("x-open-api-signature", "fixture-signature"),
            ("x-open-api-ref_id", "fixture-ref"),
        ];
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let source = bind().await;
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new().fallback(move |request: Request| {
            let calls = upstream_calls.clone();
            async move {
                calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let path = request.uri().path();
                let headers = request.headers();
                assert_eq!(headers["x-api-v2-proxy-secret"], SECRET);
                assert!(!headers.contains_key(header::AUTHORIZATION));
                assert!(!headers.contains_key(header::COOKIE));
                let query = match path {
                    "/v2/api/categories" => None,
                    "/v2/api/operators" => Some("category=fixture-category"),
                    "/v2/api/product-types" => {
                        Some("category=fixture-category&operator=fixture-operator")
                    }
                    "/v2/api/products" => Some(
                        "category=fixture-category&operator=fixture-operator&type=fixture-type",
                    ),
                    "/v2/api/profile" => Some("source=fixture-profile"),
                    "/v2/api/transactions" => Some("page=2&limit=3"),
                    "/v2/api/transaction/check" => Some("trx_id=12345678-1234-4234-8234-123456789abc&ref_id=fixture-ref"),
                    _ => panic!("unexpected upstream route: {path}"),
                };
                assert_eq!(request.uri().query(), query);
                let valid = API_HEADERS.iter().all(|(name, expected)| {
                    headers.get(*name).is_some_and(|value| value == *expected)
                });
                if !valid {
                    return (StatusCode::UNAUTHORIZED, Json(json!({"message":"Invalid API key"}))).into_response();
                }
                Json(json!({"success":true,"route":path,"data":{"trx_id":"fixture-transaction","status":"pending"}})).into_response()
            }
        });
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let edge = bind().await;
        let base = format!("http://{}/api/v2", edge.local_addr().unwrap());
        let app = router(
            PathBuf::new(),
            PathBuf::new(),
            public_api::Upstream::new(&origin, SECRET).unwrap(),
            None,
        );
        let edge_task = tokio::spawn(async move { axum::serve(edge, app).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let routes = [
            ("/api/categories", None, "/v2/api/categories"),
            (
                "/api/operators",
                Some("category=fixture-category"),
                "/v2/api/operators",
            ),
            (
                "/api/product-types",
                Some("category=fixture-category&operator=fixture-operator"),
                "/v2/api/product-types",
            ),
            (
                "/api/products",
                Some("category=fixture-category&operator=fixture-operator&type=fixture-type"),
                "/v2/api/products",
            ),
            (
                "/api/profile",
                Some("source=fixture-profile"),
                "/v2/api/profile",
            ),
            (
                "/api/transactions",
                Some("page=2&limit=3"),
                "/v2/api/transactions",
            ),
            (
                "/api/transaction/check",
                Some("trx_id=12345678-1234-4234-8234-123456789abc&ref_id=fixture-ref"),
                "/v2/api/transaction/check",
            ),
        ];
        for (path, query, upstream_path) in routes {
            let url = match query {
                Some(query) => format!("{base}{path}?{query}"),
                None => format!("{base}{path}"),
            };
            let anonymous = client
                .get(&url)
                .header(header::AUTHORIZATION, "Bearer do-not-forward")
                .header(header::COOKIE, "wb_refresh=do-not-forward")
                .send()
                .await
                .unwrap();
            assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED, "{path}");
            assert_eq!(anonymous.headers()[header::CACHE_CONTROL], "no-store");
            let mut request = client
                .get(&url)
                .header(header::AUTHORIZATION, "Bearer do-not-forward")
                .header(header::COOKIE, "wb_refresh=do-not-forward");
            for (name, value) in API_HEADERS {
                request = request.header(name, value);
            }
            let allowed = request.send().await.unwrap();
            assert_eq!(allowed.status(), StatusCode::OK, "{path}");
            assert_eq!(allowed.headers()[header::CACHE_CONTROL], "no-store");
            let body = allowed.json::<serde_json::Value>().await.unwrap();
            assert_eq!(body["route"], upstream_path);
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 14);
        let post = client
            .post(format!("{base}/api/transaction/check?trx_id=fixture"))
            .send()
            .await
            .unwrap();
        assert!(post.status().is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 14);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn leaderboard_forwards_bearer_without_forwarding_browser_credentials() {
        const SECRET: &str = "fixture-secret-only-for-local-tests";
        let source = bind().await;
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new().route(
            "/v2/leaderboard",
            get(|request: Request| async move {
                let headers = request.headers();
                assert_eq!(headers["x-api-v2-proxy-secret"], SECRET);
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member-access-token");
                assert!(!headers.contains_key(header::COOKIE));
                assert!(!headers.contains_key("x-webtopup-user-id"));
                assert!(!headers.contains_key("x-webtopup-user-role"));
                assert_eq!(request.uri().query(), Some("period=weekly"));
                (
                    [(header::CACHE_CONTROL, "public, max-age=60")],
                    Json(json!({
                        "items": [],
                        "currentUser": null,
                        "meta": {"period": "weekly"}
                    })),
                )
            }),
        );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let edge = bind().await;
        let base = format!("http://{}/api/v2", edge.local_addr().unwrap());
        let app = router(
            PathBuf::new(),
            PathBuf::new(),
            public_api::Upstream::new(&origin, SECRET).unwrap(),
            None,
        );
        let edge_task = tokio::spawn(async move { axum::serve(edge, app).await.unwrap() });
        let response = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("{base}/leaderboard?period=weekly"))
            .header(header::AUTHORIZATION, "Bearer member-access-token")
            .header(header::COOKIE, "wb_refresh=must-not-forward")
            .header("x-webtopup-user-id", "must-not-forward")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.json::<serde_json::Value>().await.unwrap(),
            json!({
                "items": [],
                "currentUser": null,
                "meta": {"period": "weekly"}
            })
        );
        edge_task.abort();
        source_task.abort();
    }

    async fn public_reads_preserve_contract_without_forwarding_credentials_or_other_routes() {
        const SECRET: &str = "fixture-secret-only-for-local-tests";
        let source = bind().await;
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new()
            .route(
                "/health",
                get(|| async { Json(json!({"status": "ok", "service": "internal"})) }),
            )
            .route(
                "/v2/ping",
                get(|| async { Json(json!({"ok": true, "runtime": "internal"})) }),
            )
            .route("/v2/operators", get(|| async { Json(json!([])) }))
            .route(
                "/v2/product-types",
                get(|| async { (StatusCode::BAD_REQUEST, "private parser details") }),
            )
            .route(
                "/v2/categories",
                get(|request: Request| async move {
                    let headers = request.headers();
                    assert_eq!(headers["x-api-v2-proxy-secret"], SECRET);
                    assert_eq!(headers["x-webtopup-correlation-id"].as_bytes().len(), 32);
                    assert!(!headers.contains_key("x-webtopup-user-id"));
                    assert!(!headers.contains_key("authorization"));
                    assert!(!headers.contains_key("cookie"));
                    assert_eq!(request.uri().query(), Some("limit=2&search=a%2Bb"));
                    if headers
                        .get("if-none-match")
                        .is_some_and(|value| value == "\"catalog\"")
                    {
                        return (StatusCode::NOT_MODIFIED, [("etag", "\"catalog\"")])
                            .into_response();
                    }
                    (
                        [
                            ("etag", "\"catalog\""),
                            ("cache-control", "public, max-age=60"),
                        ],
                        Json(json!([])),
                    )
                        .into_response()
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let edge = bind().await;
        let base = format!("http://{}/api/v2", edge.local_addr().unwrap());
        let app = router(
            PathBuf::new(),
            PathBuf::new(),
            public_api::Upstream::new(&origin, SECRET).unwrap(),
            None,
        );
        let edge_task = tokio::spawn(async move { axum::serve(edge, app).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for (path, body) in [
            ("health", json!({"status": "ok"})),
            ("ping", json!({"ok": true})),
            ("operators", json!([])),
        ] {
            let response = client.get(format!("{base}/{path}")).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.json::<serde_json::Value>().await.unwrap(), body);
        }
        let catalog = format!("{base}/categories?limit=2&search=a%2Bb");
        let response = client.get(&catalog).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["etag"], "\"catalog\"");
        let response = client
            .get(&catalog)
            .header("if-none-match", "\"catalog\"")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
        let response = client.head(&catalog).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.bytes().await.unwrap().is_empty());
        let response = client
            .get(&catalog)
            .header("authorization", "Bearer fixture")
            .header("cookie", "wb_refresh=fixture")
            .header("x-webtopup-user-id", "fixture")
            .header("x-api-v2-proxy-secret", "discarded")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["cache-control"], "no-store");
        assert!(!response.headers().contains_key("etag"));
        let response = client
            .get(format!("{base}/product-types"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.json::<serde_json::Value>().await.unwrap(),
            json!({"message":"Invalid request"})
        );
        for (method, path) in [
            (Method::POST, "health"),
            (Method::GET, "categories/admin/all"),
            (Method::GET, "auth/session-presence"),
        ] {
            let response = client
                .request(method, format!("{base}/{path}"))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
            assert_eq!(
                response.json::<serde_json::Value>().await.unwrap(),
                json!({"message":"API route not found"})
            );
        }
        source_task.abort();
        let _ = source_task.await;
        let response = client.get(format!("{base}/health")).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(response.headers()["cache-control"], "no-store");
        edge_task.abort();
    }
    #[tokio::test]
    async fn report_routes_forward_auth_only_to_exact_get_routes() {
        const SECRET: &str = "fixture-secret-only-for-local-tests";
        let source = bind().await;
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = ["dashboard", "sales", "sales/summary", "promo"]
            .into_iter()
            .fold(Router::new(), |router, route| {
                router.route(
                    &format!("/v2/reports/{route}"),
                    get(move |request: Request| async move {
                        assert_eq!(request.headers()["x-api-v2-proxy-secret"], SECRET);
                        assert_eq!(request.headers()[header::AUTHORIZATION], "Bearer fixture");
                        Json(json!({"route":route})).into_response()
                    }),
                )
            })
            .route(
                "/v2/reports/promo/export",
                get(|request: Request| async move {
                    assert_eq!(request.headers()["x-api-v2-proxy-secret"], SECRET);
                    assert_eq!(request.headers()[header::AUTHORIZATION], "Bearer fixture");
                    (
                        [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                        "csv-data",
                    )
                        .into_response()
                }),
            );
        let upstream = upstream.route(
            "/v2/vouchers",
            get(|request: Request| async move {
                assert_eq!(request.headers()["x-api-v2-proxy-secret"], SECRET);
                assert_eq!(request.headers()[header::AUTHORIZATION], "Bearer fixture");
                Json(json!({"items":[]})).into_response()
            }),
        );
        let upstream = upstream.route(
            "/v2/vouchers/export",
            get(|request: Request| async move {
                assert_eq!(request.headers()["x-api-v2-proxy-secret"], SECRET);
                assert_eq!(request.headers()[header::AUTHORIZATION], "Bearer fixture");
                (
                    [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                    "voucher-csv",
                )
                    .into_response()
            }),
        );
        let upstream = upstream.route(
            "/v2/dashboard/ops-snapshot",
            get(|request: Request| async move {
                assert_eq!(request.headers()["x-api-v2-proxy-secret"], SECRET);
                assert_eq!(request.headers()[header::AUTHORIZATION], "Bearer fixture");
                Json(json!({"snapshot":"ops"})).into_response()
            }),
        );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let edge = bind().await;
        let base = format!("http://{}/api/v2", edge.local_addr().unwrap());
        let app = router(
            PathBuf::new(),
            PathBuf::new(),
            public_api::Upstream::new(&origin, SECRET).unwrap(),
            None,
        );
        let edge_task = tokio::spawn(async move { axum::serve(edge, app).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();

        for route in ["dashboard", "sales", "sales/summary", "promo"] {
            let response = client
                .get(format!("{base}/reports/{route}"))
                .header(header::AUTHORIZATION, "Bearer fixture")
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{route}");
            assert_eq!(
                response.json::<serde_json::Value>().await.unwrap(),
                json!({"route":route})
            );
        }
        let response = client
            .get(format!("{base}/reports/promo/export?startDate=2026-12-01"))
            .header(header::AUTHORIZATION, "Bearer fixture")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(response.text().await.unwrap(), "csv-data");
        let response = client
            .get(format!("{base}/vouchers"))
            .header(header::AUTHORIZATION, "Bearer fixture")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<serde_json::Value>().await.unwrap(),
            json!({"items":[]})
        );
        let response = client
            .get(format!("{base}/vouchers/export?kind=all"))
            .header(header::AUTHORIZATION, "Bearer fixture")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(response.text().await.unwrap(), "voucher-csv");
        let response = client
            .get(format!("{base}/dashboard/ops-snapshot"))
            .header(header::AUTHORIZATION, "Bearer fixture")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<serde_json::Value>().await.unwrap(),
            json!({"snapshot":"ops"})
        );

        for (method, path) in [
            (Method::GET, "vouchers/giveaways"),
            (Method::POST, "vouchers/export"),
            (Method::GET, "reports/promo/export/other"),
            (Method::POST, "reports/promo/export"),
            (Method::GET, "dashboard/ops-snapshot/other"),
            (Method::POST, "dashboard/ops-snapshot"),
        ] {
            let response = client
                .request(method, format!("{base}/{path}"))
                .header(header::AUTHORIZATION, "Bearer fixture")
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
        }
        edge_task.abort();
        source_task.abort();
    }
}
