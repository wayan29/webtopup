use super::*;
use crate::{security::require_sql_permission, state::AppState};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};
use std::{collections::HashMap, sync::Arc};

pub async fn validation_taxonomy_operators(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageSettings").await {
        return r;
    }
    list(&state.pg_pool).await
}
pub async fn operators_admin_all(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "viewProducts").await {
        return r;
    }
    list(&state.pg_pool).await
}
async fn list(pool: &PgPool) -> Response {
    match operator_rows(pool).await {
        Ok(rows) => Json(rows).into_response(),
        Err(_) => internal(),
    }
}
pub async fn operator_admin_detail(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "viewProducts").await {
        return r;
    }
    detail(&state.pg_pool, &id, false).await
}
pub async fn operator_public_detail(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    detail(&state.pg_pool, &id, true).await
}
async fn detail(pool: &PgPool, id: &str, public: bool) -> Response {
    match sqlx::query_scalar::<_,Value>("SELECT document || jsonb_build_object('categoryId',category_brief) FROM catalog_operators WHERE (id=$1 OR slug=$2) AND (NOT $3 OR (status AND category_visible)) ORDER BY id LIMIT 1").bind(uuid(id)).bind(id).bind(public).fetch_optional(pool).await{Ok(Some(v))=>Json(v).into_response(),Ok(None)=>not_found("Operator not found"),Err(_)=>internal()}
}
pub async fn operators_public(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let filter = query
        .get("categoryId")
        .map(|v| v.trim())
        .filter(|v| !v.is_empty());
    if filter.is_some_and(|v| uuid(v).is_none()) {
        return Json(Vec::<Value>::new()).into_response();
    }
    match sqlx::query_scalar::<_,Value>("SELECT document || jsonb_build_object('categoryId',category_brief) FROM catalog_operators WHERE status AND category_visible AND ($1::uuid IS NULL OR category_id=$1) ORDER BY sort_order,name,id").bind(filter.and_then(uuid)).fetch_all(&state.pg_pool).await{Ok(v)=>Json(v).into_response(),Err(_)=>internal()}
}
pub async fn operator_admin_create(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateOperatorPayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    write(&state.pg_pool, None, payload).await
}
pub async fn operator_admin_update(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(payload): Json<UpdateOperatorPayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    let Some(id) = uuid(&id) else {
        return not_found("Operator not found");
    };
    write(&state.pg_pool, Some(id), payload).await
}
async fn write(pool: &PgPool, id: Option<Uuid>, p: UpdateOperatorPayload) -> Response {
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return internal(),
    };
    if lock_catalog(&mut tx).await.is_err() {
        return internal();
    }
    let old = if let Some(id) = id {
        match sqlx::query_scalar::<_, Value>("SELECT document FROM catalog_operators WHERE id=$1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => return not_found("Operator not found"),
            Err(_) => return internal(),
        }
    } else {
        json!({"name":"","icon":"","instructionImage":"","checkUsername":false,"usernameLabel":"","validationType":"none","description":"","isCustomProduct":false,"userIdLabel":"User ID","userIdType":"number","hasServerId":false,"serverIdLabel":"Server ID","serverIdDropdown":false,"serverIdType":"number","serverOptions":[],"status":true})
    };
    let name = p
        .name
        .as_deref()
        .unwrap_or_else(|| old["name"].as_str().unwrap_or(""))
        .trim();
    if name.is_empty() {
        return bad("Nama operator wajib diisi");
    }
    let Some(slug) = slugify(name) else {
        return bad("Nama operator tidak valid untuk dijadikan slug");
    };
    let Some(category) = p
        .category_id
        .as_deref()
        .or_else(|| old["categoryId"].as_str())
        .and_then(uuid)
    else {
        return bad("Kategori operator tidak valid");
    };
    let category_name =
        match sqlx::query_scalar::<_, String>("SELECT name FROM categories WHERE id=$1")
            .bind(category)
            .fetch_optional(&mut *tx)
            .await
        {
            Ok(Some(v)) => v,
            Ok(None) => return bad("Kategori operator tidak ditemukan"),
            Err(_) => return internal(),
        };
    let icon = p
        .icon
        .as_deref()
        .unwrap_or_else(|| old["icon"].as_str().unwrap_or(""));
    let image = p
        .instruction_image
        .as_deref()
        .unwrap_or_else(|| old["instructionImage"].as_str().unwrap_or(""));
    let entity = id.unwrap_or_else(Uuid::new_v4);
    if let Err(r) = assets(
        &mut tx,
        &format!("operator:{entity}"),
        &[("icon", icon), ("instructionImage", image)],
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
            "SELECT COALESCE(max(sort_order)+1,0) FROM operators WHERE category_id=$1",
        )
        .bind(category)
        .fetch_one(&mut *tx)
        .await
        {
            Ok(v) => v,
            Err(_) => return internal(),
        }
    };
    let options = p.server_options.as_ref().unwrap_or(&old["serverOptions"]);
    let mut q=sqlx::query("INSERT INTO operators(id,category_id,name,slug,icon,instruction_image,check_username,username_label,validation_type,description,is_custom_product,user_id_label,user_id_type,has_server_id,server_id_label,server_id_dropdown,server_id_type,server_options,sort_order,status) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20) ON CONFLICT(id) DO UPDATE SET category_id=EXCLUDED.category_id,name=EXCLUDED.name,slug=EXCLUDED.slug,icon=EXCLUDED.icon,instruction_image=EXCLUDED.instruction_image,check_username=EXCLUDED.check_username,username_label=EXCLUDED.username_label,validation_type=EXCLUDED.validation_type,description=EXCLUDED.description,is_custom_product=EXCLUDED.is_custom_product,user_id_label=EXCLUDED.user_id_label,user_id_type=EXCLUDED.user_id_type,has_server_id=EXCLUDED.has_server_id,server_id_label=EXCLUDED.server_id_label,server_id_dropdown=EXCLUDED.server_id_dropdown,server_id_type=EXCLUDED.server_id_type,server_options=EXCLUDED.server_options,sort_order=EXCLUDED.sort_order,status=EXCLUDED.status,updated_at=now()")
 .bind(entity).bind(category).bind(name).bind(slug).bind(icon).bind(image).bind(p.check_username.unwrap_or_else(||old["checkUsername"].as_bool().unwrap_or(false)));
    q = q
        .bind(
            p.username_label
                .as_deref()
                .unwrap_or_else(|| old["usernameLabel"].as_str().unwrap_or("")),
        )
        .bind(
            p.validation_type
                .as_deref()
                .unwrap_or_else(|| old["validationType"].as_str().unwrap_or("none")),
        )
        .bind(
            p.description
                .as_deref()
                .unwrap_or_else(|| old["description"].as_str().unwrap_or("")),
        )
        .bind(
            p.is_custom_product
                .unwrap_or_else(|| old["isCustomProduct"].as_bool().unwrap_or(false)),
        )
        .bind(
            p.user_id_label
                .as_deref()
                .unwrap_or_else(|| old["userIdLabel"].as_str().unwrap_or("User ID")),
        )
        .bind(
            p.user_id_type
                .as_deref()
                .unwrap_or_else(|| old["userIdType"].as_str().unwrap_or("number")),
        )
        .bind(
            p.has_server_id
                .unwrap_or_else(|| old["hasServerId"].as_bool().unwrap_or(false)),
        )
        .bind(
            p.server_id_label
                .as_deref()
                .unwrap_or_else(|| old["serverIdLabel"].as_str().unwrap_or("Server ID")),
        )
        .bind(
            p.server_id_dropdown
                .unwrap_or_else(|| old["serverIdDropdown"].as_bool().unwrap_or(false)),
        )
        .bind(
            p.server_id_type
                .as_deref()
                .unwrap_or_else(|| old["serverIdType"].as_str().unwrap_or("number")),
        )
        .bind(options)
        .bind(order)
        .bind(
            p.status
                .unwrap_or_else(|| old["status"].as_bool().unwrap_or(true)),
        );
    if let Err(e) = q.execute(&mut *tx).await {
        return db_error(e, "Operator dengan nama ini sudah ada di kategori ini");
    }
    if id.is_some()
        && (old["name"].as_str() != Some(name)
            || old["categoryId"].as_str() != Some(category.to_string().as_str()))
    {
        if sqlx::query("UPDATE products SET brand=$2,category_id=$3,category=$4 WHERE operator_id=$1 OR (operator_id IS NULL AND brand=$5 AND (category_id=$6 OR category=(SELECT name FROM categories WHERE id=$6)))").bind(entity).bind(name).bind(category).bind(&category_name).bind(old["name"].as_str().unwrap_or("")).bind(old["categoryId"].as_str().and_then(uuid)).execute(&mut *tx).await.is_err(){return internal();}
        if sqlx::query("UPDATE product_types SET category_id=$2 WHERE operator_id=$1")
            .bind(entity)
            .bind(category)
            .execute(&mut *tx)
            .await
            .is_err()
        {
            return internal();
        }
    }
    let row=match sqlx::query_scalar::<_,Value>("SELECT document || CASE WHEN $2 THEN jsonb_build_object('directProductCount',direct_count,'legacyProductCount',legacy_count,'productCount',direct_count+legacy_count,'productTypeCount',type_count,'dependencyCount',direct_count+legacy_count+type_count,'canDelete',direct_count+legacy_count+type_count=0) ELSE '{}'::jsonb END FROM catalog_operators WHERE id=$1").bind(entity).bind(id.is_some()).fetch_one(&mut *tx).await{Ok(v)=>v,Err(_)=>return internal()};
    if tx.commit().await.is_err() {
        return internal();
    }
    (if id.is_some(){StatusCode::OK}else{StatusCode::CREATED},Json(json!({"message":if id.is_some(){"Operator updated successfully"}else{"Operator created successfully"},"operator":row}))).into_response()
}
pub async fn operator_admin_delete(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    let Some(id) = uuid(&id) else {
        return not_found("Operator not found");
    };
    let mut tx = match state.pg_pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return internal(),
    };
    if lock_catalog(&mut tx).await.is_err() {
        return internal();
    }
    let (d, l, t) = match sqlx::query_as::<_, (i64, i64, i64)>(
        "SELECT direct_count,legacy_count,type_count FROM catalog_operators WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    {
        Ok(Some(v)) => v,
        Ok(None) => return not_found("Operator not found"),
        Err(_) => return internal(),
    };
    if d + l + t > 0 {
        let mut parts = Vec::new();
        if d > 0 {
            parts.push(format!("{d} produk"));
        }
        if l > 0 {
            parts.push(format!("{l} referensi legacy"));
        }
        if t > 0 {
            parts.push(format!("{t} tipe produk"));
        }
        return(StatusCode::BAD_REQUEST,Json(json!({"message":format!("Operator masih dipakai oleh {}. Nonaktifkan operator jika belum ingin ditampilkan.",parts.join(", ")),"dependencies":{"directProductCount":d,"legacyProductCount":l,"productCount":d+l,"productTypeCount":t,"dependencyCount":d+l+t,"canDelete":false}}))).into_response();
    }
    if sqlx::query("DELETE FROM asset_references WHERE resource=$1")
        .bind(format!("operator:{id}"))
        .execute(&mut *tx)
        .await
        .is_err()
        || sqlx::query("DELETE FROM operators WHERE id=$1")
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
    message("Operator deleted successfully")
}
pub async fn operators_update_sort_order(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(p): Json<SortOrderPayload>,
) -> Response {
    if let Err(r) = require_sql_permission(&headers, &state, "manageProducts").await {
        return r;
    }
    let Some(parent) = p.category_id.as_deref().and_then(uuid) else {
        return bad("Kategori operator tidak valid");
    };
    let Some(orders) = p.orders.filter(|v| !v.is_empty()) else {
        return bad("Orders array is required");
    };
    let mut ids = Vec::with_capacity(orders.len());
    for item in orders {
        let Some(id) = uuid(item.id.trim()) else {
            return bad("Ada ID operator yang tidak valid");
        };
        if ids.contains(&id) {
            return bad("Urutan operator mengandung ID duplikat");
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
        match sqlx::query_scalar::<_, Uuid>("SELECT id FROM operators WHERE category_id=$1")
            .bind(parent)
            .fetch_all(&mut *tx)
            .await
        {
            Ok(v) => v,
            Err(_) => return internal(),
        };
    if existing.len() != ids.len() {
        return bad("Urutan operator harus memuat semua operator pada kategori aktif");
    }
    if ids.iter().any(|v| !existing.contains(v)) {
        return bad("Ada operator yang tidak ditemukan pada kategori aktif");
    }
    if sqlx::query("UPDATE operators o SET sort_order=u.position FROM unnest($1::uuid[]) WITH ORDINALITY u(id,position) WHERE o.id=u.id").bind(ids).execute(&mut *tx).await.is_err(){return internal();}
    if tx.commit().await.is_err() {
        return internal();
    }
    message("Sort order updated successfully")
}
