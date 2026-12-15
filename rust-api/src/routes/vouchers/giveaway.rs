//! PostgreSQL-backed balance giveaway lottery routes.
use std::{collections::HashSet, env, sync::Arc};

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rand::{seq::SliceRandom, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::{
    routes::auth::require_trusted_step_up_group, security::require_sql_permission, state::AppState,
};

#[derive(Deserialize)]
pub struct GiveawayListQuery {
    pub(super) page: Option<i64>,
    pub(super) limit: Option<i64>,
}
#[derive(Deserialize, Serialize)]
pub struct GiveawayPayload {
    #[serde(rename = "participantFilter", default)]
    pub(super) participant_filter: Option<String>,
    pub(super) emails: Option<Vec<String>>,
    #[serde(rename = "winnerCount")]
    pub(super) winner_count: Option<i64>,
    #[serde(rename = "totalPool")]
    pub(super) total_pool: Option<i64>,
    #[serde(rename = "minAmount")]
    pub(super) min_amount: Option<i64>,
    #[serde(rename = "maxAmount")]
    pub(super) max_amount: Option<i64>,
    pub(super) seed: Option<String>,
    pub(super) name: Option<String>,
    pub(super) note: Option<String>,
}
#[derive(Serialize)]
struct Winner {
    user_id: Uuid,
    email: String,
    name: String,
    amount: i64,
}
fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"message":message}))).into_response()
}
fn unavailable() -> Response {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Layanan giveaway tidak tersedia",
    )
}
fn digest(payload: &GiveawayPayload) -> String {
    Sha256::digest(serde_json::to_vec(payload).unwrap_or_default())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn parse_uuid(s: &str) -> Option<Uuid> {
    Uuid::parse_str(s.trim()).ok()
}

fn giveaway_execution_opted_in(value: Result<String, env::VarError>) -> bool {
    value.as_deref() == Ok("true")
}

async fn giveaway_execution_available(pool: &sqlx::PgPool) -> bool {
    if !giveaway_execution_opted_in(env::var("GIVEAWAY_EXECUTION_ENABLED")) {
        return false;
    }
    sqlx::query_scalar::<_, bool>(
        "SELECT NOT pg_is_in_recovery() \
         AND current_setting('transaction_read_only') = 'off' \
         AND has_table_privilege(current_user, 'users', 'SELECT') \
         AND has_column_privilege(current_user, 'users', 'balance', 'UPDATE') \
         AND has_column_privilege(current_user, 'users', 'updated_at', 'UPDATE') \
         AND has_table_privilege(current_user, 'ledger_entries', 'INSERT') \
         AND has_table_privilege(current_user, 'financial_audits', 'INSERT') \
         AND has_table_privilege(current_user, 'promo_giveaways', 'SELECT') \
         AND has_table_privilege(current_user, 'promo_giveaways', 'INSERT') \
         AND has_table_privilege(current_user, 'promo_giveaway_winners', 'SELECT') \
         AND has_table_privilege(current_user, 'promo_giveaway_winners', 'INSERT') \
         AND has_table_privilege(current_user, 'promo_giveaway_claims', 'SELECT') \
         AND has_table_privilege(current_user, 'promo_giveaway_claims', 'INSERT') \
         AND EXISTS (SELECT 1 FROM pg_constraint c \
                     WHERE c.conrelid = 'financial_audits'::regclass \
                       AND c.contype = 'u' \
                       AND pg_get_constraintdef(c.oid) LIKE '%operation_key%')",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(false)
}

fn execution_unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({"error":{"code":"GIVEAWAY_TRANSACTIONS_UNAVAILABLE","message":"Eksekusi giveaway sementara tidak tersedia"}})),
    )
        .into_response()
}
pub async fn giveaway_list(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(q): Query<GiveawayListQuery>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageVouchers").await {
        return r;
    }
    let execution_available = giveaway_execution_available(&state.pg_pool).await;
    let page = q.page.unwrap_or(1).clamp(1, 100000);
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let offset = (page - 1) * limit;
    let rows = match sqlx::query("SELECT g.*,jsonb_build_object('name',c.name,'email',c.email) creator_json FROM promo_giveaways g LEFT JOIN users c ON c.id=g.created_by ORDER BY g.created_at DESC,g.id DESC LIMIT $1 OFFSET $2")
        .bind(limit).bind(offset).fetch_all(&state.pg_pool).await {
        Ok(rows) => rows,
        Err(_) => return unavailable(),
    };
    let total = match sqlx::query_scalar::<_, i64>("SELECT count(*) FROM promo_giveaways")
        .fetch_one(&state.pg_pool)
        .await
    {
        Ok(total) => total,
        Err(_) => return unavailable(),
    };
    let items = rows.iter().map(row_json).collect::<Vec<_>>();
    let pages = (total + limit - 1) / limit;
    Json(json!({
        "items": items,
        "meta": {"page":page,"limit":limit,"total":total,"totalPages":pages},
        "executionAvailable": execution_available,
        "giveaways": items.clone(),
        "pagination": {"page":page,"limit":limit,"total":total,"pages":pages}
    }))
    .into_response()
}
fn row_json(row: &sqlx::postgres::PgRow) -> Value {
    let id = row.get::<Uuid, _>("id");
    let created_at = row
        .get::<chrono::DateTime<chrono::Utc>, _>("created_at")
        .to_rfc3339();
    let creator = row
        .try_get::<Option<Value>, _>("creator_json")
        .ok()
        .flatten();
    let created_by = creator.filter(|value| !value.is_null()).map(|value| {
        json!({
            "name": value.get("name").and_then(Value::as_str).unwrap_or_default(),
            "email": value.get("email").and_then(Value::as_str).unwrap_or_default()
        })
    });
    json!({"_id":id.to_string(),"id":id,"name":row.get::<String,_>("name"),"note":row.get::<String,_>("note"),"participantFilter":row.get::<String,_>("participant_filter"),"winnerCount":row.get::<i64,_>("winner_count"),"totalPool":row.get::<i64,_>("total_pool"),"minAmount":row.get::<i64,_>("min_amount"),"maxAmount":row.get::<i64,_>("max_amount"),"participantCount":row.get::<i64,_>("participant_count"),"status":row.get::<String,_>("status"),"createdAt":created_at,"seed":row.get::<String,_>("seed"),"createdBy":created_by})
}
pub async fn giveaway_detail(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageVouchers").await {
        return r;
    }
    let Some(id) = parse_uuid(&id) else {
        return error(StatusCode::NOT_FOUND, "Giveaway not found");
    };
    let row = match sqlx::query("SELECT g.*,jsonb_build_object('name',c.name,'email',c.email) creator_json FROM promo_giveaways g LEFT JOIN users c ON c.id=g.created_by WHERE g.id=$1")
        .bind(id).fetch_optional(&state.pg_pool).await {
        Ok(Some(row)) => row,
        Ok(None) => return error(StatusCode::NOT_FOUND, "Giveaway not found"),
        Err(_) => return unavailable(),
    };
    let mut result = row_json(&row);
    let winners = match sqlx::query("SELECT w.user_id,u.email,u.name,w.amount,w.position,w.balance_after,w.points_after FROM promo_giveaway_winners w JOIN users u ON u.id=w.user_id WHERE w.giveaway_id=$1 ORDER BY w.position")
        .bind(id).fetch_all(&state.pg_pool).await {
        Ok(winners) => winners,
        Err(_) => return unavailable(),
    };
    result["winners"] = json!(winners.iter().map(|w|json!({"userId":w.get::<Uuid,_>("user_id"),"email":w.get::<String,_>("email"),"name":w.get::<String,_>("name"),"amount":w.get::<i64,_>("amount"),"position":w.get::<i64,_>("position"),"balance":w.get::<i64,_>("balance_after"),"points":w.get::<i64,_>("points_after")})).collect::<Vec<_>>());
    result["allocatedTotal"] = json!(winners
        .iter()
        .map(|w| w.get::<i64, _>("amount"))
        .sum::<i64>());
    result["executionAvailable"] = json!(giveaway_execution_available(&state.pg_pool).await);
    Json(result).into_response()
}
pub async fn giveaway_preview(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<GiveawayPayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageVouchers").await {
        return r;
    }
    let execution_available = giveaway_execution_available(&state.pg_pool).await;
    match draw(&state, &payload).await {
        Ok((winners, count, seed)) => Json(json!({
            "name": payload.name.clone().unwrap_or_else(||"Balance Giveaway".into()),
            "totalPool": payload.total_pool.unwrap_or(0),
            "winnerCount": payload.winner_count.unwrap_or(1),
            "minAmount": payload.min_amount.unwrap_or(0),
            "maxAmount": payload.max_amount.unwrap_or(payload.total_pool.unwrap_or(0)),
            "note": payload.note.clone().unwrap_or_default(),
            "eligibleMembers": count,
            "winners": winners.iter().map(|winner|json!({"userId":winner.user_id,"email":winner.email,"name":winner.name,"amount":winner.amount})).collect::<Vec<_>>(),
            "allocatedTotal": winners.iter().map(|winner|winner.amount).sum::<i64>(),
            "seed": seed,
            "executionAvailable": execution_available
        })).into_response(),
        Err(e) => error(StatusCode::BAD_REQUEST, &e),
    }
}
async fn draw(state: &AppState, p: &GiveawayPayload) -> Result<(Vec<Winner>, i64, String), String> {
    let mode = p.participant_filter.as_deref().unwrap_or("members");
    if mode != "members" && mode != "emails" {
        return Err("participantFilter must be members or emails".into());
    }
    let wc = p.winner_count.unwrap_or(1);
    let pool = p.total_pool.unwrap_or(0);
    let min = p.min_amount.unwrap_or(0);
    let max = p.max_amount.unwrap_or(pool);
    if wc <= 0
        || pool <= 0
        || min < 0
        || max < min
        || max.checked_mul(wc).is_none()
        || min.checked_mul(wc).is_none()
        || min * wc > pool
        || max * wc < pool
    {
        return Err("Invalid giveaway totals or winner count".into());
    }
    let mut candidates = if mode == "members" {
        sqlx::query("SELECT id,email,name FROM users WHERE role='member' AND active ORDER BY id")
            .fetch_all(&state.pg_pool)
            .await
            .map_err(|_| "Unable to load participants")?
    } else {
        let emails = p
            .emails
            .as_ref()
            .filter(|e| !e.is_empty())
            .ok_or("emails are required for email participant filter")?;
        let mut norm = Vec::new();
        let mut seen = HashSet::new();
        for e in emails {
            let e = e.trim().to_lowercase();
            if e.is_empty() || !e.contains('@') || !seen.insert(e.clone()) {
                return Err("Invalid or duplicate participant email".into());
            }
            norm.push(e);
        }
        sqlx::query(
            "SELECT id,email,name FROM users WHERE normalized_email=ANY($1) AND active ORDER BY id",
        )
        .bind(norm)
        .fetch_all(&state.pg_pool)
        .await
        .map_err(|_| "Unable to load participants")?
    };
    if candidates.len() < wc as usize {
        return Err("Not enough participants for requested winners".into());
    }
    let count = candidates.len() as i64;
    let seed = p.seed.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
    let mut rng = ChaCha8Rng::from_seed(Sha256::digest(seed.as_bytes()).into());
    candidates.shuffle(&mut rng);
    candidates.truncate(wc as usize);
    let mut amounts = vec![min; wc as usize];
    let mut remainder = pool - min * wc;
    let mut i = 0;
    while remainder > 0 {
        let capacity = max - amounts[i];
        if capacity == 0 {
            i = (i + 1) % amounts.len();
            continue;
        }
        let take = remainder.min(capacity);
        amounts[i] += take;
        remainder -= take;
        i = (i + 1) % amounts.len();
    }
    if remainder != 0
        || amounts.iter().any(|amount| *amount < min || *amount > max)
        || amounts.iter().sum::<i64>() != pool
    {
        return Err("Unable to allocate giveaway pool within winner bounds".into());
    }
    Ok((
        candidates
            .into_iter()
            .zip(amounts)
            .map(|(r, amount)| Winner {
                user_id: r.get("id"),
                email: r.get("email"),
                name: r.get("name"),
                amount,
            })
            .collect(),
        count,
        seed,
    ))
}
pub async fn giveaway_execute(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<GiveawayPayload>,
) -> Response {
    let actor = match require_sql_permission(&headers, &state, "manageVouchers").await {
        Ok(v) => v,
        Err(r) => return r,
    };
    if let Err(response) = require_giveaway_step_up(&headers) {
        return response;
    }
    let Some(key) = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 200)
    else {
        return error(StatusCode::BAD_REQUEST, "Idempotency-Key is required");
    };
    let hash = digest(&payload);
    let mut tx = match state.pg_pool.begin().await {
        Ok(v) => v,
        Err(_) => return unavailable(),
    };
    if sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!("{}:{}", actor.id, key))
        .execute(&mut *tx)
        .await
        .is_err()
    {
        return unavailable();
    }
    match sqlx::query("SELECT payload_digest,response,response_status FROM promo_giveaway_claims WHERE actor_id=$1 AND idempotency_key=$2").bind(actor.id).bind(key).fetch_optional(&mut *tx).await {Ok(Some(r))=>{if r.get::<String,_>("payload_digest")!=hash{return error(StatusCode::CONFLICT,"Idempotency key reused with different payload")}let body:Value=r.get("response");let status=StatusCode::from_u16(r.get::<i32,_>("response_status") as u16).unwrap_or(StatusCode::OK);return (status,Json(body)).into_response()},Ok(None)=>{},Err(_)=>return unavailable()}
    if !giveaway_execution_available(&state.pg_pool).await {
        return execution_unavailable();
    }
    let (winners, count, seed) = match draw(&state, &payload).await {
        Ok(v) => v,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e),
    };
    let id = Uuid::new_v4();
    let mode = payload.participant_filter.as_deref().unwrap_or("members");
    let emails = payload.emails.clone().unwrap_or_default();
    let name = payload
        .name
        .clone()
        .unwrap_or_else(|| "Balance Giveaway".into());
    let note = payload.note.clone().unwrap_or_default();
    let (pool, min, max, wc) = (
        payload.total_pool.unwrap_or(0),
        payload.min_amount.unwrap_or(0),
        payload
            .max_amount
            .unwrap_or(payload.total_pool.unwrap_or(0)),
        payload.winner_count.unwrap_or(1),
    );
    let created = match sqlx::query("INSERT INTO promo_giveaways AS g(id,created_by,name,note,participant_filter,emails,winner_count,total_pool,min_amount,max_amount,seed,participant_count,status) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,'completed') RETURNING created_at,(SELECT jsonb_build_object('name',u.name,'email',u.email) FROM users u WHERE u.id=g.created_by) created_by")
        .bind(id).bind(actor.id).bind(&name).bind(&note).bind(mode).bind(json!(emails)).bind(wc).bind(pool).bind(min).bind(max).bind(&seed).bind(count).fetch_one(&mut *tx).await {
        Ok(created) => created,
        Err(_) => return unavailable(),
    };
    let created_at = created
        .get::<chrono::DateTime<chrono::Utc>, _>("created_at")
        .to_rfc3339();
    let created_by = created
        .try_get::<Value, _>("created_by")
        .unwrap_or(Value::Null);
    let mut output = Vec::new();
    for (i, w) in winners.iter().enumerate() {
        let r=match sqlx::query("UPDATE users SET balance=balance+$2,updated_at=now() WHERE id=$1 RETURNING balance,points").bind(w.user_id).bind(w.amount).fetch_one(&mut *tx).await{Ok(v)=>v,Err(_)=>return unavailable()};
        let balance: i64 = r.get("balance");
        let points: i64 = r.get("points");
        let source = format!("giveaway:{id}:{}", w.user_id);
        if w.amount>0&&(sqlx::query("INSERT INTO ledger_entries(user_id,source,kind,direction,amount,balance_after) VALUES($1,$2,'credit',1,$3,$4)").bind(w.user_id).bind(source).bind(w.amount).bind(balance).execute(&mut *tx).await.is_err()||sqlx::query("INSERT INTO financial_audits(actor_id,action,subject_id,amount,operation_key) VALUES($1,'giveaway-credit',$2,$3,$4)").bind(actor.id).bind(w.user_id).bind(w.amount).bind(format!("giveaway:{id}:{}",w.user_id)).execute(&mut *tx).await.is_err()){return unavailable()}
        if sqlx::query("INSERT INTO promo_giveaway_winners(giveaway_id,user_id,amount,position,balance_after,points_after) VALUES($1,$2,$3,$4,$5,$6)").bind(id).bind(w.user_id).bind(w.amount).bind(i as i64+1).bind(balance).bind(points).execute(&mut *tx).await.is_err(){return unavailable()}
        output.push(json!({"userId":w.user_id,"email":w.email,"name":w.name,"amount":w.amount,"position":i+1,"balance":balance,"points":points}));
    }
    let campaign = json!({"_id":id.to_string(),"id":id,"name":name,"note":note,"participantFilter":mode,"winnerCount":wc,"totalPool":pool,"minAmount":min,"maxAmount":max,"participantCount":count,"status":"completed","seed":seed,"createdAt":created_at,"createdBy":created_by,"winners":output,"allocatedTotal":output.iter().map(|winner|winner["amount"].as_i64().unwrap_or(0)).sum::<i64>(),"executionAvailable":true});
    let response = json!({"success":true,"message":"Giveaway executed successfully","giveawayId":id,"participantCount":count,"winners":output,"campaign":campaign});
    if sqlx::query("INSERT INTO promo_giveaway_claims(actor_id,idempotency_key,payload_digest,giveaway_id,response,response_status) VALUES($1,$2,$3,$4,$5,200)").bind(actor.id).bind(key).bind(hash).bind(id).bind(&response).execute(&mut *tx).await.is_err()||tx.commit().await.is_err(){return unavailable()}
    Json(response).into_response()
}

fn require_giveaway_step_up(headers: &HeaderMap) -> Result<(), Response> {
    require_trusted_step_up_group(headers, "finance.adjust_balance")
}

#[cfg(test)]
mod tests {
    use super::{giveaway_execution_opted_in, require_giveaway_step_up};
    use axum::http::HeaderMap;
    use std::env;

    #[test]
    fn giveaway_execution_requires_exact_true_opt_in() {
        assert!(giveaway_execution_opted_in(Ok("true".to_owned())));
        assert!(!giveaway_execution_opted_in(Ok("TRUE".to_owned())));
        assert!(!giveaway_execution_opted_in(Ok("1".to_owned())));
        assert!(!giveaway_execution_opted_in(Ok("false".to_owned())));
        assert!(!giveaway_execution_opted_in(Ok(String::new())));
        assert!(!giveaway_execution_opted_in(Err(env::VarError::NotPresent)));
    }

    #[test]
    fn giveaway_execution_requires_the_trusted_finance_step_up_group() {
        let headers = HeaderMap::new();
        let response = require_giveaway_step_up(&headers).unwrap_err();
        assert_eq!(response.status(), axum::http::StatusCode::FORBIDDEN);

        let mut headers = HeaderMap::new();
        headers.insert(
            "x-webtopup-step-up-group",
            "finance.refund".parse().unwrap(),
        );
        assert!(require_giveaway_step_up(&headers).is_err());

        headers.insert(
            "x-webtopup-step-up-group",
            "finance.adjust_balance".parse().unwrap(),
        );
        assert!(require_giveaway_step_up(&headers).is_ok());
    }
}
