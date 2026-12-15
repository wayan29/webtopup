use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::header,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    routes::auth::require_trusted_step_up_group, security::require_sql_permission, state::AppState,
};

use super::{internal_error, status_message};

const MAX_PROOF_BYTES: usize = 3 * 1024 * 1024;
pub(crate) const MAX_REFUND_JSON_BYTES: usize = 4 * 1024 * 1024 + 4096;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GuestRefundPayload {
    #[serde(default)]
    bank_reference: String,
    transferred_at: DateTime<Utc>,
    #[serde(default)]
    complete_evidence: bool,
    transfer_proof: Option<String>,
    #[serde(default)]
    bank_statement_checked: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RefundAttachmentPayload {
    transfer_proof: String,
    bank_statement_checked: bool,
}

pub(crate) async fn record_refund(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<GuestRefundPayload>,
) -> Response {
    let actor = match require_sql_permission(&headers, &state, "processManualTransaction").await {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    if let Err(response) = require_trusted_step_up_group(&headers, "finance.refund") {
        return response;
    }
    let reference = payload.bank_reference.trim();
    if reference.len() > 128 || reference.chars().any(char::is_control) {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Referensi transfer bank maksimal 128 byte",
        );
    }
    if payload.transfer_proof.is_some() {
        if !payload.complete_evidence || !reference.is_empty() || !payload.bank_statement_checked {
            return status_message(
                StatusCode::BAD_REQUEST,
                "Untuk unggahan tanpa referensi, konfirmasi pencocokan dengan mutasi bank",
            );
        }
    } else if reference.is_empty() {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Isi referensi transfer bank atau unggah bukti refund lama",
        );
    }
    let now = Utc::now();
    if payload.transferred_at > now {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Waktu transfer refund tidak boleh di masa depan",
        );
    }
    let proof = match payload.transfer_proof {
        Some(encoded) => match validate_proof(encoded).await {
            Ok(proof) => Some(proof),
            Err(response) => return response,
        },
        None => None,
    };
    let Ok(mut tx) = state.pg_pool.begin().await else {
        return internal_error();
    };
    let invoice = sqlx::query_as::<_, (String, String, i64, Option<DateTime<Utc>>)>(
        "SELECT payment_status,transaction_status,total_amount,paid_at FROM guest_transactions WHERE id=$1 FOR UPDATE",
    ).bind(id).fetch_optional(&mut *tx).await;
    let (payment, fulfillment, total, paid_at) = match invoice {
        Ok(Some(row)) => row,
        Ok(None) => {
            return status_message(StatusCode::NOT_FOUND, "Transaksi guest tidak ditemukan")
        }
        Err(_) => return internal_error(),
    };
    let existing = sqlx::query_as::<_, (Uuid, serde_json::Value)>(
        "SELECT id,payload FROM guest_transaction_status_events WHERE transaction_id=$1 AND payload->>'source'='manual_bank_refund' ORDER BY created_at,id LIMIT 1 FOR UPDATE",
    ).bind(id).fetch_optional(&mut *tx).await;
    let transferred_at = payload.transferred_at.to_rfc3339();
    let existing = match existing {
        Ok(Some((_, refund)))
            if match &proof {
                Some((digest, _)) => refund["transferProof"]["sha256"] == *digest,
                None => refund["bankReference"] == reference,
            } && refund["transferredAt"] == transferred_at
                && refund.get("evidenceCompletedAt").is_some() == payload.complete_evidence =>
        {
            return Json(json!({"refund":refund})).into_response();
        }
        Ok(Some((event_id, refund)))
            if payload.complete_evidence
                && refund["evidence"] == "reported_by_user"
                && refund.get("evidenceCompletedAt").is_none()
                && refund["bankReference"]
                    .as_str()
                    .is_none_or(|value| value.trim().is_empty()) =>
        {
            Some((event_id, refund))
        }
        Ok(Some(_)) => {
            return status_message(
                StatusCode::CONFLICT,
                "Refund invoice ini sudah tercatat atau dilaporkan",
            )
        }
        Ok(None) if payload.complete_evidence => {
            return status_message(StatusCode::CONFLICT, "Catatan refund lama tidak ditemukan")
        }
        Ok(None) => None,
        Err(_) => return internal_error(),
    };
    if let Some((event_id, mut refund)) = existing {
        if refund["amount"]
            .as_i64()
            .is_none_or(|amount| amount <= 0 || amount != total)
        {
            return status_message(
                StatusCode::CONFLICT,
                "Nominal refund lama tidak cocok dengan total invoice",
            );
        }
        if paid_at.is_some_and(|paid| payload.transferred_at < paid) {
            return status_message(
                StatusCode::BAD_REQUEST,
                "Waktu transfer refund tidak boleh sebelum pembayaran dikonfirmasi",
            );
        }
        let before = refund.clone();
        if let Some((digest, image)) = proof {
            refund["transferProof"] = match store_proof(&mut tx, event_id, digest, image).await {
                Ok(metadata) => metadata,
                Err(response) => return response,
            };
        } else {
            refund["bankReference"] = json!(reference);
        }
        refund["transferredAt"] = json!(transferred_at);
        refund["evidenceCompletedAt"] = json!(now.to_rfc3339());
        refund["evidenceCompletedBy"] = json!({"id":actor.id,"email":actor.email});
        if sqlx::query("UPDATE guest_transaction_status_events SET payload=$2 WHERE id=$1")
            .bind(event_id).bind(&refund).execute(&mut *tx).await.is_err()
            || sqlx::query("INSERT INTO audit_events(actor,action,outcome,correlation,payload) VALUES($1,'guest_refund_evidence_completed','success',$2,$3)")
                .bind(actor.id.to_string()).bind(event_id.to_string())
                .bind(json!({"transactionId":id,"refundEventId":event_id,"before":before,"after":refund}))
                .execute(&mut *tx).await.is_err()
            || tx.commit().await.is_err() {
            return internal_error();
        }
        return Json(json!({"refund":refund})).into_response();
    }
    if payment != "paid" || fulfillment != "failed" || total <= 0 || paid_at.is_none() {
        return status_message(
            StatusCode::CONFLICT,
            "Refund hanya dapat dicatat untuk pesanan guest lunas yang gagal",
        );
    }
    if paid_at.is_some_and(|paid| payload.transferred_at < paid) {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Waktu transfer refund tidak boleh sebelum pembayaran dikonfirmasi",
        );
    }
    let refund = json!({
        "source":"manual_bank_refund", "amount":total, "currency":"IDR",
        "evidence":"recorded_by_staff", "bankReference":reference,
        "transferredAt":transferred_at, "recordedAt":now.to_rfc3339(),
        "recordedBy":{"id":actor.id,"email":actor.email},
    });
    if sqlx::query("INSERT INTO guest_transaction_status_events(transaction_id,status,payload) VALUES($1,'failed',$2)")
        .bind(id).bind(&refund).execute(&mut *tx).await.is_err() || tx.commit().await.is_err() {
        return internal_error();
    }
    Json(json!({"refund":refund})).into_response()
}

pub(crate) async fn attach_refund_proof(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(payload): Json<RefundAttachmentPayload>,
) -> Response {
    let actor = match require_sql_permission(&headers, &state, "processManualTransaction").await {
        Ok(actor) => actor,
        Err(response) => return response,
    };
    if let Err(response) = require_trusted_step_up_group(&headers, "finance.refund") {
        return response;
    }
    if !payload.bank_statement_checked {
        return status_message(
            StatusCode::BAD_REQUEST,
            "Konfirmasi pencocokan dengan mutasi bank",
        );
    }
    let (digest, image) = match validate_proof(payload.transfer_proof).await {
        Ok(proof) => proof,
        Err(response) => return response,
    };
    let Ok(mut tx) = state.pg_pool.begin().await else {
        return internal_error();
    };
    let existing = sqlx::query_as::<_, (Uuid, serde_json::Value)>(
        "SELECT id,payload FROM guest_transaction_status_events WHERE transaction_id=$1 AND payload->>'source'='manual_bank_refund' ORDER BY created_at,id LIMIT 1 FOR UPDATE",
    ).bind(id).fetch_optional(&mut *tx).await;
    let (event_id, mut refund) = match existing {
        Ok(Some(row)) => row,
        Ok(None) => return status_message(StatusCode::NOT_FOUND, "Catatan refund tidak ditemukan"),
        Err(_) => return internal_error(),
    };
    if refund["bankReference"]
        .as_str()
        .is_none_or(|reference| reference.trim().is_empty())
        || refund["transferredAt"]
            .as_str()
            .is_none_or(|time| time.is_empty())
    {
        return status_message(
            StatusCode::CONFLICT,
            "Lengkapi bukti refund terlebih dahulu",
        );
    }
    if let Some(saved) = refund.get("transferProof") {
        return if saved["sha256"] == digest {
            Json(json!({"refund":refund})).into_response()
        } else {
            status_message(
                StatusCode::CONFLICT,
                "Lampiran bukti refund sudah tersimpan",
            )
        };
    }
    let mut metadata = match store_proof(&mut tx, event_id, digest, image).await {
        Ok(metadata) => metadata,
        Err(response) => return response,
    };
    metadata["attachedAt"] = json!(Utc::now().to_rfc3339());
    metadata["attachedBy"] = json!({"id":actor.id,"email":actor.email});
    refund["transferProof"] = metadata;
    if sqlx::query("UPDATE guest_transaction_status_events SET payload=$2 WHERE id=$1")
        .bind(event_id).bind(&refund).execute(&mut *tx).await.is_err()
        || sqlx::query("INSERT INTO audit_events(actor,action,outcome,correlation,payload) VALUES($1,'guest_refund_proof_attached','success',$2,$3)")
            .bind(actor.id.to_string()).bind(event_id.to_string())
            .bind(json!({"transactionId":id,"refundEventId":event_id,"transferProof":refund["transferProof"]}))
            .execute(&mut *tx).await.is_err()
        || tx.commit().await.is_err() {
        return internal_error();
    }
    Json(json!({"refund":refund})).into_response()
}

async fn store_proof(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    event_id: Uuid,
    digest: String,
    image: crate::routes::uploads::policy::CanonicalImage,
) -> Result<serde_json::Value, Response> {
    let content_type = image.format.content_type();
    sqlx::query("INSERT INTO guest_refund_transfer_proofs (refund_event_id, content_type, image) VALUES ($1,$2,$3)")
        .bind(event_id).bind(content_type).bind(image.bytes).execute(&mut **tx).await
        .map_err(|_| internal_error())?;
    Ok(json!({"sha256":digest,"contentType":content_type,"bankStatementChecked":true}))
}

async fn validate_proof(
    encoded: String,
) -> Result<(String, crate::routes::uploads::policy::CanonicalImage), Response> {
    let invalid = || {
        status_message(
            StatusCode::BAD_REQUEST,
            "Bukti harus berupa gambar JPG, PNG, atau WebP yang valid (maksimal 3 MiB)",
        )
    };
    if encoded.len() > MAX_PROOF_BYTES / 3 * 4 {
        return Err(invalid());
    }
    tokio::task::spawn_blocking(move || {
        let raw = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let digest = format!("{:x}", Sha256::digest(&raw));
        let image = crate::routes::uploads::policy::validate_and_reencode_image(&raw)
            .map_err(|error| status_message(StatusCode::BAD_REQUEST, error.message()))?;
        Ok((digest, image))
    })
    .await
    .map_err(|_| internal_error())?
}

pub(crate) async fn download_refund_proof(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(response) =
        require_sql_permission(&headers, &state, "processManualTransaction").await
    {
        return response;
    }
    if let Err(response) = require_trusted_step_up_group(&headers, "finance.refund") {
        return response;
    }
    let proof = sqlx::query_as::<_, (String, Vec<u8>)>(
        "SELECT p.content_type,p.image FROM guest_refund_transfer_proofs p JOIN guest_transaction_status_events e ON e.id=p.refund_event_id WHERE e.transaction_id=$1 AND e.payload->>'source'='manual_bank_refund' ORDER BY e.created_at,e.id LIMIT 1",
    ).bind(id).fetch_optional(&state.pg_pool).await;
    match proof {
        Ok(Some((content_type, bytes))) => {
            let name = match content_type.as_str() {
                "image/jpeg" => "attachment; filename=bukti-refund.jpg",
                "image/png" => "attachment; filename=bukti-refund.png",
                "image/webp" => "attachment; filename=bukti-refund.webp",
                _ => return internal_error(),
            };
            (
                [
                    (header::CONTENT_TYPE, content_type.as_str()),
                    (header::CONTENT_DISPOSITION, name),
                    (header::CACHE_CONTROL, "private, no-store"),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                ],
                bytes,
            )
                .into_response()
        }
        Ok(None) => status_message(
            StatusCode::NOT_FOUND,
            "Lampiran bukti refund tidak ditemukan",
        ),
        Err(_) => internal_error(),
    }
}
