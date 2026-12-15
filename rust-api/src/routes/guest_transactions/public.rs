use std::sync::Arc;

use crate::checkout_fixture::Fixture;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rand::Rng;
use sqlx::Row;
use uuid::Uuid;

use crate::{
    routes::auth,
    security::ErrorResponse,
    services::bot_protection::{
        cloudflare_turnstile_verifier, enforce_turnstile, kill_switch_enabled,
    },
    state::AppState,
};

use super::checkout::{
    active_maintenance_message, generate_invoice_number, guest_checkout_enabled,
    is_bank_transfer_category, is_operational_now, product_price_for_level,
    product_purchase_issues, resolve_payment_category, resolve_payment_method,
};
use super::idempotency::{
    digest_guest_idempotency_key, guest_checkout_digest, GuestCheckoutFingerprint,
};
use super::provider::{load_guest_product_by_code, product_validation_config};
use super::utils::{normalize_payload_text, normalize_phone};
use super::*;
use crate::routes::checkout_validation::{
    normalize_checkout_whatsapp, validate_checkout_target, OperatorInputRules,
};

const GUEST_CREATE_MESSAGE: &str = "Transaction created, please complete payment";

// Re-project durable responses as well: pre-cutover records may contain internal fields.
fn guest_create_replay(status: i32, body: serde_json::Value) -> Response {
    match serde_json::from_value::<GuestCreateResponse>(body) {
        Ok(public) => (
            StatusCode::from_u16(status as u16).unwrap_or(StatusCode::CREATED),
            Json(public),
        )
            .into_response(),
        Err(_) => internal_error(),
    }
}

struct NormalizedGuestCreate {
    product_code: String,
    target: String,
    server_id: String,
    whatsapp: String,
    email: String,
    payment_method_id: String,
    use_flash_sale: bool,
    voucher_code: String,
}

impl NormalizedGuestCreate {
    fn from_payload(payload: &GuestCreatePayload) -> Result<Self, &'static str> {
        Ok(Self {
            product_code: normalize_payload_text(payload.product_code.as_deref()),
            target: normalize_payload_text(payload.target.as_deref()),
            server_id: normalize_payload_text(payload.server_id.as_deref()),
            whatsapp: normalize_checkout_whatsapp(payload.whatsapp.as_deref().unwrap_or_default())?,
            email: normalize_payload_text(payload.email.as_deref()),
            payment_method_id: normalize_payload_text(payload.payment_method_id.as_deref()),
            use_flash_sale: payload.use_flash_sale.unwrap_or(false),
            voucher_code: normalize_payload_text(payload.voucher_code.as_deref()).to_uppercase(),
        })
    }

    fn required_fields_present(&self) -> bool {
        !self.product_code.is_empty()
            && !self.target.is_empty()
            && !self.whatsapp.is_empty()
            && !self.payment_method_id.is_empty()
    }
}

pub async fn create_public(
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    Json(payload): Json<GuestCreatePayload>,
) -> Response {
    let raw_key = match crate::services::idempotency::require_idempotency_key(&headers) {
        Ok(Some(key)) => key,
        Ok(None) | Err(crate::services::idempotency::IdempotencyError::MissingKey) => {
            return crate::services::idempotency::IdempotencyError::MissingKey.into_response()
        }
        Err(error) => return error.into_response(),
    };
    if let Some(message) = active_maintenance_message(&state.pg_pool).await {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(OwnedErrorResponse { message }),
        )
            .into_response();
    }
    if !guest_checkout_enabled(&state.pg_pool).await {
        return status_message(StatusCode::FORBIDDEN, "Guest checkout sedang dinonaktifkan");
    }
    let mut normalized = match NormalizedGuestCreate::from_payload(&payload) {
        Ok(value) => value,
        Err(message) => return status_message(StatusCode::BAD_REQUEST, message),
    };
    if !normalized.required_fields_present() {
        return status_message(StatusCode::BAD_REQUEST, "Missing required fields");
    }
    let member = auth::resolve_optional_member_access(&headers, &state).await;
    let hmac_key = state.session_token_hash_secret.as_bytes();
    let stored_key = digest_guest_idempotency_key(hmac_key, &raw_key);
    drop(raw_key);
    let request_digest = guest_checkout_digest(
        hmac_key,
        &GuestCheckoutFingerprint {
            product_code: &normalized.product_code,
            target: &normalized.target,
            server_id: &normalized.server_id,
            whatsapp: &normalized.whatsapp,
            email: &normalized.email,
            payment_method_id: &normalized.payment_method_id,
            use_flash_sale: normalized.use_flash_sale,
            voucher_code: &normalized.voucher_code,
            member_id: member.as_ref().map(|access| access.user_id),
        },
    );

    if let Some(row) = match sqlx::query("SELECT payload_digest,state,response_status,response_body FROM guest_checkout_idempotency WHERE idempotency_key=$1")
        .bind(&stored_key).fetch_optional(&state.pg_pool).await { Ok(row) => row, Err(_) => return internal_error() } {
        if row.get::<String, _>("payload_digest") != request_digest { return crate::services::idempotency::conflict_response(); }
        if row.get::<String, _>("state") == "completed" {
            if let (Some(status), Some(body)) = (row.get::<Option<i32>, _>("response_status"), row.get::<Option<serde_json::Value>, _>("response_body")) {
                return guest_create_replay(status, body);
            }
        }
        if row.get::<String, _>("state") == "started" { return crate::services::idempotency::in_progress_response(); }
    }
    let settings = match sqlx::query("SELECT key,value FROM site_settings WHERE key IN ('botProtectionEnabled','turnstileSiteKey')")
        .fetch_all(&state.pg_pool).await {
        Ok(rows) => rows,
        Err(_) => return internal_error(),
    };
    let stored_enabled = settings
        .iter()
        .find(|row| row.get::<String, _>("key") == "botProtectionEnabled")
        .and_then(|row| row.get::<serde_json::Value, _>("value").as_bool())
        .unwrap_or(false);
    let site_key = settings
        .iter()
        .find(|row| row.get::<String, _>("key") == "turnstileSiteKey")
        .and_then(|row| {
            row.get::<serde_json::Value, _>("value")
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let secret = std::env::var("TURNSTILE_SECRET_KEY").unwrap_or_default();
    let kill_switch = kill_switch_enabled(std::env::var("TURNSTILE_DISABLED").ok().as_deref());
    let remote_ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("unknown");
    if let Err(response) = enforce_turnstile(
        stored_enabled,
        &site_key,
        &secret,
        kill_switch,
        payload.turnstile_token.as_deref(),
        Some(remote_ip),
        cloudflare_turnstile_verifier(),
    )
    .await
    {
        return response;
    }

    let product = match load_guest_product_by_code(&state.pg_pool, &normalized.product_code).await {
        Some(product) if product.status => product,
        Some(_) => return status_message(StatusCode::BAD_REQUEST, "Product is unavailable"),
        None => return status_message(StatusCode::NOT_FOUND, "Product not found"),
    };
    let operator_rules = OperatorInputRules {
        validation_type: &product.operator_validation_type,
        user_id_type: &product.operator_user_id_type,
        has_server_id: product.operator_has_server_id,
    };
    // Keep the original request fingerprint for replays, but persist the provider format.
    normalized.target = match validate_checkout_target(
        &normalized.target,
        &product.validation,
        Some(&operator_rules),
        &normalized.server_id,
    ) {
        Ok(target) => target,
        Err(message) => return status_message(StatusCode::BAD_REQUEST, message),
    };
    let tokovoucher = product
        .vendor_name
        .trim()
        .eq_ignore_ascii_case("tokovoucher");
    if tokovoucher
        && (product.code != "CEKFF"
            || product.vendor_sku != "CEKFF"
            || !normalized.server_id.is_empty())
    {
        return status_message(
            StatusCode::FORBIDDEN,
            "Produk Toko Voucher ini tidak tersedia untuk checkout guest",
        );
    }
    let digiflazz = product.vendor_name.trim().eq_ignore_ascii_case("digiflazz");
    if digiflazz
        && (!matches!(product.code.as_str(), "s100" | "s120" | "s14" | "chgs")
            || product.code != product.vendor_sku
            || !normalized.server_id.is_empty())
    {
        return status_message(
            StatusCode::FORBIDDEN,
            "Produk Digiflazz ini tidak tersedia untuk checkout guest",
        );
    }
    let issues = product_purchase_issues(&state.pg_pool, &product).await;
    if !issues.is_empty() {
        return status_message_owned(
            StatusCode::BAD_REQUEST,
            format!("Produk tidak tersedia untuk dibeli: {}", issues.join(", ")),
        );
    }
    let payment_method_id = match Uuid::parse_str(&normalized.payment_method_id) {
        Ok(id) => id,
        Err(_) => return status_message(StatusCode::NOT_FOUND, "Payment method not found"),
    };
    let Some(payment_method) = resolve_payment_method(&state.pg_pool, payment_method_id).await
    else {
        return status_message(StatusCode::NOT_FOUND, "Payment method not found");
    };
    if payment_method.status != "active" {
        return status_message(StatusCode::BAD_REQUEST, "Payment method is not available");
    }
    let Some(category) = resolve_payment_category(&state.pg_pool, &payment_method).await else {
        return status_message(StatusCode::BAD_REQUEST, "Payment category is not available");
    };
    if category.status != "active" {
        return status_message(StatusCode::BAD_REQUEST, "Payment category is not available");
    }
    if !is_operational_now(
        &payment_method.operational_start,
        &payment_method.operational_end,
    ) {
        return status_message_owned(
            StatusCode::BAD_REQUEST,
            format!(
                "Payment method is available only between {} and {}",
                payment_method.operational_start, payment_method.operational_end
            ),
        );
    }
    if !is_bank_transfer_category(&category) {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Only bank transfer is allowed for guest checkout",
        );
    }
    if digiflazz || tokovoucher {
        let configured = sqlx::query_scalar::<_, bool>("SELECT trim(account_number)<>'' AND trim(account_name)<>'' FROM payment_methods WHERE id=$1")
            .bind(payment_method_id).fetch_optional(&state.pg_pool).await;
        match configured {
            Ok(Some(true)) => {}
            Ok(_) => {
                return status_message(StatusCode::BAD_REQUEST, "Rekening transfer belum tersedia")
            }
            Err(_) => return internal_error(),
        }
    }
    if tokovoucher {
        let bca = sqlx::query_scalar::<_, bool>(
            "SELECT name='BCA' AND use_unique_code FROM payment_methods WHERE id=$1",
        )
        .bind(payment_method_id)
        .fetch_optional(&state.pg_pool)
        .await;
        match bca {
            Ok(Some(true)) => {}
            Ok(_) => {
                return status_message(
                    StatusCode::BAD_REQUEST,
                    "CEKFF guest hanya menerima transfer BCA dengan kode unik",
                )
            }
            Err(_) => return internal_error(),
        }
    }
    let level = if digiflazz && product.code == "chgs" {
        "basic"
    } else {
        member
            .as_ref()
            .map(|access| access.level.as_str())
            .unwrap_or("basic")
    };
    if tokovoucher && (normalized.use_flash_sale || !normalized.voucher_code.is_empty()) {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Tarif guest CEKFF tidak berlaku untuk voucher atau flash sale",
        );
    }
    let base_price = if tokovoucher {
        10_000
    } else {
        product_price_for_level(&product, level)
    };
    if base_price <= 0 {
        return status_message(StatusCode::BAD_REQUEST, "Product is not available");
    }

    let product_ctx = crate::routes::vouchers::DiscountProductContext {
        product_id: Some(product.id),
        category_id: product.category_id,
        operator_id: product.operator_id,
    };
    let mut tx = match state.pg_pool.begin().await {
        Ok(tx) => tx,
        Err(_) => return internal_error(),
    };
    if sqlx::query("INSERT INTO guest_checkout_idempotency(idempotency_key,payload_digest,state) VALUES($1,$2,'started') ON CONFLICT(idempotency_key) DO NOTHING")
        .bind(&stored_key).bind(&request_digest).execute(&mut *tx).await.is_err() { return internal_error(); }
    let existing = match sqlx::query("SELECT payload_digest,state,response_status,response_body,transaction_id FROM guest_checkout_idempotency WHERE idempotency_key=$1 FOR UPDATE")
        .bind(&stored_key).fetch_one(&mut *tx).await {
        Ok(row) => row,
        Err(_) => return internal_error(),
    };
    if existing.get::<String, _>("payload_digest") != request_digest {
        return crate::services::idempotency::conflict_response();
    }
    if existing.get::<String, _>("state") == "completed" {
        if let (Some(status), Some(body)) = (
            existing.get::<Option<i32>, _>("response_status"),
            existing.get::<Option<serde_json::Value>, _>("response_body"),
        ) {
            return guest_create_replay(status, body);
        }
    }
    // Started and domain state commit together, so a row without a transaction is an in-flight request.
    if existing.get::<Option<Uuid>, _>("transaction_id").is_some() {
        return crate::services::idempotency::in_progress_response();
    }

    let flash_reservation = if normalized.use_flash_sale {
        match crate::services::flash_sales::reserve_flash_sale_stock(
            &mut *tx,
            crate::services::flash_sales::FlashProductKey::Code(&product.code),
            base_price,
        )
        .await
        {
            Ok(value) => value,
            Err(_) => return internal_error(),
        }
    } else {
        None
    };
    let pre_voucher_price = flash_reservation
        .as_ref()
        .map_or(base_price, |reservation| reservation.price);
    let mut price = pre_voucher_price;
    let voucher = if normalized.voucher_code.is_empty() {
        None
    } else {
        match crate::routes::vouchers::consume_discount_voucher_sql(
            &mut *tx,
            &normalized.voucher_code,
            price,
            member.as_ref().map(|access| access.user_id),
            &product_ctx,
        )
        .await
        {
            Ok(applied) => {
                price = applied.final_price;
                Some(applied)
            }
            Err(response) => return response,
        }
    };
    let digiflazz_cost = if digiflazz {
        match sqlx::query_scalar::<_, i64>("SELECT cost_price::bigint FROM products WHERE id=$1 AND status AND vendor_sku=$2 AND lower(trim(vendor_name))='digiflazz' AND cost_price BETWEEN 1 AND LEAST($3::bigint,2147483647) AND cost_price=trunc(cost_price) FOR SHARE")
            .bind(product.id).bind(&product.vendor_sku).bind(price).fetch_optional(&mut *tx).await {
            Ok(Some(cost)) => Some(cost),
            Ok(None) => return status_message(StatusCode::BAD_REQUEST, "Harga akhir produk Digiflazz tidak tersedia"),
            Err(_) => return internal_error(),
        }
    } else {
        None
    };

    let admin_fee = (payment_method_admin_fee(&state.pg_pool, payment_method_id)
        .await
        .unwrap_or(0.0)
        + (price as f64
            * payment_method_admin_percent(&state.pg_pool, payment_method_id)
                .await
                .unwrap_or(0.0)
            / 100.0)
            .ceil()) as i64;
    let unique_code = if payment_method_use_unique_code(&state.pg_pool, payment_method_id)
        .await
        .unwrap_or(true)
    {
        rand::thread_rng().gen_range(100..=999)
    } else {
        0
    };
    let total_amount = price + admin_fee + unique_code;
    let min_amount = payment_method_min_amount(&state.pg_pool, payment_method_id)
        .await
        .unwrap_or(10_000);
    let max_amount = payment_method_max_amount(&state.pg_pool, payment_method_id)
        .await
        .unwrap_or(5_000_000);
    if total_amount < min_amount {
        return status_message_owned(
            StatusCode::BAD_REQUEST,
            format!("Minimum amount is Rp {}", min_amount),
        );
    }
    if total_amount > max_amount {
        return status_message_owned(
            StatusCode::BAD_REQUEST,
            format!("Maximum amount is Rp {}", max_amount),
        );
    }
    let invoice_number = match generate_invoice_number(&state.pg_pool).await {
        Ok(value) => value,
        Err(_) => return internal_error(),
    };
    let transaction_id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let expired_at = now + chrono::Duration::hours(24);
    let response = GuestCreateResponse {
        message: GUEST_CREATE_MESSAGE.to_string(),
        payment_info: GuestPaymentInfo {
            bank_name: payment_method_name(&state.pg_pool, payment_method_id)
                .await
                .unwrap_or_default(),
            account_number: payment_method_account_number(&state.pg_pool, payment_method_id)
                .await
                .unwrap_or_default(),
            account_name: payment_method_account_name(&state.pg_pool, payment_method_id)
                .await
                .unwrap_or_default(),
            amount: price,
            admin_fee,
            unique_code,
            total_amount,
            base_amount: voucher.as_ref().map(|_| pre_voucher_price),
            discount_voucher_code: voucher.as_ref().map(|value| value.code.clone()),
            discount_amount: voucher.as_ref().map(|value| value.discount_amount),
            expired_at: expired_at.to_rfc3339(),
        },
        transaction: GuestCreatedTransaction {
            invoice_number: invoice_number.clone(),
        },
    };
    let body = match serde_json::to_value(response) {
        Ok(body) => body,
        Err(_) => return internal_error(),
    };
    if crate::services::idempotency::bound_response_body(&body).is_err() {
        return crate::services::idempotency::IdempotencyError::ResponseTooLarge.into_response();
    }
    let snapshot = serde_json::json!({"product":{"id":product.id,"code":product.code,"name":product.name,"vendorName":product.vendor_name,"vendorSku":product.vendor_sku,"validation":product_validation_config(&product)},"target":normalized.target,"serverId":normalized.server_id,"discountVoucherCode":voucher.as_ref().map(|v|v.code.clone()),"discountAmount":voucher.as_ref().map(|v|v.discount_amount),"baseAmount":voucher.as_ref().map(|_| pre_voucher_price),"flashSaleId":flash_reservation.as_ref().map(|r|r.flash_sale_id.to_string())});
    let insert = sqlx::query("INSERT INTO guest_transactions(id,invoice_number,idempotency_key,payload_digest,user_id,product_id,payment_method_id,target,server_id,whatsapp,email,amount,admin_fee,unique_code,total_amount,payment_status,transaction_status,expired_at,discount_voucher_code,discount_amount,base_amount,flash_sale_id,snapshot,idempotency_response_status,idempotency_response_body) VALUES($1,$2,$3,$4,$5,$6,$7,$8,NULLIF($9,''),NULLIF($10,''),NULLIF($11,''),$12,$13,$14,$15,'waiting_payment','pending',$16,$17,$18,$19,$20,$21,201,$22)")
        .bind(transaction_id).bind(&invoice_number).bind(&stored_key).bind(&request_digest).bind(member.as_ref().map(|a| a.user_id)).bind(product.id).bind(payment_method.id).bind(&normalized.target).bind(&normalized.server_id).bind(&normalized.whatsapp).bind(&normalized.email).bind(price).bind(admin_fee).bind(unique_code).bind(total_amount).bind(expired_at).bind(voucher.as_ref().map(|v|v.code.as_str())).bind(voucher.as_ref().map(|v|v.discount_amount)).bind(voucher.as_ref().map(|_| pre_voucher_price)).bind(flash_reservation.as_ref().map(|r|r.flash_sale_id.to_string())).bind(&snapshot).bind(&body).execute(&mut *tx).await;
    if insert.is_err() {
        return internal_error();
    }
    if sqlx::query("INSERT INTO guest_transaction_status_events(transaction_id,status,payload) VALUES($1,'pending',$2)")
        .bind(transaction_id).bind(serde_json::json!({"source":"guest_checkout","invoiceNumber":invoice_number})).execute(&mut *tx).await.is_err() { return internal_error(); }
    let mut provider_job = serde_json::json!({"guestTransactionId":transaction_id,"invoiceNumber":invoice_number,"productId":product.id,"productCode":product.code,"sku":product.vendor_sku,"target":normalized.target,"serverId":normalized.server_id,"amount":price,"source":"guest"});
    if let Some(cost) = digiflazz_cost {
        provider_job["digiflazzMaxPrice"] = serde_json::json!(cost);
    }
    if tokovoucher {
        provider_job["provider"] = serde_json::json!("tokovoucher");
    }
    if sqlx::query("INSERT INTO provider_outbox(ref_id,payload,state) VALUES($1,$2,'pending')")
        .bind(&invoice_number)
        .bind(&provider_job)
        .execute(&mut *tx)
        .await
        .is_err()
    {
        return internal_error();
    }
    if sqlx::query("UPDATE guest_checkout_idempotency SET state='completed',response_status=201,response_body=$2,transaction_id=$3,updated_at=now() WHERE idempotency_key=$1")
        .bind(&stored_key).bind(&body).bind(transaction_id).execute(&mut *tx).await.is_err() { return internal_error(); }
    if tx.commit().await.is_err() {
        return internal_error();
    }
    (StatusCode::CREATED, Json(body)).into_response()
}

async fn payment_method_admin_fee(pool: &sqlx::PgPool, id: Uuid) -> Option<f64> {
    sqlx::query_scalar("SELECT admin_fee FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}
async fn payment_method_admin_percent(pool: &sqlx::PgPool, id: Uuid) -> Option<f64> {
    sqlx::query_scalar("SELECT admin_percent FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}
async fn payment_method_min_amount(pool: &sqlx::PgPool, id: Uuid) -> Option<i64> {
    sqlx::query_scalar::<_, f64>("SELECT min_amount FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .map(|v| v as i64)
}
async fn payment_method_max_amount(pool: &sqlx::PgPool, id: Uuid) -> Option<i64> {
    sqlx::query_scalar::<_, f64>("SELECT max_amount FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .map(|v| v as i64)
}
async fn payment_method_use_unique_code(pool: &sqlx::PgPool, id: Uuid) -> Option<bool> {
    sqlx::query_scalar("SELECT use_unique_code FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}
async fn payment_method_name(pool: &sqlx::PgPool, id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT name FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}
async fn payment_method_account_number(pool: &sqlx::PgPool, id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT account_number FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}
async fn payment_method_account_name(pool: &sqlx::PgPool, id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT account_name FROM payment_methods WHERE id=$1")
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

fn guest_lookup_identity(
    payload: &CheckGuestTransactionPayload,
) -> Result<(&str, String), &'static str> {
    let invoice_number = payload.invoice_number.trim();
    if invoice_number.is_empty() || payload.invoice_number.len() > 128 {
        return Err("Nomor invoice tidak valid");
    }
    if payload.whatsapp.len() > 32 {
        return Err("Nomor WhatsApp tidak valid");
    }
    let whatsapp = normalize_phone(Some(&payload.whatsapp));
    // Match the existing member-profile phone convention, without requiring a country prefix.
    if !(8..=20).contains(&whatsapp.len()) {
        return Err("Nomor WhatsApp tidak valid");
    }
    Ok((invoice_number, whatsapp))
}

pub async fn check_public(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CheckGuestTransactionPayload>,
) -> Response {
    let (invoice_number, normalized_whatsapp) = match guest_lookup_identity(&payload) {
        Ok(identity) => identity,
        Err(message) => return status_message(StatusCode::BAD_REQUEST, message),
    };
    // Older invoices retain the originally entered prefix; new ones use 08.
    let canonical = normalize_checkout_whatsapp(&payload.whatsapp).ok();
    let row = match sqlx::query("SELECT gt.invoice_number,gt.target,gt.server_id,gt.amount,gt.admin_fee,gt.unique_code,gt.total_amount,gt.base_amount,gt.discount_voucher_code,gt.discount_amount,gt.payment_status,gt.transaction_status,gt.expired_at,gt.created_at,gt.sn,p.name product_name,pm.name payment_method_name,pm.account_number,pm.account_name FROM guest_transactions gt JOIN products p ON p.id=gt.product_id JOIN payment_methods pm ON pm.id=gt.payment_method_id WHERE gt.invoice_number=$1 AND gt.whatsapp IN ($2, $3) LIMIT 1")
        .bind(invoice_number).bind(&normalized_whatsapp).bind(canonical).fetch_optional(&state.pg_pool).await {
        Ok(Some(row)) => row,
        Ok(None) => return transaction_not_found(),
        Err(_) => return internal_error(),
    };
    let item = GuestTransactionCheckItem {
        invoice_number: row.get("invoice_number"),
        product: ProductCheckBrief {
            name: row.get("product_name"),
        },
        target: row.get("target"),
        server_id: row.get("server_id"),
        amount: row.get("amount"),
        admin_fee: row.get("admin_fee"),
        unique_code: row.get("unique_code"),
        total_amount: row.get("total_amount"),
        discount_voucher_code: row.get("discount_voucher_code"),
        discount_amount: row.get("discount_amount"),
        base_amount: row.get("base_amount"),
        payment_method: PaymentMethodCheckBrief {
            name: row.get("payment_method_name"),
            account_number: row.get("account_number"),
            account_name: row.get("account_name"),
        },
        payment_status: row.get("payment_status"),
        transaction_status: row.get("transaction_status"),
        expired_at: row
            .get::<chrono::DateTime<chrono::Utc>, _>("expired_at")
            .to_rfc3339(),
        created_at: row
            .get::<chrono::DateTime<chrono::Utc>, _>("created_at")
            .to_rfc3339(),
        sn: row.get("sn"),
    };
    Json(item).into_response()
}

pub(crate) async fn run_checkout_preview() -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:19012").await?;
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let fixture = Fixture::create(
        &std::env::var("CHECKOUT_FIXTURE_POSTGRES")?,
        &std::env::var("CHECKOUT_FIXTURE_REDIS")?,
    )
    .await?;
    let result = async {
        const ORIGIN: &str = "http://127.0.0.1:19012";
        let method = seed_checkout_fixture(&fixture.pool).await?;
        let app = checkout_preview_router(fixture.app_state(), method);
        eprintln!("Checkout preview listening on {ORIGIN}/checkout");
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            })
            .await?;
        Ok(())
    }
    .await;
    let cleanup = fixture.cleanup().await;
    result.and(cleanup)
}

async fn checkout_preview_unavailable(pool: &sqlx::PgPool) -> Option<Response> {
    let (status, message) = if let Some(message) = active_maintenance_message(pool).await {
        (StatusCode::SERVICE_UNAVAILABLE, html_escape(&message))
    } else if !guest_checkout_enabled(pool).await {
        (
            StatusCode::FORBIDDEN,
            "Checkout tamu sedang dinonaktifkan.".into(),
        )
    } else {
        return None;
    };
    Some(checkout_html(status, "Checkout tamu uji", &format!("<p role='alert' tabindex='-1' autofocus>{message}</p><p><a href='/check-transaction'>Cek status invoice uji</a></p>")))
}

fn checkout_preview_router(state: Arc<AppState>, method: Uuid) -> axum::Router {
    use axum::{extract::DefaultBodyLimit, routing::get, Router};
    let checkout_state = Arc::clone(&state);
    let initial_state = Arc::clone(&state);
    Router::new().route("/checkout", get(move || {
            let state = Arc::clone(&initial_state);
            async move {
                if let Some(response) = checkout_preview_unavailable(&state.pg_pool).await {
                    return response;
                }
                let quoted = preview_checkout_quote(&state.pg_pool, method, "").await.unwrap_or_else(|_| CheckoutQuote::fixture_default());
                checkout_form(StatusCode::OK, Uuid::new_v4(), "", "", "", "", &quoted)
            }
        }).post(move |headers: HeaderMap, axum::Form(form): axum::Form<CheckoutPreviewForm>| {
            let state = Arc::clone(&checkout_state);
            async move {
                if !checkout_preview_origin(&headers, "/checkout") {
                    return checkout_html(StatusCode::FORBIDDEN, "Checkout tamu uji", "<p>Asal formulir tidak valid.</p>");
                }
                if let Some(response) = checkout_preview_unavailable(&state.pg_pool).await {
                    return response;
                }
                let base_quote = preview_checkout_quote(&state.pg_pool, method, "").await.unwrap_or_else(|_| CheckoutQuote::fixture_default());
                if matches!(form.action, CheckoutPreviewAction::Edit) {
                    return checkout_form(StatusCode::OK, form.key, "", &form.target, &form.whatsapp, &form.voucher_code, &base_quote);
                }
                let target = form.target.trim();
                if target.is_empty() || target.chars().count() > 120 || target.chars().any(char::is_control) {
                    return checkout_form_with_error(StatusCode::BAD_REQUEST, form.key, "Target wajib diisi, maksimal 120 karakter, tanpa karakter kontrol.", "", &form.whatsapp, Some("target"), &form.voucher_code, &base_quote);
                }
                if form.whatsapp.len() > 32 || !(8..=20).contains(&normalize_phone(Some(&form.whatsapp)).len()) {
                    return checkout_form_with_error(StatusCode::BAD_REQUEST, form.key, "Masukkan nomor WhatsApp uji dengan 8–20 digit.", target, "", Some("whatsapp"), &form.voucher_code, &base_quote);
                }
                let voucher_code = form.voucher_code.trim().to_ascii_uppercase();
                if matches!(form.action, CheckoutPreviewAction::Review) {
                    return match preview_checkout_quote(&state.pg_pool, method, &voucher_code).await {
                        Ok(quoted) => checkout_review(&form, &quoted),
                        Err(message) => checkout_form_with_voucher_error(StatusCode::BAD_REQUEST, &form, &message, &base_quote),
                    };
                }
                let mut request_headers = HeaderMap::new();
                request_headers.insert("idempotency-key", form.key.to_string().parse().expect("UUID header"));
                let response = create_public(request_headers, State(state), Json(GuestCreatePayload {
                    product_code: Some("CHECKOUT-TEST".into()), target: Some(form.target.clone()),
                    whatsapp: Some(form.whatsapp.clone()), payment_method_id: Some(method.to_string()),
                    email: None, server_id: None, use_flash_sale: Some(true),
                    voucher_code: (!voucher_code.is_empty()).then_some(voucher_code), turnstile_token: None,
                })).await;
                let status = response.status();
                if status != StatusCode::CREATED {
                    return checkout_failure_form(response, &form, &base_quote).await;
                }
                let order = async {
                    let bytes = axum::body::to_bytes(response.into_body(), 65536).await.ok()?;
                    serde_json::from_slice::<GuestCreateResponse>(&bytes).ok()
                }.await;
                let Some(order) = order else {
                    return checkout_form(StatusCode::INTERNAL_SERVER_ERROR, form.key, "Hasil belum pasti. Coba lagi dengan isian yang sama.", target, &form.whatsapp, &form.voucher_code, &base_quote);
                };
                let invoice = html_escape(&order.transaction.invoice_number);
                let lookup_href = checkout_lookup_href(&order.transaction.invoice_number);
                let amount = format_price(order.payment_info.base_amount.unwrap_or(order.payment_info.amount));
                let admin_fee = format_price(order.payment_info.admin_fee);
                let total = format_price(order.payment_info.total_amount);
                let discount_rows = checkout_discount_rows(order.payment_info.discount_voucher_code.as_deref(), order.payment_info.discount_amount);
                let unique_rows = checkout_unique_rows(order.payment_info.unique_code);
                let deadline = checkout_deadline(&order.payment_info.expired_at);
                checkout_html(status, "Pesanan uji dibuat", &format!("<h2 tabindex='-1' autofocus>Pesanan uji dibuat</h2><dl><dt>Invoice uji</dt><dd>{invoice}</dd><dt>Harga produk</dt><dd>Rp{amount}</dd><dt>Biaya admin</dt><dd>Rp{admin_fee}</dd>{discount_rows}{unique_rows}<dt>Total</dt><dd><strong>Rp{total}</strong></dd><dt>Batas pembayaran</dt><dd>{deadline}</dd></dl><p>Menunggu pembayaran (simulasi). Jangan transfer uang.</p><p><a href='{lookup_href}'>Cek status invoice uji</a></p><a href='/checkout'>Checkout uji baru</a>"))
            }
        }))
        .route("/check-transaction", get(checkout_lookup_page).post(checkout_lookup_submit))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(state)
}

fn checkout_preview_origin(headers: &HeaderMap, path: &str) -> bool {
    let get = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    get("host") == Some("127.0.0.1:19012")
        && get("origin") == Some("http://127.0.0.1:19012")
        && get("referer")
            .and_then(|value| value.strip_prefix("http://127.0.0.1:19012"))
            .is_some_and(|value| value.split('?').next() == Some(path))
}

#[derive(serde::Deserialize)]
struct CheckoutLookupQuery {
    invoice: Option<String>,
}

async fn checkout_lookup_page(
    axum::extract::Query(query): axum::extract::Query<CheckoutLookupQuery>,
) -> Response {
    checkout_lookup_form(
        StatusCode::OK,
        query.invoice.as_deref().unwrap_or_default(),
        "",
    )
}

async fn checkout_lookup_submit(
    state: State<Arc<AppState>>,
    headers: HeaderMap,
    axum::Form(form): axum::Form<CheckGuestTransactionPayload>,
) -> Response {
    if !checkout_preview_origin(&headers, "/check-transaction") {
        return checkout_html(
            StatusCode::FORBIDDEN,
            "Cek status invoice uji",
            "<p>Asal formulir tidak valid.</p>",
        );
    }
    let invoice = form.invoice_number.trim().to_owned();
    let response = check_public(state, Json(form)).await;
    let status = response.status();
    if status != StatusCode::OK {
        let message = match status {
            StatusCode::NOT_FOUND => "Invoice atau nomor WhatsApp tidak cocok.",
            StatusCode::BAD_REQUEST => "Periksa nomor invoice dan WhatsApp uji.",
            _ => "Status belum dapat dibaca. Coba lagi.",
        };
        return checkout_lookup_form(status, &invoice, message);
    }
    let result = axum::body::to_bytes(response.into_body(), 65536)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<GuestTransactionCheckItem>(&bytes).ok());
    let Some(result) = result else {
        return checkout_lookup_form(
            StatusCode::INTERNAL_SERVER_ERROR,
            &invoice,
            "Status belum dapat dibaca. Coba lagi.",
        );
    };
    let invoice = html_escape(&result.invoice_number);
    let lookup_href = checkout_lookup_href(&result.invoice_number);
    let payment = payment_status_label(&result.payment_status);
    let transaction = transaction_status_label(&result.transaction_status);
    let amount = format_price(result.base_amount.unwrap_or(result.amount));
    let admin_fee = format_price(result.admin_fee);
    let total = format_price(result.total_amount);
    let discount_rows = checkout_discount_rows(
        result.discount_voucher_code.as_deref(),
        result.discount_amount,
    );
    let unique_rows = checkout_unique_rows(result.unique_code);
    let deadline = checkout_deadline(&result.expired_at);
    let expiry_notice = if result.payment_status == "expired" {
        "<p>Batas pembayaran invoice ini sudah lewat. Jika masih ingin memesan, buat pesanan uji baru.</p>"
    } else {
        ""
    };
    let checkout_link = if result.payment_status == "expired" {
        "Buat pesanan uji baru"
    } else {
        "Kembali ke checkout uji"
    };
    checkout_html(StatusCode::OK, "Status invoice uji", &format!("<h2 tabindex='-1' autofocus>Status invoice uji</h2><dl><dt>Invoice uji</dt><dd>{invoice}</dd><dt>Harga produk</dt><dd>Rp{amount}</dd><dt>Biaya admin</dt><dd>Rp{admin_fee}</dd>{discount_rows}{unique_rows}<dt>Total</dt><dd><strong>Rp{total}</strong></dd><dt>Status pembayaran</dt><dd>{payment}</dd><dt>Status pesanan</dt><dd>{transaction}</dd><dt>Batas pembayaran</dt><dd>{deadline}</dd></dl>{expiry_notice}<p>Simulasi. Jangan transfer uang.</p><p><a href='{lookup_href}'>Cek ulang invoice ini</a></p><p><a href='/check-transaction'>Cek invoice lain</a></p><a href='/checkout'>{checkout_link}</a>"))
}

fn checkout_lookup_href(invoice: &str) -> String {
    let mut query = url::form_urlencoded::Serializer::for_suffix(
        "/check-transaction?".to_owned(),
        "/check-transaction?".len(),
    );
    query.append_pair("invoice", invoice);
    query.finish()
}

fn checkout_deadline(expired_at: &str) -> String {
    let Ok(deadline) = chrono::DateTime::parse_from_rfc3339(expired_at) else {
        return "Tidak tersedia".into();
    };
    let wib = chrono::FixedOffset::east_opt(7 * 3600).expect("valid WIB offset");
    let local = deadline.with_timezone(&wib).format("%d/%m/%Y %H:%M");
    format!(
        "<time datetime='{}'>{local} WIB</time>",
        deadline.to_rfc3339()
    )
}

fn checkout_lookup_form(status: StatusCode, invoice: &str, message: &str) -> Response {
    let invoice = html_escape(invoice);
    let heading_focus = if message.is_empty() {
        " tabindex='-1' autofocus"
    } else {
        ""
    };
    let error = if message.is_empty() {
        String::new()
    } else {
        format!(
            "<p role='alert' tabindex='-1' autofocus>{}</p>",
            html_escape(message)
        )
    };
    checkout_html(status, "Cek status invoice uji", &format!("<h2{heading_focus}>Cek status invoice uji</h2>{error}<form method='post' action='/check-transaction' autocomplete='off'><label for='invoice'>Nomor invoice uji</label><input id='invoice' name='invoiceNumber' value='{invoice}' required maxlength='128' aria-describedby='invoice-hint'><small id='invoice-hint'>Salin nomor invoice dari halaman konfirmasi pesanan uji.</small><label for='lookup-phone'>WhatsApp uji</label><input id='lookup-phone' name='whatsapp' type='tel' required maxlength='32' aria-describedby='lookup-phone-hint whatsapp-hint'><small id='lookup-phone-hint'>Gunakan nomor WhatsApp yang dipakai saat checkout.</small><small id='whatsapp-hint'>{CHECKOUT_WHATSAPP_HINT}</small><button>Cek status</button></form><p><a href='/checkout'>Kembali ke checkout uji</a></p>"))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutPreviewForm {
    key: Uuid,
    target: String,
    whatsapp: String,
    #[serde(default)]
    voucher_code: String,
    action: CheckoutPreviewAction,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum CheckoutPreviewAction {
    Review,
    Edit,
    Confirm,
}

fn checkout_review(form: &CheckoutPreviewForm, quoted: &CheckoutQuote) -> Response {
    let key = form.key;
    let target = html_escape(form.target.trim());
    let whatsapp = html_escape(&form.whatsapp);
    let amount = format_price(quoted.product_price);
    let admin_fee = format_price(quoted.admin_fee);
    let total = format_price(quoted.total);
    let voucher_rows =
        checkout_discount_rows(quoted.voucher_code.as_deref(), quoted.discount_amount);
    let flash_note = if quoted.flash_sale {
        "<p>Harga flash sale diperiksa kembali saat pesanan dibuat; estimasi dapat berubah jika stok habis.</p>"
    } else {
        ""
    };
    checkout_html(StatusCode::OK, "Tinjau pesanan uji", &format!("<h2 tabindex='-1' autofocus>Tinjau pesanan uji</h2><p>Belum ada pesanan yang dibuat.</p><dl><dt>Target</dt><dd>{target}</dd><dt>WhatsApp uji</dt><dd>{whatsapp}</dd><dt>Harga produk</dt><dd>Rp{amount}</dd><dt>Biaya admin</dt><dd>Rp{admin_fee}</dd>{voucher_rows}<dt>Estimasi total</dt><dd><strong>Rp{total}</strong></dd></dl>{}{}<form method='post' action='/checkout' autocomplete='off'><input type='hidden' name='key' value='{key}'><input type='hidden' name='target' value='{}'><input type='hidden' name='whatsapp' value='{}'><input type='hidden' name='voucherCode' value='{}'><button name='action' value='edit'>Ubah isian</button><button name='action' value='confirm'>Buat pesanan uji</button></form>", flash_note, checkout_unique_note(quoted.unique_code), html_escape(form.target.trim()), html_escape(&form.whatsapp), html_escape(&form.voucher_code)))
}
struct CheckoutQuote {
    product_price: i64,
    admin_fee: i64,
    discount_amount: Option<i64>,
    voucher_code: Option<String>,
    unique_code: bool,
    flash_sale: bool,
    total: i64,
}

impl CheckoutQuote {
    fn fixture_default() -> Self {
        Self {
            product_price: CHECKOUT_FIXTURE_PRICE,
            admin_fee: CHECKOUT_FIXTURE_ADMIN_FEE,
            discount_amount: None,
            voucher_code: None,
            unique_code: false,
            flash_sale: false,
            total: CHECKOUT_FIXTURE_PRICE + CHECKOUT_FIXTURE_ADMIN_FEE,
        }
    }
}
async fn preview_checkout_quote(
    pool: &sqlx::PgPool,
    method: Uuid,
    voucher_code: &str,
) -> Result<CheckoutQuote, String> {
    let flash_price =
        super::checkout::preview_flash_sale_price(pool, "CHECKOUT-TEST", CHECKOUT_FIXTURE_PRICE)
            .await
            .map_err(|_| "Estimasi pesanan uji belum dapat dihitung.".to_string())?;
    let product_price = flash_price.unwrap_or(CHECKOUT_FIXTURE_PRICE);
    let voucher = if voucher_code.is_empty() {
        None
    } else {
        Some(preview_checkout_voucher(pool, voucher_code, product_price).await?)
    };
    let discounted = voucher
        .as_ref()
        .map(|value| value.final_amount)
        .unwrap_or(product_price);
    let fixed = payment_method_admin_fee(pool, method)
        .await
        .unwrap_or(CHECKOUT_FIXTURE_ADMIN_FEE as f64);
    let percent = payment_method_admin_percent(pool, method)
        .await
        .unwrap_or(0.0);
    let admin_fee = (fixed + (discounted as f64 * percent / 100.0).ceil()) as i64;
    let unique_code = payment_method_use_unique_code(pool, method)
        .await
        .unwrap_or(true);
    Ok(CheckoutQuote {
        product_price,
        admin_fee,
        discount_amount: voucher.as_ref().map(|value| value.discount_amount),
        voucher_code: voucher.map(|value| value.code),
        unique_code,
        flash_sale: flash_price.is_some(),
        total: discounted + admin_fee,
    })
}

fn checkout_discount_rows(code: Option<&str>, amount: Option<i64>) -> String {
    match (
        code.filter(|value| !value.is_empty()),
        amount.filter(|value| *value > 0),
    ) {
        (Some(code), Some(amount)) => format!(
            "<dt>Voucher diskon</dt><dd>{}</dd><dt>Potongan</dt><dd>Rp{}</dd>",
            html_escape(code),
            format_price(amount)
        ),
        _ => String::new(),
    }
}
fn checkout_unique_rows(amount: i64) -> String {
    if amount <= 0 {
        String::new()
    } else {
        format!("<dt>Kode unik</dt><dd>Rp{}</dd>", format_price(amount))
    }
}
fn checkout_unique_note(enabled: bool) -> &'static str {
    if enabled {
        "<p>Kode unik Rp100–Rp999 ditambahkan saat pesanan dibuat.</p>"
    } else {
        ""
    }
}
async fn preview_checkout_voucher(
    pool: &sqlx::PgPool,
    code: &str,
    price: i64,
) -> Result<crate::routes::vouchers::DiscountValidateResponse, String> {
    let (id, category_id, operator_id) = sqlx::query_as::<_, (Uuid, Option<Uuid>, Option<Uuid>)>(
        "SELECT id, category_id, operator_id FROM products WHERE code='CHECKOUT-TEST'",
    )
    .fetch_one(pool)
    .await
    .map_err(|_| "Voucher uji tidak dapat divalidasi.".to_string())?;
    let product_ctx = crate::routes::vouchers::DiscountProductContext {
        product_id: Some(id),
        category_id,
        operator_id,
    };
    match crate::routes::vouchers::validate_discount_code(pool, code, price, None, &product_ctx)
        .await
    {
        Ok(value) => Ok(value),
        Err(response) => {
            let body = axum::body::to_bytes(response.into_body(), 4096)
                .await
                .map_err(|_| "Voucher uji tidak dapat divalidasi.".to_string())?;
            let message = serde_json::from_slice::<serde_json::Value>(&body)
                .ok()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| "Voucher uji tidak dapat divalidasi.".into());
            Err(message)
        }
    }
}
fn checkout_form_with_voucher_error(
    status: StatusCode,
    form: &CheckoutPreviewForm,
    message: &str,
    quoted: &CheckoutQuote,
) -> Response {
    let key = form.key;
    let target = html_escape(form.target.trim());
    let whatsapp = html_escape(&form.whatsapp);
    let voucher = html_escape(&form.voucher_code);
    let total = format_price(quoted.total);
    let message = html_escape(message);
    checkout_html(status, "Checkout tamu uji", &format!("<p role='alert' tabindex='-1' autofocus>{message}</p><h2>Ringkasan pesanan uji</h2><dl><dt>Harga produk</dt><dd>Rp{}</dd><dt>Biaya admin</dt><dd>Rp{}</dd><dt>Estimasi total tanpa voucher</dt><dd><strong>Rp{total}</strong></dd></dl>{}<form method='post' action='/checkout'><input type='hidden' name='key' value='{key}'><input type='hidden' name='target' value='{target}'><input type='hidden' name='whatsapp' value='{whatsapp}'><label for='voucher'>Kode voucher diskon</label><input id='voucher' name='voucherCode' value='{voucher}' maxlength='64'><button name='action' value='review'>Tinjau ulang</button></form>", format_price(quoted.product_price), format_price(quoted.admin_fee), checkout_unique_note(quoted.unique_code)))
}
async fn checkout_failure_form(
    response: Response,
    form: &CheckoutPreviewForm,
    quoted: &CheckoutQuote,
) -> Response {
    let status = response.status();
    let has_voucher = !form.voucher_code.trim().is_empty();
    let body =
        if status == StatusCode::CONFLICT || (status == StatusCode::BAD_REQUEST && has_voucher) {
            axum::body::to_bytes(response.into_body(), 4096)
                .await
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        } else {
            None
        };
    let message = if status == StatusCode::CONFLICT {
        match body.as_ref().and_then(|body| body.pointer("/error/code")).and_then(serde_json::Value::as_str) {
            Some("IDEMPOTENCY_KEY_CONFLICT") => "Isian berbeda dari pengiriman sebelumnya. Kembalikan isian semula untuk melihat invoice yang sama.",
            Some("IDEMPOTENCY_IN_PROGRESS") => "Pesanan sedang diproses. Tunggu sebentar, lalu kirim ulang tanpa mengubah isian.",
            _ => "Checkout belum dapat dikonfirmasi. Coba lagi tanpa mengubah isian.",
        }
    } else if status == StatusCode::BAD_REQUEST
        && body
            .as_ref()
            .and_then(|body| body.get("message"))
            .and_then(serde_json::Value::as_str)
            == Some("Kuota voucher diskon sudah habis")
    {
        "Kuota voucher diskon sudah habis. Hapus kode voucher untuk melanjutkan tanpa diskon, lalu tinjau ulang pesanan."
    } else {
        "Checkout tidak berhasil. Periksa isian; jika hasil sebelumnya belum pasti, coba lagi dengan isian yang sama."
    };
    checkout_form(
        status,
        form.key,
        message,
        form.target.trim(),
        &form.whatsapp,
        &form.voucher_code,
        quoted,
    )
}

const CHECKOUT_FIXTURE_PRICE: i64 = 12_000;
const CHECKOUT_FIXTURE_ADMIN_FEE: i64 = 1_500;
const CHECKOUT_WHATSAPP_HINT: &str = "Gunakan nomor uji dengan 8–20 digit. Spasi boleh digunakan.";

fn checkout_form(
    status: StatusCode,
    key: Uuid,
    message: &str,
    target: &str,
    whatsapp: &str,
    voucher: &str,
    quoted: &CheckoutQuote,
) -> Response {
    checkout_form_with_error(
        status, key, message, target, whatsapp, None, voucher, quoted,
    )
}

fn checkout_form_with_error(
    status: StatusCode,
    key: Uuid,
    message: &str,
    target: &str,
    whatsapp: &str,
    invalid_field: Option<&str>,
    voucher: &str,
    quoted: &CheckoutQuote,
) -> Response {
    let target = html_escape(target);
    let whatsapp = html_escape(whatsapp);
    let invalid = " aria-invalid='true' aria-describedby='checkout-error' autofocus";
    let target_state = if invalid_field == Some("target") {
        invalid
    } else {
        ""
    };
    let whatsapp_state = if invalid_field == Some("whatsapp") {
        " aria-invalid='true' aria-describedby='checkout-error whatsapp-hint' autofocus"
    } else {
        " aria-describedby='whatsapp-hint'"
    };
    let amount = format_price(quoted.product_price);
    let admin_fee = format_price(quoted.admin_fee);
    let total = format_price(quoted.total);
    let error = if message.is_empty() {
        String::new()
    } else {
        let focus = if invalid_field.is_none() {
            " tabindex='-1' autofocus"
        } else {
            ""
        };
        format!(
            "<p id='checkout-error' role='alert'{focus}>{}</p>",
            html_escape(message)
        )
    };
    let voucher = html_escape(voucher);
    checkout_html(status, "Checkout tamu uji", &format!("{error}<h2>Ringkasan pesanan uji</h2><p>Produk uji · Transfer bank simulasi</p><dl><dt>Harga produk</dt><dd>Rp{amount}</dd><dt>Biaya admin</dt><dd>Rp{admin_fee}</dd><dt>Estimasi total</dt><dd><strong>Rp{total}</strong></dd></dl>{}<form method='post' action='/checkout' autocomplete='off'><input type='hidden' name='key' value='{key}'><label for='target'>Target</label><input id='target' name='target' value='{target}' required maxlength='120'{target_state}><label for='whatsapp'>WhatsApp uji</label><input id='whatsapp' name='whatsapp' type='tel' value='{whatsapp}' required maxlength='32'{whatsapp_state}><small id='whatsapp-hint'>{CHECKOUT_WHATSAPP_HINT}</small><label for='voucher'>Kode voucher diskon (opsional)</label><input id='voucher' name='voucherCode' value='{voucher}' maxlength='64'><button name='action' value='review'>Tinjau pesanan uji</button></form><p>Sudah punya invoice uji? <a href='/check-transaction'>Cek status invoice uji</a></p>", checkout_unique_note(quoted.unique_code)))
}

fn checkout_html(status: StatusCode, title: &'static str, content: &str) -> Response {
    (status, [("cache-control", "no-store"), ("referrer-policy", "same-origin"), ("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'")], axum::response::Html(format!("<!doctype html><html lang='id'><meta charset='utf-8'><meta name='viewport' content='width=device-width, initial-scale=1'><title>{title}</title><style>body{{font:1rem/1.5 system-ui;margin:1rem auto;padding:0 1rem;max-width:32rem}}form{{display:grid;gap:.5rem}}input,button{{font:inherit;padding:.5rem;min-width:0}}dd{{overflow-wrap:anywhere}}</style><main><h1>Checkout tamu uji</h1><p>Gunakan data sintetis saja.</p>{content}</main></html>"))).into_response()
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}

async fn seed_checkout_fixture(pool: &sqlx::PgPool) -> anyhow::Result<Uuid> {
    sqlx::raw_sql("INSERT INTO categories(slug,name) VALUES('checkout-game','Checkout Game');
        INSERT INTO operators(category_id,slug,name) SELECT id,'checkout-operator','Checkout Operator' FROM categories WHERE slug='checkout-game';
        INSERT INTO payment_categories(name,slug) VALUES('Fixture Bank','checkout-bank');
        INSERT INTO site_settings(key,value) VALUES('botProtectionEnabled','false') ON CONFLICT(key) DO UPDATE SET value=excluded.value;")
        .execute(pool).await?;
    sqlx::query("INSERT INTO products(code,name,operator_id,price_basic,status) SELECT 'CHECKOUT-TEST','Checkout Product',id,$1,true FROM operators WHERE slug='checkout-operator'")
        .bind(CHECKOUT_FIXTURE_PRICE).execute(pool).await?;
    Ok(sqlx::query_scalar("INSERT INTO payment_methods(name,category_id,admin_fee,use_unique_code) SELECT 'Fixture Transfer',id,$1,false FROM payment_categories WHERE slug='checkout-bank' RETURNING id")
        .bind(CHECKOUT_FIXTURE_ADMIN_FEE as f64).fetch_one(pool).await?)
}

fn payment_status_label(value: &str) -> &'static str {
    match value {
        "waiting_payment" => "Menunggu pembayaran",
        "paid" => "Sudah dibayar",
        "expired" => "Kedaluwarsa",
        "cancelled" => "Dibatalkan",
        _ => "Tidak diketahui",
    }
}

fn transaction_status_label(value: &str) -> &'static str {
    match value {
        "pending" => "Menunggu proses",
        "processing" => "Sedang diproses",
        "success" => "Berhasil",
        "failed" => "Gagal",
        "cancelled" => "Dibatalkan",
        _ => "Tidak diketahui",
    }
}

fn format_price(value: i64) -> String {
    let digits = value.max(0).to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index != 0 && (digits.len() - index) % 3 == 0 {
            formatted.push('.');
        }
        formatted.push(digit);
    }
    formatted
}

#[cfg(test)]
mod tests;
