use std::sync::Arc;

use super::{internal_error, status_message, types::*, unavailable, validation::*};
use crate::{security::ErrorResponse, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::Value;
use sqlx::Row;

pub async fn admin_list(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<VoucherQuery>,
) -> Response {
    if let Err(r) =
        crate::security::require_sql_permission(&headers, &state, "manageVouchers").await
    {
        return r;
    }
    let f = match sql_filter(&query) {
        Ok(v) => v,
        Err(m) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(ErrorResponse { message: m.into() }),
            )
                .into_response()
        }
    };
    let count_sql = format!(
        "SELECT count(*)::bigint FROM vouchers v LEFT JOIN users c ON c.id=v.created_by WHERE {}",
        f.sql
    );
    let mut count_query = sqlx::query_scalar::<_, i64>(&count_sql);
    for bind in &f.binds {
        count_query = count_query.bind(bind)
    }
    let total = match count_query.fetch_one(&state.pg_pool).await {
        Ok(v) => v,
        Err(_) => return internal_error(),
    };
    let sum_sql=format!("SELECT count(*)::bigint total,coalesce(sum(v.amount),0)::bigint total_amount,count(*) FILTER(WHERE NOT v.is_archived AND NOT v.is_redeemed)::bigint available,count(*) FILTER(WHERE v.is_redeemed)::bigint redeemed,count(*) FILTER(WHERE v.is_archived)::bigint archived FROM vouchers v LEFT JOIN users c ON c.id=v.created_by WHERE {}",f.sql);
    let summary = match sqlbind(sqlx::query(&sum_sql), &f.binds)
        .fetch_one(&state.pg_pool)
        .await
    {
        Ok(v) => v,
        Err(_) => return internal_error(),
    };
    let sql=format!("SELECT v.*,to_jsonb(c) creator_json,to_jsonb(r) redeemer_json,to_jsonb(a) archiver_json FROM vouchers v LEFT JOIN users c ON c.id=v.created_by LEFT JOIN users r ON r.id=v.redeemed_by LEFT JOIN users a ON a.id=v.archived_by WHERE {} ORDER BY v.created_at DESC LIMIT ${} OFFSET ${}",f.sql,f.binds.len()+1,f.binds.len()+2);
    let q = sqlbind(sqlx::query(&sql), &f.binds);
    let page = query.page.unwrap_or(1).clamp(1, 100000);
    let limit = query.limit.unwrap_or(20).clamp(1, 100);
    let rows = match q
        .bind(limit)
        .bind((page - 1) * limit)
        .fetch_all(&state.pg_pool)
        .await
    {
        Ok(v) => v,
        Err(_) => return internal_error(),
    };
    Json(VoucherResponse {
        items: rows.iter().map(voucher_from_row).collect(),
        meta: VoucherMeta {
            page,
            limit,
            total,
            total_pages: std::cmp::max(1, (total + limit - 1) / limit),
        },
        summary: VoucherSummary {
            total: summary.get("total"),
            total_amount: summary.get("total_amount"),
            available: summary.get("available"),
            redeemed: summary.get("redeemed"),
            archived: summary.get("archived"),
        },
    })
    .into_response()
}
const VOUCHER_EXPORT_LIMIT: i64 = 5000;
pub async fn admin_export(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Query(query): Query<VoucherQuery>,
) -> Response {
    if let Err(r) =
        crate::security::require_sql_permission(&headers, &state, "manageVouchers").await
    {
        return r;
    }
    let f = match sql_filter(&query) {
        Ok(v) => v,
        Err(m) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                Json(ErrorResponse { message: m.into() }),
            )
                .into_response()
        }
    };
    let sql=format!("SELECT v.*,to_jsonb(c) creator_json,to_jsonb(r) redeemer_json,to_jsonb(a) archiver_json FROM vouchers v LEFT JOIN users c ON c.id=v.created_by LEFT JOIN users r ON r.id=v.redeemed_by LEFT JOIN users a ON a.id=v.archived_by WHERE {} ORDER BY v.created_at DESC LIMIT {}",f.sql,VOUCHER_EXPORT_LIMIT);
    let rows = match sqlbind(sqlx::query(&sql), &f.binds)
        .fetch_all(&state.pg_pool)
        .await
    {
        Ok(v) => v,
        Err(_) => return internal_error(),
    };
    let mut out = vec![vec![
        "Kode".to_string(),
        "Nominal".into(),
        "Status".into(),
        "Dibuat Oleh".into(),
        "Dibuat Pada".into(),
        "Ditukar Oleh".into(),
        "Ditukar Pada".into(),
        "Diarsip Oleh".into(),
        "Alasan Arsip".into(),
    ]];
    for row in &rows {
        let i = voucher_from_row(row);
        out.push(vec![
            i.code,
            i.amount.to_string(),
            if i.is_archived {
                "Arsip"
            } else if i.is_redeemed {
                "Redeemed"
            } else {
                "Aktif"
            }
            .into(),
            i.created_by.map(|u| u.email).unwrap_or_default(),
            i.created_at,
            i.redeemed_by.map(|u| u.email).unwrap_or_default(),
            i.redeemed_at.unwrap_or_default(),
            i.archived_by.map(|u| u.email).unwrap_or_default(),
            i.archive_reason.unwrap_or_default(),
        ]);
    }
    let csv = out
        .iter()
        .map(|r| {
            r.iter()
                .map(|v| format!("\"{}\"", v.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&format!(
        "attachment; filename=\"vouchers-{}.csv\"",
        chrono::Utc::now().format("%Y-%m-%d")
    )) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert("x-export-limit", HeaderValue::from_static("5000"));
    (axum::http::StatusCode::OK, h, format!("\u{FEFF}{csv}")).into_response()
}

fn sql_filter(q: &VoucherQuery) -> Result<Filter, &'static str> {
    let mut c = vec![];
    let mut b = vec![];
    match q.kind.as_deref().unwrap_or("balance").trim() {
        "balance" => c.push("v.kind='balance'".into()),
        "discount" => c.push("v.kind='discount'".into()),
        "all" => (),
        _ => return Err("Jenis voucher tidak valid"),
    };
    match q.status.as_deref().unwrap_or("").trim() {
        "" | "all" => (),
        "active" => c.push("NOT v.is_archived AND NOT v.is_redeemed".into()),
        "redeemed" => c.push("v.is_redeemed".into()),
        "archived" => c.push("v.is_archived".into()),
        _ => return Err("Status voucher tidak valid"),
    };
    let mut add = |expr: &str, val: String| {
        b.push(val);
        c.push(format!("{expr}${}", b.len()))
    };
    if let Some(v) = boundary(q.start_date.as_deref(), false)? {
        add("v.created_at >= ", v.to_rfc3339())
    }
    if let Some(v) = boundary(q.end_date.as_deref(), true)? {
        add("v.created_at <= ", v.to_rfc3339())
    }
    if let Some(v) = q.min_amount.filter(|v| *v >= 0) {
        add("v.amount >= ", v.to_string())
    }
    if let Some(v) = q.max_amount.filter(|v| *v >= 0) {
        add("v.amount <= ", v.to_string())
    }
    if q.min_amount.zip(q.max_amount).is_some_and(|(a, b)| a > b) {
        return Err("Rentang nominal voucher tidak valid");
    }
    if let Some(s) = q.search.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        b.push(format!("%{}%", s.to_lowercase()));
        let n = b.len();
        c.push(format!("(lower(v.code) LIKE ${n} OR lower(coalesce(c.email,'')) LIKE ${n} OR lower(coalesce(c.name,'')) LIKE ${n})"))
    }
    Ok(Filter {
        sql: if c.is_empty() {
            "TRUE".into()
        } else {
            c.join(" AND ")
        },
        binds: b,
    })
}
struct Filter {
    sql: String,
    binds: Vec<String>,
}
fn sqlbind<'a>(
    mut q: sqlx::query::Query<'a, sqlx::Postgres, sqlx::postgres::PgArguments>,
    b: &'a [String],
) -> sqlx::query::Query<'a, sqlx::Postgres, sqlx::postgres::PgArguments> {
    for v in b {
        q = q.bind(v)
    }
    q
}
fn boundary(
    v: Option<&str>,
    end: bool,
) -> Result<Option<chrono::DateTime<chrono::Utc>>, &'static str> {
    let Some(v) = v.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    chrono::DateTime::parse_from_rfc3339(&format!(
        "{}T{}Z",
        v,
        if end { "23:59:59.999" } else { "00:00:00.000" }
    ))
    .map(|v| Some(v.with_timezone(&chrono::Utc)))
    .map_err(|_| "Format tanggal voucher tidak valid")
}
fn value_i64(v: Option<Value>) -> Option<i64> {
    match v? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|v| v.round() as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}
fn pg_datetime(v: Option<Value>) -> Result<Option<chrono::DateTime<chrono::Utc>>, Response> {
    let Some(Value::String(v)) = v else {
        return Ok(None);
    };
    if v.trim().is_empty() {
        return Ok(None);
    }
    chrono::DateTime::parse_from_rfc3339(v.trim())
        .map(|d| Some(d.with_timezone(&chrono::Utc)))
        .map_err(|_| {
            status_message(
                axum::http::StatusCode::BAD_REQUEST,
                "Format tanggal voucher tidak valid",
            )
        })
}
fn random_code(prefix: &str) -> String {
    let mut b = [0u8; 5];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut b);
    format!(
        "{}{}",
        prefix,
        b.iter().map(|x| format!("{x:02X}")).collect::<String>()
    )
}
fn voucher_from_row(r: &sqlx::postgres::PgRow) -> VoucherItem {
    let user = |key: &str| -> Option<UserBrief> {
        let v = r.try_get::<Option<Value>, _>(key).ok().flatten()?;
        if v.is_null() {
            None
        } else {
            Some(UserBrief {
                id: v.get("id")?.as_str()?.to_string(),
                email: v
                    .get("email")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                name: v
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
                role: v
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into(),
            })
        }
    };
    let date = |k: &str| {
        r.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(k)
            .ok()
            .flatten()
            .map(|v| v.to_rfc3339())
    };
    VoucherItem {
        id: r.get::<uuid::Uuid, _>("id").to_string(),
        code: r.get("code"),
        amount: r.get("amount"),
        kind: r.get("kind"),
        discount_type: r.get("discount_type"),
        discount_value: r.get("discount_value"),
        max_uses: Some(r.get("max_uses")),
        used_count: Some(r.get("used_count")),
        min_purchase: Some(r.get("min_purchase")),
        max_discount: Some(r.get("max_discount")),
        one_per_user: Some(r.get("one_per_user")),
        product_ids: Some(
            r.get::<Vec<uuid::Uuid>, _>("product_ids")
                .iter()
                .map(ToString::to_string)
                .collect(),
        ),
        category_ids: Some(
            r.get::<Vec<uuid::Uuid>, _>("category_ids")
                .iter()
                .map(ToString::to_string)
                .collect(),
        ),
        operator_ids: Some(
            r.get::<Vec<uuid::Uuid>, _>("operator_ids")
                .iter()
                .map(ToString::to_string)
                .collect(),
        ),
        starts_at: date("starts_at"),
        expires_at: date("expires_at"),
        is_redeemed: r.get("is_redeemed"),
        is_archived: r.get("is_archived"),
        redeemed_at: date("redeemed_at"),
        redeemed_balance_before: r.get("redeemed_balance_before"),
        redeemed_balance_after: r.get("redeemed_balance_after"),
        archive_reason: r.get("archive_reason"),
        archived_at: date("archived_at"),
        created_at: date("created_at").unwrap_or_default(),
        updated_at: date("updated_at"),
        version: None,
        redeemed_by: user("redeemer_json"),
        created_by: user("creator_json"),
        archived_by: user("archiver_json"),
    }
}
pub async fn create(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<VoucherCreatePayload>,
) -> Response {
    let actor =
        match crate::security::require_sql_permission(&headers, &state, "manageVouchers").await {
            Ok(v) => v,
            Err(r) => return r,
        };
    let amount = if payload
        .kind
        .as_ref()
        .and_then(|v| v.as_str())
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("discount"))
    {
        0
    } else {
        match normalize_amount(payload.amount.clone()) {
            Ok(v) => v,
            Err(r) => return r,
        }
    };
    let prefix = match normalize_voucher_prefix(payload.prefix.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let requested = match normalize_voucher_code(payload.code.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let raw_quantity = normalize_quantity(payload.quantity.clone());
    let kind = payload
        .kind
        .as_ref()
        .and_then(|v| v.as_str())
        .unwrap_or("balance")
        .trim()
        .to_lowercase();
    if kind != "balance" && kind != "discount" {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            "Jenis voucher tidak valid",
        );
    };
    let quantity = if !requested.is_empty() || kind == "discount" {
        1
    } else {
        raw_quantity
    };
    if !requested.is_empty() && !prefix.is_empty() {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            "Prefix tidak dapat digunakan bersama kode voucher khusus",
        );
    }
    if !requested.is_empty()
        && (payload
            .quantity
            .as_ref()
            .and_then(|v| value_i64(Some(v.clone())))
            .is_some_and(|v| v > 1)
            || payload
                .max_uses
                .as_ref()
                .and_then(|v| value_i64(Some(v.clone())))
                .is_some_and(|v| v != 1))
    {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            "Kode voucher khusus hanya dapat dibuat satu kali",
        );
    }
    if kind == "discount" && raw_quantity > 1 {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            "Voucher diskon hanya dapat dibuat satu kali",
        );
    }
    let discount_type = payload
        .discount_type
        .as_ref()
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_lowercase);
    let discount_value = payload
        .discount_value
        .clone()
        .and_then(|v| value_i64(Some(v)));
    if kind == "discount"
        && (!matches!(discount_type.as_deref(), Some("percentage" | "fixed"))
            || discount_value.is_none_or(|v| v <= 0)
            || (discount_type.as_deref() == Some("percentage")
                && discount_value.is_some_and(|v| v > 100)))
    {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            match discount_type.as_deref() {
                Some("percentage") => "Persentase diskon harus antara 1 dan 100",
                Some("fixed") => "Nominal diskon harus lebih besar dari 0",
                _ => "Data diskon voucher tidak valid",
            },
        );
    }
    let max_uses = payload
        .max_uses
        .clone()
        .and_then(|v| value_i64(Some(v)))
        .unwrap_or(1)
        .clamp(1, 10_000);
    let min_purchase = payload
        .min_purchase
        .clone()
        .and_then(|v| value_i64(Some(v)))
        .unwrap_or(0)
        .max(0);
    let max_discount = payload
        .max_discount
        .clone()
        .and_then(|v| value_i64(Some(v)))
        .unwrap_or(0)
        .max(0);
    let starts = match pg_datetime(payload.starts_at.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let expires = match pg_datetime(payload.expires_at.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    if starts.zip(expires).is_some_and(|(a, b)| a >= b) {
        return status_message(
            axum::http::StatusCode::BAD_REQUEST,
            "Tanggal mulai harus sebelum tanggal selesai",
        );
    }
    let parse_ids = |xs: Option<Vec<String>>| -> Result<Vec<uuid::Uuid>, Response> {
        xs.unwrap_or_default()
            .into_iter()
            .map(|s| {
                uuid::Uuid::parse_str(&s).map_err(|_| {
                    status_message(
                        axum::http::StatusCode::BAD_REQUEST,
                        "ID relasi voucher tidak valid",
                    )
                })
            })
            .collect()
    };
    let products = match parse_ids(payload.product_ids.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let categories = match parse_ids(payload.category_ids.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let operators = match parse_ids(payload.operator_ids.clone()) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let codes = if requested.is_empty() {
        (0..quantity)
            .map(|_| random_code(&prefix))
            .collect::<Vec<_>>()
    } else {
        vec![requested.clone()]
    };
    let mut tx = match state.pg_pool.begin().await {
        Ok(v) => v,
        Err(_) => return unavailable(),
    };
    let mut items = Vec::new();
    for code in codes {
        let result=sqlx::query("INSERT INTO vouchers(code,kind,amount,discount_type,discount_value,max_uses,min_purchase,max_discount,one_per_user,starts_at,expires_at,product_ids,category_ids,operator_ids,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) RETURNING *, (SELECT to_jsonb(u) FROM users u WHERE u.id=created_by) AS creator_json,NULL::jsonb AS redeemer_json,NULL::jsonb AS archiver_json").bind(code).bind(&kind).bind(amount).bind(&discount_type).bind(discount_value).bind(if !requested.is_empty(){1}else{max_uses}).bind(min_purchase).bind(max_discount).bind(payload.one_per_user.unwrap_or(true)).bind(starts).bind(expires).bind(&products).bind(&categories).bind(&operators).bind(actor.id).fetch_one(&mut *tx).await;
        match result {
            Ok(row) => items.push(voucher_from_row(&row)),
            Err(e)
                if e.as_database_error()
                    .is_some_and(|d| d.is_unique_violation()) =>
            {
                return status_message(
                    axum::http::StatusCode::CONFLICT,
                    "Kode voucher sudah digunakan",
                )
            }
            Err(_) => return internal_error(),
        }
    }
    if tx.commit().await.is_err() {
        return internal_error();
    }
    Json(VoucherCreateResponse {
        message: "Voucher berhasil dibuat".into(),
        created_count: items.len() as i64,
        items,
    })
    .into_response()
}
pub async fn archive(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    payload: Option<Json<VoucherArchivePayload>>,
) -> Response {
    let actor =
        match crate::security::require_sql_permission(&headers, &state, "manageVouchers").await {
            Ok(v) => v,
            Err(r) => return r,
        };
    let Some(id) = uuid::Uuid::parse_str(id.trim()).ok() else {
        return status_message(axum::http::StatusCode::NOT_FOUND, "Voucher tidak ditemukan");
    };
    let reason = match normalize_archive_reason(payload.and_then(|Json(v)| v.reason)) {
        Ok(v) => v,
        Err(r) => return r,
    };
    let mut tx = match state.pg_pool.begin().await {
        Ok(v) => v,
        Err(_) => return unavailable(),
    };
    let row =
        match sqlx::query("SELECT is_archived,is_redeemed FROM vouchers WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => {
                return status_message(axum::http::StatusCode::NOT_FOUND, "Voucher tidak ditemukan")
            }
            Err(_) => return internal_error(),
        };
    if row.get::<bool, _>("is_archived") {
        return Json(VoucherActionResponse {
            message: "Voucher sudah diarsipkan",
            archived: Some(true),
        })
        .into_response();
    }
    let redeemed = row.get::<bool, _>("is_redeemed");
    let reason = if reason.is_empty() {
        if redeemed {
            "Voucher redeemed diarsipkan untuk audit".to_string()
        } else {
            "Voucher diarsipkan manual oleh admin".to_string()
        }
    } else {
        reason
    };
    if sqlx::query("UPDATE vouchers SET is_archived=true,archived_by=$2,archive_reason=$3,archived_at=now(),updated_at=now() WHERE id=$1").bind(id).bind(actor.id).bind(reason).execute(&mut *tx).await.is_err(){return internal_error()}
    if tx.commit().await.is_err() {
        return internal_error();
    }
    Json(VoucherActionResponse {
        message: if redeemed {
            "Voucher redeemed diarsipkan agar histori audit tetap tersimpan"
        } else {
            "Voucher berhasil diarsipkan"
        },
        archived: Some(true),
    })
    .into_response()
}
pub async fn restore(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) =
        crate::security::require_sql_permission(&headers, &state, "manageVouchers").await
    {
        return r;
    }
    let Some(id) = uuid::Uuid::parse_str(id.trim()).ok() else {
        return status_message(axum::http::StatusCode::NOT_FOUND, "Voucher tidak ditemukan");
    };
    let mut tx = match state.pg_pool.begin().await {
        Ok(v) => v,
        Err(_) => return unavailable(),
    };
    let row =
        match sqlx::query("SELECT is_archived,is_redeemed FROM vouchers WHERE id=$1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => {
                return status_message(axum::http::StatusCode::NOT_FOUND, "Voucher tidak ditemukan")
            }
            Err(_) => return internal_error(),
        };
    if !row.get::<bool, _>("is_archived") {
        return Json(VoucherActionResponse {
            message: "Voucher sudah aktif",
            archived: Some(false),
        })
        .into_response();
    }
    if row.get::<bool, _>("is_redeemed") {
        return status_message(
            axum::http::StatusCode::CONFLICT,
            "Voucher yang sudah ditukar tidak dapat dipulihkan",
        );
    }
    if sqlx::query("UPDATE vouchers SET is_archived=false,archived_by=NULL,archive_reason=NULL,archived_at=NULL,updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await.is_err(){return internal_error()}
    if tx.commit().await.is_err() {
        return internal_error();
    }
    Json(VoucherActionResponse {
        message: "Voucher berhasil dipulihkan",
        archived: Some(false),
    })
    .into_response()
}
