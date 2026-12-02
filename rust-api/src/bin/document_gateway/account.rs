use super::*;
use axum::routing::{on, MethodFilter};
use serde::Deserialize;

#[derive(Clone, Copy)]
struct Route {
    path: &'static str,
    method: MethodFilter,
    group: Option<&'static str>,
}

fn route(path: &'static str, method: MethodFilter) -> Route {
    Route {
        path,
        method,
        group: None,
    }
}

pub(super) fn routes(mut router: Router<Config>) -> Router<Config> {
    use MethodFilter as M;
    for route in [
        route("/auth/me", M::GET),
        route("/auth/2fa/status", M::GET),
        route("/auth/activity-status", M::GET),
        route("/auth/activity", M::POST),
        route("/auth/step-up", M::POST),
        route("/auth/sessions", M::GET),
        route("/auth/sessions/revoke-current", M::POST),
        route("/auth/sessions/revoke-device", M::POST),
        route("/auth/sessions/revoke", M::POST),
        Route {
            group: Some("security.sessions_all"),
            ..route("/auth/sessions/revoke-all", M::POST)
        },
        route("/users/me/profile", M::GET.or(M::PUT)),
        route("/users/me/preferences", M::GET.or(M::PUT)),
        route("/users/me/login-activity", M::GET),
        route("/users/me/balance-history", M::GET),
        route("/users/me/password", M::PUT),
        route("/staff/me/profile", M::GET),
        Route {
            group: Some("security.password"),
            ..route("/staff/me/profile", M::PUT)
        },
        Route {
            group: Some("security.password"),
            ..route("/staff/me/password", M::PUT)
        },
    ] {
        router = router.route(
            route.path,
            on(
                route.method,
                move |State(config): State<Config>, request: Request| {
                    handle(config, request, route)
                },
            ),
        );
    }
    router
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Admission {
    user: User,
    session_id: Uuid,
    admission_kind: AdmissionKind,
}
#[derive(Deserialize)]
struct User {
    id: Uuid,
    email: String,
    role: String,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum AdmissionKind {
    Ordinary,
    RevokeAllRecovery,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grant {
    sub: Uuid,
    sid: Uuid,
    action_group: String,
    purpose: String,
    iat: i64,
    exp: i64,
    jti: Uuid,
}

fn valid_grant(
    token: &str,
    key: &jsonwebtoken::DecodingKey,
    admission: &Admission,
    group: &str,
    now: i64,
) -> bool {
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validation.leeway = 0;
    jsonwebtoken::decode::<Grant>(token, key, &validation).is_ok_and(|token| {
        let claim = token.claims;
        claim.sub == admission.user.id
            && claim.sid == admission.session_id
            && claim.action_group == group
            && claim.purpose == "step-up"
            && claim.iat <= now
            && now < claim.exp
            && !claim.jti.is_nil()
    })
}

fn auth_error(status: StatusCode, code: &str, text: &str) -> Response {
    reply(status, json!({"error":{"code":code,"message":text}}))
}
fn unavailable() -> Response {
    auth_error(
        StatusCode::SERVICE_UNAVAILABLE,
        "AUTH_STORE_UNAVAILABLE",
        "Authentication service unavailable",
    )
}
fn invalid_admission() -> Response {
    auth_error(
        StatusCode::BAD_GATEWAY,
        "AUTH_UPSTREAM_INVALID",
        "Invalid authentication service response",
    )
}

async fn read_json(mut response: reqwest::Response) -> Option<Value> {
    if !single(response.headers(), "content-type").is_some_and(is_json) {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_BODY - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).ok()
}

async fn admit(
    config: &Settings,
    bearer: &str,
    method: &Method,
    path: &str,
    trace: &HeaderValue,
) -> Result<Admission, Response> {
    let response = config
        .upstream
        .request(Method::POST, "/v2/internal/auth/admit", trace)
        .timeout(std::time::Duration::from_secs(5))
        .header(header::AUTHORIZATION, bearer)
        .json(&json!({"method":method.as_str(), "path":path}))
        .send()
        .await
        .map_err(|_| unavailable())?;
    let status = response.status();
    if status.is_server_error() {
        return Err(unavailable());
    }
    let value = read_json(response).await.ok_or_else(invalid_admission)?;
    if !status.is_success() {
        if matches!(status.as_u16(), 401 | 403 | 409) {
            if let (Some(code), Some(text)) = (
                value["error"]["code"].as_str(),
                value["error"]["message"].as_str(),
            ) {
                return Err(auth_error(status, code, text));
            }
        }
        return Err(invalid_admission());
    }
    let identity: Admission = serde_json::from_value(value).map_err(|_| invalid_admission())?;
    if identity.user.email.is_empty()
        || !matches!(
            identity.user.role.as_str(),
            "member" | "owner" | "admin" | "cs"
        )
        || (identity.admission_kind == AdmissionKind::RevokeAllRecovery
            && !(method == Method::POST && path == "/auth/sessions/revoke-all"))
    {
        return Err(invalid_admission());
    }
    Ok(identity)
}

async fn handle(config: Config, request: Request, route: Route) -> Response {
    let config = &config.0;
    let method = request.method().clone();
    let mutation = method != Method::GET && method != Method::HEAD;
    if mutation
        && !single(request.headers(), "origin")
            .is_some_and(|origin| config.origins.iter().any(|allowed| allowed == origin))
    {
        return message(StatusCode::FORBIDDEN, "Forbidden origin");
    }
    let session_mutation = mutation && route.path.starts_with("/auth/");
    if session_mutation {
        if !single(request.headers(), "content-type").is_some_and(is_json) {
            return message(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Content-Type must be application/json",
            );
        }
        if cookie_names(config.secure)
            .iter()
            .any(|name| cookie(request.headers(), name).is_some_and(|value| !value.is_empty()))
        {
            let Some(expected) = cookie(request.headers(), CSRF) else {
                let mut response = invalid_session();
                clear(&mut response, config.secure);
                return response;
            };
            if !single(request.headers(), "x-csrf-token").is_some_and(|value| {
                !value.is_empty() && bool::from(value.as_bytes().ct_eq(expected.as_bytes()))
            }) {
                return message(StatusCode::FORBIDDEN, "Invalid CSRF token");
            }
        }
    }
    let ip = client_ip(&request, config.trust_local_proxy);
    let (parts, body) = request.into_parts();
    let Some(bearer) = single(&parts.headers, "authorization").filter(|value| {
        value
            .strip_prefix("Bearer ")
            .is_some_and(|token| !token.is_empty() && !token.chars().any(char::is_whitespace))
    }) else {
        return auth_error(
            StatusCode::UNAUTHORIZED,
            "AUTH_TOKEN_INVALID",
            "Unauthorized: No token provided",
        );
    };
    let body = if mutation {
        let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
            return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large");
        };
        if bytes.is_empty() {
            None
        } else {
            if !single(&parts.headers, "content-type").is_some_and(is_json) {
                return message(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "Content-Type must be application/json",
                );
            }
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(value) => Some(value),
                Err(_) => return message(StatusCode::BAD_REQUEST, "Bad Request"),
            }
        }
    } else {
        None
    };
    if session_mutation {
        let email = body
            .as_ref()
            .and_then(|value| value["email"].as_str())
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        match config
            .limiter
            .check(route.path, ip, &email, None, config.upstream.secret())
            .await
        {
            Ok(None) => {}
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
            Err(_) => {
                return message(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Layanan autentikasi sedang tidak tersedia. Coba lagi beberapa saat lagi.",
                )
            }
        }
    }
    let trace = HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).unwrap();
    let identity = match admit(config, bearer, &method, route.path, &trace).await {
        Ok(identity) => identity,
        Err(response) => return response,
    };
    let mut target = format!("/v2{}", route.path);
    if let Some(query) = parts
        .uri
        .query()
        .filter(|_| route.path != "/auth/activity-status")
    {
        target.push('?');
        target.push_str(query);
    }
    let mut outbound = config
        .upstream
        .request(method.clone(), &target, &trace)
        .header(header::AUTHORIZATION, bearer)
        .header("x-webtopup-session-id", identity.session_id.to_string());
    let granted = route.group.map(|group| {
        single(&parts.headers, "x-step-up-token")
            .map(str::trim)
            .filter(|token| {
                valid_grant(
                    token,
                    &config.step_up_key,
                    &identity,
                    group,
                    chrono::Utc::now().timestamp(),
                )
            })
            .map(|token| (group, token))
    });
    let mut response = if let Some(None) = granted {
        reply(
            StatusCode::FORBIDDEN,
            json!({"error":{"code":"AUTH_STEP_UP_REQUIRED","message":"Verifikasi ulang diperlukan untuk aksi sensitif","actionGroup":route.group}}),
        )
    } else {
        if let Some(Some((group, token))) = granted {
            outbound = outbound
                .header("x-webtopup-step-up-group", group)
                .header("x-webtopup-step-up-token", token);
        }
        if let Some(body) = body.as_ref() {
            outbound = outbound.json(body);
        }
        let mut response = match outbound.send().await {
            Ok(upstream) => {
                let status = upstream.status();
                if method == Method::HEAD {
                    let mut response = reply(status, Value::Null);
                    *response.body_mut() = axum::body::Body::empty();
                    response
                } else if matches!(status.as_u16(), 400 | 413 | 415 | 422)
                    && !single(upstream.headers(), "content-type").is_some_and(is_json)
                {
                    message(status, "Invalid request")
                } else {
                    match read_json(upstream).await {
                        Some(value) => reply(status, value),
                        None => invalid_upstream(),
                    }
                }
            }
            Err(_) => message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
        };
        if matches!(
            route.path,
            "/auth/sessions/revoke-current" | "/auth/sessions/revoke-all"
        ) {
            clear(&mut response, config.secure);
        }
        response
    };
    if mutation && identity.user.role != "member" {
        audit(
            config,
            &identity,
            route.path,
            &method,
            response.status(),
            ip,
            &trace,
        )
        .await;
    }
    response.headers_mut().insert("x-trace-id", trace);
    response
}

async fn audit(
    config: &Settings,
    identity: &Admission,
    path: &str,
    method: &Method,
    status: StatusCode,
    ip: IpAddr,
    trace: &HeaderValue,
) {
    let outcome = if status.as_u16() < 400 {
        "success"
    } else if matches!(status.as_u16(), 401 | 403) {
        "unauthorized"
    } else {
        "failed"
    };
    let trace_id = trace.to_str().expect("hex trace ID");
    let resource = match path.split('/').nth(1) {
        Some("auth") => "Auth",
        Some("users") => "User",
        Some("staff") => "staff",
        _ => unreachable!("fixed account route"),
    };
    let action = if method == Method::PUT {
        "update"
    } else {
        "create"
    };
    let path = format!("/api/v2{path}");
    let body = json!({"actor":identity.user.id,"actorEmail":identity.user.email,"actorName":identity.user.email,"actorRole":identity.user.role,
        "action":action,"resource":resource,"method":method.as_str(),"path":path,"statusCode":status.as_u16(),"outcome":outcome,"correlation":trace_id,"ip":ip.to_string(),
        "summary":format!("{method} {path}"),"metadata":{"auditSource":"rust_gateway","actorId":identity.user.id,"traceId":trace_id,"correlationSource":"gateway"}});
    if !config
        .upstream
        .request(Method::POST, "/v2/internal/audit", trace)
        .timeout(std::time::Duration::from_secs(5))
        .json(&body)
        .send()
        .await
        .is_ok_and(|result| result.status().is_success())
    {
        tracing::error!(trace_id, "failed to persist staff account audit event");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::put;

    const ACTOR: &str = "12345678-1234-4234-8234-123456789abc";
    const SID: &str = "12345678-1234-4234-8234-123456789abd";
    const KEY: &[u8] = b"fixture-jwt-secret-only-for-local-tests";

    #[tokio::test]
    async fn account_routes_use_admitted_identity_and_require_bound_staff_grants() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                if headers[header::AUTHORIZATION] != "Bearer fixture" {
                    return auth_error(StatusCode::UNAUTHORIZED, "AUTH_TOKEN_INVALID", "Unauthorized");
                }
                assert!(matches!(body["path"].as_str(), Some("/auth/sessions" | "/staff/me/profile")));
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"admin"},"sessionId":SID,"admissionKind":"ordinary"})).into_response()
            }))
            .route("/v2/auth/sessions", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-session-id"], SID);
                assert!(!headers.contains_key("x-webtopup-user-role"));
                Json(json!({"sessions":[{"sessionId":SID,"isCurrent":true}]}))
            }))
            .route("/v2/staff/me/profile", put(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(headers["x-webtopup-step-up-group"], "security.password");
                assert!(headers.contains_key("x-webtopup-step-up-token"));
                Json(json!({"profile":body}))
            }))
            .route("/v2/internal/audit", post(|Json(body): Json<Value>| async move {
                assert_eq!(body["actor"], ACTOR);
                assert!(body["metadata"].get("body").is_none());
                StatusCode::CREATED
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "account-fixture".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let sessions = format!("{base}/auth/sessions");
        let response = client.get(&sessions).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let response = client
            .get(&sessions)
            .bearer_auth("fixture")
            .header("x-webtopup-session-id", ACTOR)
            .header("x-webtopup-user-role", "owner")
            .send()
            .await
            .unwrap();
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.json::<Value>().await.unwrap()["sessions"][0]["sessionId"],
            SID
        );
        let profile = format!("{base}/staff/me/profile");
        let update = || {
            client
                .put(&profile)
                .bearer_auth("fixture")
                .header(header::ORIGIN, "https://example.test")
                .json(&json!({"name":"Updated"}))
        };
        let response = update()
            .header("x-webtopup-step-up-group", "security.password")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.json::<Value>().await.unwrap()["error"]["actionGroup"],
            "security.password"
        );
        let now = chrono::Utc::now().timestamp();
        for (sid, exp, status) in [
            (ACTOR, now + 60, StatusCode::FORBIDDEN),
            (SID, now, StatusCode::FORBIDDEN),
            (SID, now + 60, StatusCode::OK),
        ] {
            let token = jsonwebtoken::encode(&jsonwebtoken::Header::default(), &json!({"sub":ACTOR,"sid":sid,"actionGroup":"security.password","purpose":"step-up","iat":now-1,"exp":exp,"jti":ACTOR}), &jsonwebtoken::EncodingKey::from_secret(KEY)).unwrap();
            let response = update()
                .header("x-step-up-token", token)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            if status == StatusCode::OK {
                assert_eq!(
                    response.json::<Value>().await.unwrap()["profile"]["name"],
                    "Updated"
                );
            }
        }
        edge_task.abort();
        source_task.abort();
    }
}
