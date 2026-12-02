use super::*;

const GUEST: &str = "/guest-transactions";
const WALLET: &str = "/transactions";

pub(super) fn routes(mut router: Router<Config>) -> Router<Config> {
    for path in [
        GUEST,
        WALLET,
        "/guest-transactions/check",
        "/vouchers/discount/validate",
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
    if key.is_none()
        && (path == GUEST || (path == WALLET && parts.headers.contains_key("idempotency-key")))
    {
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
    if path == WALLET {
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
            return message(StatusCode::NOT_FOUND, "User not found");
        }
        outbound = outbound.header("x-webtopup-user-id", identity.user.id.to_string());
    } else {
        let mut buckets = vec![(format!("guest-transaction:/api/v2{path}:{ip}"), 10)];
        for (field, bucket) in [
            ("whatsapp", "whatsapp"),
            ("customerNo", "customer"),
            ("userId", "user"),
            ("invoiceNumber", "custom"),
        ] {
            if let Some(value) = payload
                .get(field)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                buckets.push((
                    format!("guest-transaction:{bucket}:{}", value.to_lowercase()),
                    10,
                ));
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
