use super::*;
use axum::body::to_bytes;

/// Credentials emitted by session creation or rotation; serialization preserves the gateway wire contract.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEnvelope {
    pub access_token: String,
    pub refresh_token: String,
    pub recovery_token: String,
    pub refresh_cookie_max_age_seconds: i64,
    pub recovery_cookie_max_age_seconds: i64,
    pub refresh_cookie_persistent: bool,
    pub user: Value,
    pub session: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSummary {
    pub session_id: Uuid,
    pub device_label: String,
    pub user_agent_summary: String,
    pub last_used_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub ip_context: String,
}

#[derive(Clone, Debug)]
pub enum LoginOutcome {
    Authenticated(SessionEnvelope),
    TwoFactorRequired {
        challenge_token: String,
    },
    DeviceSelectionRequired {
        challenge_token: String,
        sessions: Vec<DeviceSummary>,
    },
}

impl Serialize for LoginOutcome {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Authenticated(session) => session.serialize(serializer),
            Self::TwoFactorRequired { challenge_token } => {
                json!({"requiresTwoFactor":true,"challengeToken":challenge_token})
                    .serialize(serializer)
            }
            Self::DeviceSelectionRequired {
                challenge_token,
                sessions,
            } => json!({
                "requiresDeviceSelection":true,
                "challengeToken":challenge_token,
                "sessions":sessions
            })
            .serialize(serializer),
        }
    }
}

/// Preview capabilities are restricted to the isolated identity fixture database.
pub struct PreviewPolicy {
    database: String,
}

impl PreviewPolicy {
    pub async fn verify(state: &AppState) -> Result<Self, AuthError> {
        let target = Self::verify_target(state).await?;
        let enabled = setting(&state.pg_pool, "botProtectionEnabled")
            .await?
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let kill_switch = crate::services::bot_protection::kill_switch_enabled(
            std::env::var("TURNSTILE_DISABLED").ok().as_deref(),
        );
        if crate::services::bot_protection::effective_bot_protection(enabled, kill_switch) {
            return Err(AuthError::new(
                StatusCode::FORBIDDEN,
                "PREVIEW_POLICY_REQUIRED",
                "Isolated identity preview policy required",
            ));
        }
        Ok(target)
    }

    /// Logout remains available if the login bot policy changes.
    pub async fn verify_target(state: &AppState) -> Result<Self, AuthError> {
        let database: String = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&state.pg_pool)
            .await?;
        let suffix = database.strip_prefix("webtopup_ci_identity_").unwrap_or("");
        if suffix.is_empty()
            || !suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(invalid());
        }
        Ok(Self { database })
    }

    async fn check(&self, state: &AppState) -> Result<(), AuthError> {
        let actual = Self::verify(state).await?;
        if actual.database != self.database {
            return Err(invalid());
        }
        Ok(())
    }

    async fn check_target(&self, state: &AppState) -> Result<(), AuthError> {
        if Self::verify_target(state).await?.database != self.database {
            return Err(invalid());
        }
        Ok(())
    }
}

fn proxy_headers(state: &AppState) -> Result<HeaderMap, AuthError> {
    let value = axum::http::HeaderValue::from_str(&state.proxy_secret).map_err(|_| {
        AuthError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "AUTH_UNAVAILABLE",
            "Authentication service unavailable",
        )
    })?;
    let mut headers = HeaderMap::new();
    headers.insert("x-api-v2-proxy-secret", value);
    Ok(headers)
}

fn unavailable() -> AuthError {
    AuthError::new(
        StatusCode::SERVICE_UNAVAILABLE,
        "AUTH_UNAVAILABLE",
        "Authentication service unavailable",
    )
}

fn mapped_response_error(status: StatusCode, value: &Value) -> AuthError {
    let code = value
        .pointer("/error/code")
        .and_then(Value::as_str)
        .unwrap_or("");
    let (code, message) = match code {
        "AUTH_INVALID_CREDENTIALS" => (
            "AUTH_INVALID_CREDENTIALS",
            "Login gagal. Periksa email dan password Anda.",
        ),
        "AUTH_REFRESH_RACE" => ("AUTH_REFRESH_RACE", "Refresh already rotated"),
        "AUTH_REFRESH_REUSED" => ("AUTH_REFRESH_REUSED", "Refresh token reused"),
        "AUTH_REFRESH_RECOVERY_EXPIRED" => {
            ("AUTH_REFRESH_RECOVERY_EXPIRED", "Refresh recovery expired")
        }
        "AUTH_ACCOUNT_DISABLED" => ("AUTH_ACCOUNT_DISABLED", "Account disabled"),
        "AUTH_SESSION_EXPIRED" => ("AUTH_SESSION_EXPIRED", "Session expired"),
        "AUTH_SESSION_REVOKED" => ("AUTH_SESSION_REVOKED", "Session revoked"),
        "AUTH_SESSION_POLICY_CHANGED" => ("AUTH_SESSION_POLICY_CHANGED", "Session policy changed"),
        "AUTH_IDLE_LOCKED" => ("AUTH_IDLE_LOCKED", "Session idle locked"),
        "REAUTH_OTP_INVALID" => ("REAUTH_OTP_INVALID", "Kode OTP tidak valid"),
        "AUTH_CHALLENGE_CONFLICT" => (
            "AUTH_CHALLENGE_CONFLICT",
            "Device selection already completed",
        ),
        "AUTH_BUSY" => ("AUTH_BUSY", "Authentication is busy; try again"),
        "AUTH_FORBIDDEN" => ("AUTH_FORBIDDEN", "Forbidden"),
        "AUTH_UNAVAILABLE" => ("AUTH_UNAVAILABLE", "Authentication service unavailable"),
        _ => (
            "AUTH_TOKEN_INVALID",
            "Verifikasi gagal atau sesi telah berakhir.",
        ),
    };
    AuthError::new(status, code, message)
}

async fn response_json(response: Response) -> Result<Value, AuthError> {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024)
        .await
        .map_err(|_| unavailable())?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| unavailable())?;
    if status.is_success() {
        Ok(value)
    } else {
        Err(mapped_response_error(status, &value))
    }
}

fn parse_login_outcome(value: Value) -> Result<LoginOutcome, AuthError> {
    if value.get("requiresTwoFactor").and_then(Value::as_bool) == Some(true) {
        let challenge_token = value
            .get("challengeToken")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .ok_or_else(unavailable)?;
        return Ok(LoginOutcome::TwoFactorRequired {
            challenge_token: challenge_token.to_owned(),
        });
    }
    if value
        .get("requiresDeviceSelection")
        .and_then(Value::as_bool)
        == Some(true)
    {
        let challenge_token = value
            .get("challengeToken")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .ok_or_else(unavailable)?;
        let sessions =
            serde_json::from_value(value.get("sessions").cloned().ok_or_else(unavailable)?)
                .map_err(|_| unavailable())?;
        return Ok(LoginOutcome::DeviceSelectionRequired {
            challenge_token: challenge_token.to_owned(),
            sessions,
        });
    }
    serde_json::from_value(value)
        .map(LoginOutcome::Authenticated)
        .map_err(|_| unavailable())
}

pub async fn browser_login(
    state: &Arc<AppState>,
    policy: &PreviewPolicy,
    email: String,
    password: String,
    device: String,
) -> Result<LoginOutcome, AuthError> {
    policy.check(state).await?;
    let response = member_login(
        State(Arc::clone(state)),
        proxy_headers(state)?,
        Json(
            serde_json::from_value(json!({
                "email": email,
                "password": password,
                "rememberMe": false,
                "deviceName": device,
            }))
            .map_err(|_| unavailable())?,
        ),
    )
    .await;
    parse_login_outcome(response_json(response).await?)
}

pub async fn browser_verify_otp(
    state: &Arc<AppState>,
    policy: &PreviewPolicy,
    challenge: &str,
    code: &str,
) -> Result<LoginOutcome, AuthError> {
    policy.check(state).await?;
    let Json(value) = factors::verify_two_factor_login(
        State(Arc::clone(state)),
        proxy_headers(state)?,
        Json(
            serde_json::from_value(json!({
                "challengeToken": challenge,
                "code": code,
            }))
            .map_err(|_| unavailable())?,
        ),
    )
    .await?;
    parse_login_outcome(value)
}

pub async fn browser_select_device(
    state: &Arc<AppState>,
    policy: &PreviewPolicy,
    challenge: &str,
    target: &str,
) -> Result<LoginOutcome, AuthError> {
    policy.check(state).await?;
    let Json(value) = issuance::device_selection(
        State(Arc::clone(state)),
        proxy_headers(state)?,
        Json(
            serde_json::from_value(json!({
                "challengeToken": challenge,
                "revokeSessionId": target,
            }))
            .map_err(|_| unavailable())?,
        ),
    )
    .await?;
    parse_login_outcome(value)
}

pub async fn browser_refresh(
    state: &Arc<AppState>,
    policy: &PreviewPolicy,
    refresh: &str,
    recovery: &str,
) -> Result<SessionEnvelope, AuthError> {
    policy.check(state).await?;
    let Json(value) = sessions::refresh(
        State(Arc::clone(state)),
        proxy_headers(state)?,
        Json(credential_payload(refresh, recovery)),
    )
    .await?;
    serde_json::from_value(value).map_err(|_| unavailable())
}

pub async fn browser_logout(
    state: &Arc<AppState>,
    policy: &PreviewPolicy,
    refresh: &str,
) -> Result<(), AuthError> {
    policy.check_target(state).await?;
    let Json(value) = sessions::logout(
        State(Arc::clone(state)),
        proxy_headers(state)?,
        Json(credential_payload(refresh, "")),
    )
    .await?;
    if value.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(())
    } else {
        Err(unavailable())
    }
}

fn credential_payload(refresh: &str, recovery: &str) -> sessions::CredentialPayload {
    serde_json::from_value(json!({
        "refreshToken": refresh,
        "recoveryToken": recovery,
    }))
    .expect("static preview credential payload is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Value {
        json!({
            "accessToken":"access",
            "refreshToken":"refresh",
            "recoveryToken":"recovery",
            "refreshCookieMaxAgeSeconds":86400,
            "recoveryCookieMaxAgeSeconds":86400,
            "refreshCookiePersistent":false,
            "user":{"role":"member"},
            "session":{"roleClass":"member"}
        })
    }

    #[test]
    fn parses_all_member_login_outcomes() {
        assert!(matches!(
            parse_login_outcome(session()).unwrap(),
            LoginOutcome::Authenticated(SessionEnvelope { access_token, .. }) if access_token == "access"
        ));
        assert!(matches!(
            parse_login_outcome(json!({"requiresTwoFactor":true,"challengeToken":"otp"})).unwrap(),
            LoginOutcome::TwoFactorRequired { challenge_token } if challenge_token == "otp"
        ));
        let outcome = parse_login_outcome(json!({
            "requiresDeviceSelection":true,
            "challengeToken":"device",
            "sessions":[{
                "sessionId":"46ac19b0-2bee-4f90-9158-2047621fbab4",
                "deviceLabel":"Synthetic device",
                "userAgentSummary":"browser",
                "lastUsedAt":"2026-12-11T00:00:00Z",
                "createdAt":"2026-12-10T00:00:00Z",
                "ipContext":"unknown"
            }]
        }))
        .unwrap();
        assert!(matches!(
            outcome,
            LoginOutcome::DeviceSelectionRequired { challenge_token, sessions }
                if challenge_token == "device" && sessions.len() == 1
        ));
    }

    #[test]
    fn rejects_malformed_login_outcomes_without_leaking_body() {
        for value in [
            json!({"requiresTwoFactor":true}),
            json!({"requiresDeviceSelection":true,"challengeToken":"device","sessions":[{}]}),
            json!({"internal":"sensitive response"}),
        ] {
            let error = parse_login_outcome(value).unwrap_err();
            assert_eq!(error.code, "AUTH_UNAVAILABLE");
            assert!(!error.message.contains("sensitive"));
        }
    }

    #[test]
    fn maps_handler_errors_without_echoing_upstream_message() {
        let error = mapped_response_error(
            StatusCode::BAD_REQUEST,
            &json!({"error":{"code":"AUTH_INVALID_CREDENTIALS","message":"private detail"}}),
        );
        assert_eq!(error.code, "AUTH_INVALID_CREDENTIALS");
        assert!(!error.message.contains("private detail"));
        let unknown = mapped_response_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({"error":{"code":"INTERNAL","message":"database secret"}}),
        );
        assert_eq!(unknown.code, "AUTH_TOKEN_INVALID");
        assert!(!unknown.message.contains("database secret"));
    }
}
