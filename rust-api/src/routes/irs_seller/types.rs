use serde::Serialize;
use serde_json::Value;
use sqlx::Row;
use subtle::ConstantTimeEq;

const MAX_FORMATTER_MARKER_BYTES: usize = 80;
pub(super) fn validated_irs_formatter(
    value: Option<&Value>,
) -> Result<Option<Value>, &'static str> {
    let Some(value) = value else { return Ok(None) };
    let Value::Object(map) = value else {
        return Err("formatter must be an object");
    };
    if map.keys().any(|key| key != "sn") {
        return Err("only sn markers are allowed");
    }
    let Some(sn) = map.get("sn") else {
        return Ok(Some(serde_json::json!({"sn":{"start":"","end":""}})));
    };
    let Value::Object(sn) = sn else {
        return Err("sn must be an object");
    };
    if sn.keys().any(|key| key != "start" && key != "end") {
        return Err("only sn.start and sn.end are allowed");
    }
    let marker = |k: &str| -> Result<String, &'static str> {
        match sn.get(k) {
            None => Ok(String::new()),
            Some(Value::String(v)) if v.len() <= MAX_FORMATTER_MARKER_BYTES => Ok(v.clone()),
            Some(Value::String(_)) => Err("sn markers must be at most 80 bytes"),
            _ => Err("sn markers must be strings"),
        }
    };
    Ok(Some(
        serde_json::json!({"sn":{"start":marker("start")?,"end":marker("end")?}}),
    ))
}
pub(super) fn constant_time_required_match(
    payload: Option<&Value>,
    config: &Value,
    aliases: &[&str],
    key: &str,
) -> bool {
    let expected = config.get(key).and_then(Value::as_str).unwrap_or("");
    if expected.is_empty() {
        return false;
    }
    let Some(payload) = payload else { return false };
    let Some(provided) = text_value(payload, aliases) else {
        return false;
    };
    expected.len() == provided.len() && bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
}
pub(super) fn irs_admin_order_item_sql(r: &sqlx::postgres::PgRow) -> IrsAdminOrderItem {
    let s: Value = r.try_get("snapshot").unwrap_or_default();
    let v: Value = r.try_get("response").unwrap_or_default();
    let get = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .or_else(|| s.get(k).and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned()
    };
    IrsAdminOrderItem {
        id: r.try_get("id").unwrap_or_default(),
        ref_id: r.try_get("reference_id").unwrap_or_default(),
        internal_ref_id: get("internalRefId"),
        irs_code: get("irsCode").if_empty_owned(r.try_get("buyer_sku_code").unwrap_or_default()),
        target: r.try_get("customer_no").unwrap_or_default(),
        status: r.try_get("status").unwrap_or_default(),
        status_code: get("statusCode"),
        message: v
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        sn: v
            .get("sn")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        vendor_trx_id: r.try_get("vendor_reference").unwrap_or_default(),
        request_ip: s
            .get("requestIp")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        created_at: r
            .try_get::<chrono::DateTime<chrono::Utc>, _>("created_at")
            .map(|v| v.to_rfc3339())
            .unwrap_or_default(),
        updated_at: r
            .try_get::<chrono::DateTime<chrono::Utc>, _>("updated_at")
            .map(|v| v.to_rfc3339())
            .unwrap_or_default(),
    }
}
pub(super) fn irs_log_item_sql(r: &sqlx::postgres::PgRow) -> IrsLogItem {
    IrsLogItem {
        id: r.try_get("id").unwrap_or_default(),
        timestamp: r
            .try_get::<chrono::DateTime<chrono::Utc>, _>("created_at")
            .map(|v| v.to_rfc3339())
            .unwrap_or_default(),
        event: r
            .try_get::<String, _>("event")
            .unwrap_or_else(|_| "request".into()),
        ref_id: r.try_get("reference_id").unwrap_or_default(),
        status: r.try_get("status").unwrap_or_default(),
        message: r.try_get("message").unwrap_or_default(),
        verified: r.try_get("verified").unwrap_or(false),
        request_ip: r.try_get("request_ip").unwrap_or_default(),
    }
}
trait OwnedFallback {
    fn if_empty_owned(self, fallback: String) -> String;
}
impl OwnedFallback for String {
    fn if_empty_owned(self, fallback: String) -> String {
        if self.is_empty() {
            fallback
        } else {
            self
        }
    }
}
#[derive(Serialize)]
pub(super) struct IrsSettingsResponse {
    pub(super) configured: bool,
    pub(super) ready: bool,
    pub(super) enabled: bool,
    #[serde(rename = "merchantId")]
    pub(super) merchant_id: String,
    #[serde(rename = "passwordConfigured")]
    pub(super) password_configured: bool,
    #[serde(rename = "pinConfigured")]
    pub(super) pin_configured: bool,
    #[serde(rename = "secretConfigured")]
    pub(super) secret_configured: bool,
    #[serde(rename = "endpointUrl")]
    pub(super) endpoint_url: String,
    #[serde(rename = "allowedIps")]
    pub(super) allowed_ips: Vec<String>,
    #[serde(rename = "sellerMarginFlat")]
    pub(super) seller_margin_flat: i64,
    #[serde(rename = "callbackEnabled")]
    pub(super) callback_enabled: bool,
    #[serde(rename = "callbackUrl")]
    pub(super) callback_url: String,
    #[serde(rename = "prepaidEndpointPath")]
    pub(super) prepaid_endpoint_path: String,
    #[serde(rename = "mappingSummary")]
    pub(super) mapping_summary: IrsMappingSummary,
    pub(super) formatter: IrsFormatterMarkers,
}
#[derive(Serialize)]
pub(super) struct IrsFormatterMarkers {
    pub(super) sn: IrsFormatterSnMarkers,
}
#[derive(Serialize)]
pub(super) struct IrsFormatterSnMarkers {
    pub(super) start: String,
    pub(super) end: String,
}
#[derive(Serialize)]
pub(super) struct IrsMappingSummary {
    pub(super) active: i64,
}
#[derive(Serialize)]
pub(super) struct IrsAdminOrdersResponse {
    pub(super) items: Vec<IrsAdminOrderItem>,
}
#[derive(Serialize)]
pub(super) struct IrsAdminOrderItem {
    pub(super) id: String,
    #[serde(rename = "refId")]
    pub(super) ref_id: String,
    #[serde(rename = "internalRefId")]
    pub(super) internal_ref_id: String,
    #[serde(rename = "irsCode")]
    pub(super) irs_code: String,
    pub(super) target: String,
    pub(super) status: String,
    #[serde(rename = "statusCode")]
    pub(super) status_code: String,
    pub(super) message: String,
    pub(super) sn: String,
    #[serde(rename = "vendorTrxId")]
    pub(super) vendor_trx_id: String,
    #[serde(rename = "requestIp")]
    pub(super) request_ip: String,
    #[serde(rename = "createdAt")]
    pub(super) created_at: String,
    #[serde(rename = "updatedAt")]
    pub(super) updated_at: String,
}
#[derive(Serialize)]
pub(super) struct IrsLogItem {
    pub(super) id: String,
    pub(super) timestamp: String,
    pub(super) event: String,
    #[serde(rename = "refId")]
    pub(super) ref_id: String,
    pub(super) status: String,
    pub(super) message: String,
    pub(super) verified: bool,
    #[serde(rename = "requestIp")]
    pub(super) request_ip: String,
}
pub(super) fn text_value(p: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| {
        p.get(*k)
            .and_then(|v| match v {
                Value::String(s) => Some(s.trim().to_owned()),
                Value::Number(n) => Some(n.to_string()),
                Value::Bool(b) => Some(b.to_string()),
                _ => None,
            })
            .filter(|v| !v.is_empty())
    })
}
pub(super) fn bool_value(p: &Value, k: &str) -> Option<bool> {
    p.get(k).and_then(|v| match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.trim() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    })
}
pub(super) fn i64_value(p: &Value, k: &str) -> Option<i64> {
    p.get(k).and_then(|v| match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}
fn text_json(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
    .filter(|s| !s.is_empty())
}
pub(super) fn string_list_value(p: &Value, k: &str) -> Option<Vec<String>> {
    match p.get(k)? {
        Value::Array(a) => Some(a.iter().filter_map(text_json).collect()),
        Value::String(s) => Some(
            s.split([',', ';', '\n'])
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .collect(),
        ),
        _ => None,
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SaveIrsSettingsPayload {
    pub(super) enabled: Option<bool>,
    pub(super) merchant_id: Option<String>,
    pub(super) password: Option<String>,
    pub(super) pin: Option<String>,
    pub(super) secret: Option<String>,
    pub(super) endpoint_url: Option<String>,
    pub(super) allowed_ips: Option<Vec<String>>,
    pub(super) seller_margin_flat: Option<i64>,
    pub(super) callback_enabled: Option<bool>,
    pub(super) callback_url: Option<String>,
    pub(super) formatter: Option<Value>,
}
impl SaveIrsSettingsPayload {
    pub(super) fn from_value(p: &Value) -> Self {
        Self {
            enabled: bool_value(p, "enabled"),
            merchant_id: text_value(p, &["merchantId", "merchant_id"]),
            password: text_value(p, &["password", "pass"]),
            pin: text_value(p, &["pin"]),
            secret: text_value(p, &["secret", "id"]),
            endpoint_url: text_value(p, &["endpointUrl"]),
            allowed_ips: string_list_value(p, "allowedIps"),
            seller_margin_flat: i64_value(p, "sellerMarginFlat"),
            callback_enabled: bool_value(p, "callbackEnabled"),
            callback_url: text_value(p, &["callbackUrl"]),
            formatter: p.get("formatter").cloned(),
        }
    }
}
