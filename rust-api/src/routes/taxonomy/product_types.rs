use super::*;
use crate::{security::require_sql_permission, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};
use std::{collections::HashMap, sync::Arc};

pub async fn validation_taxonomy_product_types(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageSettings").await {
        return r;
    }
    list(&state.pg_pool).await
}
pub async fn product_types_admin_all(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "viewProducts").await {
        return r;
    }
    list(&state.pg_pool).await
}
async fn list(pool: &PgPool) -> Response {
    match type_rows(pool).await {
        Ok(rows) => Json(rows.into_iter().map(sanitize_type).collect::<Vec<_>>()).into_response(),
        Err(_) => internal(),
    }
}
pub async fn product_type_admin_detail(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "viewProducts").await {
        return r;
    }
    detail(&state.pg_pool, &id, false).await
}
pub async fn product_type_public_detail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    detail(&state.pg_pool, &id, true).await
}
async fn detail(pool: &PgPool, id: &str, public: bool) -> Response {
    match sqlx::query_scalar::<_,Value>("SELECT document FROM catalog_product_types WHERE (id=$1 OR slug=$2) AND (NOT $3 OR (status AND parents_visible)) ORDER BY id LIMIT 1").bind(uuid(id)).bind(id).bind(public).fetch_optional(pool).await{Ok(Some(v))=>Json(sanitize_type(v)).into_response(),Ok(None)=>not_found("Product type not found"),Err(_)=>internal()}
}
pub async fn product_types_public(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let category = query
        .get("categoryId")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty());
    let operator = query
        .get("operatorId")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty());
    if category.is_some_and(|v| uuid(v).is_none()) || operator.is_some_and(|v| uuid(v).is_none()) {
        return Json(Vec::<Value>::new()).into_response();
    }
    match sqlx::query_scalar::<_,Value>("SELECT document FROM catalog_product_types WHERE status AND parents_visible AND ($1::uuid IS NULL OR category_id=$1) AND ($2::uuid IS NULL OR operator_id=$2) ORDER BY sort_order,name,id").bind(category.and_then(uuid)).bind(operator.and_then(uuid)).fetch_all(&state.pg_pool).await{Ok(rows)=>Json(rows.into_iter().map(sanitize_type).collect::<Vec<_>>()).into_response(),Err(_)=>internal()}
}
pub async fn product_type_admin_create(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(p): Json<UpdateProductTypePayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    write(&state.pg_pool, None, p).await
}
pub async fn product_type_admin_update(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(p): Json<UpdateProductTypePayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    let Some(id) = uuid(&id) else {
        return not_found("Product type not found");
    };
    write(&state.pg_pool, Some(id), p).await
}
async fn write(pool: &PgPool, id: Option<Uuid>, p: UpdateProductTypePayload) -> Response {
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return internal(),
    };
    if lock_catalog(&mut tx).await.is_err() {
        return internal();
    }
    let old = if let Some(id) = id {
        match sqlx::query_scalar::<_,Value>("SELECT document || jsonb_build_object('categoryId',category_id::text,'operatorId',operator_id::text) FROM catalog_product_types WHERE id=$1").bind(id).fetch_optional(&mut *tx).await{Ok(Some(v))=>v,Ok(None)=>return not_found("Product type not found"),Err(_)=>return internal()}
    } else {
        json!({"name":"","icon":"","cover":"","openTime":"00:00","closeTime":"23:59","open24Hours":true,"estimatedDelivery":"","processType":"auto","description":"","popupInfo":{"title":"","content":"","image":"","buttonText":"","buttonLink":"","enabled":false},"status":true})
    };
    let name = p
        .name
        .as_deref()
        .unwrap_or_else(|| old["name"].as_str().unwrap_or(""))
        .trim();
    if name.is_empty() {
        return bad("Nama jenis produk wajib diisi");
    }
    let Some(slug) = slugify(name) else {
        return bad("Nama jenis produk tidak valid untuk dijadikan slug");
    };
    let Some(operator) = p
        .operator_id
        .as_deref()
        .or_else(|| old["operatorId"].as_str())
        .and_then(uuid)
    else {
        return bad("Operator jenis produk tidak valid");
    };
    let (parent, brand) = match sqlx::query_as::<_, (Uuid, String)>(
        "SELECT category_id,name FROM operators WHERE id=$1",
    )
    .bind(operator)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(v)) => v,
        Ok(None) => return bad("Operator tidak ditemukan"),
        Err(_) => return internal(),
    };
    let category = match p.category_id.as_deref() {
        Some(v) if !v.trim().is_empty() || id.is_some() => match uuid(v) {
            Some(v) => v,
            None => return bad("Kategori jenis produk tidak valid"),
        },
        _ => parent,
    };
    if category != parent {
        return bad("Operator tidak berada di kategori yang dipilih");
    }
    let category_name =
        match sqlx::query_scalar::<_, String>("SELECT name FROM categories WHERE id=$1")
            .bind(category)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => return bad("Kategori jenis produk tidak ditemukan"),
            Err(_) => return internal(),
        };
    let icon = p
        .icon
        .as_deref()
        .unwrap_or_else(|| old["icon"].as_str().unwrap_or(""));
    let cover = p
        .cover
        .as_deref()
        .unwrap_or_else(|| old["cover"].as_str().unwrap_or(""));
    let popup = p.popup_info.as_ref().unwrap_or(&old["popupInfo"]);
    let image = popup.get("image").and_then(Value::as_str).unwrap_or("");
    let entity = id.unwrap_or_else(Uuid::new_v4);
    if let Err(r) = assets(
        &mut tx,
        &format!("product_type:{entity}"),
        &[("icon", icon), ("cover", cover), ("popupImage", image)],
        id.map(|_| &old),
    )
    .await
    {
        return r;
    }
    let order = if id.is_some() {
        p.sort_order
            .map(number)
            .unwrap_or_else(|| old["sortOrder"].as_i64().unwrap_or(0))
    } else {
        match sqlx::query_scalar::<_, i64>(
            "SELECT COALESCE(max(sort_order)+1,0) FROM product_types WHERE operator_id=$1",
        )
        .bind(operator)
        .fetch_one(&mut *tx)
        .await
        {
            Ok(v) => v,
            Err(_) => return internal(),
        }
    };
    let description = description_html::sanitize_product_description(
        p.description
            .as_deref()
            .unwrap_or_else(|| old["description"].as_str().unwrap_or("")),
    );
    if let Err(e)=sqlx::query("INSERT INTO product_types(id,category_id,operator_id,name,slug,icon,cover,open_time,close_time,open_24_hours,estimated_delivery,process_type,description,popup_info,sort_order,status) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16) ON CONFLICT(id) DO UPDATE SET category_id=EXCLUDED.category_id,operator_id=EXCLUDED.operator_id,name=EXCLUDED.name,slug=EXCLUDED.slug,icon=EXCLUDED.icon,cover=EXCLUDED.cover,open_time=EXCLUDED.open_time,close_time=EXCLUDED.close_time,open_24_hours=EXCLUDED.open_24_hours,estimated_delivery=EXCLUDED.estimated_delivery,process_type=EXCLUDED.process_type,description=EXCLUDED.description,popup_info=EXCLUDED.popup_info,sort_order=EXCLUDED.sort_order,status=EXCLUDED.status,updated_at=now()")
 .bind(entity).bind(category).bind(operator).bind(name).bind(slug).bind(icon).bind(cover).bind(p.open_time.as_deref().unwrap_or_else(||old["openTime"].as_str().unwrap_or("00:00"))).bind(p.close_time.as_deref().unwrap_or_else(||old["closeTime"].as_str().unwrap_or("23:59"))).bind(p.open_24_hours.unwrap_or_else(||old["open24Hours"].as_bool().unwrap_or(true))).bind(p.estimated_delivery.as_deref().unwrap_or_else(||old["estimatedDelivery"].as_str().unwrap_or(""))).bind(p.process_type.as_deref().unwrap_or_else(||old["processType"].as_str().unwrap_or("auto"))).bind(description).bind(popup).bind(order).bind(p.status.unwrap_or_else(||old["status"].as_bool().unwrap_or(true))).execute(&mut *tx).await{return db_error(e,"Jenis produk dengan nama ini sudah ada untuk operator ini");}
    if id.is_some()
        && (old["operatorId"].as_str().and_then(uuid) != Some(operator)
            || old["categoryId"].as_str().and_then(uuid) != Some(category))
    {
        if sqlx::query("UPDATE products SET operator_id=$2,category_id=$3,brand=$4,category=$5 WHERE product_type_id=$1").bind(entity).bind(operator).bind(category).bind(brand).bind(category_name).execute(&mut *tx).await.is_err(){return internal();}
    }
    let row=match sqlx::query_scalar::<_,Value>("SELECT document || jsonb_build_object('productCount',product_count) FROM catalog_product_types WHERE id=$1").bind(entity).fetch_one(&mut *tx).await{Ok(v)=>sanitize_type(v),Err(_)=>return internal()};
    if tx.commit().await.is_err() {
        return internal();
    }
    (if id.is_some(){StatusCode::OK}else{StatusCode::CREATED},Json(json!({"message":if id.is_some(){"Product type updated successfully"}else{"Product type created successfully"},"productType":row}))).into_response()
}
pub async fn product_type_admin_delete(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    let Some(id) = uuid(&id) else {
        return not_found("Product type not found");
    };
    let mut tx = match state.pg_pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return internal(),
    };
    if lock_catalog(&mut tx).await.is_err() {
        return internal();
    }
    let count = match sqlx::query_scalar::<_, i64>(
        "SELECT product_count FROM catalog_product_types WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(v)) => v,
        Ok(None) => return not_found("Product type not found"),
        Err(_) => return internal(),
    };
    if count > 0 {
        return(StatusCode::BAD_REQUEST,Json(json!({"message":format!("Jenis produk masih dipakai oleh {count} produk. Nonaktifkan jenis produk jika belum ingin ditampilkan."),"dependencies":{"productCount":count,"dependencyCount":count,"canDelete":false}}))).into_response();
    }
    if sqlx::query("DELETE FROM asset_references WHERE resource=$1")
        .bind(format!("product_type:{id}"))
        .execute(&mut *tx)
        .await
        .is_err()
        || sqlx::query("DELETE FROM product_types WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .is_err()
    {
        return internal();
    }
    if tx.commit().await.is_err() {
        return internal();
    }
    message("Product type deleted successfully")
}
pub async fn product_types_update_sort_order(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(p): Json<SortOrderPayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    let Some(parent) = p.operator_id.as_deref().and_then(uuid) else {
        return bad("Operator jenis produk tidak valid");
    };
    let Some(orders) = p.orders.filter(|v| !v.is_empty()) else {
        return bad("Orders array is required");
    };
    let mut ids = Vec::with_capacity(orders.len());
    for item in orders {
        let Some(id) = uuid(item.id.trim()) else {
            return bad("Ada ID jenis produk yang tidak valid");
        };
        if ids.contains(&id) {
            return bad("Urutan jenis produk mengandung ID duplikat");
        }
        ids.push(id);
    }
    let mut tx = match state.pg_pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return internal(),
    };
    if lock_catalog(&mut tx).await.is_err() {
        return internal();
    }
    let existing =
        match sqlx::query_scalar::<_, Uuid>("SELECT id FROM product_types WHERE operator_id=$1")
            .bind(parent)
            .fetch_all(&mut *tx)
            .await
        {
            Ok(v) => v,
            Err(_) => return internal(),
        };
    if existing.len() != ids.len() {
        return bad("Urutan jenis produk harus memuat semua jenis pada operator aktif");
    }
    if ids.iter().any(|v| !existing.contains(v)) {
        return bad("Ada jenis produk yang tidak ditemukan pada operator aktif");
    }
    if sqlx::query("UPDATE product_types t SET sort_order=u.position FROM unnest($1::uuid[]) WITH ORDINALITY u(id,position) WHERE t.id=u.id").bind(ids).execute(&mut *tx).await.is_err(){return internal();}
    if tx.commit().await.is_err() {
        return internal();
    }
    message("Sort order updated successfully")
}
