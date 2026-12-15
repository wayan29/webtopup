use super::*;

const GUEST: &str = "/guest-transactions";
const WALLET: &str = "/transactions";

pub(super) fn routes(mut router: Router<Config>) -> Router<Config> {
    for path in [
        GUEST,
        WALLET,
        "/guest-transactions/check",
        "/vouchers/discount/validate",
        "/vouchers/redeem",
    ] {
        router = router.route(
            path,
            post(move |State(config): State<Config>, request| checkout(config, request, path)),
        );
    }
    router
}

fn idempotency_key(headers: &HeaderMap) -> Option<&str> {
    single(headers, "idempotency-key")
        .map(str::trim)
        .filter(|key| {
            (8..=128).contains(&key.len())
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}

async fn checkout(config: Config, request: Request, path: &'static str) -> Response {
    let config = &config.0;
    if !single(request.headers(), "origin")
        .is_some_and(|origin| config.origins.iter().any(|allowed| allowed == origin))
    {
        return message(StatusCode::FORBIDDEN, "Forbidden origin");
    }
    if !single(request.headers(), "content-type").is_some_and(is_json) {
        return message(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Type must be application/json",
        );
    }
    let ip = client_ip(&request, config.trust_local_proxy);
    let (parts, body) = request.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large");
    };
    let Ok(payload) = serde_json::from_slice::<Value>(&bytes) else {
        return message(StatusCode::BAD_REQUEST, "Bad Request");
    };
    let key = idempotency_key(&parts.headers);
    if key.is_none() && (path == GUEST || path == WALLET) {
        let text = "Header Idempotency-Key wajib untuk mutasi finansial ini";
        return reply(
            StatusCode::BAD_REQUEST,
            json!({"message":text,"error":{"code":"IDEMPOTENCY_KEY_REQUIRED","message":text}}),
        );
    }
    let trace = HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).expect("hex trace ID");
    let mut outbound = config
        .upstream
        .request(Method::POST, &format!("/v2{path}"), &trace)
        .header("x-forwarded-for", ip.to_string());
    let bearer = single(&parts.headers, "authorization").filter(|value| {
        value
            .strip_prefix("Bearer ")
            .is_some_and(|token| !token.is_empty() && !token.chars().any(char::is_whitespace))
    });
    let redeem = path == "/vouchers/redeem";
    if path != WALLET {
        let prefix = if redeem {
            "voucher-redeem"
        } else {
            "guest-transaction"
        };
        let max = if redeem { 8 } else { 10 };
        let mut buckets = vec![(format!("{prefix}:/api/v2{path}:{ip}"), max)];
        for (field, bucket) in [
            ("whatsapp", "whatsapp"),
            ("customerNo", "customer"),
            ("userId", "user"),
            ("invoiceNumber", "custom"),
            ("code", "custom"),
        ] {
            if let Some(value) = payload
                .get(field)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                buckets.push((format!("{prefix}:{bucket}:{}", value.to_lowercase()), max));
            }
        }
        match config.limiter.check_buckets(buckets, 60_000, 600_000).await {
            Ok(None) => {}
            Ok(Some(seconds)) => {
                let mut response = message(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Terlalu banyak request. Coba lagi beberapa menit lagi.",
                );
                response.headers_mut().insert(
                    header::RETRY_AFTER,
                    HeaderValue::from_str(&seconds.to_string()).expect("retry duration"),
                );
                return response;
            }
            Err(_) => {
                return message(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Layanan sedang tidak tersedia. Coba lagi beberapa saat lagi.",
                )
            }
        }
    }
    if matches!(path, WALLET | "/vouchers/redeem") {
        let Some(bearer) = bearer else {
            return auth_error(
                StatusCode::UNAUTHORIZED,
                "AUTH_TOKEN_INVALID",
                "Unauthorized: No token provided",
            );
        };
        let identity = match admit(
            config,
            &Credential::Bearer(bearer),
            &Method::POST,
            path,
            &trace,
        )
        .await
        {
            Ok(identity) => identity,
            Err(response) => return response,
        };
        if identity.user.role != "member" {
            if path == WALLET {
                return message(
                    StatusCode::FORBIDDEN,
                    "Pembayaran saldo hanya tersedia untuk akun member aktif.",
                );
            }
            return message(StatusCode::NOT_FOUND, "User not found");
        }
        outbound = outbound.header("x-webtopup-user-id", identity.user.id.to_string());
    }
    if let Some(bearer) = bearer {
        outbound = outbound.header(header::AUTHORIZATION, bearer);
    }
    if let Some(key) = key {
        outbound = outbound.header("idempotency-key", key);
    }
    let mut response = match outbound.json(&payload).send().await {
        Ok(upstream) => {
            let status = upstream.status();
            let retry = upstream.headers().get(header::RETRY_AFTER).cloned();
            let mut response = match read_json(upstream).await {
                Some(value) => reply(status, value),
                None if matches!(status.as_u16(), 400 | 413 | 415 | 422) => {
                    message(status, "Invalid request")
                }
                None => message(
                    StatusCode::BAD_GATEWAY,
                    "Invalid checkout upstream response",
                ),
            };
            if let Some(retry) = retry {
                response.headers_mut().insert(header::RETRY_AFTER, retry);
            }
            response
        }
        Err(_) => message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
    };
    response.headers_mut().insert("x-trace-id", trace);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::connect_info::ConnectInfo;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn guest_lookup_is_read_only_and_rate_limited() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = source.local_addr().unwrap();
        let origin = format!("http://{address}");
        let upstream = Router::new()
            .route(
                "/v2/guest-transactions/check",
                post(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, Ordering::SeqCst);
                        assert_eq!(headers["x-forwarded-for"], "127.0.0.1");
                        assert!(!headers.contains_key("idempotency-key"));
                        assert_eq!(body["invoiceNumber"], "INV1");
                        Json(json!({"invoiceNumber":"INV1","paymentStatus":"pending"}))
                    }
                }),
            )
            .route(
                "/v2/guest-transactions",
                post(|| async { StatusCode::CREATED }),
            );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "guest-check".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(
                b"fixture-jwt-secret-only-for-local-tests",
            ),
        }));
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/guest-transactions/check")
            .header(header::ORIGIN, "https://example.test")
            .header(header::CONTENT_TYPE, "application/json")
            .body(axum::body::Body::from(
                r#"{"invoiceNumber":"INV1","whatsapp":"08123456789"}"#,
            ))
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
        let response = checkout(config, request, "/guest-transactions/check").await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        source_task.abort();
    }

    #[tokio::test]
    async fn voucher_redeem_requires_admitted_member_and_closed_limiter() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new().route(
            "/v2/vouchers/redeem",
            post(move || {
                seen.fetch_add(1, Ordering::SeqCst);
                async { StatusCode::OK }
            }),
        );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "voucher-redeem".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(
                b"fixture-jwt-secret-only-for-local-tests",
            ),
        }));
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/vouchers/redeem")
            .header(header::ORIGIN, "https://example.test")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, "Bearer member-token")
            .body(axum::body::Body::from(r#"{"code":"ABC123"}"#))
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
        let response = checkout(config, request, "/vouchers/redeem").await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        source_task.abort();
    }

    #[tokio::test]
    async fn wallet_checkout_requires_member_identity_and_idempotency() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap| async move {
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":"12345678-1234-4234-8234-123456789abc","email":"member@example.test","role":role},"sessionId":"12345678-1234-4234-8234-123456789abd","admissionKind":"ordinary"}))
            }))
            .route("/v2/transactions", post(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, Ordering::SeqCst); assert_eq!(headers["idempotency-key"], "wallet-key"); assert_eq!(headers["x-webtopup-user-id"], "12345678-1234-4234-8234-123456789abc"); Json(json!({"transaction":{"referenceId":"INV1"}})) } }));
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "wallet".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(
                b"fixture-jwt-secret-only-for-local-tests",
            ),
        }));
        let request = |role: &str, key: Option<&str>| {
            let mut builder = Request::builder()
                .method(Method::POST)
                .uri("/transactions")
                .header(header::ORIGIN, "https://example.test")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {role}"));
            if let Some(key) = key {
                builder = builder.header("idempotency-key", key);
            }
            let mut request = builder
                .body(axum::body::Body::from(r#"{"target":"0812"}"#))
                .unwrap();
            request
                .extensions_mut()
                .insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
            request
        };
        assert_eq!(
            checkout(config.clone(), request("member", None), WALLET)
                .await
                .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(
            checkout(config.clone(), request("staff", Some("wallet-key")), WALLET)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let response = checkout(config, request("member", Some("wallet-key")), WALLET).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn guest_checkout_requires_idempotency_and_closed_limiter() {
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new().route(
            "/v2/guest-transactions",
            post(move || {
                seen.fetch_add(1, Ordering::SeqCst);
                async { StatusCode::CREATED }
            }),
        );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "guest-order".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(
                b"fixture-jwt-secret-only-for-local-tests",
            ),
        }));
        let request = |key: Option<&str>| {
            let mut builder = Request::builder()
                .method(Method::POST)
                .uri(GUEST)
                .header(header::ORIGIN, "https://example.test")
                .header(header::CONTENT_TYPE, "application/json");
            if let Some(key) = key {
                builder = builder.header("idempotency-key", key);
            }
            let mut request = builder
                .body(axum::body::Body::from(
                    r#"{"target":"0812","whatsapp":"0812"}"#,
                ))
                .unwrap();
            request
                .extensions_mut()
                .insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
            request
        };
        assert_eq!(
            checkout(config.clone(), request(None), GUEST)
                .await
                .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            checkout(config, request(Some("guest-key")), GUEST)
                .await
                .status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        source_task.abort();
    }
}
