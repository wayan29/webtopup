use sqlx::{PgPool, Postgres, Transaction};

use super::validation::number_value;

pub(super) const POINTS_PER_TRANSACTION_KEY: &str = "points_per_transaction";
pub(super) const POINT_VALUE_RATE_KEY: &str = "point_value_rate";

/// Reads a numeric site setting without requiring client-side JSONB decoding:
/// `value #>> '{}'` renders the stored JSON scalar as text.
pub(super) async fn site_setting_i64(
    pool: &PgPool,
    key: &str,
    fallback: i64,
) -> Result<i64, sqlx::Error> {
    let stored: Option<String> =
        sqlx::query_scalar("SELECT value #>> '{}' FROM site_settings WHERE key = $1")
            .bind(key)
            .fetch_optional(pool)
            .await?;
    Ok(stored
        .as_deref()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        .and_then(|value| number_value(value))
        .unwrap_or(fallback))
}

/// Last-write-wins numeric upsert; the site_settings row revision advances on update.
pub(super) async fn upsert_points_setting(
    tx: &mut Transaction<'_, Postgres>,
    key: &str,
    value: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO site_settings (key, value, revision, updated_at) \
         VALUES ($1, to_jsonb($2::bigint), 1, now()) \
         ON CONFLICT (key) DO UPDATE \
         SET value = EXCLUDED.value, revision = site_settings.revision + 1, updated_at = now()",
    )
    .bind(key)
    .bind(value)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// `users.points` is the authoritative balance; missing rows read as zero.
pub(super) async fn user_points(pool: &PgPool, user_id: uuid::Uuid) -> Result<i64, sqlx::Error> {
    let points: Option<i64> = sqlx::query_scalar("SELECT points FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(points.unwrap_or_default())
}

/// Ledger sum for one transaction type, optionally scoped to a user_ref.
/// `absolute` mirrors the Mongo `$sum: { $abs: "$points" }` redemption totals.
pub(super) async fn sum_points(
    pool: &PgPool,
    user_ref: Option<&str>,
    transaction_type: &str,
    absolute: bool,
) -> Result<i64, sqlx::Error> {
    // PostgreSQL returns numeric from SUM(bigint); convert the total to the API's i64.
    let total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(CASE WHEN $3::boolean THEN ABS(points::numeric) ELSE points END), 0)::bigint \
         FROM point_ledger WHERE transaction_type = $1::text \
         AND ($2::text IS NULL OR user_ref = $2::text)",
    )
        .bind(transaction_type)
        .bind(user_ref)
        .bind(absolute)
        .fetch_one(pool)
        .await?;
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "requires TEST_DATABASE_URL pointing to an isolated PostgreSQL database"]
    async fn ledger_totals_decode_bigint_sums_for_empty_and_populated_ledgers() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL"))
            .await
            .unwrap();
        sqlx::query(
            "CREATE TEMP TABLE point_ledger (user_ref text, points bigint, transaction_type text)",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(sum_points(&pool, None, "earn", false).await.unwrap(), 0);
        assert_eq!(sum_points(&pool, None, "redeem", true).await.unwrap(), 0);
        sqlx::query("INSERT INTO point_ledger VALUES ('a', 3000000000, 'earn'), ('b', 7, 'earn'), ('a', -20, 'redeem'), ('a', 3, 'redeem')")
            .execute(&pool).await.unwrap();
        assert_eq!(
            sum_points(&pool, None, "earn", false).await.unwrap(),
            3000000007
        );
        assert_eq!(
            sum_points(&pool, Some("a"), "earn", false).await.unwrap(),
            3000000000
        );
        assert_eq!(sum_points(&pool, None, "redeem", true).await.unwrap(), 23);
        pool.close().await;
    }
}
