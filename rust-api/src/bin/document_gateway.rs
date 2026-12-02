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

fn router(client_dist: PathBuf, uploads: PathBuf) -> Router {
    let index = ServeFile::new(client_dist.join("index.html"));
    let document_fallback = Router::new().fallback(document).with_state(index);
    let asset_fallback: Router = Router::new().fallback(missing_asset);
    let api: Router = Router::new().fallback(api_not_found);
    Router::new()
        // Reserve both namespaces rather than forwarding arbitrary paths to the private Rust API.
        .nest("/api", api.clone())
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
    let port = env::var("GATEWAY_DOCUMENT_PORT")
        .unwrap_or_else(|_| "19013".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    eprintln!(
        "Axum document gateway listening on http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, router(dist, uploads)).await?;
    Ok(())
}
