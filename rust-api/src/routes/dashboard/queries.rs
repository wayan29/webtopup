use sqlx::{Executor, PgPool, Postgres, Row};

use super::types::{
    DepositOpsSummary, PromoOpsSummary, ProviderOutboxOpsSummary, StuckOpsSummary,
    TransactionTodaySummary, VendorOpsSummary,
};

pub async fn ops_snapshot_queries(
    pool: &PgPool,
) -> (
    TransactionTodaySummary,
    DepositOpsSummary,
    VendorOpsSummary,
    StuckOpsSummary,
    PromoOpsSummary,
    ProviderOutboxOpsSummary,
) {
    let transactions_today = match sqlx::query(
        "SELECT COUNT(*)::bigint AS total, COUNT(*) FILTER (WHERE status='success')::bigint AS success, COUNT(*) FILTER (WHERE status IN ('pending','processing'))::bigint AS pending, COUNT(*) FILTER (WHERE status='failed')::bigint AS failed, COALESCE(SUM(amount) FILTER (WHERE status='success'),0)::bigint AS omset FROM financial_transactions WHERE created_at >= date_trunc('day', now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'",
    ).fetch_one(pool).await {
        Ok(row) => {
            let total: i64 = row.get("total");
            let success: i64 = row.get("success");
            TransactionTodaySummary { total, success, pending: row.get("pending"), failed: row.get("failed"), omset: row.get("omset"), success_rate: if total > 0 { ((success as f64 / total as f64) * 100.0).round() as i64 } else { 0 } }
        }
        Err(_) => TransactionTodaySummary::default(),
    };
    let deposits = sqlx::query("SELECT COUNT(*)::bigint AS pending, COALESCE(SUM(amount),0)::bigint AS amount, COALESCE(SUM(COALESCE(total_amount,amount)),0)::bigint AS total FROM deposits WHERE status='pending'")
        .fetch_one(pool).await.map(|row| DepositOpsSummary { pending: row.get("pending"), pending_amount_total: row.get("amount"), pending_transfer_total: row.get("total") }).unwrap_or_default();
    let vendors = sqlx::query("SELECT COUNT(*)::bigint AS total, COUNT(*) FILTER (WHERE status)::bigint AS active, COUNT(*) FILTER (WHERE NOT status)::bigint AS inactive, COUNT(*) FILTER (WHERE low_balance_threshold>0)::bigint AS low_balance FROM vendors")
        .fetch_one(pool).await.map(|row| VendorOpsSummary { total: row.get("total"), active: row.get("active"), inactive: row.get("inactive"), low_balance_configured: row.get("low_balance") }).unwrap_or_default();
    let stuck = sqlx::query_scalar::<_, i64>("SELECT COUNT(*)::bigint FROM financial_transactions WHERE status IN ('pending','processing') AND updated_at <= now()-interval '15 minutes'")
        .fetch_one(pool).await.unwrap_or(0);
    let provider_outbox = provider_outbox_ops_summary(pool).await;
    // Giveaway aggregates remain None until SQL has an authoritative giveaway entity and credit-event table.
    let promo = sqlx::query("SELECT COUNT(*) FILTER(WHERE kind='balance' AND NOT is_redeemed AND NOT is_archived AND created_at<=now()-interval '30 days')::bigint idle,COUNT(*) FILTER(WHERE kind='discount' AND NOT is_archived AND used_count<max_uses)::bigint discount_open,(SELECT COUNT(*)::bigint FROM content_flash_sales WHERE is_active AND start_date<=now() AND end_date>=now()) flash_live FROM vouchers")
        .fetch_one(pool).await.map(|row| PromoOpsSummary { idle_vouchers: row.get("idle"), discount_vouchers_open: row.get("discount_open"), flash_sales_live: row.get("flash_live"), ..PromoOpsSummary::default() }).unwrap_or_default();
    (
        transactions_today,
        deposits,
        vendors,
        StuckOpsSummary {
            threshold_minutes: 15,
            total: stuck,
        },
        promo,
        provider_outbox,
    )
}

pub async fn provider_outbox_ops_summary<'e, E>(executor: E) -> ProviderOutboxOpsSummary
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query(
        "SELECT COUNT(*)::bigint AS pending, CASE WHEN COUNT(*)=0 THEN NULL ELSE GREATEST(0, EXTRACT(EPOCH FROM now()-MIN(created_at)))::bigint END AS oldest_pending_age_seconds FROM provider_outbox WHERE state='pending'",
    )
    .fetch_one(executor)
    .await
    .map(|row| ProviderOutboxOpsSummary {
        pending: row.get("pending"),
        oldest_pending_age_seconds: row.get("oldest_pending_age_seconds"),
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{ops_snapshot_queries, provider_outbox_ops_summary};
    use sqlx::postgres::PgPoolOptions;
    use url::Url;

    fn disposable_database_url() -> String {
        let url = std::env::var("WEBTOPUP_OPS_SNAPSHOT_TEST_DATABASE_URL")
            .expect("explicit disposable PostgreSQL test URL is required");
        let parsed = Url::parse(&url).expect("test database URL must be a valid URL");
        let database = parsed.path().trim_start_matches('/');
        assert!(
            matches!(
                parsed.host_str(),
                Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
            ) && database.starts_with("webtopup_ci_"),
            "refusing non-loopback or non-disposable PostgreSQL test target"
        );
        url
    }

    #[tokio::test]
    #[ignore = "requires disposable loopback PostgreSQL URL migrated from repository SQL"]
    async fn provider_outbox_query_counts_pending_and_reports_oldest_age() {
        use uuid::Uuid;

        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&disposable_database_url())
            .await
            .expect("connect to migrated disposable PostgreSQL fixture");
        let mut tx = pool.begin().await.unwrap();
        let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_outbox")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            existing, 0,
            "fixture database must start with an empty outbox"
        );
        let prefix = format!("ops-snapshot-test-{}", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO provider_outbox(ref_id, payload, state, created_at) VALUES ($1, '{}'::jsonb, 'pending', now()-interval '120 seconds'), ($2, '{}'::jsonb, 'pending', now()-interval '30 seconds'), ($3, '{}'::jsonb, 'sent', now()-interval '600 seconds')",
        )
        .bind(format!("{prefix}-old"))
        .bind(format!("{prefix}-new"))
        .bind(format!("{prefix}-sent"))
        .execute(&mut *tx)
        .await
        .unwrap();

        let summary = provider_outbox_ops_summary(&mut *tx).await;
        assert_eq!(summary.pending, 2);
        let age = summary.oldest_pending_age_seconds.unwrap();
        assert!((120..125).contains(&age), "unexpected oldest age: {age}");

        tx.rollback().await.unwrap();
        pool.close().await;
    }

    #[tokio::test]
    #[ignore = "requires disposable loopback PostgreSQL URL migrated from repository SQL"]
    async fn provider_outbox_query_returns_no_age_when_empty() {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&disposable_database_url())
            .await
            .expect("connect to migrated disposable PostgreSQL fixture");
        let mut tx = pool.begin().await.unwrap();
        let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_outbox")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            existing, 0,
            "fixture database must start with an empty outbox"
        );
        let ref_id = format!("ops-snapshot-test-{}", uuid::Uuid::new_v4());
        sqlx::query(
            "INSERT INTO provider_outbox(ref_id, payload, state) VALUES ($1, '{}'::jsonb, 'sent')",
        )
        .bind(ref_id)
        .execute(&mut *tx)
        .await
        .unwrap();

        let summary = provider_outbox_ops_summary(&mut *tx).await;
        assert_eq!(summary.pending, 0);
        assert_eq!(summary.oldest_pending_age_seconds, None);

        tx.rollback().await.unwrap();
        pool.close().await;
    }

    #[tokio::test]
    #[ignore = "requires disposable loopback PostgreSQL URL migrated from repository SQL"]
    async fn provider_outbox_age_ignores_sent_rows_and_clamps_future_pending() {
        use uuid::Uuid;

        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(&disposable_database_url())
            .await
            .expect("connect to migrated disposable PostgreSQL fixture");
        let mut tx = pool.begin().await.unwrap();
        let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_outbox")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            existing, 0,
            "fixture database must start with an empty outbox"
        );

        let prefix = format!("ops-snapshot-edge-{}", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO provider_outbox(ref_id, payload, state, created_at) VALUES ($1, '{}'::jsonb, 'sent', now()-interval '30 days'), ($2, '{}'::jsonb, 'pending', now()+interval '30 seconds')",
        )
        .bind(format!("{prefix}-sent"))
        .bind(format!("{prefix}-future"))
        .execute(&mut *tx)
        .await
        .unwrap();

        let summary = provider_outbox_ops_summary(&mut *tx).await;
        assert_eq!(summary.pending, 1);
        assert_eq!(summary.oldest_pending_age_seconds, Some(0));

        tx.rollback().await.unwrap();
        pool.close().await;
    }

    #[tokio::test]
    #[ignore = "requires disposable loopback PostgreSQL URL migrated from repository SQL"]
    async fn missing_provider_outbox_uses_defaults_without_blocking_other_snapshot_queries() {
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&disposable_database_url())
            .await
            .expect("connect to migrated disposable PostgreSQL fixture");
        let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM provider_outbox")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(
            existing, 0,
            "fixture database must start with an empty outbox"
        );

        sqlx::query("ALTER TABLE provider_outbox RENAME TO provider_outbox_hidden_for_test")
            .execute(&pool)
            .await
            .unwrap();
        let snapshot = ops_snapshot_queries(&pool).await;
        sqlx::query("ALTER TABLE provider_outbox_hidden_for_test RENAME TO provider_outbox")
            .execute(&pool)
            .await
            .expect("restore fixture schema after snapshot fallback check");

        assert_eq!(snapshot.5.pending, 0);
        assert_eq!(snapshot.5.oldest_pending_age_seconds, None);
        assert_eq!(snapshot.0.total, 0);
        pool.close().await;
    }
}
