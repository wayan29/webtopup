use serde::Serialize;

// Shared by the list, pagination count, and global follow-up counters.
pub(super) const CASES: &str = "WITH cases AS (
    SELECT g.id, refund.payload AS refund,
        CASE
            WHEN refund.payload IS NOT NULL AND NULLIF(btrim(refund.payload->>'bankReference'),'') IS NULL
                AND refund.payload->'transferProof' IS NULL THEN 'refund_evidence'
            WHEN g.payment_status='paid' AND g.transaction_status='failed' AND refund.payload IS NULL THEN 'refund_missing'
            WHEN g.payment_status='paid' AND g.transaction_status IN ('pending','processing')
                AND (o.state='ambiguous' OR g.paid_at <= now() - interval '15 minutes') THEN 'provider_check'
        END AS follow_up
    FROM guest_transactions g
    LEFT JOIN provider_outbox o ON o.ref_id=g.invoice_number AND o.payload->>'guestTransactionId'=g.id::text
    LEFT JOIN LATERAL (
        SELECT payload FROM guest_transaction_status_events
        WHERE transaction_id=g.id AND payload->>'source'='manual_bank_refund'
        ORDER BY created_at,id LIMIT 1
    ) refund ON true
)";

pub(super) const FILTER: &str = "WHERE ($1='' OR gt.invoice_number ILIKE '%'||$1||'%' OR gt.target ILIKE '%'||$1||'%' OR gt.whatsapp ILIKE '%'||$1||'%' OR p.name ILIKE '%'||$1||'%')
    AND ($2::text IS NULL OR gt.payment_status=$2)
    AND ($3::text IS NULL OR gt.transaction_status=$3)
    AND ($4::text IS NULL OR c.follow_up=$4)";

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub(super) struct FollowUpCounts {
    refund_missing: i64,
    refund_evidence: i64,
    provider_check: i64,
}

pub(super) async fn counts(pool: &sqlx::PgPool) -> Result<FollowUpCounts, sqlx::Error> {
    sqlx::query_as(&format!(
        "{CASES} SELECT
        count(*) FILTER (WHERE follow_up='refund_missing') AS refund_missing,
        count(*) FILTER (WHERE follow_up='refund_evidence') AS refund_evidence,
        count(*) FILTER (WHERE follow_up='provider_check') AS provider_check
        FROM cases"
    ))
    .fetch_one(pool)
    .await
}
