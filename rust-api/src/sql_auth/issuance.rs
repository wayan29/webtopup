use super::*;
#[derive(sqlx::FromRow)]
struct DeviceChallenge {
    id: Uuid,
    user_id: Uuid,
    audience: String,
    role: String,
    session_version: i32,
    security_generation: i64,
    two_factor_enabled: bool,
    remember_me: bool,
    device: String,
    expires_at: DateTime<Utc>,
    target_session_id: Option<Uuid>,
    result_ciphertext: Option<Vec<u8>>,
}
#[derive(Serialize, Deserialize)]
struct DeviceClaims {
    sub: String,
    nonce: String,
    purpose: String,
    iat: i64,
    exp: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSelectionPayload {
    challenge_token: String,
    revoke_session_id: String,
}
pub(crate) async fn issue(
    tx: &mut Transaction<'_, Postgres>,
    state: &AppState,
    user: &User,
    audience: &str,
    remember: bool,
    device: &str,
    now: DateTime<Utc>,
) -> Result<Value, AuthError> {
    sqlx::query("UPDATE auth_sessions SET state='expired',owns_slot=false WHERE user_id=$1 AND owns_slot AND absolute_expires_at<=$2").bind(user.id).bind(now).execute(&mut **tx).await?;
    let owned: Vec<i32> = sqlx::query_scalar(
        "SELECT slot FROM auth_sessions WHERE user_id=$1 AND owns_slot ORDER BY slot",
    )
    .bind(user.id)
    .fetch_all(&mut **tx)
    .await?;
    let max = if audience == "staff" { 2 } else { 5 };
    let slot = (0..max).find(|n| !owned.contains(n));
    let Some(slot) = slot else {
        let id = Uuid::new_v4();
        let expires = now + Duration::minutes(5);
        sqlx::query("INSERT INTO auth_device_challenges(id,user_id,audience,role,session_version,security_generation,two_factor_enabled,remember_me,device,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)").bind(id).bind(user.id).bind(audience).bind(&user.role).bind(user.session_version).bind(user.security_generation).bind(user.two_factor_enabled).bind(remember).bind(device).bind(expires).execute(&mut **tx).await?;
        let token = sign(
            state,
            &DeviceClaims {
                sub: user.id.to_string(),
                nonce: id.to_string(),
                purpose: "device-selection".into(),
                iat: now.timestamp(),
                exp: expires.timestamp(),
            },
        )?;
        let rows: Vec<Session> = sqlx::query_as(
            "SELECT * FROM auth_sessions WHERE user_id=$1 AND owns_slot ORDER BY last_seen_at DESC",
        )
        .bind(user.id)
        .fetch_all(&mut **tx)
        .await?;
        let summaries:Vec<Value>=rows.iter().map(|s|json!({"sessionId":s.id,"deviceLabel":s.device_id,"userAgentSummary":s.user_agent,"lastUsedAt":s.last_seen_at,"createdAt":s.created_at,"ipContext":"unknown"})).collect();
        return Ok(
            json!({"requiresDeviceSelection":true,"challengeToken":token,"sessions":summaries}),
        );
    };
    install(tx, state, user, audience, remember, device, slot, now).await
}
async fn install(
    tx: &mut Transaction<'_, Postgres>,
    state: &AppState,
    user: &User,
    audience: &str,
    remember: bool,
    device: &str,
    slot: i32,
    now: DateTime<Utc>,
) -> Result<Value, AuthError> {
    let sid = Uuid::new_v4();
    let refresh = crypto::new_secret();
    let recovery = crypto::new_secret();
    let absolute = now
        + Duration::seconds(if audience == "staff" {
            8 * 3600
        } else if remember {
            30 * 86400
        } else {
            86400
        });
    let idle = if audience == "staff" {
        Some(now + Duration::minutes(30))
    } else {
        None
    };
    let session:Session=sqlx::query_as("INSERT INTO auth_sessions(id,user_id,session_version,security_generation,audience,state,role,slot,owns_slot,device_id,remember_me,absolute_expires_at,idle_expires_at,cleanup_at,last_seen_at,refresh_digest,recovery_digest,rotation_key_id) VALUES($1,$2,$3,$4,$5,'active',$6,$7,true,$8,$9,$10,$11,$10,$12,$13,$14,$15) RETURNING *").bind(sid).bind(user.id).bind(user.session_version).bind(user.security_generation).bind(audience).bind(&user.role).bind(slot).bind(device).bind(remember).bind(absolute).bind(idle).bind(now).bind(crypto::digest(&refresh,&state.session_token_hash_secret,"refresh")).bind(crypto::digest(&recovery,&state.session_token_hash_secret,"recovery")).bind(state.rotation_keys.active().0).fetch_one(&mut **tx).await?;
    session_envelope(state, user, &session, refresh, recovery, now).await
}
pub(crate) async fn session_envelope(
    state: &AppState,
    user: &User,
    session: &Session,
    refresh: [u8; 32],
    recovery: [u8; 32],
    now: DateTime<Utc>,
) -> Result<Value, AuthError> {
    let access_end = (now
        + Duration::seconds(if session.audience == "staff" {
            300
        } else {
            900
        }))
    .min(session.absolute_expires_at);
    let access = sign(
        state,
        &AccessClaims {
            sub: user.id.to_string(),
            sid: session.id.to_string(),
            session_version: user.session_version,
            role: user.role.clone(),
            iat: now.timestamp(),
            exp: access_end.timestamp(),
            jti: Uuid::new_v4().to_string(),
            token_type: "access".into(),
        },
    )?;
    let age = (session.absolute_expires_at - now).num_seconds().max(0);
    Ok(
        json!({"accessToken":access,"refreshToken":crypto::encode_token(session.id,&refresh),"recoveryToken":crypto::encode_token(session.id,&recovery),"refreshCookieMaxAgeSeconds":age,"recoveryCookieMaxAgeSeconds":age,"refreshCookiePersistent":session.remember_me&&session.audience=="member","user":user_json(user),"session":{"sessionId":session.id,"sid":session.id,"roleClass":if session.audience=="staff"{"staff"}else{"member"},"accessExpiresAt":access_end,"absoluteExpiresAt":session.absolute_expires_at,"idleExpiresAt":session.idle_expires_at,"deviceLabel":session.device_id,"lastUsedAt":session.last_seen_at,"createdAt":session.created_at,"ipContext":"unknown"}}),
    )
}
pub async fn device_selection(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<DeviceSelectionPayload>,
) -> ApiResult {
    proxy(&headers, &state).await?;
    let claims = jsonwebtoken::decode::<DeviceClaims>(
        &payload.challenge_token,
        &jsonwebtoken::DecodingKey::from_secret(state.jwt_secret.as_bytes()),
        &jsonwebtoken::Validation::default(),
    )
    .map_err(|_| invalid())?
    .claims;
    if claims.purpose != "device-selection" {
        return Err(invalid());
    }
    let id = Uuid::parse_str(&claims.nonce).map_err(|_| invalid())?;
    let uid = Uuid::parse_str(&claims.sub).map_err(|_| invalid())?;
    let target = Uuid::parse_str(&payload.revoke_session_id).map_err(|_| invalid())?;
    let mut tx = state.pg_pool.begin().await?;
    let user: User = sqlx::query_as("SELECT * FROM users WHERE id=$1 FOR UPDATE")
        .bind(uid)
        .fetch_one(&mut *tx)
        .await?;
    let challenge: DeviceChallenge =
        sqlx::query_as("SELECT * FROM auth_device_challenges WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    let now = Utc::now();
    if challenge.user_id != uid
        || !user.active
        || challenge.expires_at <= now
        || challenge.role != user.role
        || challenge.session_version != user.session_version
        || challenge.security_generation != user.security_generation
        || challenge.two_factor_enabled != user.two_factor_enabled
        || !accepts(&challenge.audience, &user.role)
    {
        return Err(invalid());
    }
    if let Some(cipher) = challenge.result_ciphertext {
        if challenge.target_session_id != Some(target) {
            return Err(AuthError::new(
                StatusCode::CONFLICT,
                "AUTH_CHALLENGE_CONFLICT",
                "Device selection already completed",
            ));
        }
        let plaintext = crypto::open(&state, &format!("device:{id}"), &cipher)?;
        let result = serde_json::from_slice(&plaintext).map_err(|_| invalid())?;
        tx.commit().await?;
        return Ok(Json(result));
    }
    let old: Session = sqlx::query_as(
        "SELECT * FROM auth_sessions WHERE id=$1 AND user_id=$2 AND owns_slot FOR UPDATE",
    )
    .bind(target)
    .bind(uid)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(invalid)?;
    sqlx::query("UPDATE auth_sessions SET state='revoked',owns_slot=false WHERE id=$1")
        .bind(target)
        .execute(&mut *tx)
        .await?;
    let result = install(
        &mut tx,
        &state,
        &user,
        &challenge.audience,
        challenge.remember_me,
        &challenge.device,
        old.slot,
        now,
    )
    .await?;
    let plaintext = serde_json::to_vec(&result).map_err(|_| invalid())?;
    let cipher = crypto::seal(&state, &format!("device:{id}"), &plaintext)?;
    sqlx::query(
        "UPDATE auth_device_challenges SET target_session_id=$2,result_ciphertext=$3 WHERE id=$1",
    )
    .bind(id)
    .bind(target)
    .bind(cipher)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    audit(
        &state.pg_pool,
        Some(uid),
        "device_replaced",
        json!({"sessionId":target}),
    )
    .await?;
    Ok(Json(result))
}
