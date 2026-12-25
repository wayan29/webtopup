use std::{
    env,
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

use axum::{
    body::to_bytes,
    extract::{connect_info::ConnectInfo, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use super::public_api::Upstream;
#[path = "account.rs"]
mod account;
#[path = "auth_limit.rs"]
mod limit;

const MAX_BODY: usize = 1024 * 1024;
const CSRF: &str = "wb_csrf";

#[derive(Clone)]
pub(super) struct Config(Arc<Settings>);
struct Settings {
    upstream: Upstream,
    origins: Vec<String>,
    limiter: limit::Limiter,
    secure: bool,
    trust_local_proxy: bool,
    step_up_key: jsonwebtoken::DecodingKey,
}

impl Config {
    pub(super) fn from_env(upstream: Upstream) -> anyhow::Result<Option<Self>> {
        if env::var("GATEWAY_AUTH_ENABLED").as_deref() != Ok("true") {
            return Ok(None);
        }
        let mode = env::var("NODE_ENV").unwrap_or_else(|_| "development".into());
        let mut origins = Vec::new();
        for value in env::var("CORS_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .chain(
                ["PUBLIC_APP_URL", "FRONTEND_URL", "APP_URL"]
                    .into_iter()
                    .filter_map(|key| env::var(key).ok())
                    .filter(|v| !v.trim().is_empty()),
            )
        {
            let url = reqwest::Url::parse(value.trim())?;
            anyhow::ensure!(
                matches!(url.scheme(), "http" | "https")
                    && url.host().is_some()
                    && url.path() == "/"
                    && url.query().is_none()
                    && url.fragment().is_none()
                    && url.username().is_empty()
                    && url.password().is_none(),
                "Invalid gateway auth origin"
            );
            origins.push(url.origin().ascii_serialization());
        }
        anyhow::ensure!(
            !origins.is_empty(),
            "Gateway auth requires a configured origin"
        );
        let namespace = env::var("REDIS_NAMESPACE")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| format!("webtopup-gateway-{mode}"));
        let timeout = env::var("REDIS_TIMEOUT_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(3000)
            .clamp(250, 15000);
        Ok(Some(Self(Arc::new(Settings {
            upstream,
            origins,
            limiter: limit::Limiter::new(
                &env::var("REDIS_URL")?,
                namespace.trim().into(),
                timeout,
            )?,
            secure: mode == "production",
            trust_local_proxy: env::var("GATEWAY_TRUST_LOCAL_PROXY").as_deref() == Ok("true"),
            step_up_key: {
                let secret = env::var("JWT_SECRET")?;
                anyhow::ensure!(
                    secret.trim().len() >= 32,
                    "JWT_SECRET requires at least 32 characters"
                );
                jsonwebtoken::DecodingKey::from_secret(secret.trim().as_bytes())
            },
        }))))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Member,
    Staff,
    Register,
    TwoFactor,
    Device,
    Refresh,
    Logout,
    Unlock,
    ConfirmTwoFactor,
    DisableTwoFactor,
}
impl Action {
    fn path(self) -> &'static str {
        match self {
            Self::Member => "/auth/member/login",
            Self::Staff => "/auth/staff/login",
            Self::Register => "/auth/register",
            Self::TwoFactor => "/auth/2fa/login-verify",
            Self::Device => "/auth/device-selection",
            Self::Refresh => "/auth/refresh",
            Self::Logout => "/auth/logout",
            Self::Unlock => "/auth/unlock",
            Self::ConfirmTwoFactor => "/auth/2fa/confirm",
            Self::DisableTwoFactor => "/auth/2fa/disable",
        }
    }

    fn is_two_factor_change(self) -> bool {
        matches!(self, Self::ConfirmTwoFactor | Self::DisableTwoFactor)
    }
}

pub(super) fn router(config: Config) -> Router {
    let mut router = Router::new().route("/auth/session-presence", get(presence));
    for action in [
        Action::Member,
        Action::Staff,
        Action::Register,
        Action::TwoFactor,
        Action::Device,
        Action::Refresh,
        Action::Logout,
    ] {
        router = router.route(
            action.path(),
            post(move |State(config): State<Config>, request: Request| {
                handle(config, request, action)
            }),
        );
    }
    for path in [
        "/validate/freefire",
        "/validate/mobilelegends",
        "/validate/operator",
    ] {
        router = router.route(
            path,
            post(move |State(config): State<Config>, request: Request| {
                validate(config, request, path)
            }),
        );
    }
    router = account::routes(router);
    router
        .method_not_allowed_fallback(super::api_not_found)
        .with_state(config)
}

fn single<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        None
    } else {
        Some(value)
    }
}

fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

fn cookie_names(secure: bool) -> [&'static str; 2] {
    if secure {
        ["__Secure-wb_refresh", "__Secure-wb_rotation_recovery"]
    } else {
        ["wb_refresh", "wb_rotation_recovery"]
    }
}

fn reply(status: StatusCode, body: Value) -> Response {
    no_store((status, Json(body)).into_response())
}

fn no_store(mut response: Response) -> Response {
    for name in ["cache-control", "cdn-cache-control", "surrogate-control"] {
        response
            .headers_mut()
            .insert(name, HeaderValue::from_static("no-store"));
    }
    response
}
fn message(status: StatusCode, text: &str) -> Response {
    reply(status, json!({"message":text}))
}
fn invalid_session() -> Response {
    reply(
        StatusCode::UNAUTHORIZED,
        json!({"error":{"code":"AUTH_TOKEN_INVALID","message":"Invalid refresh token"}}),
    )
}
fn invalid_payload() -> Response {
    reply(
        StatusCode::BAD_REQUEST,
        json!({"code":"VALIDATION_ERROR","message":"Data autentikasi tidak valid."}),
    )
}
fn invalid_upstream() -> Response {
    message(StatusCode::BAD_GATEWAY, "Invalid auth upstream response")
}

async fn presence(State(config): State<Config>, headers: HeaderMap) -> Response {
    if headers
        .get_all("sec-fetch-site")
        .iter()
        .any(|value| value == "cross-site")
    {
        return message(StatusCode::FORBIDDEN, "Forbidden origin");
    }
    let has_session = cookie_names(config.0.secure)
        .iter()
        .all(|name| cookie(&headers, name).is_some_and(|v| !v.is_empty()));
    reply(StatusCode::OK, json!({"hasSession":has_session}))
}

fn append_cookie(
    response: &mut Response,
    name: &str,
    token: &str,
    age: Option<u64>,
    secure: bool,
    http_only: bool,
) {
    let path = if http_only { "/api/v2/auth" } else { "/" };
    let mut value = format!("{name}={token}; Path={path}; SameSite=Lax");
    if let Some(age) = age {
        value.push_str(&format!("; Max-Age={age}"));
    }
    if secure {
        value.push_str("; Secure");
    }
    if http_only {
        value.push_str("; HttpOnly");
    }
    response.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&value).expect("validated cookie value"),
    );
}
fn clear(response: &mut Response, secure: bool) {
    for name in cookie_names(secure) {
        append_cookie(response, name, "", Some(0), secure, true);
    }
    append_cookie(response, CSRF, "", Some(0), secure, false);
}
fn csrf(response: &mut Response, secure: bool) {
    let mut random = [0; 32];
    OsRng.fill_bytes(&mut random);
    append_cookie(
        response,
        CSRF,
        &URL_SAFE_NO_PAD.encode(random),
        Some(28800),
        secure,
        false,
    );
}

fn client_ip(request: &Request, trust: bool) -> IpAddr {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .expect("socket connect info")
        .0
        .ip()
        .to_canonical();
    if trust && peer.is_loopback() {
        // The local reverse proxy replaces this header with one verified address.
        if let Some(ip) = single(request.headers(), "x-forwarded-for")
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
        {
            return ip.to_canonical();
        }
    }
    peer
}

async fn validate(config: Config, request: Request, path: &'static str) -> Response {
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
    let (_, body) = request.into_parts();
    let bytes = match to_bytes(body, MAX_BODY).await {
        Ok(bytes) => bytes,
        Err(_) => return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large"),
    };
    let payload: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return message(StatusCode::BAD_REQUEST, "Bad Request"),
    };
    let game = path != "/validate/operator";
    let prefix = if game {
        "public-game-validate"
    } else {
        "public-validate"
    };
    let max = if game { 8 } else { 20 };
    let mut buckets = vec![(format!("{prefix}:{path}:{ip}"), max)];
    for (name, field) in [
        ("whatsapp", "whatsapp"),
        ("customer", "customerNo"),
        ("user", "userId"),
    ] {
        if let Some(value) = payload
            .get(field)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            buckets.push((format!("{prefix}:{name}:{}", value.to_lowercase()), max));
        }
    }
    if game {
        for field in ["userId", "zoneId"] {
            if let Some(value) = payload
                .get(field)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                buckets.push((format!("{prefix}:custom:{}", value.to_lowercase()), max));
            }
        }
    }
    match config
        .limiter
        .check_buckets(buckets, 60_000, if game { 600_000 } else { 300_000 })
        .await
    {
        Ok(Some(seconds)) => {
            let mut response = message(
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak request. Coba lagi beberapa menit lagi.",
            );
            response.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_str(&seconds.to_string()).unwrap(),
            );
            return response;
        }
        Ok(None) | Err(_) => {}
    }
    let trace = HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).unwrap();
    let mut response = match config
        .upstream
        .request(Method::POST, &format!("/v2{path}"), &trace)
        .json(&payload)
        .send()
        .await
    {
        Ok(upstream) => {
            let status = upstream.status();
            match account::read_json(upstream).await {
                Some(value) => reply(status, value),
                None => message(
                    StatusCode::BAD_GATEWAY,
                    "Invalid validation upstream response",
                ),
            }
        }
        Err(_) => message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
    };
    response.headers_mut().insert("x-trace-id", trace);
    response
}

fn is_json(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
}

async fn handle(config: Config, request: Request, action: Action) -> Response {
    let config = &config.0;
    let headers = request.headers();
    if !single(headers, "origin").is_some_and(|origin| config.origins.iter().any(|v| v == origin)) {
        return message(StatusCode::FORBIDDEN, "Forbidden origin");
    }
    if !single(headers, "content-type").is_some_and(is_json) {
        return message(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Content-Type must be application/json",
        );
    }
    let [refresh_name, recovery_name] = cookie_names(config.secure);
    let refresh = cookie(headers, refresh_name).filter(|v| !v.is_empty());
    let recovery = cookie(headers, recovery_name).filter(|v| !v.is_empty());
    if matches!(action, Action::Device | Action::Refresh | Action::Logout)
        && (refresh.is_some() || recovery.is_some())
    {
        let Some(expected) = cookie(headers, CSRF) else {
            let mut response = invalid_session();
            clear(&mut response, config.secure);
            return response;
        };
        if !single(headers, "x-csrf-token")
            .is_some_and(|v| !v.is_empty() && bool::from(v.as_bytes().ct_eq(expected.as_bytes())))
        {
            return message(StatusCode::FORBIDDEN, "Invalid CSRF token");
        }
    }
    if action == Action::Refresh && (refresh.is_none() || recovery.is_none()) {
        return invalid_session();
    }
    let ip = client_ip(&request, config.trust_local_proxy);
    let (parts, body) = request.into_parts();
    let bytes = match to_bytes(body, MAX_BODY).await {
        Ok(bytes) => bytes,
        Err(_) => return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large"),
    };
    let mut payload: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return message(StatusCode::BAD_REQUEST, "Bad Request"),
    };
    if matches!(action, Action::Member | Action::Staff | Action::Register) && !valid_login(&payload)
    {
        return invalid_payload();
    }
    let refresh = cookie(&parts.headers, refresh_name).filter(|v| !v.is_empty());
    let recovery = cookie(&parts.headers, recovery_name).filter(|v| !v.is_empty());
    let email = payload
        .get("email")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let credentials = if action == Action::Refresh {
        refresh.zip(recovery)
    } else {
        None
    };
    match config
        .limiter
        .check(
            action.path(),
            ip,
            &email,
            credentials,
            config.upstream.secret(),
        )
        .await
    {
        Ok(Some(seconds)) => {
            let mut response = message(
                StatusCode::TOO_MANY_REQUESTS,
                "Terlalu banyak percobaan. Coba lagi beberapa menit lagi.",
            );
            response.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_str(&seconds.to_string()).unwrap(),
            );
            return response;
        }
        Ok(None) => {}
        Err(_) => {
            return message(
                StatusCode::SERVICE_UNAVAILABLE,
                "Layanan autentikasi sedang tidak tersedia. Coba lagi beberapa saat lagi.",
            )
        }
    }
    if action == Action::Logout && refresh.is_none() {
        let mut response = invalid_session();
        clear(&mut response, config.secure);
        return response;
    }
    if action == Action::Refresh {
        payload = json!({"refreshToken":refresh,"recoveryToken":recovery});
    }
    if action == Action::Logout {
        payload = json!({"refreshToken":refresh});
    }
    let trace = HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).unwrap();
    let mut request = config
        .upstream
        .request(Method::POST, &format!("/v2{}", action.path()), &trace)
        .header("x-forwarded-for", ip.to_string())
        .json(&payload);
    if let Some(agent) = parts.headers.get(header::USER_AGENT) {
        request = request.header(header::USER_AGENT, agent);
    }
    let mut response = match request.send().await {
        Ok(upstream) => read_response(upstream, action, config.secure).await,
        Err(_) => message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
    };
    if action == Action::Logout {
        clear(&mut response, config.secure);
    }
    response.headers_mut().insert("x-trace-id", trace);
    response
}

fn valid_login(payload: &Value) -> bool {
    payload.as_object().is_some_and(|fields| {
        fields.iter().all(|(key, value)| {
            if value.is_null() {
                return true;
            }
            let max = match key.as_str() {
                "email" => 254,
                "password" => 1024,
                "name" | "deviceName" => 200,
                "turnstileToken" => 2048,
                "rememberMe" => return value.is_boolean(),
                _ => return !value.is_object() && !value.is_array(),
            };
            value
                .as_str()
                .is_some_and(|v| v.encode_utf16().count() <= max)
        })
    })
}

async fn read_response(mut upstream: reqwest::Response, action: Action, secure: bool) -> Response {
    let status = upstream.status();
    if !single(upstream.headers(), "content-type").is_some_and(is_json) {
        if matches!(
            action,
            Action::Member | Action::Staff | Action::TwoFactor | Action::Device
        ) && matches!(status.as_u16(), 400 | 415 | 422)
        {
            return invalid_payload();
        }
        return invalid_upstream();
    }
    let mut body = Vec::new();
    loop {
        match upstream.chunk().await {
            Ok(Some(chunk)) if chunk.len() <= MAX_BODY - body.len() => {
                body.extend_from_slice(&chunk)
            }
            Ok(None) => break,
            Ok(Some(_)) => return invalid_upstream(),
            Err(_) => return message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
        }
    }
    let Ok(Value::Object(mut fields)) = serde_json::from_slice::<Value>(&body) else {
        return invalid_upstream();
    };
    let refresh = fields.remove("refreshToken");
    let recovery = fields.remove("recoveryToken");
    let refresh_age = fields.remove("refreshCookieMaxAgeSeconds");
    let recovery_age = fields.remove("recoveryCookieMaxAgeSeconds");
    let csrf_token = fields.remove("csrfToken");
    let has_challenge =
        fields.contains_key("requiresTwoFactor") || fields.contains_key("requiresDeviceSelection");
    if status.is_success() && action == Action::Logout {
        for key in [
            "refreshToken",
            "recoveryToken",
            "refreshCookieMaxAgeSeconds",
            "recoveryCookieMaxAgeSeconds",
            "csrfToken",
        ] {
            fields.remove(key);
        }
        let mut response = reply(status, Value::Object(fields));
        clear(&mut response, secure);
        return response;
    }
    if status.is_success() {
        if has_challenge {
            if matches!(action, Action::Refresh | Action::Unlock)
                || action.is_two_factor_change()
                || refresh.is_some()
                || recovery.is_some()
                || refresh_age.is_some()
                || recovery_age.is_some()
                || csrf_token.is_some()
            {
                return invalid_upstream();
            }
            let valid_token = fields
                .get("challengeToken")
                .and_then(Value::as_str)
                .is_some_and(|v| !v.trim().is_empty() && v.encode_utf16().count() <= 4096);
            if !valid_token {
                return invalid_upstream();
            }
            if fields.get("requiresTwoFactor") == Some(&Value::Bool(true))
                && (fields.len() == 2
                    || (fields.len() == 3
                        && fields.get("message").and_then(Value::as_str)
                            == Some("Two-factor verification required")))
            {
                return reply(status, Value::Object(fields));
            }
            if fields.get("requiresDeviceSelection") == Some(&Value::Bool(true))
                && fields.len() == 3
                && fields
                    .get("sessions")
                    .and_then(Value::as_array)
                    .is_some_and(|items| {
                        !items.is_empty()
                            && items.iter().all(|item| {
                                item["sessionId"].as_str().is_some_and(|id| !id.is_empty())
                            })
                    })
            {
                fields.insert("code".into(), json!("AUTH_DEVICE_LIMIT_REACHED"));
                fields.insert(
                    "message".into(),
                    json!("Batas perangkat tercapai. Pilih sesi yang ingin dikeluarkan."),
                );
                let mut response = reply(StatusCode::CONFLICT, Value::Object(fields));
                csrf(&mut response, secure);
                return response;
            }
            return invalid_upstream();
        }
        let role = fields.get("user").and_then(|value| value["role"].as_str());
        if ((action == Action::Member || action == Action::Register) && role != Some("member"))
            || (action == Action::Staff && !matches!(role, Some("owner" | "admin" | "cs")))
        {
            return invalid_upstream();
        }
        fn safe_token(value: &Value) -> Option<&str> {
            value.as_str().filter(|v| {
                !v.is_empty()
                    && v.len() <= 256
                    && v.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
            })
        }
        let (Some(refresh), Some(recovery)) = (
            refresh.as_ref().and_then(safe_token),
            recovery.as_ref().and_then(safe_token),
        ) else {
            return invalid_upstream();
        };
        let mut response = reply(status, Value::Object(fields));
        let [refresh_name, recovery_name] = cookie_names(secure);
        append_cookie(
            &mut response,
            refresh_name,
            refresh,
            refresh_age.and_then(|v| v.as_u64()),
            secure,
            true,
        );
        append_cookie(
            &mut response,
            recovery_name,
            recovery,
            recovery_age.and_then(|v| v.as_u64()),
            secure,
            true,
        );
        csrf(&mut response, secure);
        return response;
    }
    let device_limit =
        fields.get("code").and_then(Value::as_str) == Some("AUTH_DEVICE_LIMIT_REACHED");
    let terminal = (fields.get("error").and_then(|value| value["code"].as_str()))
        .or_else(|| {
            action
                .is_two_factor_change()
                .then(|| fields.get("code").and_then(Value::as_str))
                .flatten()
        })
        .is_some_and(|code| {
            matches!(
                code,
                "AUTH_SESSION_EXPIRED"
                    | "AUTH_SESSION_REVOKED"
                    | "AUTH_SESSION_POLICY_CHANGED"
                    | "AUTH_REFRESH_REUSED"
                    | "AUTH_REFRESH_RECOVERY_EXPIRED"
                    | "AUTH_ACCOUNT_DISABLED"
                    | "AUTH_TOKEN_INVALID"
                    | "AUTH_SECURITY_CHANGE_RECOVERY_EXPIRED"
            )
        });
    let mut response = reply(status, Value::Object(fields));
    if (matches!(action, Action::Refresh | Action::Unlock) || action.is_two_factor_change())
        && status == StatusCode::UNAUTHORIZED
        && terminal
    {
        clear(&mut response, secure);
    }
    if matches!(
        action,
        Action::Member | Action::Staff | Action::TwoFactor | Action::Device
    ) && device_limit
    {
        csrf(&mut response, secure);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unlock_and_enrollment_rotate_only_complete_credentials_and_keep_retry_proofs() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let upstream = Router::new()
            .route("/complete", get(|| async { Json(json!({"accessToken":"access","refreshToken":"new-refresh","recoveryToken":"new-recovery"})) }))
            .route("/partial", get(|| async { Json(json!({"refreshToken":"new-refresh"})) }))
            .route("/retry", get(|| async { (StatusCode::CONFLICT, Json(json!({"error":{"code":"AUTH_REFRESH_RACE"}}))) }))
            .route("/expired", get(|| async { (StatusCode::UNAUTHORIZED, Json(json!({"error":{"code":"AUTH_SESSION_EXPIRED"}}))) }));
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for action in [
            Action::Unlock,
            Action::ConfirmTwoFactor,
            Action::DisableTwoFactor,
        ] {
            for (path, status, cookies) in [
                ("complete", StatusCode::OK, 3),
                ("partial", StatusCode::BAD_GATEWAY, 0),
                ("retry", StatusCode::CONFLICT, 0),
                ("expired", StatusCode::UNAUTHORIZED, 3),
            ] {
                let upstream = client.get(format!("{base}/{path}")).send().await.unwrap();
                let response = read_response(upstream, action, true).await;
                assert_eq!(response.status(), status);
                assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
                assert_eq!(
                    response
                        .headers()
                        .get_all(header::SET_COOKIE)
                        .iter()
                        .count(),
                    cookies
                );
                if path == "expired" {
                    assert!(response
                        .headers()
                        .get_all(header::SET_COOKIE)
                        .iter()
                        .all(|value| value.to_str().unwrap().contains("Max-Age=0")));
                }
                let body = to_bytes(response.into_body(), MAX_BODY).await.unwrap();
                let body: Value = serde_json::from_slice(&body).unwrap();
                assert!(body.get("refreshToken").is_none() && body.get("recoveryToken").is_none());
            }
        }
        task.abort();
    }
    #[tokio::test]
    async fn logout_clears_cookies_even_when_upstream_returns_credentials() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let upstream = Router::new().route(
            "/logout",
            get(|| async {
                Json(json!({
                    "ok": true,
                    "refreshToken": "replacement-refresh",
                    "recoveryToken": "replacement-recovery",
                    "refreshCookieMaxAgeSeconds": 3600,
                    "csrfToken": "replacement-csrf"
                }))
            }),
        );
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let upstream = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("{base}/logout"))
            .send()
            .await
            .unwrap();
        let response = read_response(upstream, Action::Logout, false).await;
        assert_eq!(response.status(), StatusCode::OK);
        let cookies: Vec<_> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|value| value.to_str().unwrap().to_owned())
            .collect();
        assert_eq!(cookies.len(), 3);
        assert!(cookies.iter().all(|value| value.contains("Max-Age=0")));
        assert!(cookies.iter().all(|value| {
            let pair = value.split(';').next().unwrap();
            pair.ends_with('=')
        }));
        assert!(cookies.iter().all(|value| !value.contains("replacement-")));
        let body = to_bytes(response.into_body(), MAX_BODY).await.unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["ok"], true);
        assert!(body.get("refreshToken").is_none());
        task.abort();
    }
    #[tokio::test]
    async fn register_installs_member_cookies_without_leaking_credentials() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let upstream = Router::new().route(
            "/register",
            get(|| async {
                Json(json!({
                    "accessToken": "access",
                    "refreshToken": "new-refresh",
                    "recoveryToken": "new-recovery",
                    "user": {"role": "member"}
                }))
            }),
        );
        let task = tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });
        let upstream = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(format!("{base}/register"))
            .send()
            .await
            .unwrap();
        let response = read_response(upstream, Action::Register, false).await;
        assert_eq!(response.status(), StatusCode::OK);
        let cookies: Vec<_> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|value| value.to_str().unwrap().to_owned())
            .collect();
        assert!(cookies
            .iter()
            .any(|value| value.starts_with("wb_refresh=new-refresh;")));
        assert!(cookies
            .iter()
            .any(|value| value.starts_with("wb_rotation_recovery=new-recovery;")));
        assert!(cookies.iter().any(|value| value.starts_with("wb_csrf=")
            && !value.to_ascii_lowercase().contains("httponly")));
        let body = to_bytes(response.into_body(), MAX_BODY).await.unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert!(body.get("refreshToken").is_none() && body.get("recoveryToken").is_none());
        assert_eq!(body["user"]["role"], "member");
        task.abort();
    }

    #[tokio::test]
    async fn combined_gateway_keeps_account_guards_on_shared_report_paths() {
        let upstream =
            Upstream::new("http://127.0.0.1:1", "fixture-secret-only-for-local-tests").unwrap();
        let config = Config(Arc::new(Settings {
            upstream: upstream.clone(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "combined-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(b"fixture-only"),
        }));
        let app = crate::router(
            Default::default(),
            Default::default(),
            upstream,
            Some(config),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for path in [
            "vouchers",
            "dashboard/ops-snapshot",
            "products/admin/all",
            "payment-methods/active",
        ] {
            let response = client
                .get(format!("http://{addr}/api/v2/{path}"))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
        }
        task.abort();
    }
    #[tokio::test]
    async fn session_admission_checks_cookie_pair_origin_csrf_and_redis() {
        let unavailable = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream = Upstream::new(
            &format!("http://{}", unavailable.local_addr().unwrap()),
            "fixture-secret-only-for-local-tests",
        )
        .unwrap();
        let config = Config(Arc::new(Settings {
            upstream,
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                &format!("redis://{}", unavailable.local_addr().unwrap()),
                "auth-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(
                b"fixture-jwt-secret-only-for-local-tests",
            ),
        }));
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("__Secure-wb_refresh=fixture"),
        );
        let response = presence(State(config.clone()), headers.clone()).await;
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY).await.unwrap(),
            r#"{"hasSession":false}"#
        );
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static(
                "__Secure-wb_refresh=fixture; __Secure-wb_rotation_recovery=fixture",
            ),
        );
        let response = presence(State(config.clone()), headers.clone()).await;
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY).await.unwrap(),
            r#"{"hasSession":true}"#
        );
        headers.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
        assert_eq!(
            presence(State(config.clone()), headers).await.status(),
            StatusCode::FORBIDDEN
        );
        for (origin, cookie, csrf, expected) in [
            ("https://elsewhere.test", "", "", StatusCode::FORBIDDEN),
            ("https://example.test", "", "", StatusCode::UNAUTHORIZED),
            (
                "https://example.test",
                "__Secure-wb_refresh=a; __Secure-wb_rotation_recovery=b",
                "",
                StatusCode::UNAUTHORIZED,
            ),
            (
                "https://example.test",
                "__Secure-wb_refresh=a; __Secure-wb_rotation_recovery=b; wb_csrf=c",
                "wrong",
                StatusCode::FORBIDDEN,
            ),
            (
                "https://example.test",
                "__Secure-wb_refresh=a; __Secure-wb_rotation_recovery=b; wb_csrf=c",
                "c",
                StatusCode::SERVICE_UNAVAILABLE,
            ),
        ] {
            let mut request = Request::builder()
                .method(Method::POST)
                .header(header::ORIGIN, origin)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .header("x-csrf-token", csrf)
                .body(axum::body::Body::from("{}"))
                .unwrap();
            request
                .extensions_mut()
                .insert(ConnectInfo("127.0.0.1:1234".parse::<SocketAddr>().unwrap()));
            let response = handle(config.clone(), request, Action::Refresh).await;
            assert_eq!(response.status(), expected);
            if expected == StatusCode::UNAUTHORIZED && !cookie.is_empty() {
                assert_eq!(
                    response
                        .headers()
                        .get_all(header::SET_COOKIE)
                        .iter()
                        .count(),
                    3
                );
            }
        }
    }

    #[tokio::test]
    async fn public_validation_checks_origin_and_forwards_without_credentials() {
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", source.local_addr().unwrap());
        let upstream = Router::new()
            .route(
                "/v2/validate/freefire",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(
                        headers["x-api-v2-proxy-secret"],
                        "fixture-secret-only-for-local-tests"
                    );
                    assert!(
                        !headers.contains_key(header::AUTHORIZATION)
                            && !headers.contains_key(header::COOKIE)
                            && !headers.contains_key(header::ORIGIN)
                    );
                    Json(json!({"success": true, "userId": body["userId"]}))
                }),
            )
            .route(
                "/v2/validate/operator",
                post(|Json(body): Json<Value>| async move {
                    Json(json!({"success": true, "phone": body["phoneNumber"]}))
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(source, upstream).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "validation-fixture".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(
                b"fixture-jwt-secret-only-for-local-tests",
            ),
        }));
        let forbidden = Request::builder()
            .method(Method::POST)
            .uri("/validate/freefire")
            .header(header::CONTENT_TYPE, "application/json")
            .body(axum::body::Body::from(r#"{"userId":"12345"}"#))
            .unwrap();
        let forbidden = {
            let mut request = forbidden;
            request
                .extensions_mut()
                .insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
            request
        };
        assert_eq!(
            validate(config.clone(), forbidden, "/validate/freefire")
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/validate/operator")
            .header(header::ORIGIN, "https://example.test")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, "Bearer secret")
            .body(axum::body::Body::from(
                r#"{"phoneNumber":"08123456789","userId":"Player"}"#,
            ))
            .unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo("127.0.0.1:9".parse::<SocketAddr>().unwrap()));
        let response = validate(config, request, "/validate/operator").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY).await.unwrap(),
            r#"{"phone":"08123456789","success":true}"#
        );
        source_task.abort();
    }
}
