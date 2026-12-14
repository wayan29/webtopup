use serde::Serialize;

use crate::security::ProxyContextResponse;

#[derive(Serialize)]
pub struct OpsSnapshotResponse {
    pub ok: bool,
    pub service: &'static str,
    pub api_prefix: &'static str,
    pub generated_at: String,
    pub source: &'static str,
    pub user: Option<ProxyContextResponse>,
    pub transactions_today: TransactionTodaySummary,
    pub deposits: DepositOpsSummary,
    pub vendors: VendorOpsSummary,
    pub stuck: StuckOpsSummary,
    pub promo: PromoOpsSummary,
    pub provider_outbox: ProviderOutboxOpsSummary,
}

#[derive(Default, Serialize)]
pub struct ProviderOutboxOpsSummary {
    pub pending: i64,
    pub oldest_pending_age_seconds: Option<i64>,
}

#[derive(Default, Serialize)]
pub struct PromoOpsSummary {
    /// Active balance vouchers idle >30 days (not redeemed, not archived).
    pub idle_vouchers: i64,
    /// Unavailable until a SQL balance-giveaway entity and credit-event contract exist.
    pub giveaways_total: Option<i64>,
    pub giveaways_amount_total: Option<i64>,
    pub giveaways_available: bool,
    /// Live flash sales currently in window.
    pub flash_sales_live: i64,
    /// Discount vouchers with remaining slots.
    pub discount_vouchers_open: i64,
}

#[derive(Default, Serialize)]
pub struct TransactionTodaySummary {
    pub total: i64,
    pub success: i64,
    pub pending: i64,
    pub failed: i64,
    pub omset: i64,
    pub success_rate: i64,
}

#[derive(Default, Serialize)]
pub struct DepositOpsSummary {
    pub pending: i64,
    pub pending_amount_total: i64,
    pub pending_transfer_total: i64,
}

#[derive(Default, Serialize)]
pub struct VendorOpsSummary {
    pub total: i64,
    pub active: i64,
    pub inactive: i64,
    pub low_balance_configured: i64,
}

#[derive(Default, Serialize)]
pub struct StuckOpsSummary {
    pub threshold_minutes: i64,
    pub total: i64,
}

#[cfg(test)]
mod tests {
    use super::ProviderOutboxOpsSummary;
    use serde_json::json;

    #[test]
    fn provider_outbox_snapshot_exposes_only_pending_count_and_age() {
        let snapshot = serde_json::to_value(ProviderOutboxOpsSummary {
            pending: 8,
            oldest_pending_age_seconds: Some(5_184_000),
        })
        .unwrap();

        assert_eq!(snapshot["pending"].as_i64(), Some(8));
        assert_eq!(
            snapshot["oldest_pending_age_seconds"].as_i64(),
            Some(5_184_000)
        );
        assert_eq!(
            snapshot,
            json!({
                "pending": 8,
                "oldest_pending_age_seconds": 5_184_000,
            })
        );
    }

    #[test]
    fn empty_provider_outbox_snapshot_has_no_oldest_age() {
        let snapshot = serde_json::to_value(ProviderOutboxOpsSummary::default()).unwrap();

        assert!(snapshot["oldest_pending_age_seconds"].is_null());
        assert_eq!(
            snapshot,
            json!({
                "pending": 0,
                "oldest_pending_age_seconds": null,
            })
        );
    }
}
