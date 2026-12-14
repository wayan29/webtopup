use serde_json::Value;
use sqlx::PgPool;

pub async fn setting_string(pool: &PgPool, key: &str) -> Result<String, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, String>("SELECT value FROM webhook_settings WHERE key=$1")
            .bind(key)
            .fetch_optional(pool)
            .await?
            .unwrap_or_default(),
    )
}
pub async fn upsert_setting(pool: &PgPool, key: &str, value: String) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO webhook_settings(key,value) VALUES($1,$2) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value").bind(key).bind(value).execute(pool).await?;
    Ok(())
}
pub(super) async fn tokovoucher_credentials(
    pool: &PgPool,
) -> Result<(String, String, String), sqlx::Error> {
    let vendor = sqlx::query_as::<_, (Value, String)>(
        "SELECT config,api_base_url FROM vendors WHERE lower(name) LIKE '%tokovoucher%' AND status=true ORDER BY name LIMIT 1",
    )
    .fetch_optional(pool)
    .await?
    .unwrap_or_default();
    let (config, base_url) = vendor;
    let open = |field| {
        let value = config.get(field)?.as_str()?;
        crate::services::seller_secrets::open("tokovoucher", field, value)
            .ok()
            .filter(|value| !value.trim().is_empty())
    };
    Ok((
        open("memberCode")
            .or_else(|| open("apiKey"))
            .unwrap_or_default(),
        open("secret").unwrap_or_default(),
        base_url,
    ))
}
pub async fn tokovoucher_credentials_configured(pool: &PgPool) -> Result<bool, sqlx::Error> {
    let (member, secret, _) = tokovoucher_credentials(pool).await?;
    Ok(!member.is_empty() && !secret.is_empty())
}
