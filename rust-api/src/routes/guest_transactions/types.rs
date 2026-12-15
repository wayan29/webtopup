use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct GuestTransactionsQuery {
    pub(super) page: Option<String>,
    pub(super) limit: Option<String>,
    pub(super) search: Option<String>,
    #[serde(rename = "paymentStatus")]
    pub(super) payment_status: Option<String>,
    #[serde(rename = "transactionStatus")]
    pub(super) transaction_status: Option<String>,
    #[serde(rename = "followUp")]
    pub(super) follow_up: Option<FollowUp>,
    #[serde(rename = "startDate")]
    pub(super) start_date: Option<String>,
    #[serde(rename = "endDate")]
    pub(super) end_date: Option<String>,
    pub(super) scope: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FollowUp {
    RefundMissing,
    RefundEvidence,
    ProviderCheck,
}

impl FollowUp {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::RefundMissing => "refund_missing",
            Self::RefundEvidence => "refund_evidence",
            Self::ProviderCheck => "provider_check",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckGuestTransactionPayload {
    pub(super) invoice_number: String,
    pub(super) whatsapp: String,
}

#[derive(Deserialize)]
pub struct GuestCancelPayload {
    pub(super) note: Option<String>,
}

#[derive(Deserialize)]
pub struct GuestConfirmPayload {
    pub(super) note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestCreatePayload {
    pub(super) product_code: Option<String>,
    pub(super) target: Option<String>,
    pub(super) server_id: Option<String>,
    pub(super) whatsapp: Option<String>,
    pub(super) email: Option<String>,
    pub(super) payment_method_id: Option<String>,
    pub(super) use_flash_sale: Option<bool>,
    pub(super) voucher_code: Option<String>,
    pub(super) turnstile_token: Option<String>,
}

#[derive(Deserialize)]
pub struct GuestStatusPayload {
    #[serde(rename = "transactionStatus")]
    pub(super) transaction_status: String,
    pub(super) note: Option<String>,
    #[serde(rename = "vendorTrxId")]
    pub(super) vendor_trx_id: Option<String>,
    pub(super) sn: Option<String>,
}

#[derive(Serialize)]
pub(super) struct GuestTransactionsResponse {
    pub(super) items: Vec<GuestTransactionItem>,
    pub(super) meta: GuestTransactionsMeta,
    pub(super) summary: GuestTransactionsSummary,
    #[serde(rename = "followUpCounts")]
    pub(super) follow_up_counts: super::follow_up::FollowUpCounts,
}

#[derive(Serialize)]
pub(super) struct GuestMutationResponse {
    pub(super) message: &'static str,
    pub(super) transaction: GuestTransactionItem,
}

#[derive(Serialize)]
pub(super) struct GuestTransactionsMeta {
    pub(super) page: i64,
    pub(super) limit: i64,
    pub(super) total: i64,
    #[serde(rename = "totalPages")]
    pub(super) total_pages: i64,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct GuestTransactionsSummary {
    pub(super) total: i64,
    #[serde(rename = "amountTotal")]
    pub(super) amount_total: i64,
    #[serde(rename = "waitingPayment")]
    pub(super) waiting_payment: i64,
    pub(super) paid: i64,
    pub(super) expired: i64,
    pub(super) cancelled: i64,
    pub(super) processing: i64,
    pub(super) success: i64,
    pub(super) failed: i64,
}

#[derive(Serialize)]
pub(super) struct GuestTransactionItem {
    #[serde(rename = "_id")]
    pub(super) id: String,
    #[serde(rename = "invoiceNumber")]
    pub(super) invoice_number: String,
    pub(super) target: String,
    pub(super) whatsapp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) email: Option<String>,
    pub(super) amount: i64,
    #[serde(rename = "adminFee")]
    pub(super) admin_fee: i64,
    #[serde(rename = "uniqueCode")]
    pub(super) unique_code: i64,
    #[serde(rename = "totalAmount")]
    pub(super) total_amount: i64,
    #[serde(rename = "paymentStatus")]
    pub(super) payment_status: String,
    #[serde(rename = "transactionStatus")]
    pub(super) transaction_status: String,
    #[serde(rename = "vendorTrxId", skip_serializing_if = "Option::is_none")]
    pub(super) vendor_trx_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) sn: Option<String>,
    #[serde(rename = "paidAt", skip_serializing_if = "Option::is_none")]
    pub(super) paid_at: Option<String>,
    #[serde(rename = "expiredAt")]
    pub(super) expired_at: String,
    #[serde(rename = "createdAt")]
    pub(super) created_at: String,
    #[serde(rename = "updatedAt")]
    pub(super) updated_at: String,
    #[serde(rename = "statusUpdatedAt", skip_serializing_if = "Option::is_none")]
    pub(super) status_updated_at: Option<String>,
    #[serde(rename = "statusUpdateNote", skip_serializing_if = "Option::is_none")]
    pub(super) status_update_note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) refund: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) product: Option<ProductBrief>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) user: Option<UserBrief>,
    #[serde(rename = "paymentMethod", skip_serializing_if = "Option::is_none")]
    pub(super) payment_method: Option<PaymentMethodBrief>,
    #[serde(rename = "statusUpdatedBy", skip_serializing_if = "Option::is_none")]
    pub(super) status_updated_by: Option<UserBrief>,
}

#[derive(Serialize)]
pub(super) struct ProductBrief {
    #[serde(rename = "_id")]
    pub(super) id: String,
    pub(super) name: String,
    pub(super) code: String,
    pub(super) category: String,
    pub(super) brand: String,
    #[serde(rename = "vendorName", skip_serializing_if = "Option::is_none")]
    pub(super) vendor_name: Option<String>,
}

#[derive(Serialize)]
pub(super) struct UserBrief {
    #[serde(rename = "_id")]
    pub(super) id: String,
    pub(super) name: String,
    pub(super) email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) role: Option<String>,
}

#[derive(Serialize)]
pub(super) struct PaymentMethodBrief {
    #[serde(rename = "_id")]
    pub(super) id: String,
    pub(super) name: String,
    #[serde(rename = "categoryName", skip_serializing_if = "Option::is_none")]
    pub(super) category_name: Option<String>,
    #[serde(rename = "accountName", skip_serializing_if = "Option::is_none")]
    pub(super) account_name: Option<String>,
    #[serde(rename = "accountNumber", skip_serializing_if = "Option::is_none")]
    pub(super) account_number: Option<String>,
}

#[derive(Serialize, serde::Deserialize)]
pub(super) struct GuestTransactionCheckItem {
    #[serde(rename = "invoiceNumber")]
    pub(super) invoice_number: String,
    pub(super) product: ProductCheckBrief,
    pub(super) target: String,
    #[serde(rename = "serverId", skip_serializing_if = "Option::is_none")]
    pub(super) server_id: Option<String>,
    pub(super) amount: i64,
    #[serde(rename = "adminFee")]
    pub(super) admin_fee: i64,
    #[serde(rename = "uniqueCode")]
    pub(super) unique_code: i64,
    #[serde(rename = "totalAmount")]
    pub(super) total_amount: i64,
    #[serde(
        rename = "baseAmount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) base_amount: Option<i64>,
    #[serde(
        rename = "discountVoucherCode",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) discount_voucher_code: Option<String>,
    #[serde(
        rename = "discountAmount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) discount_amount: Option<i64>,
    #[serde(rename = "paymentMethod")]
    pub(super) payment_method: PaymentMethodCheckBrief,
    #[serde(rename = "paymentStatus")]
    pub(super) payment_status: String,
    #[serde(rename = "transactionStatus")]
    pub(super) transaction_status: String,
    #[serde(rename = "expiredAt")]
    pub(super) expired_at: String,
    #[serde(rename = "createdAt")]
    pub(super) created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) sn: Option<String>,
}

#[derive(Serialize, serde::Deserialize)]
pub(super) struct ProductCheckBrief {
    pub(super) name: String,
}

#[derive(Serialize, serde::Deserialize)]
pub(super) struct PaymentMethodCheckBrief {
    pub(super) name: String,
    #[serde(rename = "accountNumber", skip_serializing_if = "Option::is_none")]
    pub(super) account_number: Option<String>,
    #[serde(rename = "accountName", skip_serializing_if = "Option::is_none")]
    pub(super) account_name: Option<String>,
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GuestCreatedTransaction {
    pub(super) invoice_number: String,
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GuestCreateResponse {
    pub(super) message: String,
    pub(super) transaction: GuestCreatedTransaction,
    pub(super) payment_info: GuestPaymentInfo,
}

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GuestPaymentInfo {
    pub(super) bank_name: String,
    pub(super) account_number: String,
    pub(super) account_name: String,
    pub(super) amount: i64,
    pub(super) admin_fee: i64,
    pub(super) unique_code: i64,
    pub(super) total_amount: i64,
    #[serde(
        rename = "baseAmount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) base_amount: Option<i64>,
    #[serde(
        rename = "discountVoucherCode",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) discount_voucher_code: Option<String>,
    #[serde(
        rename = "discountAmount",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub(super) discount_amount: Option<i64>,
    pub(super) expired_at: String,
}

#[derive(Serialize)]
pub(super) struct OwnedErrorResponse {
    pub(super) message: String,
}

#[cfg(test)]
mod public_contract_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn guest_lookup_requires_both_identity_fields_in_json() {
        assert!(serde_json::from_value::<CheckGuestTransactionPayload>(
            json!({"invoiceNumber":"INV1"})
        )
        .is_err());
        assert!(serde_json::from_value::<CheckGuestTransactionPayload>(
            json!({"whatsapp":"628123456789"})
        )
        .is_err());
        let payload: CheckGuestTransactionPayload =
            serde_json::from_value(json!({"invoiceNumber":"INV1","whatsapp":"628123456789"}))
                .unwrap();
        assert_eq!(payload.invoice_number, "INV1");
        assert_eq!(payload.whatsapp, "628123456789");
    }

    #[test]
    fn guest_lookup_exposes_only_ui_fields_even_when_source_has_internal_data() {
        let public = json!({
            "invoiceNumber":"INV1", "product":{"name":"Product"}, "target":"customer",
            "serverId":"server", "amount":10000, "adminFee":100, "uniqueCode":123,
            "totalAmount":10223, "paymentMethod":{"name":"Bank","accountNumber":"123","accountName":"Shop"},
            "paymentStatus":"paid", "transactionStatus":"success", "expiredAt":"expiry",
            "createdAt":"creation", "sn":"customer-token"
        });
        let mut internal = public.clone();
        for key in [
            "_id",
            "user",
            "email",
            "whatsapp",
            "vendorTrxId",
            "statusUpdateNote",
            "statusUpdatedBy",
            "statusUpdatedAt",
            "updatedAt",
            "__v",
            "snapshot",
        ] {
            internal[key] = json!("private");
        }
        internal["product"]["vendorName"] = json!("provider");
        internal["product"]["code"] = json!("provider-sku");
        internal["paymentMethod"]["category"] = json!("internal-category");
        let dto: GuestTransactionCheckItem = serde_json::from_value(internal).unwrap();
        assert_eq!(serde_json::to_value(dto).unwrap(), public);
    }

    #[test]
    fn historical_checkout_replay_is_projected_to_minimal_public_contract() {
        let payment = json!({"bankName":"Bank","accountNumber":"123","accountName":"Shop","amount":10000,"adminFee":100,"uniqueCode":123,"totalAmount":10223,"expiredAt":"expiry"});
        let old_response = json!({"message":"created","transaction":{"invoiceNumber":"INV1","_id":"internal-id","user":"member-id","email":"private@example.com","vendorTrxId":"provider-id","snapshot":{"vendorSku":"secret"}},"paymentInfo":payment});
        let dto: GuestCreateResponse = serde_json::from_value(old_response).unwrap();
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({"message":"created","transaction":{"invoiceNumber":"INV1"},"paymentInfo":payment})
        );
    }
}
