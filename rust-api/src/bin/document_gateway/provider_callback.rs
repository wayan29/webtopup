use super::*;

pub(super) fn routes(mut router: Router<Config>) -> Router<Config> {
    for path in ["/webhook/digiflazz", "/webhook/tokovoucher"] {
        router = router.route(
            path,
            post(move |State(config): State<Config>, request| forward(config, request, path)),
        );
    }
    router
}

async fn forward(config: Config, request: Request, path: &'static str) -> Response {
    let config = &config.0;
    let ip = client_ip(&request, config.trust_local_proxy);
    let (parts, body) = request.into_parts();
    if !single(&parts.headers, "content-type").is_some_and(is_json) {
        return message(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Type must be application/json",
        );
    }
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large");
    };
    if bytes.is_empty() {
        return message(StatusCode::BAD_REQUEST, "Raw webhook body is required");
    }
    let Ok(payload) = serde_json::from_slice::<Value>(&bytes) else {
        return message(StatusCode::BAD_REQUEST, "Bad Request");
    };
    let signature_header = match path {
        "/webhook/digiflazz" => "x-hub-signature",
        _ => "x-tokovoucher-authorization",
    };
    let signature = single(&parts.headers, signature_header);
    if parts.headers.contains_key(signature_header) && signature.is_none() {
        return message(StatusCode::UNAUTHORIZED, "Invalid signature");
    }
    let mut buckets = vec![(format!("vendor-webhook:/api/v2{path}:{ip}"), 120)];
    for (field, name) in [
        ("whatsapp", "whatsapp"),
        ("customerNo", "customer"),
        ("userId", "user"),
    ] {
        if let Some(value) = payload
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            buckets.push((
                format!("vendor-webhook:{name}:{}", value.to_lowercase()),
                120,
            ));
        }
    }
    match config.limiter.check_buckets(buckets, 60_000, 300_000).await {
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
        Ok(None) => {}
        Err(_) => tracing::warn!(
            route = path,
            "webhook rate limiter unavailable; upstream verification still applies"
        ),
    }
    let trace = HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).expect("hex trace ID");
    let mut outbound = config
        .upstream
        .request(Method::POST, &format!("/v2{path}"), &trace)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-forwarded-for", ip.to_string());
    if let Some(signature) = signature {
        outbound = outbound.header(signature_header, signature);
    }
    let mut response = match outbound.body(bytes).send().await {
        Ok(upstream) => {
            let status = upstream.status();
            match read_json(upstream).await {
                Some(payload) => reply(status, payload),
                None if matches!(status.as_u16(), 400 | 413 | 415 | 422) => {
                    message(status, "Invalid request")
                }
                None => message(StatusCode::BAD_GATEWAY, "Invalid webhook upstream response"),
            }
        }
        Err(_) => message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
    };
    response.headers_mut().insert("x-trace-id", trace);
    response
}
