use super::*;
use axum::routing::{on, MethodFilter};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::Sha256;

#[path = "checkout.rs"]
mod checkout;
#[path = "provider_callback.rs"]
mod provider_callback;

const GUEST_LIST: &str = "/guest-transactions";
const MANUAL_LIST: &str = "/transactions/manual";
const ADMIN_TRANSACTION_LIST: &str = "/transactions/admin";
const ADMIN_STUCK_TRANSACTIONS: &str = "/transactions/admin/stuck";
const TRANSACTION_ADMIN_EXPORT: &str = "/transactions/admin/export";
const NOTIFICATION_LIST: &str = "/notifications/admin";
const NOTIFICATION_READ_ALL: &str = "/notifications/admin/read-all";
const NOTIFICATION_MARK_READ: &str = "/notifications/admin/{id}/read";
const NOTIFICATION_DISMISS: &str = "/notifications/admin/{id}/dismiss";
const DEPOSIT_ADMIN_ALL: &str = "/deposits/admin/all";
const DEPOSIT_ADMIN_EXPORT: &str = "/deposits/admin/export";
const DEPOSIT_LIST: &str = "/deposits/admin/list";
const DEPOSIT_QUEUE_SNAPSHOT: &str = "/deposits/queue-snapshot";
const PRODUCT_LIST: &str = "/products/admin/all";
const CATALOG_AUDIT: &str = "/products/admin/catalog-audit";
const PAYMENT_CATEGORY_LIST: &str = "/payment-categories/admin/all";
const FLASH_SALE_LIST: &str = "/flash-sales/admin/all";
const FLASH_SALE_DETAIL: &str = "/flash-sales/admin/{id}";
const CATALOG_CATEGORY_LIST: &str = "/categories/admin/all";
const CATEGORY_ADMIN_CREATE: &str = "/categories/admin/create";
const CATEGORY_ADMIN_UPDATE: &str = "/categories/admin/{id}";
const OPERATOR_LIST: &str = "/operators/admin/all";
const OPERATOR_ADMIN_CREATE: &str = "/operators/admin/create";
const OPERATOR_ADMIN_SORT_ORDER: &str = "/operators/admin/sort-order";
const PRODUCT_TYPE_LIST: &str = "/product-types/admin/all";
const PRODUCT_TYPE_ADMIN_CREATE: &str = "/product-types/admin/create";
const PRODUCT_TYPE_ADMIN_SORT_ORDER: &str = "/product-types/admin/sort-order";
const PAYMENT_METHOD_LIST: &str = "/payment-methods/admin/all";
const PRODUCT_SORTING: &str = "/products/admin/sorting";
const MARGINS: &str = "/margins";
const OPERATOR_DETAIL: &str = "/operators/admin/{id}";
const PRODUCT_TYPE_DETAIL: &str = "/product-types/admin/{id}";
const NOTIFICATION_SUMMARY: &str = "/notifications/admin/summary";
const STUCK_TRANSACTIONS: &str = "/transactions/stuck";
const PAYMENT_METHODS_ACTIVE: &str = "/payment-methods/active";
const OPEN_API_KEY: &str = "/api/key";
const PROMO_REPORT: &str = "/reports/promo";
const SQL_REPORT_SUMMARY: &str = "/reports/sql/summary";
const SALES_REPORT_EXPORT: &str = "/reports/sales/export";
const AUDIT_LOGS: &str = "/audit-logs";
const AUDIT_LOGS_EXPORT: &str = "/audit-logs/export";
const TEAM_DETAIL: &str = "/teams/{id}";
const TEAM_ADMIN_LIST: &str = "/teams/admin/list";
const TEAM_ADMIN_AUDIT_LOGS: &str = "/teams/admin/audit-logs";
const TEAM_AUDIT_LOGS: &str = "/teams/audit-logs";
const TEAM_LOGIN_LOGS_ALL: &str = "/teams/login-logs/all";
const TEAM_LOGIN_LOGS: &str = "/teams/{id}/login-logs";
const VALIDATION_PRODUCTS: &str = "/validation-products";
const VALIDATION_PRODUCT_DETAIL: &str = "/validation-products/{id}";
const VALIDATION_TAXONOMY_CATEGORIES: &str = "/validation-products/taxonomy/categories";
const VALIDATION_TAXONOMY_OPERATORS: &str = "/validation-products/taxonomy/operators";
const VALIDATION_TAXONOMY_PRODUCT_TYPES: &str = "/validation-products/taxonomy/product-types";
const DIGIFLAZZ_CENTER_SUMMARY: &str = "/digiflazz-seller/center-summary";
const DIGIFLAZZ_CALLBACK_SCHEDULER_CONFIG: &str =
    "/digiflazz-seller/orders/process-callback-retries/scheduler/config";
const DIGIFLAZZ_SELLER_ROOT: &str = "/digiflazz-seller/orders";
const DIGIFLAZZ_SELLER_SETTINGS: &str = "/digiflazz-seller/settings";
const DIGIFLAZZ_SELLER_LIST: &str = "/digiflazz-seller/orders/admin";
const DIGIFLAZZ_SELLER_ADMIN_EXPORT: &str = "/digiflazz-seller/orders/admin/export";
const DIGIFLAZZ_SELLER_LOGS: &str = "/digiflazz-seller/logs";
const DIGIFLAZZ_SELLER_MAPPINGS: &str = "/digiflazz-seller/mappings";
const IRS_SELLER_LIST: &str = "/irs-seller/orders/admin";
const IRS_SELLER_SETTINGS: &str = "/irs-seller/settings";
const IRS_SELLER_LOGS: &str = "/irs-seller/logs";
const IRS_SELLER_MAPPINGS: &str = "/irs-seller/mappings";
const SETTING_DETAIL: &str = "/settings/admin/{key}";
const DIGIFLAZZ_SETTINGS: &str = "/vendors/digiflazz/settings";
const DIGIFLAZZ_PRICELIST: &str = "/vendors/digiflazz/pricelist";
const DIGIFLAZZ_WEBHOOK_CONFIG: &str = "/webhook/digiflazz/config";
const DIGIFLAZZ_WEBHOOK_LOGS: &str = "/webhook/digiflazz/logs";
const TOKOVOUCHER_WEBHOOK_LOGS: &str = "/webhook/tokovoucher/logs";
const TOKOVOUCHER_WEBHOOK_CONFIG: &str = "/webhook/tokovoucher/config";
const TOKOVOUCHER_SETTINGS: &str = "/vendors/tokovoucher/settings";
const DIGIFLAZZ_SYNC_SETTINGS: &str = "/vendors/digiflazz/pricelist/sync-settings";
const DIGIFLAZZ_BALANCE: &str = "/vendors/digiflazz/balance";
const DIGIFLAZZ_INTERNAL_PURCHASES: &str = "/vendors/digiflazz/internal-purchases";
const VENDOR_LIST: &str = "/vendors";
const VENDOR_DETAIL: &str = "/vendors/{id}";
const VENDOR_HEALTH: &str = "/vendors/health";
const VENDOR_HEALTH_EXPORT: &str = "/vendors/health/export";
const VENDOR_HEALTH_SNAPSHOT: &str = "/vendors/health-snapshot";
const VENDOR_STATS: &str = "/vendors/{id}/stats";
const SYSTEM_STATUS: &str = "/system/status";
const TOKOVOUCHER_CATEGORIES: &str = "/vendors/tokovoucher/categories";
const TOKOVOUCHER_OPERATORS: &str = "/vendors/tokovoucher/operators";
const TOKOVOUCHER_JENIS: &str = "/vendors/tokovoucher/jenis";
const TOKOVOUCHER_PRODUCTS: &str = "/vendors/tokovoucher/products";
const TOKOVOUCHER_SEARCH: &str = "/vendors/tokovoucher/search";
const TOKOVOUCHER_BALANCE: &str = "/vendors/tokovoucher/balance";
const TOKOVOUCHER_INTERNAL_PURCHASES: &str = "/vendors/tokovoucher/internal-purchases";
const USER_DETAIL: &str = "/users/{id}";
const USER_BALANCE_ADJUSTMENTS: &str = "/users/{id}/balance-adjustments";
const USERS_LIST: &str = "/users";
const USERS_ADMIN_LIST: &str = "/users/admin/list";
const POINTS_HISTORY: &str = "/points/history";
const POINTS_TRANSACTIONS: &str = "/points/transactions";
const SLIDER_ADMIN_ALL: &str = "/sliders/admin/all";
const SLIDER_ADMIN_ARCHIVED: &str = "/sliders/admin/archived";
const SLIDER_ADMIN_SORT_ORDER: &str = "/sliders/admin/sort-order";

fn is_team_member_role(role: &str) -> bool {
    matches!(role, "owner" | "admin" | "cs")
}

fn permission_granted(user_permissions: &[String], required: &str) -> bool {
    user_permissions
        .iter()
        .any(|permission| permission == required)
        || (required == "viewUsers"
            && user_permissions
                .iter()
                .any(|permission| permission == "manageUsers"))
        || (required == "viewVendors"
            && user_permissions
                .iter()
                .any(|permission| permission == "manageVendors"))
        || (required == "viewDeposits"
            && user_permissions
                .iter()
                .any(|permission| permission == "approveDeposits"))
}

fn list_permission(path: &str) -> Option<&'static str> {
    match path {
        GUEST_LIST
        | DIGIFLAZZ_SELLER_LIST
        | IRS_SELLER_LIST
        | STUCK_TRANSACTIONS
        | ADMIN_TRANSACTION_LIST
        | ADMIN_STUCK_TRANSACTIONS
        | TRANSACTION_ADMIN_EXPORT => Some("viewTransactions"),
        MANUAL_LIST => Some("processManualTransaction"),
        NOTIFICATION_LIST => Some("viewDashboard"),
        DEPOSIT_LIST | DEPOSIT_ADMIN_ALL | DEPOSIT_ADMIN_EXPORT | DEPOSIT_QUEUE_SNAPSHOT => {
            Some("viewDeposits")
        }
        PRODUCT_LIST => Some("viewProducts"),
        PAYMENT_CATEGORY_LIST => Some("viewPayment"),
        FLASH_SALE_LIST | FLASH_SALE_DETAIL | CATALOG_AUDIT | POINTS_TRANSACTIONS => {
            Some("manageProducts")
        }
        CATALOG_CATEGORY_LIST => Some("viewProducts"),
        OPERATOR_LIST => Some("viewProducts"),
        PRODUCT_TYPE_LIST => Some("viewProducts"),
        PAYMENT_METHOD_LIST => Some("viewPayment"),
        PRODUCT_SORTING => Some("viewProducts"),
        MARGINS => Some("viewProducts"),
        OPERATOR_DETAIL => Some("viewProducts"),
        PRODUCT_TYPE_DETAIL => Some("viewProducts"),
        NOTIFICATION_SUMMARY => Some("viewDashboard"),
        PAYMENT_METHODS_ACTIVE | OPEN_API_KEY => Some("__authenticated"),
        USER_DETAIL | USER_BALANCE_ADJUSTMENTS | USERS_LIST | USERS_ADMIN_LIST => Some("viewUsers"),
        PROMO_REPORT | SQL_REPORT_SUMMARY | SALES_REPORT_EXPORT => Some("viewReports"),
        AUDIT_LOGS | TEAM_DETAIL | TEAM_ADMIN_LIST => Some("viewTeam"),
        AUDIT_LOGS_EXPORT
        | TEAM_ADMIN_AUDIT_LOGS
        | TEAM_AUDIT_LOGS
        | TEAM_LOGIN_LOGS
        | TEAM_LOGIN_LOGS_ALL => Some("manageTeam"),
        VALIDATION_PRODUCTS
        | VALIDATION_TAXONOMY_CATEGORIES
        | VALIDATION_TAXONOMY_OPERATORS
        | VALIDATION_TAXONOMY_PRODUCT_TYPES
        | SETTING_DETAIL
        | SLIDER_ADMIN_ALL
        | SLIDER_ADMIN_ARCHIVED => Some("manageSettings"),
        DIGIFLAZZ_CENTER_SUMMARY
        | DIGIFLAZZ_CALLBACK_SCHEDULER_CONFIG
        | DIGIFLAZZ_SELLER_ROOT
        | DIGIFLAZZ_SELLER_SETTINGS
        | DIGIFLAZZ_SELLER_ADMIN_EXPORT
        | DIGIFLAZZ_SELLER_LOGS
        | DIGIFLAZZ_SELLER_MAPPINGS
        | IRS_SELLER_SETTINGS
        | IRS_SELLER_LOGS
        | IRS_SELLER_MAPPINGS
        | DIGIFLAZZ_SYNC_SETTINGS
        | DIGIFLAZZ_BALANCE
        | DIGIFLAZZ_INTERNAL_PURCHASES
        | DIGIFLAZZ_WEBHOOK_LOGS
        | TOKOVOUCHER_WEBHOOK_LOGS
        | TOKOVOUCHER_CATEGORIES
        | TOKOVOUCHER_OPERATORS
        | TOKOVOUCHER_JENIS
        | TOKOVOUCHER_PRODUCTS
        | TOKOVOUCHER_SEARCH
        | TOKOVOUCHER_BALANCE
        | TOKOVOUCHER_INTERNAL_PURCHASES
        | TOKOVOUCHER_WEBHOOK_CONFIG
        | VENDOR_LIST
        | VENDOR_DETAIL
        | VENDOR_HEALTH
        | VENDOR_HEALTH_EXPORT
        | VENDOR_HEALTH_SNAPSHOT
        | VENDOR_STATS => Some("manageVendors"),
        DIGIFLAZZ_SETTINGS | TOKOVOUCHER_SETTINGS | DIGIFLAZZ_PRICELIST => Some("viewVendors"),
        DIGIFLAZZ_WEBHOOK_CONFIG => Some("manageVendors"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct Route {
    path: &'static str,
    method: MethodFilter,
    group: Option<&'static str>,
}
const VENDOR_HEALTH_EXPORT_ROUTE: Route = Route {
    path: VENDOR_HEALTH_EXPORT,
    method: MethodFilter::GET,
    group: Some("exports.sensitive"),
};
const DEPOSIT_ADMIN_EXPORT_ROUTE: Route = Route {
    path: DEPOSIT_ADMIN_EXPORT,
    method: MethodFilter::GET,
    group: Some("exports.sensitive"),
};
const TRANSACTION_ADMIN_EXPORT_ROUTE: Route = Route {
    path: TRANSACTION_ADMIN_EXPORT,
    method: MethodFilter::GET,
    group: Some("exports.sensitive"),
};
const AUDIT_LOGS_EXPORT_ROUTE: Route = Route {
    path: AUDIT_LOGS_EXPORT,
    method: MethodFilter::GET,
    group: Some("exports.sensitive"),
};
const SALES_REPORT_EXPORT_ROUTE: Route = Route {
    path: SALES_REPORT_EXPORT,
    method: MethodFilter::GET,
    group: Some("exports.sensitive"),
};

fn route(path: &'static str, method: MethodFilter) -> Route {
    Route {
        path,
        method,
        group: None,
    }
}

pub(super) fn routes(mut router: Router<Config>) -> Router<Config> {
    use MethodFilter as M;
    for route in [
        route(GUEST_LIST, M::GET),
        route(MANUAL_LIST, M::GET),
        route(ADMIN_TRANSACTION_LIST, M::GET),
        TRANSACTION_ADMIN_EXPORT_ROUTE,
        route(ADMIN_STUCK_TRANSACTIONS, M::GET),
        route(NOTIFICATION_LIST, M::GET),
        route(NOTIFICATION_READ_ALL, M::POST),
        route(NOTIFICATION_MARK_READ, M::POST),
        route(NOTIFICATION_DISMISS, M::POST),
        route(DEPOSIT_LIST, M::GET),
        route(DEPOSIT_ADMIN_ALL, M::GET),
        route(DEPOSIT_QUEUE_SNAPSHOT, M::GET),
        DEPOSIT_ADMIN_EXPORT_ROUTE,
        route(PRODUCT_LIST, M::GET),
        route(CATALOG_AUDIT, M::GET),
        route(PAYMENT_CATEGORY_LIST, M::GET),
        route(FLASH_SALE_LIST, M::GET),
        route(FLASH_SALE_DETAIL, M::GET),
        route(CATALOG_CATEGORY_LIST, M::GET),
        route(CATEGORY_ADMIN_CREATE, M::POST),
        route(CATEGORY_ADMIN_UPDATE, M::PUT),
        route(OPERATOR_LIST, M::GET),
        route(OPERATOR_ADMIN_CREATE, M::POST),
        route(OPERATOR_ADMIN_SORT_ORDER, M::PUT),
        route(PRODUCT_TYPE_LIST, M::GET),
        route(PRODUCT_TYPE_ADMIN_CREATE, M::POST),
        route(PRODUCT_TYPE_ADMIN_SORT_ORDER, M::PUT),
        route(PAYMENT_METHOD_LIST, M::GET),
        route(PRODUCT_SORTING, M::GET),
        route(MARGINS, M::GET),
        route(OPERATOR_DETAIL, M::GET.or(M::PUT)),
        route(PRODUCT_TYPE_DETAIL, M::GET.or(M::PUT)),
        route("/auth/me", M::GET),
        route("/auth/2fa/status", M::GET),
        route(OPEN_API_KEY, M::GET),
        route(NOTIFICATION_SUMMARY, M::GET),
        route(STUCK_TRANSACTIONS, M::GET),
        route(PAYMENT_METHODS_ACTIVE, M::GET),
        route(PROMO_REPORT, M::GET),
        route(SQL_REPORT_SUMMARY, M::GET),
        SALES_REPORT_EXPORT_ROUTE,
        route(AUDIT_LOGS, M::GET),
        AUDIT_LOGS_EXPORT_ROUTE,
        route(TEAM_DETAIL, M::GET),
        route(TEAM_ADMIN_LIST, M::GET),
        route(TEAM_ADMIN_AUDIT_LOGS, M::GET),
        route(TEAM_AUDIT_LOGS, M::GET),
        route(TEAM_LOGIN_LOGS_ALL, M::GET),
        route(TEAM_LOGIN_LOGS, M::GET),
        route(VALIDATION_PRODUCTS, M::GET.or(M::POST)),
        route(VALIDATION_PRODUCT_DETAIL, M::PUT),
        route(VALIDATION_TAXONOMY_CATEGORIES, M::GET),
        route(VALIDATION_TAXONOMY_OPERATORS, M::GET),
        route(VALIDATION_TAXONOMY_PRODUCT_TYPES, M::GET),
        route(DIGIFLAZZ_CENTER_SUMMARY, M::GET),
        route(DIGIFLAZZ_CALLBACK_SCHEDULER_CONFIG, M::GET),
        route(DIGIFLAZZ_SELLER_ROOT, M::GET),
        route(DIGIFLAZZ_SELLER_SETTINGS, M::GET),
        route(DIGIFLAZZ_SELLER_LIST, M::GET),
        route(DIGIFLAZZ_SELLER_ADMIN_EXPORT, M::GET),
        route(DIGIFLAZZ_SELLER_LOGS, M::GET),
        route(DIGIFLAZZ_SELLER_MAPPINGS, M::GET),
        route(IRS_SELLER_LIST, M::GET),
        route(IRS_SELLER_SETTINGS, M::GET),
        route(IRS_SELLER_LOGS, M::GET),
        route(IRS_SELLER_MAPPINGS, M::GET),
        route(DIGIFLAZZ_SETTINGS, M::GET),
        route(DIGIFLAZZ_PRICELIST, M::GET),
        route(DIGIFLAZZ_WEBHOOK_CONFIG, M::GET),
        route(DIGIFLAZZ_WEBHOOK_LOGS, M::GET),
        route(TOKOVOUCHER_WEBHOOK_CONFIG, M::GET),
        route(TOKOVOUCHER_WEBHOOK_LOGS, M::GET),
        route(DIGIFLAZZ_SYNC_SETTINGS, M::GET),
        route(DIGIFLAZZ_BALANCE, M::GET),
        route(DIGIFLAZZ_INTERNAL_PURCHASES, M::GET),
        route(TOKOVOUCHER_SETTINGS, M::GET),
        route(TOKOVOUCHER_CATEGORIES, M::GET),
        route(TOKOVOUCHER_OPERATORS, M::GET),
        route(TOKOVOUCHER_JENIS, M::GET),
        route(TOKOVOUCHER_PRODUCTS, M::GET),
        route(TOKOVOUCHER_SEARCH, M::GET),
        route(TOKOVOUCHER_BALANCE, M::GET),
        route(TOKOVOUCHER_INTERNAL_PURCHASES, M::GET),
        route(VENDOR_LIST, M::GET),
        route(VENDOR_DETAIL, M::GET),
        route(VENDOR_HEALTH, M::GET),
        VENDOR_HEALTH_EXPORT_ROUTE,
        route(VENDOR_HEALTH_SNAPSHOT, M::GET),
        route(VENDOR_STATS, M::GET),
        route(SLIDER_ADMIN_ALL, M::GET),
        route(SLIDER_ADMIN_ARCHIVED, M::GET),
        route(SLIDER_ADMIN_SORT_ORDER, M::PUT),
        route(SYSTEM_STATUS, M::GET),
        route("/auth/activity-status", M::GET),
        route("/auth/activity", M::POST),
        route("/auth/step-up", M::POST),
        route(Action::Unlock.path(), M::POST),
        route("/auth/2fa/setup", M::POST),
        route(Action::ConfirmTwoFactor.path(), M::POST),
        route(Action::DisableTwoFactor.path(), M::POST),
        route("/auth/sessions", M::GET),
        route("/auth/sessions/revoke-current", M::POST),
        route("/auth/sessions/revoke-device", M::POST),
        route("/auth/sessions/revoke", M::POST),
        Route {
            group: Some("security.sessions_all"),
            ..route("/auth/sessions/revoke-all", M::POST)
        },
        route("/users/me/profile", M::GET.or(M::PUT)),
        route("/users/me/preferences", M::GET.or(M::PUT)),
        route("/users/me/login-activity", M::GET),
        route("/users/me/balance-history", M::GET),
        route(USER_DETAIL, M::GET),
        route(USER_BALANCE_ADJUSTMENTS, M::GET),
        route(USERS_LIST, M::GET),
        route(USERS_ADMIN_LIST, M::GET),
        route(POINTS_HISTORY, M::GET),
        route(POINTS_TRANSACTIONS, M::GET),
        route("/users/me/password", M::PUT),
        route("/transactions", M::GET),
        route("/deposits", M::GET.or(M::POST)),
        route("/staff/me/profile", M::GET),
        route("/articles", M::POST),
        route("/articles/{slug}", M::PUT.or(M::DELETE)),
        route("/products", M::POST),
        route("/products/{id}", M::PUT.or(M::DELETE)),
        route("/staff/me/avatar", M::POST.or(M::DELETE)),
        route("/payment-categories/active", M::GET),
        route("/dashboard/ops-snapshot", M::GET),
        route("/rewards/admin/all", M::GET),
        route("/settings/admin/all", M::GET),
        route(SETTING_DETAIL, M::GET),
        route("/points/stats", M::GET),
        route("/points/settings", M::GET),
        route("/vouchers", M::GET),
        route("/vouchers/giveaways", M::GET),
        route("/vouchers/giveaways/{id}", M::GET),
        route("/upload/list", M::GET),
        route("/vendors/admin/all", M::GET),
        Route {
            group: Some("security.password"),
            ..route("/staff/me/profile", M::PUT)
        },
        Route {
            group: Some("security.password"),
            ..route("/staff/me/password", M::PUT)
        },
    ] {
        router = router.route(
            route.path,
            on(
                route.method,
                move |State(config): State<Config>, request: Request| async move {
                    let list =
                        list_permission(route.path).is_some() && request.method() == Method::GET;
                    let mut response = handle(config, request, route).await;
                    if list && !response.headers().contains_key("x-trace-id") {
                        response.headers_mut().insert("x-trace-id", trace_id());
                    }
                    response
                },
            ),
        );
    }
    // Keep the bulk mutation path out of the dynamic setting reader.
    router = router.route(
        "/settings/admin/update",
        axum::routing::get(super::super::api_not_found),
    );
    provider_callback::routes(checkout::routes(router))
}

fn slider_capability_assertion(
    secret: &[u8],
    method: &Method,
    path: &str,
    timestamp: &str,
    correlation_id: &str,
) -> String {
    let input = [
        "slider-contract-capability/v1",
        method.as_str(),
        path,
        timestamp,
        correlation_id,
    ]
    .join("\n");
    let mut mac = Hmac::<Sha256>::new_from_slice(secret).expect("HMAC supports any key size");
    mac.update(input.as_bytes());
    format!("{:x}", mac.finalize().into_bytes())
}

fn trace_id() -> HeaderValue {
    HeaderValue::from_str(&Uuid::new_v4().simple().to_string()).unwrap()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Admission {
    user: User,
    session_id: Uuid,
    admission_kind: AdmissionKind,
}
#[derive(Deserialize)]
struct User {
    id: Uuid,
    email: String,
    role: String,
    #[serde(default)]
    permissions: Vec<String>,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum AdmissionKind {
    Ordinary,
    RevokeAllRecovery,
    Unlock,
    SecurityChangeRecovery,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grant {
    sub: Uuid,
    sid: Uuid,
    action_group: String,
    purpose: String,
    iat: i64,
    exp: i64,
    jti: Uuid,
}

fn valid_grant(
    token: &str,
    key: &jsonwebtoken::DecodingKey,
    admission: &Admission,
    group: &str,
    now: i64,
) -> bool {
    let mut validation = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validation.leeway = 0;
    jsonwebtoken::decode::<Grant>(token, key, &validation).is_ok_and(|token| {
        let claim = token.claims;
        claim.sub == admission.user.id
            && claim.sid == admission.session_id
            && claim.action_group == group
            && claim.purpose == "step-up"
            && claim.iat <= now
            && now < claim.exp
            && !claim.jti.is_nil()
    })
}

fn auth_error(status: StatusCode, code: &str, text: &str) -> Response {
    reply(status, json!({"error":{"code":code,"message":text}}))
}
fn unavailable() -> Response {
    auth_error(
        StatusCode::SERVICE_UNAVAILABLE,
        "AUTH_STORE_UNAVAILABLE",
        "Authentication service unavailable",
    )
}
fn invalid_admission() -> Response {
    auth_error(
        StatusCode::BAD_GATEWAY,
        "AUTH_UPSTREAM_INVALID",
        "Invalid authentication service response",
    )
}

// Lists can exceed the auth JSON limit. Stream only the trusted JSON body,
// never upstream cookies or cache directives.
fn stream_json_list(upstream: reqwest::Response) -> Response {
    if !single(upstream.headers(), "content-type").is_some_and(is_json) {
        return invalid_upstream();
    }
    let chunks = futures_util::stream::try_unfold(upstream, |mut response| async move {
        let chunk = response.chunk().await?;
        Ok::<_, reqwest::Error>(chunk.map(|bytes| (bytes, response)))
    });
    let body = axum::body::Body::from_stream(chunks);
    no_store(([(header::CONTENT_TYPE, "application/json")], body).into_response())
}

// Deserialize only vendor metadata. The edit form's private configuration is
// skipped by serde, never stored in the response or forwarded to the client.
#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct VendorSummary {
    #[serde(rename = "_id")]
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    slug: Option<String>,
    low_balance_threshold: i64,
    status: bool,
    created_at: String,
    updated_at: String,
    #[serde(rename = "__v")]
    version: i64,
    #[serde(default, deserialize_with = "vendor_origin")]
    api_base_url: String,
    #[serde(skip_deserializing)]
    config: serde_json::Map<String, Value>,
}

fn vendor_origin<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?
        .and_then(|raw| url::Url::parse(&raw).ok())
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .map(|url| url.origin().ascii_serialization())
        .unwrap_or_default())
}

async fn vendor_response<T>(mut upstream: reqwest::Response) -> Response
where
    T: serde::de::DeserializeOwned + serde::Serialize + Send + 'static,
{
    if !single(upstream.headers(), "content-type").is_some_and(is_json) {
        return invalid_upstream();
    }
    // Bound queued input while letting serde skip configs larger than MAX_BODY.
    let (tx, rx) = tokio::sync::mpsc::channel::<axum::body::Bytes>(2);
    let parsed = tokio::task::spawn_blocking(move || {
        struct Chunks {
            rx: tokio::sync::mpsc::Receiver<axum::body::Bytes>,
            current: axum::body::Bytes,
        }
        impl std::io::Read for Chunks {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                while self.current.is_empty() {
                    let Some(chunk) = self.rx.blocking_recv() else {
                        return Ok(0);
                    };
                    self.current = chunk;
                }
                let n = buf.len().min(self.current.len());
                buf[..n].copy_from_slice(&self.current.split_to(n));
                Ok(n)
            }
        }
        let reader = Chunks {
            rx,
            current: Default::default(),
        };
        serde_json::from_reader::<_, T>(std::io::BufReader::new(reader))
    });
    loop {
        match upstream.chunk().await {
            Ok(Some(chunk)) => {
                if tx.send(chunk).await.is_err() {
                    return invalid_upstream();
                }
            }
            Ok(None) => break,
            Err(_) => return invalid_upstream(),
        }
    }
    drop(tx);
    match parsed.await {
        Ok(Ok(rows)) => no_store(Json(rows).into_response()),
        _ => invalid_upstream(),
    }
}

pub(super) async fn read_json(mut response: reqwest::Response) -> Option<Value> {
    if !single(response.headers(), "content-type").is_some_and(is_json) {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if chunk.len() > MAX_BODY - bytes.len() {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).ok()
}

fn is_csv(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/csv"))
}

fn stream_csv_response(upstream: reqwest::Response) -> Response {
    let status = upstream.status();
    let content_type = upstream.headers().get(header::CONTENT_TYPE).cloned();
    let content_disposition = upstream.headers().get(header::CONTENT_DISPOSITION).cloned();
    let export_limit = upstream.headers().get("x-export-limit").cloned();
    let export_truncated = upstream.headers().get("x-export-truncated").cloned();
    let stream = futures_util::stream::try_unfold(upstream, |mut response| async move {
        match response.chunk().await? {
            Some(chunk) => Ok::<_, reqwest::Error>(Some((chunk, response))),
            None => Ok::<_, reqwest::Error>(None),
        }
    });
    let mut response = Response::new(axum::body::Body::from_stream(stream));
    *response.status_mut() = status;
    if let Some(value) = content_type {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    if let Some(value) = content_disposition {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    if let Some(value) = export_limit {
        response
            .headers_mut()
            .insert(header::HeaderName::from_static("x-export-limit"), value);
    }
    if let Some(value) = export_truncated {
        response
            .headers_mut()
            .insert(header::HeaderName::from_static("x-export-truncated"), value);
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

enum Credential<'a> {
    Bearer(&'a str),
    UnlockCookies { refresh: &'a str, recovery: &'a str },
}

async fn admit(
    config: &Settings,
    credential: &Credential<'_>,
    method: &Method,
    path: &str,
    trace: &HeaderValue,
) -> Result<Admission, Response> {
    let mut request = config
        .upstream
        .request(Method::POST, "/v2/internal/auth/admit", trace)
        .timeout(std::time::Duration::from_secs(5));
    let mut body = json!({"method": method.as_str(), "path": path});
    match credential {
        Credential::Bearer(value) => request = request.header(header::AUTHORIZATION, *value),
        Credential::UnlockCookies { refresh, recovery } => {
            body["refreshToken"] = json!(refresh);
            body["recoveryToken"] = json!(recovery);
        }
    }
    let response = request
        .json(&body)
        .send()
        .await
        .map_err(|_| unavailable())?;
    let status = response.status();
    if status.is_server_error() {
        return Err(unavailable());
    }
    let value = read_json(response).await.ok_or_else(invalid_admission)?;
    if !status.is_success() {
        if matches!(status.as_u16(), 401 | 403 | 409) {
            if let (Some(code), Some(text)) = (
                value["error"]["code"].as_str(),
                value["error"]["message"].as_str(),
            ) {
                return Err(auth_error(status, code, text));
            }
        }
        return Err(invalid_admission());
    }
    let identity: Admission = serde_json::from_value(value).map_err(|_| invalid_admission())?;
    if identity.user.email.is_empty()
        || !matches!(
            identity.user.role.as_str(),
            "member" | "owner" | "admin" | "cs"
        )
        || (identity.admission_kind == AdmissionKind::RevokeAllRecovery
            && !(method == Method::POST && path == "/auth/sessions/revoke-all"))
        || (identity.admission_kind == AdmissionKind::Unlock && path != Action::Unlock.path())
        || (identity.admission_kind == AdmissionKind::SecurityChangeRecovery
            && !matches!(path, "/auth/2fa/confirm" | "/auth/2fa/disable"))
        || (identity.admission_kind == AdmissionKind::SecurityChangeRecovery
            && method != Method::POST)
        || (matches!(credential, Credential::UnlockCookies { .. })
            && (identity.admission_kind != AdmissionKind::Unlock || identity.user.role == "member"))
    {
        return Err(invalid_admission());
    }
    Ok(identity)
}

async fn handle(config: Config, request: Request, route: Route) -> Response {
    let config = &config.0;
    let method = request.method().clone();
    // Axum otherwise dispatches HEAD to the registered GET handler.
    let permission =
        if method == Method::PUT && matches!(route.path, OPERATOR_DETAIL | PRODUCT_TYPE_DETAIL) {
            None
        } else {
            list_permission(route.path)
        };
    if permission.is_some()
        && method != Method::GET
        && !(route.path == VALIDATION_PRODUCTS && method == Method::POST)
    {
        return super::super::api_not_found().await;
    }
    let mutation = method != Method::GET && method != Method::HEAD;
    if mutation
        && !single(request.headers(), "origin")
            .is_some_and(|origin| config.origins.iter().any(|allowed| allowed == origin))
    {
        return message(StatusCode::FORBIDDEN, "Forbidden origin");
    }
    let session_mutation = mutation && route.path.starts_with("/auth/");
    // Setup has no payload and uses bearer admission plus the Origin guard above.
    if session_mutation && route.path != "/auth/2fa/setup" {
        if !single(request.headers(), "content-type").is_some_and(is_json) {
            return message(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Content-Type must be application/json",
            );
        }
        if cookie_names(config.secure)
            .iter()
            .any(|name| cookie(request.headers(), name).is_some_and(|value| !value.is_empty()))
        {
            let Some(expected) = cookie(request.headers(), CSRF) else {
                let mut response = invalid_session();
                clear(&mut response, config.secure);
                return response;
            };
            if !single(request.headers(), "x-csrf-token").is_some_and(|value| {
                !value.is_empty() && bool::from(value.as_bytes().ct_eq(expected.as_bytes()))
            }) {
                return message(StatusCode::FORBIDDEN, "Invalid CSRF token");
            }
        }
    }
    let ip = client_ip(&request, config.trust_local_proxy);
    let (parts, body) = request.into_parts();
    let [refresh_name, recovery_name] = cookie_names(config.secure);
    let refresh = cookie(&parts.headers, refresh_name).filter(|value| !value.is_empty());
    let recovery = cookie(&parts.headers, recovery_name).filter(|value| !value.is_empty());
    let rotation = match route.path {
        "/auth/unlock" => Some(Action::Unlock),
        "/auth/2fa/confirm" => Some(Action::ConfirmTwoFactor),
        "/auth/2fa/disable" => Some(Action::DisableTwoFactor),
        _ => None,
    };
    let bearer = single(&parts.headers, "authorization").filter(|value| {
        value
            .strip_prefix("Bearer ")
            .is_some_and(|token| !token.is_empty() && !token.chars().any(char::is_whitespace))
    });
    let credential = if let Some(bearer) = bearer {
        Credential::Bearer(bearer)
    } else if rotation == Some(Action::Unlock) && !parts.headers.contains_key(header::AUTHORIZATION)
    {
        let Some((refresh, recovery)) = refresh.zip(recovery) else {
            return invalid_session();
        };
        Credential::UnlockCookies { refresh, recovery }
    } else {
        return auth_error(
            StatusCode::UNAUTHORIZED,
            "AUTH_TOKEN_INVALID",
            "Unauthorized: No token provided",
        );
    };
    if rotation == Some(Action::Unlock) && refresh.zip(recovery).is_none() {
        return invalid_session();
    }
    if rotation.is_some_and(Action::is_two_factor_change) && recovery.is_none() {
        return auth_error(
            StatusCode::UNAUTHORIZED,
            "AUTH_TOKEN_INVALID",
            "Recovery proof required",
        );
    }
    let mut multipart = None;
    let mut body = if method == Method::POST && route.path == "/staff/me/avatar" {
        let Some(content_type) = single(&parts.headers, "content-type").filter(|value| {
            value
                .split_once(';')
                .is_some_and(|(kind, _)| kind.trim().eq_ignore_ascii_case("multipart/form-data"))
        }) else {
            return message(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Content-Type must be multipart/form-data",
            );
        };
        // Preserve the multipart boundary and let the Rust API validate file bytes and size.
        let Ok(bytes) = to_bytes(body, 6 * 1024 * 1024).await else {
            return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large");
        };
        multipart = Some((content_type, bytes));
        None
    } else if mutation {
        let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
            return message(StatusCode::PAYLOAD_TOO_LARGE, "Payload Too Large");
        };
        if bytes.is_empty() {
            None
        } else {
            if !single(&parts.headers, "content-type").is_some_and(is_json) {
                return message(
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "Content-Type must be application/json",
                );
            }
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(value) => Some(value),
                Err(_) => return message(StatusCode::BAD_REQUEST, "Bad Request"),
            }
        }
    } else {
        None
    };
    if let Some(action) = rotation {
        let mut fields = match body.take() {
            Some(Value::Object(fields)) => fields,
            Some(_) => return invalid_payload(),
            None => serde_json::Map::new(),
        };
        fields.remove("refreshToken");
        if action == Action::Unlock {
            fields.insert("refreshToken".into(), json!(refresh));
        }
        fields.insert("recoveryToken".into(), json!(recovery));
        body = Some(Value::Object(fields));
    }
    if session_mutation {
        let email = body
            .as_ref()
            .and_then(|value| value["email"].as_str())
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        match config
            .limiter
            .check(route.path, ip, &email, None, config.upstream.secret())
            .await
        {
            Ok(None) => {}
            Ok(Some(seconds)) => {
                let mut response = message(
                    StatusCode::TOO_MANY_REQUESTS,
                    "Terlalu banyak percobaan. Coba lagi beberapa menit lagi.",
                );
                response.headers_mut().insert(
                    header::RETRY_AFTER,
                    HeaderValue::from_str(&seconds.to_string()).unwrap(),
                );
                return response;
            }
            Err(_) => {
                return message(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Layanan autentikasi sedang tidak tersedia. Coba lagi beberapa saat lagi.",
                )
            }
        }
    }
    let trace = trace_id();
    let identity = match admit(config, &credential, &method, route.path, &trace).await {
        Ok(identity) => identity,
        Err(response) => return response,
    };
    if matches!(
        route.path,
        "/transactions"
            | "/deposits"
            | "/users/me/balance-history"
            | POINTS_HISTORY
            | "/users/me/login-activity"
            | "/users/me/profile"
            | "/users/me/password"
            | OPEN_API_KEY
    ) && identity.user.role != "member"
    {
        return message(
            StatusCode::FORBIDDEN,
            "Hanya member yang dapat mengakses data ini",
        );
    }
    if route.path == SYSTEM_STATUS && !is_team_member_role(&identity.user.role) {
        return auth_error(
            StatusCode::FORBIDDEN,
            "PERMISSION_DENIED",
            "Forbidden: Team access required",
        );
    }
    if let Some(required) = permission.filter(|required| *required != "__authenticated") {
        let denial = match identity.user.role.as_str() {
            "owner" => None,
            "admin" | "cs" if permission_granted(&identity.user.permissions, required) => None,
            "admin" | "cs"
                if route.path == TEAM_ADMIN_LIST
                    && permission_granted(&identity.user.permissions, "manageTeam") =>
            {
                None
            }
            "member" => Some("Forbidden: No access to admin panel"),
            _ => Some("Forbidden: Permission denied"),
        };
        if let Some(text) = denial {
            return auth_error(StatusCode::FORBIDDEN, "PERMISSION_DENIED", text);
        }
    }
    if (rotation.is_some() || route.path == "/staff/me/avatar" || route.path == "/auth/2fa/setup")
        && identity.user.role == "member"
    {
        return message(StatusCode::FORBIDDEN, "Forbidden: No access to admin panel");
    }
    let additional_permission = match route.path {
        OPERATOR_DETAIL if method == Method::PUT => Some("manageProducts"),
        PRODUCT_TYPE_DETAIL if method == Method::PUT => Some("manageProducts"),
        "/articles" | "/articles/{slug}" | VALIDATION_PRODUCT_DETAIL => Some("manageSettings"),
        "/products"
        | "/products/{id}"
        | CATEGORY_ADMIN_CREATE
        | CATEGORY_ADMIN_UPDATE
        | OPERATOR_ADMIN_CREATE
        | OPERATOR_ADMIN_SORT_ORDER
        | PRODUCT_TYPE_ADMIN_CREATE
        | PRODUCT_TYPE_ADMIN_SORT_ORDER => Some("manageProducts"),
        "/dashboard/ops-snapshot"
        | NOTIFICATION_DISMISS
        | NOTIFICATION_READ_ALL
        | NOTIFICATION_MARK_READ => Some("viewDashboard"),
        "/rewards/admin/all" => Some("manageProducts"),
        "/settings/admin/all" => Some("manageSettings"),
        "/points/stats" | "/points/settings" => Some("manageProducts"),
        "/vouchers/giveaways" => Some("manageVouchers"),
        "/vouchers/giveaways/{id}" => Some("manageVouchers"),
        "/vouchers" => Some("manageVouchers"),
        SLIDER_ADMIN_SORT_ORDER => Some("manageSettings"),
        "/vendors/admin/all" => Some("manageVendors"),
        _ => None,
    };
    if additional_permission.is_some_and(|required| {
        identity.user.role != "owner"
            && !identity
                .user
                .permissions
                .iter()
                .any(|granted| granted == required)
    }) {
        return message(StatusCode::FORBIDDEN, "Forbidden: Permission denied");
    }
    let slider_read = matches!(route.path, SLIDER_ADMIN_ALL | SLIDER_ADMIN_ARCHIVED);
    let mut target = format!("/v2{}", parts.uri.path());
    if let Some(query) = parts
        .uri
        .query()
        .filter(|_| route.path != "/auth/activity-status" && !slider_read)
    {
        target.push('?');
        target.push_str(query);
    }
    let mut outbound = config
        .upstream
        .request(method.clone(), &target, &trace)
        .header("x-webtopup-session-id", identity.session_id.to_string());
    if permission.is_some()
        || matches!(
            route.path,
            "/transactions"
                | "/deposits"
                | "/users/me/balance-history"
                | POINTS_HISTORY
                | "/users/me/login-activity"
                | "/users/me/profile"
                | "/users/me/password"
                | TEAM_DETAIL
                | "/users/me/preferences"
                | "/auth/me"
                | "/dashboard/ops-snapshot"
                | NOTIFICATION_DISMISS
                | NOTIFICATION_READ_ALL
                | NOTIFICATION_MARK_READ
                | "/rewards/admin/all"
                | "/settings/admin/all"
                | "/system/status"
                | "/points/stats"
                | "/points/settings"
                | "/vouchers/giveaways"
                | "/vouchers/giveaways/{id}"
                | "/vouchers"
                | "/upload/list"
                | "/vendors/admin/all"
                | DIGIFLAZZ_SYNC_SETTINGS
                | CATEGORY_ADMIN_CREATE
                | CATEGORY_ADMIN_UPDATE
                | OPERATOR_ADMIN_CREATE
                | OPERATOR_ADMIN_SORT_ORDER
                | OPERATOR_DETAIL
                | PRODUCT_TYPE_ADMIN_CREATE
                | PRODUCT_TYPE_ADMIN_SORT_ORDER
                | PRODUCT_TYPE_DETAIL
                | SLIDER_ADMIN_SORT_ORDER
                | VALIDATION_PRODUCT_DETAIL
                | VALIDATION_TAXONOMY_OPERATORS
                | VENDOR_STATS
        )
    {
        outbound = outbound.header("x-webtopup-user-id", identity.user.id.to_string());
    }
    if let Some(bearer) = bearer {
        outbound = outbound.header(header::AUTHORIZATION, bearer);
    }
    if slider_read {
        let timestamp = chrono::Utc::now().timestamp_millis().to_string();
        let correlation_id = trace.to_str().expect("hex trace ID");
        let assertion = slider_capability_assertion(
            config.upstream.secret(),
            &method,
            &target,
            &timestamp,
            correlation_id,
        );
        outbound = outbound
            .header("x-webtopup-slider-contract-version", "slider-revision-v1")
            .header("x-webtopup-slider-contract-timestamp", timestamp)
            .header("x-webtopup-slider-contract-assertion", assertion);
    }
    let granted = route.group.map(|group| {
        single(&parts.headers, "x-step-up-token")
            .map(str::trim)
            .filter(|token| {
                valid_grant(
                    token,
                    &config.step_up_key,
                    &identity,
                    group,
                    chrono::Utc::now().timestamp(),
                )
            })
            .map(|token| (group, token))
    });
    let mut response = if let Some(None) = granted {
        reply(
            StatusCode::FORBIDDEN,
            json!({"error":{"code":"AUTH_STEP_UP_REQUIRED","message":"Verifikasi ulang diperlukan untuk aksi sensitif","actionGroup":route.group}}),
        )
    } else {
        if let Some(Some((group, token))) = granted {
            outbound = outbound
                .header("x-webtopup-step-up-group", group)
                .header("x-webtopup-step-up-token", token);
        }
        if let Some(body) = body.as_ref() {
            outbound = outbound.json(body);
        }
        if let Some((content_type, bytes)) = multipart {
            outbound = outbound
                .header(header::CONTENT_TYPE, content_type)
                .body(bytes);
        }
        let mut response = match outbound.send().await {
            Ok(upstream)
                if matches!(
                    route.path,
                    SLIDER_ADMIN_ARCHIVED
                        | CATALOG_AUDIT
                        | POINTS_TRANSACTIONS
                        | ADMIN_TRANSACTION_LIST
                        | ADMIN_STUCK_TRANSACTIONS
                        | MANUAL_LIST
                        | DEPOSIT_ADMIN_ALL
                        | TEAM_ADMIN_LIST
                        | DIGIFLAZZ_SELLER_LIST
                        | DIGIFLAZZ_SELLER_LOGS
                        | IRS_SELLER_LIST
                        | IRS_SELLER_LOGS
                        | DIGIFLAZZ_INTERNAL_PURCHASES
                        | DIGIFLAZZ_WEBHOOK_LOGS
                        | TOKOVOUCHER_WEBHOOK_LOGS
                        | TOKOVOUCHER_PRODUCTS
                        | TOKOVOUCHER_SEARCH
                        | TOKOVOUCHER_INTERNAL_PURCHASES
                ) && upstream.status() == StatusCode::OK =>
            {
                stream_json_list(upstream)
            }
            Ok(upstream) => {
                if let Some(action) = rotation {
                    read_response(upstream, action, config.secure).await
                } else {
                    let status = upstream.status();
                    if matches!(
                        route.path,
                        VENDOR_HEALTH_EXPORT
                            | DIGIFLAZZ_SELLER_ADMIN_EXPORT
                            | DEPOSIT_ADMIN_EXPORT
                            | TRANSACTION_ADMIN_EXPORT
                            | AUDIT_LOGS_EXPORT
                            | SALES_REPORT_EXPORT
                    ) && status.is_success()
                    {
                        if single(upstream.headers(), "content-type").is_some_and(is_csv) {
                            stream_csv_response(upstream)
                        } else {
                            invalid_upstream()
                        }
                    } else if method == Method::HEAD {
                        let mut response = reply(status, Value::Null);
                        *response.body_mut() = axum::body::Body::empty();
                        response
                    } else if matches!(status.as_u16(), 400 | 413 | 415 | 422)
                        && !single(upstream.headers(), "content-type").is_some_and(is_json)
                    {
                        message(status, "Invalid request")
                    } else if route.path == VENDOR_LIST && status.is_success() {
                        vendor_response::<Vec<VendorSummary>>(upstream).await
                    } else if route.path == VENDOR_DETAIL && status.is_success() {
                        vendor_response::<VendorSummary>(upstream).await
                    } else {
                        match read_json(upstream).await {
                            Some(value) => reply(status, value),
                            None => invalid_upstream(),
                        }
                    }
                }
            }
            Err(_) => message(StatusCode::BAD_GATEWAY, "API v2 upstream unavailable"),
        };
        if matches!(
            route.path,
            "/auth/sessions/revoke-current" | "/auth/sessions/revoke-all"
        ) {
            clear(&mut response, config.secure);
        }
        response
    };
    if mutation && identity.user.role != "member" {
        audit(
            config,
            &identity,
            parts.uri.path(),
            &method,
            response.status(),
            ip,
            &trace,
        )
        .await;
    }
    response.headers_mut().insert("x-trace-id", trace);
    response
}

async fn audit(
    config: &Settings,
    identity: &Admission,
    path: &str,
    method: &Method,
    status: StatusCode,
    ip: IpAddr,
    trace: &HeaderValue,
) {
    let outcome = if status.as_u16() < 400 {
        "success"
    } else if matches!(status.as_u16(), 401 | 403) {
        "unauthorized"
    } else {
        "failed"
    };
    let trace_id = trace.to_str().expect("hex trace ID");
    let resource = match path.split('/').nth(1) {
        Some("auth") => "Auth",
        Some("users") => "User",
        Some("staff") => "staff",
        Some("articles") => "Article",
        Some("products") => "Product",
        Some("payment-methods" | "payment-categories") => "Payment",
        Some("categories") => "Product Categories",
        Some("operators") => "Product Operators",
        Some("product-types") => "Product Types",
        Some("sliders") => "Sliders",
        Some("validation-products") => "validation-products",
        Some("notifications") => "notifications",
        _ => unreachable!("fixed account route"),
    };
    let action = match *method {
        Method::PUT => "update",
        Method::DELETE => "delete",
        _ => "create",
    };
    let path = format!("/api/v2{path}");
    let body = json!({"actor":identity.user.id,"actorEmail":identity.user.email,"actorName":identity.user.email,"actorRole":identity.user.role,
        "action":action,"resource":resource,"method":method.as_str(),"path":path,"statusCode":status.as_u16(),"outcome":outcome,"correlation":trace_id,"ip":ip.to_string(),
        "summary":format!("{method} {path}"),"metadata":{"auditSource":"rust_gateway","actorId":identity.user.id,"traceId":trace_id,"correlationSource":"gateway"}});
    if !config
        .upstream
        .request(Method::POST, "/v2/internal/audit", trace)
        .timeout(std::time::Duration::from_secs(5))
        .json(&body)
        .send()
        .await
        .is_ok_and(|result| result.status().is_success())
    {
        tracing::error!(trace_id, "failed to persist staff account audit event");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::{delete, put};

    const ACTOR: &str = "12345678-1234-4234-8234-123456789abc";
    const SID: &str = "12345678-1234-4234-8234-123456789abd";
    const KEY: &[u8] = b"fixture-jwt-secret-only-for-local-tests";
    const AVATAR: &str = "--fixture\r\nContent-Disposition: form-data; name=\"file\"; filename=\"photo.png\"\r\n\r\nfixture\r\n--fixture--\r\n";

    #[tokio::test]
    async fn sales_report_export_requires_view_reports_and_bound_step_up() {
        const PATH: &str = "/reports/sales/export";
        const QUERY: &str = "startDate=2027-01-01&endDate=2027-01-31";
        const ACTOR_ID: &str = ACTOR;
        const SESSION_ID: &str = SID;
        assert_eq!(list_permission(PATH), Some("viewReports"));

        let now = chrono::Utc::now().timestamp();
        let token = |group: &str, sid: &str| {
            jsonwebtoken::encode(
                &jsonwebtoken::Header::default(),
                &json!({
                    "sub": ACTOR_ID,
                    "sid": sid,
                    "actionGroup": group,
                    "purpose": "step-up",
                    "iat": now - 1,
                    "exp": now + 60,
                    "jti": "12345678-1234-4234-8234-123456789abe"
                }),
                &jsonwebtoken::EncodingKey::from_secret(KEY),
            )
            .unwrap()
        };
        let valid_token = token("exports.sensitive", SESSION_ID);
        let wrong_group_token = token("security.password", SESSION_ID);
        let wrong_session_token = token("exports.sensitive", ACTOR_ID);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let upstream_token = valid_token.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer sales" {
                        vec!["viewReports"]
                    } else {
                        vec!["viewDashboard"]
                    };
                    Json(json!({"user":{"id":ACTOR_ID,"email":"staff@example.test","role":"admin","permissions":permissions},"sessionId":SESSION_ID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/reports/sales/export",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let calls = upstream_calls.clone();
                    let token = upstream_token.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.query(), Some(QUERY));
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR_ID);
                        assert_eq!(headers["x-webtopup-session-id"], SESSION_ID);
                        assert_eq!(headers["x-webtopup-step-up-group"], "exports.sensitive");
                        assert_eq!(headers["x-webtopup-step-up-token"], token);
                        (
                            StatusCode::OK,
                            [
                                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                                (header::CONTENT_DISPOSITION, "attachment; filename=\"sales-report-fixture.csv\""),
                            ],
                            "Internal ID,Tanggal\nfixture,2027-01-01T00:00:00Z\n",
                        )
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "sales-report-export-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?{QUERY}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("dashboard")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        for grant in [
            None,
            Some(wrong_group_token.as_str()),
            Some(wrong_session_token.as_str()),
        ] {
            let mut request = client.get(&url).bearer_auth("sales");
            if let Some(grant) = grant {
                request = request.header("x-step-up-token", grant);
            }
            assert_eq!(
                request.send().await.unwrap().status(),
                StatusCode::FORBIDDEN
            );
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("sales")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"sales-report-fixture.csv\""
        );
        assert_eq!(
            response.text().await.unwrap(),
            "Internal ID,Tanggal\nfixture,2027-01-01T00:00:00Z\n"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_transactions_export_requires_view_transactions_and_bound_step_up() {
        const PATH: &str = "/transactions/admin/export";
        const QUERY: &str = "status=pending&search=fixture";
        const NON_CSV_QUERY: &str = "status=pending&fixture=non-csv";
        const MISSING_CONTENT_TYPE_QUERY: &str = "status=pending&fixture=missing-content-type";
        const ACTOR_ID: &str = ACTOR;
        const SESSION_ID: &str = SID;
        assert_eq!(list_permission(PATH), Some("viewTransactions"));

        let now = chrono::Utc::now().timestamp();
        let token = |group: &str, sid: &str| {
            jsonwebtoken::encode(
                &jsonwebtoken::Header::default(),
                &json!({
                    "sub": ACTOR_ID,
                    "sid": sid,
                    "actionGroup": group,
                    "purpose": "step-up",
                    "iat": now - 1,
                    "exp": now + 60,
                    "jti": "12345678-1234-4234-8234-123456789abe"
                }),
                &jsonwebtoken::EncodingKey::from_secret(KEY),
            )
            .unwrap()
        };
        let valid_token = token("exports.sensitive", SESSION_ID);
        let wrong_group_token = token("security.password", SESSION_ID);
        let wrong_session_token = token("exports.sensitive", ACTOR_ID);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let upstream_token = valid_token.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer transactions" {
                        vec!["viewTransactions"]
                    } else {
                        vec!["viewProducts"]
                    };
                    Json(json!({"user":{"id":ACTOR_ID,"email":"staff@example.test","role":"admin","permissions":permissions},"sessionId":SESSION_ID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/transactions/admin/export",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let calls = upstream_calls.clone();
                    let token = upstream_token.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let content_type = match uri.query() {
                            Some(query) if query == QUERY => Some("text/csv; charset=utf-8"),
                            Some(query) if query == NON_CSV_QUERY => Some("application/json"),
                            Some(query) if query == MISSING_CONTENT_TYPE_QUERY => None,
                            unexpected => panic!("unexpected export fixture query: {unexpected:?}"),
                        };
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR_ID);
                        assert_eq!(headers["x-webtopup-session-id"], SESSION_ID);
                        assert_eq!(headers["x-webtopup-step-up-group"], "exports.sensitive");
                        assert_eq!(headers["x-webtopup-step-up-token"], token);
                        let mut response_headers = HeaderMap::new();
                        if let Some(content_type) = content_type {
                            response_headers.insert(
                                header::CONTENT_TYPE,
                                HeaderValue::from_static(content_type),
                            );
                        }
                        response_headers.insert(
                            header::CONTENT_DISPOSITION,
                            HeaderValue::from_static(
                                "attachment; filename=\"admin-transactions-fixture.csv\"",
                            ),
                        );
                        (
                            StatusCode::OK,
                            response_headers,
                            "invoice,status\nfixture-invoice,pending\n",
                        )
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "transaction-admin-export-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?{QUERY}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("products")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        for grant in [
            None,
            Some(wrong_group_token.as_str()),
            Some(wrong_session_token.as_str()),
        ] {
            let mut request = client.get(&url).bearer_auth("transactions");
            if let Some(grant) = grant {
                request = request.header("x-step-up-token", grant);
            }
            let response = request.send().await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("transactions")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"admin-transactions-fixture.csv\""
        );
        assert_eq!(
            response.text().await.unwrap(),
            "invoice,status\nfixture-invoice,pending\n"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        for query in [NON_CSV_QUERY, MISSING_CONTENT_TYPE_QUERY] {
            let invalid_response = client
                .get(format!("{base}{PATH}?{query}"))
                .bearer_auth("transactions")
                .header("x-step-up-token", &valid_token)
                .send()
                .await
                .unwrap();
            assert_eq!(invalid_response.status(), StatusCode::BAD_GATEWAY);
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        let post = client
            .post(&url)
            .bearer_auth("transactions")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert!(post.status().is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn audit_logs_export_requires_manage_team_and_bound_step_up() {
        const PATH: &str = "/audit-logs/export";
        const QUERY: &str = "from=fixture&action=read&limit=50";
        const TRUNCATED_QUERY: &str = "from=fixture&truncated=true";
        const ACTOR_ID: &str = ACTOR;
        const SESSION_ID: &str = SID;
        assert_eq!(list_permission(PATH), Some("manageTeam"));

        let now = chrono::Utc::now().timestamp();
        let token = |group: &str, sid: &str| {
            jsonwebtoken::encode(
                &jsonwebtoken::Header::default(),
                &json!({
                    "sub": ACTOR_ID,
                    "sid": sid,
                    "actionGroup": group,
                    "purpose": "step-up",
                    "iat": now - 1,
                    "exp": now + 60,
                    "jti": "12345678-1234-4234-8234-123456789abe"
                }),
                &jsonwebtoken::EncodingKey::from_secret(KEY),
            )
            .unwrap()
        };
        let valid_token = token("exports.sensitive", SESSION_ID);
        let wrong_group_token = token("security.password", SESSION_ID);
        let wrong_session_token = token("exports.sensitive", ACTOR_ID);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let upstream_token = valid_token.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer audit" {
                        vec!["manageTeam"]
                    } else {
                        vec!["viewTeam"]
                    };
                    Json(json!({"user":{"id":ACTOR_ID,"email":"staff@example.test","role":"admin","permissions":permissions},"sessionId":SESSION_ID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/audit-logs/export",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let calls = upstream_calls.clone();
                    let token = upstream_token.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let truncated = match uri.query() {
                            Some(QUERY) => false,
                            Some(TRUNCATED_QUERY) => true,
                            unexpected => panic!("unexpected audit export fixture query: {unexpected:?}"),
                        };
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR_ID);
                        assert_eq!(headers["x-webtopup-session-id"], SESSION_ID);
                        assert_eq!(headers["x-webtopup-step-up-group"], "exports.sensitive");
                        assert_eq!(headers["x-webtopup-step-up-token"], token);
                        let mut response_headers = HeaderMap::new();
                        response_headers.insert(
                            header::CONTENT_TYPE,
                            HeaderValue::from_static("text/csv; charset=utf-8"),
                        );
                        response_headers.insert(
                            header::CONTENT_DISPOSITION,
                            HeaderValue::from_static("attachment; filename=\"audit-fixture.csv\""),
                        );
                        response_headers.insert("x-export-limit", HeaderValue::from_static("5000"));
                        response_headers.insert(
                            "x-export-truncated",
                            HeaderValue::from_static(if truncated { "true" } else { "false" }),
                        );
                        (
                            StatusCode::OK,
                            response_headers,
                            "timestamp,action\nfixture,read\n",
                        )
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "audit-export-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?{QUERY}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("viewer")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        for grant in [
            None,
            Some(wrong_group_token.as_str()),
            Some(wrong_session_token.as_str()),
        ] {
            let mut request = client.get(&url).bearer_auth("audit");
            if let Some(grant) = grant {
                request = request.header("x-step-up-token", grant);
            }
            let response = request.send().await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("audit")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"audit-fixture.csv\""
        );
        assert_eq!(response.headers()["x-export-limit"], "5000");
        assert_eq!(response.headers()["x-export-truncated"], "false");
        assert_eq!(
            response.text().await.unwrap(),
            "timestamp,action\nfixture,read\n"
        );
        let truncated_response = client
            .get(format!("{base}{PATH}?{TRUNCATED_QUERY}"))
            .bearer_auth("audit")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(truncated_response.status(), StatusCode::OK);
        assert_eq!(truncated_response.headers()["x-export-limit"], "5000");
        assert_eq!(truncated_response.headers()["x-export-truncated"], "true");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn deposit_queue_snapshot_requires_view_deposits_and_forwards_context() {
        const PATH: &str = "/deposits/queue-snapshot";
        const QUERY: &str = "scope=mine&status=pending";
        const ACTOR_ID: &str = ACTOR;
        const SESSION_ID: &str = SID;
        assert_eq!(list_permission(PATH), Some("viewDeposits"));

        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permissions = match headers[header::AUTHORIZATION].to_str().unwrap() {
                        "Bearer deposits" => vec!["viewDeposits"],
                        "Bearer approve" => vec!["approveDeposits"],
                        _ => vec!["viewProducts"],
                    };
                    Json(json!({"user":{"id":ACTOR_ID,"email":"staff@example.test","role":"admin","permissions":permissions},"sessionId":SESSION_ID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/deposits/queue-snapshot",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let calls = upstream_calls.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.query(), Some(QUERY));
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR_ID);
                        assert_eq!(headers["x-webtopup-session-id"], SESSION_ID);
                        Json(json!({"ok":true,"user":{"id":ACTOR_ID},"summary":{"pending":3}}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "deposit-queue-snapshot-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?{QUERY}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("deposits")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.json::<Value>().await.unwrap();
        assert_eq!(body["ok"], true);
        assert_eq!(body["user"]["id"], ACTOR_ID);
        assert_eq!(body["summary"]["pending"], 3);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        let approve_only = client
            .get(&url)
            .bearer_auth("approve")
            .send()
            .await
            .unwrap();
        assert_eq!(approve_only.status(), StatusCode::OK);
        let body = approve_only.json::<Value>().await.unwrap();
        assert_eq!(body["ok"], true);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_deposit_export_requires_view_deposits_and_bound_step_up() {
        const PATH: &str = "/deposits/admin/export";
        const QUERY: &str = "invoiceId=fixture-deposit&userQuery=fixture%2Buser&totalTransfer=100&status=pending&assignment=mine";
        const ACTOR_ID: &str = "12345678-1234-4234-8234-123456789abc";
        const SESSION_ID: &str = "12345678-1234-4234-8234-123456789abd";
        const KEY: &[u8] = b"fixture-jwt-secret-only-for-local-tests";
        assert_eq!(list_permission(PATH), Some("viewDeposits"));

        let now = chrono::Utc::now().timestamp();
        let token = |group: &str, sid: &str| {
            jsonwebtoken::encode(
                &jsonwebtoken::Header::default(),
                &json!({
                    "sub": ACTOR_ID,
                    "sid": sid,
                    "actionGroup": group,
                    "purpose": "step-up",
                    "iat": now - 1,
                    "exp": now + 60,
                    "jti": "12345678-1234-4234-8234-123456789abe"
                }),
                &jsonwebtoken::EncodingKey::from_secret(KEY),
            )
            .unwrap()
        };
        let valid_token = token("exports.sensitive", SESSION_ID);
        let wrong_group_token = token("finance.deposit_approval", SESSION_ID);
        let wrong_session_token = token("exports.sensitive", ACTOR_ID);
        let csv = format!("\u{FEFF}invoice,status\n{}", "x".repeat(MAX_BODY + 256));
        let expected_len = csv.len();
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let upstream_token = valid_token.clone();
        let upstream_csv = csv.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], PATH);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer deposit-view" {
                        vec!["viewDeposits"]
                    } else {
                        vec!["viewProducts"]
                    };
                    Json(json!({"user":{"id":ACTOR_ID,"email":"staff@example.test","role":"admin","permissions":permissions},"sessionId":SESSION_ID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/deposits/admin/export",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let calls = upstream_calls.clone();
                    let token = upstream_token.clone();
                    let csv = upstream_csv.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.query(), Some(QUERY));
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR_ID);
                        assert_eq!(headers["x-webtopup-session-id"], SESSION_ID);
                        assert_eq!(headers["x-webtopup-step-up-group"], "exports.sensitive");
                        assert_eq!(headers["x-webtopup-step-up-token"], token);
                        (
                            StatusCode::OK,
                            [
                                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                                (header::CONTENT_DISPOSITION, "attachment; filename=\"admin-deposits-fixture.csv\""),
                            ],
                            csv,
                        )
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "deposit-admin-export-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?{QUERY}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("products")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        let no_step_up = client
            .get(&url)
            .bearer_auth("deposit-view")
            .send()
            .await
            .unwrap();
        assert_eq!(no_step_up.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            no_step_up.json::<Value>().await.unwrap()["error"]["actionGroup"],
            "exports.sensitive"
        );
        let wrong_group = client
            .get(&url)
            .bearer_auth("deposit-view")
            .header("x-step-up-token", &wrong_group_token)
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_group.status(), StatusCode::FORBIDDEN);
        let wrong_session = client
            .get(&url)
            .bearer_auth("deposit-view")
            .header("x-step-up-token", &wrong_session_token)
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_session.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("deposit-view")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"admin-deposits-fixture.csv\""
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        let body = response.bytes().await.unwrap();
        assert_eq!(body.len(), expected_len);
        assert!(body.len() > MAX_BODY);
        assert!(body.starts_with("\u{FEFF}invoice,status\n".as_bytes()));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let post = client
            .post(&url)
            .bearer_auth("deposit-view")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert!(post.status().is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn vendor_health_export_requires_manage_vendors_and_bound_step_up() {
        const PATH: &str = "/vendors/health/export";
        assert_eq!(list_permission(PATH), Some("manageVendors"));
        const ACTOR_ID: &str = "12345678-1234-4234-8234-123456789abc";
        const SESSION_ID: &str = "12345678-1234-4234-8234-123456789abd";
        const KEY: &[u8] = b"fixture-jwt-secret-only-for-local-tests";

        let now = chrono::Utc::now().timestamp();
        let token = |group: &str, sid: &str| {
            jsonwebtoken::encode(
                &jsonwebtoken::Header::default(),
                &json!({
                    "sub": ACTOR_ID,
                    "sid": sid,
                    "actionGroup": group,
                    "purpose": "step-up",
                    "iat": now - 1,
                    "exp": now + 60,
                    "jti": "12345678-1234-4234-8234-123456789abe"
                }),
                &jsonwebtoken::EncodingKey::from_secret(KEY),
            )
            .unwrap()
        };
        let valid_token = token("exports.sensitive", SESSION_ID);
        let wrong_group_token = token("integrations.credentials", SESSION_ID);
        let wrong_session_token = token("exports.sensitive", ACTOR_ID);
        let expected_csv = format!("\u{FEFF}vendor,status\n{}", "x".repeat(MAX_BODY + 128));
        let expected_length = expected_csv.len();
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let upstream_calls = calls.clone();
        let upstream_token = valid_token.clone();
        let upstream_csv = expected_csv.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], PATH);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer vendor-manager" {
                        vec!["manageVendors"]
                    } else {
                        vec!["viewProducts"]
                    };
                    Json(json!({"user":{"id":ACTOR_ID,"email":"staff@example.test","role":"admin","permissions":permissions},"sessionId":SESSION_ID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/health/export",
                get(move |headers: HeaderMap| {
                    let calls = upstream_calls.clone();
                    let token = upstream_token.clone();
                    let csv = upstream_csv.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR_ID);
                        assert_eq!(headers["x-webtopup-session-id"], SESSION_ID);
                        assert_eq!(headers["x-webtopup-step-up-group"], "exports.sensitive");
                        assert_eq!(headers["x-webtopup-step-up-token"], token);
                        (
                            StatusCode::OK,
                            [
                                (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                                (header::CONTENT_DISPOSITION, "attachment; filename=\"vendor-health-fixture.csv\""),
                            ],
                            csv,
                        )
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "vendor-health-export-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let no_permission = client
            .get(&url)
            .bearer_auth("viewer")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(no_permission.status(), StatusCode::FORBIDDEN);
        let no_step_up = client
            .get(&url)
            .bearer_auth("vendor-manager")
            .send()
            .await
            .unwrap();
        assert_eq!(no_step_up.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            no_step_up.json::<Value>().await.unwrap()["error"]["actionGroup"],
            "exports.sensitive"
        );
        let wrong_group = client
            .get(&url)
            .bearer_auth("vendor-manager")
            .header("x-step-up-token", &wrong_group_token)
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_group.status(), StatusCode::FORBIDDEN);
        let wrong_session = client
            .get(&url)
            .bearer_auth("vendor-manager")
            .header("x-step-up-token", &wrong_session_token)
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_session.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("vendor-manager")
            .header("x-step-up-token", &valid_token)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"vendor-health-fixture.csv\""
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        let body = response.bytes().await.unwrap();
        assert_eq!(body.len(), expected_length);
        assert!(body.starts_with("\u{FEFF}vendor,status\n".as_bytes()));
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn account_routes_use_admitted_identity_and_require_bound_staff_grants() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                if headers[header::AUTHORIZATION] != "Bearer fixture" {
                    return auth_error(StatusCode::UNAUTHORIZED, "AUTH_TOKEN_INVALID", "Unauthorized");
                }
                assert!(matches!(body["path"].as_str(), Some("/auth/sessions" | "/staff/me/profile" | "/staff/me/avatar")));
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"admin"},"sessionId":SID,"admissionKind":"ordinary"})).into_response()
            }))
            .route("/v2/auth/sessions", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-session-id"], SID);
                assert!(!headers.contains_key("x-webtopup-user-role"));
                Json(json!({"sessions":[{"sessionId":SID,"isCurrent":true}]}))
            }))
            .route("/v2/staff/me/profile", put(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(headers["x-webtopup-step-up-group"], "security.password");
                assert!(headers.contains_key("x-webtopup-step-up-token"));
                Json(json!({"profile":body}))
            }))
            .route("/v2/staff/me/avatar", post(|headers: HeaderMap, bytes: axum::body::Bytes| async move {
                assert_eq!(headers[header::CONTENT_TYPE], "multipart/form-data; boundary=fixture");
                assert_eq!(bytes, AVATAR);
                Json(json!({"avatarUrl":"/uploads/avatars/fixture.png"}))
            }).delete(|| async { Json(json!({"avatarUrl":""})) }))
            .route("/v2/internal/audit", post(|Json(body): Json<Value>| async move {
                assert_eq!(body["actor"], ACTOR);
                assert!(body["metadata"].get("body").is_none());
                StatusCode::CREATED
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "account-fixture".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let avatar = format!("{base}/staff/me/avatar");
        let upload = || {
            client
                .post(&avatar)
                .bearer_auth("fixture")
                .header(header::ORIGIN, "https://example.test")
        };
        let response = upload()
            .header(header::CONTENT_TYPE, "application/json")
            .body("{}")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        let response = upload()
            .header(
                header::CONTENT_TYPE,
                "multipart/form-data; boundary=fixture",
            )
            .body(vec![0; 6 * 1024 * 1024 + 1])
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        let response = upload()
            .header(
                header::CONTENT_TYPE,
                "multipart/form-data; boundary=fixture",
            )
            .body(AVATAR)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap()["avatarUrl"],
            "/uploads/avatars/fixture.png"
        );
        let response = client
            .delete(&avatar)
            .bearer_auth("fixture")
            .header(header::ORIGIN, "https://example.test")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.json::<Value>().await.unwrap()["avatarUrl"], "");
        let sessions = format!("{base}/auth/sessions");
        let response = client.get(&sessions).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        let response = client
            .get(&sessions)
            .bearer_auth("fixture")
            .header("x-webtopup-session-id", ACTOR)
            .header("x-webtopup-user-role", "owner")
            .send()
            .await
            .unwrap();
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.json::<Value>().await.unwrap()["sessions"][0]["sessionId"],
            SID
        );
        let profile = format!("{base}/staff/me/profile");
        let update = || {
            client
                .put(&profile)
                .bearer_auth("fixture")
                .header(header::ORIGIN, "https://example.test")
                .json(&json!({"name":"Updated"}))
        };
        let response = update()
            .header("x-webtopup-step-up-group", "security.password")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.json::<Value>().await.unwrap()["error"]["actionGroup"],
            "security.password"
        );
        let now = chrono::Utc::now().timestamp();
        for (sid, exp, status) in [
            (ACTOR, now + 60, StatusCode::FORBIDDEN),
            (SID, now, StatusCode::FORBIDDEN),
            (SID, now + 60, StatusCode::OK),
        ] {
            let token = jsonwebtoken::encode(&jsonwebtoken::Header::default(), &json!({"sub":ACTOR,"sid":sid,"actionGroup":"security.password","purpose":"step-up","iat":now-1,"exp":exp,"jti":ACTOR}), &jsonwebtoken::EncodingKey::from_secret(KEY)).unwrap();
            let response = update()
                .header("x-step-up-token", token)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            if status == StatusCode::OK {
                assert_eq!(
                    response.json::<Value>().await.unwrap()["profile"]["name"],
                    "Updated"
                );
            }
        }
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn slider_admin_all_requires_manage_settings_and_signs_capability() {
        check_slider_read("/sliders/admin/all", "/v2/sliders/admin/all").await;
    }

    #[tokio::test]
    async fn slider_admin_archived_requires_manage_settings_and_signs_capability() {
        check_slider_read("/sliders/admin/archived", "/v2/sliders/admin/archived").await;
    }

    #[tokio::test]
    async fn slider_sort_order_forwards_disabled_contract_and_audits_failure() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/sliders/admin/sort-order");
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer settings" {
                        vec!["manageSettings"]
                    } else {
                        vec!["viewProducts"]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/sliders/admin/sort-order",
                put(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["orders"][0]["id"], "slider-a");
                        (
                            StatusCode::METHOD_NOT_ALLOWED,
                            Json(json!({"message":"Legacy slider sorting is disabled","error":{"code":"SLIDER_LEGACY_REORDER_DISABLED","message":"Legacy slider sorting is disabled"}})),
                        )
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Sliders");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/sliders/admin/sort-order");
                        assert_eq!(body["statusCode"], 405);
                        assert_eq!(body["outcome"], "failed");
                        Json(json!({"id":1,"outcome":"failed"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "slider-sort-order-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/sliders/admin/sort-order");
        let payload = json!({"orders":[{"id":"slider-a","sortOrder":0}]});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("settings")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["error"]["code"],
            "SLIDER_LEGACY_REORDER_DISABLED"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    async fn check_slider_read(path: &'static str, upstream_path: &'static str) {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;

        const PROXY_SECRET: &str = "fixture-secret-only-for-local-tests";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], path);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer settings" {
                        vec!["manageSettings"]
                    } else {
                        vec!["viewProducts"]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                upstream_path,
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-api-v2-proxy-secret"], PROXY_SECRET);
                        assert_eq!(headers[header::AUTHORIZATION], "Bearer settings");
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert!(!headers.contains_key(header::COOKIE));
                        assert_eq!(uri.path(), upstream_path);
                        assert!(uri.query().is_none());
                        assert_eq!(headers["x-webtopup-slider-contract-version"], "slider-revision-v1");
                        let timestamp = headers["x-webtopup-slider-contract-timestamp"].to_str().unwrap();
                        assert!(timestamp.bytes().all(|byte| byte.is_ascii_digit()));
                        let correlation = headers["x-webtopup-correlation-id"].to_str().unwrap();
                        let input = ["slider-contract-capability/v1", "GET", upstream_path, timestamp, correlation].join("\n");
                        let mut mac = Hmac::<Sha256>::new_from_slice(PROXY_SECRET.as_bytes()).unwrap();
                        mac.update(input.as_bytes());
                        let expected = format!("{:x}", mac.finalize().into_bytes());
                        assert_eq!(headers["x-webtopup-slider-contract-assertion"], expected);
                        let mut sliders = Vec::new();
                        if path == SLIDER_ADMIN_ARCHIVED {
                            let title = "x".repeat(128);
                            for id in 0..8192 {
                                sliders.push(json!({"id":id,"title":title,"lifecycle":"archived"}));
                            }
                        }
                        Json(json!({"sliders":sliders,"revision":7,"mutationContract":"slider-revision-v1"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, PROXY_SECRET).unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "slider-admin-all".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{path}?page=2&limit=5");
        let anonymous = client.get(&url).send().await.unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .get(&url)
            .bearer_auth("no-settings")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .get(&url)
            .bearer_auth("settings")
            .header(header::COOKIE, "wb_refresh=must-not-forward")
            .header("x-webtopup-user-id", "spoofed-user")
            .header("x-webtopup-slider-contract-version", "spoofed-version")
            .header("x-webtopup-slider-contract-assertion", "spoofed-assertion")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        for name in ["cache-control", "cdn-cache-control", "surrogate-control"] {
            assert_eq!(allowed.headers()[name], "no-store");
        }
        assert!(allowed.headers().contains_key("x-trace-id"));
        let bytes = allowed.bytes().await.unwrap();
        let snapshot: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(snapshot["mutationContract"], "slider-revision-v1");
        assert_eq!(snapshot["revision"], 7);
        if path == SLIDER_ADMIN_ARCHIVED {
            assert!(bytes.len() > 1024 * 1024);
            assert_eq!(snapshot["sliders"][8191]["id"], 8191);
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let method_not_allowed = client
            .post(&url)
            .bearer_auth("settings")
            .header(header::ORIGIN, "https://example.test")
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(method_not_allowed.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn catalog_routes_require_admitted_permissions_and_forward_ids() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                let permission = match (headers[header::AUTHORIZATION].to_str().unwrap_or(""), body["path"].as_str()) {
                    ("Bearer settings", Some("/products" | "/products/{id}")) => "manageSettings",
                    (_, Some("/articles" | "/articles/{slug}")) => "manageSettings",
                    (_, Some("/products" | "/products/{id}")) => "manageProducts",
                    (_, Some("/payment-methods/active" | "/payment-categories/active")) => "authenticated",
                    _ => "none",
                };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"})).into_response()
            }))
            .route("/v2/articles", post(|headers: HeaderMap| async move {
                assert_eq!(headers[header::AUTHORIZATION], "Bearer fixture");
                Json(json!({"status":"created"}))
            }))
            .route("/v2/articles/{slug}", put(|request: Request| async move {
                assert_eq!(request.uri().path(), "/v2/articles/fixture");
                Json(json!({"status":"updated"}))
            }))
            .route("/v2/products", post(|| async { Json(json!({"status":"created"})) }))
            .route("/v2/products/{id}", delete(|request: Request| async move {
                assert_eq!(request.uri().path(), "/v2/products/fixture");
                Json(json!({"status":"deleted"}))
            }))
            .route("/v2/payment-methods/active", get(|| async { Json(json!({"methods":[]})) }))
            .route("/v2/payment-categories/active", get(|| async { Json(json!({"categories":[]})) }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "catalog-fixture".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let denied = client
            .delete(format!("{base}/products/fixture"))
            .bearer_auth("settings")
            .header(header::ORIGIN, "https://example.test")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            denied.json::<Value>().await.unwrap()["message"],
            "Forbidden: Permission denied"
        );
        for (method, path, status) in [
            (Method::POST, "/articles", StatusCode::OK),
            (Method::PUT, "/articles/fixture", StatusCode::OK),
            (Method::POST, "/products", StatusCode::OK),
            (Method::DELETE, "/products/fixture", StatusCode::OK),
            (Method::GET, "/payment-methods/active", StatusCode::OK),
            (Method::GET, "/payment-categories/active", StatusCode::OK),
        ] {
            let response = client
                .request(method, format!("{base}{path}"))
                .bearer_auth("fixture")
                .header(header::ORIGIN, "https://example.test")
                .json(&json!({}))
                .send()
                .await
                .unwrap();
            assert_eq!(response.status(), status, "{path}");
        }
        let traversal = client
            .put(format!("{base}/articles/../secret"))
            .bearer_auth("fixture")
            .header(header::ORIGIN, "https://example.test")
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(traversal.status(), StatusCode::NOT_FOUND);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn member_transaction_reads_forward_only_admitted_member_identity() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/transactions");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/transactions", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                Json(json!([{"_id":"txn"}]))
            }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "transactions".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/transactions",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/transactions")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("staff", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        let response = call("member", Method::GET).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY)
                .await
                .unwrap()
                .as_ref(),
            br#"[{"_id":"txn"}]"#.as_slice()
        );
        source_task.abort();
    }

    #[tokio::test]
    async fn member_deposit_reads_forward_only_admitted_member_identity() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/deposits");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/deposits", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                Json(json!([{"_id":"deposit"}]))
            }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "deposits".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/deposits",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/deposits")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("staff").await.status(), StatusCode::FORBIDDEN);
        let response = call("member").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY)
                .await
                .unwrap()
                .as_ref(),
            br#"[{"_id":"deposit"}]"#.as_slice()
        );
        source_task.abort();
    }

    #[tokio::test]
    async fn member_deposit_creation_forwards_only_admitted_member_identity() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/deposits");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/deposits", post(move |headers: HeaderMap, Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                    assert!(body["amount"].is_number());
                    Json(json!({"deposit":{"id":"deposit"}}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "deposit-create".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/deposits",
            method: MethodFilter::GET.or(MethodFilter::POST),
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::POST)
                .uri("/deposits")
                .header(header::ORIGIN, "https://example.test")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::from(
                    r#"{"amount":10000,"paymentMethodId":"method"}"#,
                ))
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("staff").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("member").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn member_balance_history_reads_forward_only_admitted_member_identity() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/users/me/balance-history");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/users/me/balance-history", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                Json(json!({"items":[{"id":"ledger"}]}))
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "balance-history".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/users/me/balance-history",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/users/me/balance-history")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("staff").await.status(), StatusCode::FORBIDDEN);
        let response = call("member").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY)
                .await
                .unwrap()
                .as_ref(),
            br#"{"items":[{"id":"ledger"}]}"#.as_slice()
        );
        source_task.abort();
    }

    #[tokio::test]
    async fn member_points_history_reads_only_admitted_member_identity() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], "/points/history");
                    let role = if headers[header::AUTHORIZATION] == "Bearer member" {
                        "member"
                    } else {
                        "cs"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/points/history",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                        assert_eq!(uri.query(), Some("transactionType=earn&page=3&limit=12"));
                        Json(json!({"items":[{"id":"synthetic-points-entry"}]}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "member-points-history-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/points/history?transactionType=earn&page=3&limit=12");

        let staff = client.get(&url).bearer_auth("staff").send().await.unwrap();
        assert_eq!(staff.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let member = client.get(&url).bearer_auth("member").send().await.unwrap();
        assert_eq!(member.status(), StatusCode::OK);
        assert_eq!(
            member.json::<Value>().await.unwrap(),
            json!({"items":[{"id":"synthetic-points-entry"}]})
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn member_login_activity_reads_forward_only_admitted_member_identity() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/users/me/login-activity");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/users/me/login-activity", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                Json(json!({"items":[{"id":"login"}]}))
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "login-activity".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/users/me/login-activity",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/users/me/login-activity")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("staff").await.status(), StatusCode::FORBIDDEN);
        let response = call("member").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY)
                .await
                .unwrap()
                .as_ref(),
            br#"{"items":[{"id":"login"}]}"#.as_slice()
        );
        source_task.abort();
    }

    #[tokio::test]
    async fn auth_me_forwards_admitted_identity_for_member_and_staff() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/auth/me");
                let role = headers[header::AUTHORIZATION].to_str().unwrap().trim_start_matches("Bearer ");
                Json(json!({"user":{"id":ACTOR,"email":"user@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/auth/me", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                let role = headers[header::AUTHORIZATION].to_str().unwrap().trim_start_matches("Bearer ");
                Json(json!({"user":{"id":ACTOR,"role":role}}))
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "auth-me".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/auth/me",
            method: MethodFilter::GET,
            group: None,
        };
        for role in ["member", "cs"] {
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            let response = handle(config.clone(), request, route).await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                to_bytes(response.into_body(), MAX_BODY)
                    .await
                    .unwrap()
                    .as_ref(),
                format!(r#"{{"user":{{"id":"{ACTOR}","role":"{role}"}}}}"#).as_bytes()
            );
        }
        source_task.abort();
    }

    #[tokio::test]
    async fn member_api_key_read_requires_admitted_member_identity() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let app_calls = calls.clone();
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], "/api/key");
                    let role = if headers[header::AUTHORIZATION] == "Bearer member" {
                        "member"
                    } else {
                        "cs"
                    };
                    Json(json!({
                        "user":{"id":ACTOR,"email":"member@example.test","role":role},
                        "sessionId":SID,
                        "admissionKind":"ordinary"
                    }))
                }),
            )
            .route(
                "/v2/api/key",
                axum::routing::get(move |headers: HeaderMap| {
                    let calls = app_calls.clone();
                    async move {
                        calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(
                            headers["x-api-v2-proxy-secret"],
                            "fixture-secret-only-for-local-tests"
                        );
                        assert!(!headers.contains_key(header::COOKIE));
                        Json(json!({
                            "memberId":"fixture-member",
                            "hasApiKey":true,
                            "apiKey":"fixture-api-key",
                            "secret":null,
                            "hasSecret":true
                        }))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "api-key-read".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let missing = client.get(format!("{base}/api/key")).send().await.unwrap();
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        let staff = client
            .get(format!("{base}/api/key"))
            .bearer_auth("staff")
            .send()
            .await
            .unwrap();
        assert_eq!(staff.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let member = client
            .get(format!("{base}/api/key"))
            .bearer_auth("member")
            .send()
            .await
            .unwrap();
        assert_eq!(member.status(), StatusCode::OK);
        let payload = member.json::<Value>().await.unwrap();
        assert_eq!(payload["memberId"], "fixture-member");
        assert_eq!(payload["apiKey"], "fixture-api-key");
        assert_eq!(payload["secret"], Value::Null);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn member_profile_reads_forward_only_admitted_member_identity() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/users/me/profile");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/users/me/profile", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                Json(json!({"profile":{"id":ACTOR}}))
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "profile".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/users/me/profile",
            method: MethodFilter::GET.or(MethodFilter::PUT),
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/users/me/profile")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("staff").await.status(), StatusCode::FORBIDDEN);
        let response = call("member").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            to_bytes(response.into_body(), MAX_BODY)
                .await
                .unwrap()
                .as_ref(),
            format!(r#"{{"profile":{{"id":"{ACTOR}"}}}}"#).as_bytes()
        );
        source_task.abort();
    }

    #[tokio::test]
    async fn preferences_forward_admitted_identity_for_member_and_staff() {
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/users/me/preferences");
                let role = headers[header::AUTHORIZATION].to_str().unwrap().trim_start_matches("Bearer ");
                Json(json!({"user":{"id":ACTOR,"email":"user@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/users/me/preferences", get(|headers: HeaderMap| async move {
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                let role = headers[header::AUTHORIZATION].to_str().unwrap().trim_start_matches("Bearer ");
                Json(json!({"preferences":{"role":role}}))
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "preferences".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/users/me/preferences",
            method: MethodFilter::GET.or(MethodFilter::PUT),
            group: None,
        };
        for role in ["member", "cs"] {
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/users/me/preferences")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            let response = handle(config.clone(), request, route).await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                to_bytes(response.into_body(), MAX_BODY)
                    .await
                    .unwrap()
                    .as_ref(),
                format!(r#"{{"preferences":{{"role":"{role}"}}}}"#).as_bytes()
            );
        }
        source_task.abort();
    }

    #[tokio::test]
    async fn member_password_change_forwards_only_admitted_member_identity() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/users/me/password");
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":role},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/users/me/password", put(move |headers: HeaderMap, Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                    assert!(body["currentPassword"].is_string());
                    Json(json!({"message":"Password berhasil diubah"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "password".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/users/me/password",
            method: MethodFilter::PUT,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::PUT)
                .uri("/users/me/password")
                .header(header::ORIGIN, "https://example.test")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::from(
                    r#"{"currentPassword":"old","newPassword":"new","confirmPassword":"new"}"#,
                ))
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("staff").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = call("member").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn notification_summary_requires_dashboard_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/notifications/admin/summary");
                let permission = if headers[header::AUTHORIZATION] == "Bearer dashboard" { "viewDashboard" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/notifications/admin/summary", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!({"unread":1})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "notifications".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/notifications/admin/summary",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/notifications/admin/summary")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("products").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("dashboard").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn notification_dismiss_requires_dashboard_permission_and_forwards_context() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "POST");
                assert_eq!(body["path"], "/notifications/admin/{id}/dismiss");
                let permission = if headers[header::AUTHORIZATION] == "Bearer dashboard" { "viewDashboard" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/notifications/admin/{id}/dismiss", post(move |headers: HeaderMap, uri: axum::http::Uri, Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(uri.path(), "/v2/notifications/admin/notification-42/dismiss");
                    assert_eq!(uri.query(), Some("source=dashboard"));
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    assert_eq!(body["dismissed"], true);
                    Json(json!({"success":true,"dismissed":true}))
                }
            }))
            .route("/v2/internal/audit", post(move |Json(body): Json<Value>| {
                let audit_seen = audit_seen.clone();
                async move {
                    audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(body["resource"], "notifications");
                    assert_eq!(body["action"], "create");
                    assert_eq!(body["path"], "/api/v2/notifications/admin/notification-42/dismiss");
                    assert_eq!(body["outcome"], "success");
                    Json(json!({"id":1,"outcome":"success"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "notification-dismiss-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/notifications/admin/notification-42/dismiss?source=dashboard");
        let payload = json!({"dismissed":true});
        let anonymous = client
            .post(&url)
            .header("origin", "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .post(&url)
            .header("origin", "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .post(&url)
            .header("origin", "https://example.test")
            .bearer_auth("dashboard")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(allowed.json::<Value>().await.unwrap()["dismissed"], true);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn notification_read_all_requires_dashboard_permission_and_forwards_context() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "POST");
                assert_eq!(body["path"], "/notifications/admin/read-all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer dashboard" { "viewDashboard" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/notifications/admin/read-all", post(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(uri.path(), "/v2/notifications/admin/read-all");
                    assert_eq!(uri.query(), Some("source=dashboard"));
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    Json(json!({"success":true,"updated":3}))
                }
            }))
            .route("/v2/internal/audit", post(move |Json(body): Json<Value>| {
                let audit_seen = audit_seen.clone();
                async move {
                    audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(body["resource"], "notifications");
                    assert_eq!(body["action"], "create");
                    assert_eq!(body["path"], "/api/v2/notifications/admin/read-all");
                    assert_eq!(body["outcome"], "success");
                    Json(json!({"id":1,"outcome":"success"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "notification-read-all-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/notifications/admin/read-all?source=dashboard");
        let anonymous = client
            .post(&url)
            .header("origin", "https://example.test")
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .post(&url)
            .header("origin", "https://example.test")
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .post(&url)
            .header("origin", "https://example.test")
            .bearer_auth("dashboard")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(allowed.json::<Value>().await.unwrap()["updated"], 3);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn notification_mark_read_requires_dashboard_permission_and_forwards_context() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "POST");
                assert_eq!(body["path"], "/notifications/admin/{id}/read");
                let permission = if headers[header::AUTHORIZATION] == "Bearer dashboard" { "viewDashboard" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/notifications/admin/{id}/read", post(move |headers: HeaderMap, uri: axum::http::Uri, Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(uri.path(), "/v2/notifications/admin/notification-42/read");
                    assert_eq!(uri.query(), Some("source=dashboard"));
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    assert_eq!(body["read"], true);
                    Json(json!({"success":true,"read":true}))
                }
            }))
            .route("/v2/internal/audit", post(move |Json(body): Json<Value>| {
                let audit_seen = audit_seen.clone();
                async move {
                    audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(body["resource"], "notifications");
                    assert_eq!(body["action"], "create");
                    assert_eq!(body["path"], "/api/v2/notifications/admin/notification-42/read");
                    assert_eq!(body["outcome"], "success");
                    Json(json!({"id":1,"outcome":"success"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "notification-mark-read-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/notifications/admin/notification-42/read?source=dashboard");
        let payload = json!({"read":true});
        let anonymous = client
            .post(&url)
            .header("origin", "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .post(&url)
            .header("origin", "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .post(&url)
            .header("origin", "https://example.test")
            .bearer_auth("dashboard")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(allowed.json::<Value>().await.unwrap()["read"], true);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn ops_snapshot_requires_dashboard_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/dashboard/ops-snapshot");
                let permission = if headers[header::AUTHORIZATION] == "Bearer dashboard" { "viewDashboard" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/dashboard/ops-snapshot", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!({"ok":true})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "ops".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/dashboard/ops-snapshot",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/dashboard/ops-snapshot")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("products").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("dashboard").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn notification_list_requires_dashboard_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/notifications/admin");
                let permission = if headers[header::AUTHORIZATION] == "Bearer dashboard" { "viewDashboard" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/notifications/admin", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!({"notifications":[]})) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "notification-list".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/notifications/admin",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/notifications/admin")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("products", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            call("dashboard", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            call("dashboard", Method::GET).await.status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_deposit_list_requires_view_permission_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/deposits/admin/list");
                let permission = if headers[header::AUTHORIZATION] == "Bearer deposits" { "viewDeposits" } else { "viewDashboard" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/deposits/admin/list", get(move |request: Request| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR); assert_eq!(request.uri().query(), Some("page=1&limit=1")); Json(json!({"items":[]})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "admin-deposits".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/deposits/admin/list",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/deposits/admin/list?page=1&limit=1")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("dashboard").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("deposits").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_deposit_all_alias_requires_view_permission_and_streams_large_lists() {
        const PATH: &str = "/deposits/admin/all";
        const QUERY: &str = "page=3&limit=100&invoiceId=INV%2B1&userQuery=A%2BB%26C&totalTransfer=0&status=pending&assignment=mine";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permission = if headers[header::AUTHORIZATION] == "Bearer deposits" {
                        "viewDeposits"
                    } else {
                        "viewDashboard"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/deposits/admin/all",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(uri.query(), Some(QUERY));
                        let items = vec![json!({"_id":"synthetic-deposit","amount":0,"status":"pending","processingNote":"x".repeat(11_000)}); 100];
                        Json(json!({"items":items,"meta":{"page":3,"limit":100,"total":100,"totalPages":1},"summary":{"total":100,"pending":100,"approved":0,"rejected":0}}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "admin-deposits-all-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: PATH,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, token: Option<&str>| {
            let config = config.clone();
            let mut builder = Request::builder()
                .method(method)
                .uri(format!("{PATH}?{QUERY}"));
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let mut request = builder.body(axum::body::Body::empty()).unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, None).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            call(Method::GET, Some("dashboard")).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = call(Method::GET, Some("deposits")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), MAX_BODY * 8)
            .await
            .unwrap();
        assert!(body.len() > MAX_BODY);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["items"][99]["_id"], "synthetic-deposit");
        assert_eq!(body["meta"]["totalPages"], 1);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(call(Method::POST, Some("deposits"))
            .await
            .status()
            .is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }
    #[tokio::test]
    async fn sql_report_summary_requires_view_reports_and_forwards_date() {
        check_staff_read(
            "/reports/sql/summary",
            Some("date=2027-01-03"),
            "viewReports",
            "viewDashboard",
        )
        .await;
    }

    #[tokio::test]
    async fn promo_report_requires_view_reports_and_rejects_non_get() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/reports/promo");
                let permission = if headers[header::AUTHORIZATION] == "Bearer reports" { "viewReports" } else { "viewDashboard" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/reports/promo", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(uri.query(), Some("period=monthly"));
                    Json(json!({"ok":true,"synthetic":true}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "promo-report-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: PROMO_REPORT,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, bearer: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/reports/promo?period=monthly")
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, "dashboard-only").await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            call(Method::POST, "reports").await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call(Method::GET, "reports").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn validation_product_create_requires_manage_settings_and_audits_create() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "POST");
                    assert_eq!(body["path"], "/validation-products");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer settings" {
                        "manageSettings"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/validation-products",
                post(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["name"], "Synthetic validation product");
                        assert_eq!(body["code"], "SYNTH-VALIDATION");
                        (
                            StatusCode::CREATED,
                            Json(json!({"item":{"id":"synthetic-validation-product","name":"Synthetic validation product"}})),
                        )
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "validation-products");
                        assert_eq!(body["action"], "create");
                        assert_eq!(body["path"], "/api/v2/validation-products");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "validation-product-create-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/validation-products");
        let payload = json!({"name":"Synthetic validation product","code":"SYNTH-VALIDATION","categoryId":"synthetic-category","operatorId":"synthetic-operator","productTypeId":"synthetic-type"});

        let anonymous = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("settings")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::CREATED);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["item"]["id"],
            "synthetic-validation-product"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn validation_product_update_requires_manage_settings_and_audits_update() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/validation-products/{id}");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer settings" {
                        "manageSettings"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/validation-products/{id}",
                put(move |headers: HeaderMap, uri: axum::http::Uri, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.path(), "/v2/validation-products/product-42");
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["version"], 1);
                        assert_eq!(body["name"], "Synthetic updated validation product");
                        Json(json!({"item":{"id":"product-42","name":"Synthetic updated validation product","version":2}}))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "validation-products");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/validation-products/product-42");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "validation-product-update-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/validation-products/product-42");
        let payload = json!({"version":1,"name":"Synthetic updated validation product"});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("settings")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(allowed.json::<Value>().await.unwrap()["item"]["version"], 2);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn validation_taxonomy_categories_require_manage_settings_and_forward_query() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(_body): Json<Value>| async move {
                let permission = if headers[header::AUTHORIZATION] == "Bearer settings" { "manageSettings" } else { "viewDashboard" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/validation-products/taxonomy/categories", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone(); async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(uri.query(), Some("status=active&search=mobile"));
                    Json(json!([{"id":"synthetic-category"}]))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "validation-taxonomy-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: VALIDATION_TAXONOMY_CATEGORIES,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, bearer: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/validation-products/taxonomy/categories?status=active&search=mobile")
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, "dashboard-only").await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            call(Method::POST, "settings").await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call(Method::GET, "settings").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn validation_taxonomy_operators_require_manage_settings_and_forward_query() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], VALIDATION_TAXONOMY_OPERATORS);
                    let permission = if headers[header::AUTHORIZATION] == "Bearer settings" {
                        "manageSettings"
                    } else {
                        "viewDashboard"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/validation-products/taxonomy/operators",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("status=active&search=operator"));
                        Json(json!([{"id":"synthetic-operator"}]))
                    }
                })
                .post(|| async { StatusCode::CREATED }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "validation-taxonomy-operators-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{VALIDATION_TAXONOMY_OPERATORS}?status=active&search=operator");

        let denied = client
            .get(&url)
            .bearer_auth("dashboard-only")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let response = client
            .get(&url)
            .bearer_auth("settings")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!([{"id":"synthetic-operator"}])
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        let wrong_method = client
            .post(&url)
            .bearer_auth("settings")
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_method.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn validation_taxonomy_product_types_require_manage_settings_and_forward_query() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], VALIDATION_TAXONOMY_PRODUCT_TYPES);
                    let permission = if headers[header::AUTHORIZATION] == "Bearer settings" {
                        "manageSettings"
                    } else {
                        "viewDashboard"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/validation-products/taxonomy/product-types",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("status=active&search=gift"));
                        Json(json!([{"id":"synthetic-product-type"}]))
                    }
                })
                .post(|| async { StatusCode::CREATED }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "validation-taxonomy-product-types-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{VALIDATION_TAXONOMY_PRODUCT_TYPES}?status=active&search=gift");

        let denied = client
            .get(&url)
            .bearer_auth("dashboard-only")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let response = client
            .get(&url)
            .bearer_auth("settings")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!([{"id":"synthetic-product-type"}])
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        let wrong_method = client
            .post(&url)
            .bearer_auth("settings")
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_method.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn validation_products_require_manage_settings_and_reject_non_get() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(_body): Json<Value>| async move {
                let permission = if headers[header::AUTHORIZATION] == "Bearer settings" { "manageSettings" } else { "viewDashboard" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/validation-products", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone(); async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(uri.query(), Some("status=active&page=2"));
                    Json(json!({"items":[{"id":"synthetic-validation-product"}]}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "validation-products-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: VALIDATION_PRODUCTS,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, bearer: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/validation-products?status=active&page=2")
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        let denied = call(Method::GET, "dashboard-only").await;
        let denied_status = denied.status();
        let denied_body = axum::body::to_bytes(denied.into_body(), 4096)
            .await
            .unwrap();
        assert_eq!(
            denied_status,
            StatusCode::FORBIDDEN,
            "{}",
            String::from_utf8_lossy(&denied_body)
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            call(Method::POST, "settings").await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call(Method::GET, "settings").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn system_status_requires_team_member_and_forwards_identity() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], SYSTEM_STATUS);
                let role = if headers[header::AUTHORIZATION] == "Bearer member" { "member" } else { "cs" };
                Json(json!({"user":{"id":ACTOR,"email":"team@example.test","role":role,"permissions":[]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/system/status", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(uri.query(), Some("scope=summary"));
                    Json(json!({"status":"ok"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "system-status-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: SYSTEM_STATUS,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, bearer: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/system/status?scope=summary")
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, "member").await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(call(Method::POST, "team").await.status().is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call(Method::GET, "team").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn member_login_logs_require_manage_team_and_forward_member_scope() {
        const MEMBER_ID: &str = "12345678-1234-4234-8234-123456789abc";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], "/teams/{id}/login-logs");
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer team-manage" {
                        vec!["manageTeam"]
                    } else {
                        vec!["viewTeam"]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/teams/{id}/login-logs",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.path(), format!("/v2/teams/{MEMBER_ID}/login-logs"));
                        assert_eq!(uri.query(), Some("page=2&limit=5"));
                        Json(json!({"logs":[{"_id":"synthetic-login","user":MEMBER_ID,"email":"synthetic@example.test","role":"cs","status":"success","createdAt":"2026-01-01T00:00:00Z"}],"currentPage":2,"totalPages":1,"totalLogs":1,"pageSize":5,"scope":"cs"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "team-member-login-logs-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/teams/{MEMBER_ID}/login-logs?page=2&limit=5");
        let denied = client
            .get(&url)
            .bearer_auth("team-view-only")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .get(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let body = allowed.json::<Value>().await.unwrap();
        assert_eq!(body["logs"][0]["_id"], "synthetic-login");
        assert_eq!(body["scope"], "cs");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let method_not_allowed = client
            .post(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(method_not_allowed.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn all_team_login_logs_requires_manage_team_and_forwards_pagination() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], "/teams/login-logs/all");
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer team-manage" {
                        vec!["manageTeam"]
                    } else {
                        vec!["viewTeam"]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route("/v2/teams/login-logs/all", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(uri.query(), Some("page=1&limit=1"));
                    Json(json!({"logs":[{"_id":"synthetic-log","user":ACTOR,"email":"synthetic@example.test","role":"cs","status":"success","createdAt":"2026-01-01T00:00:00Z"}],"currentPage":1,"totalPages":1,"totalLogs":1,"pageSize":1,"scope":"cs"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "team-login-logs-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/teams/login-logs/all?page=1&limit=1");
        let denied = client
            .get(&url)
            .bearer_auth("team-view-only")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .get(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let body = allowed.json::<Value>().await.unwrap();
        assert_eq!(body["logs"][0]["_id"], "synthetic-log");
        assert_eq!(body["totalLogs"], 1);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let method_not_allowed = client
            .post(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(method_not_allowed.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn team_audit_logs_requires_manage_team_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], "/teams/audit-logs");
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer team-manage" {
                        vec!["manageTeam"]
                    } else {
                        vec!["viewTeam"]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"admin@example.test","role":"admin","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/teams/audit-logs",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("page=3&limit=2"));
                        Json(json!({"logs":[{"_id":"synthetic-team-audit-row","action":"team.updated"}],"currentPage":3,"totalPages":4,"totalLogs":8,"pageSize":2}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "team-audit-logs-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/teams/audit-logs?page=3&limit=2");
        let denied = client
            .get(&url)
            .bearer_auth("team-view-only")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .get(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let body = allowed.json::<Value>().await.unwrap();
        assert_eq!(body["logs"][0]["_id"], "synthetic-team-audit-row");
        assert_eq!(body["totalPages"], 4);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let method_not_allowed = client
            .post(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(method_not_allowed.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn team_admin_audit_logs_requires_manage_team_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], TEAM_ADMIN_AUDIT_LOGS);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer team-manage" {
                        vec!["manageTeam"]
                    } else {
                        vec!["viewTeam"]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"admin@example.test","role":"admin","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/teams/admin/audit-logs",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("page=2&limit=1"));
                        Json(json!({"logs":[{"_id":"synthetic-team-audit-row","actorName":"Synthetic Admin","action":"team.updated"}],"currentPage":2,"totalPages":2,"totalLogs":2,"pageSize":1}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "team-admin-audit-logs-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/teams/admin/audit-logs?page=2&limit=1");
        let denied = client
            .get(&url)
            .bearer_auth("team-view-only")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .get(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let body = allowed.json::<Value>().await.unwrap();
        assert_eq!(body["logs"][0]["_id"], "synthetic-team-audit-row");
        assert_eq!(body["currentPage"], 2);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let method_not_allowed = client
            .post(&url)
            .bearer_auth("team-manage")
            .send()
            .await
            .unwrap();
        assert_eq!(method_not_allowed.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn team_detail_requires_view_team_and_forwards_id_and_query() {
        const TEAM_ID: &str = "12345678-1234-4234-8234-123456789abc";
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/teams/{id}");
                let permissions = if headers[header::AUTHORIZATION] == "Bearer team-view" { vec!["viewTeam"] } else { vec![] };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/teams/{id}", get(|request: Request| async move {
                if request.uri().path().ends_with("12345678-1234-4234-8234-123456789abc") {
                    assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR);
                    assert_eq!(request.uri().query(), Some("includeInactive=false"));
                    Json(json!({"member":{"id":TEAM_ID,"name":"Synthetic Staff","email":"staff@example.test","role":"cs","active":true,"twoFactorEnabled":true,"permissions":{},"createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z"}})).into_response()
                } else {
                    (StatusCode::NOT_FOUND, Json(json!({"message":"Anggota tim tidak ditemukan"}))).into_response()
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "team-detail-fixture".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let denied = client
            .get(format!("{base}/teams/{TEAM_ID}"))
            .bearer_auth("team-no-access")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        let url = format!("{base}/teams/{TEAM_ID}?includeInactive=false");
        let allowed = client
            .get(&url)
            .bearer_auth("team-view")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["member"]["id"],
            TEAM_ID
        );
        let invalid_id = client
            .get(format!("{base}/teams/not-a-canonical-id"))
            .send()
            .await
            .unwrap();
        assert_eq!(invalid_id.status(), StatusCode::UNAUTHORIZED);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn users_admin_list_requires_view_users_and_forwards_query() {
        for path in ["/users", "/users/admin/list"] {
            check_users_list(path).await;
        }
    }

    async fn check_users_list(path: &'static str) {
        const QUERY: &str = "page=2&limit=1&sortBy=name&sortOrder=asc&search=a%2Bb%40example.test&level=basic&status=active";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], path);
                let permissions = match headers[header::AUTHORIZATION].to_str().unwrap() {
                    "Bearer users-view" => vec!["viewUsers"],
                    "Bearer users-manage" => vec!["manageUsers"],
                    _ => vec!["viewDashboard"],
                };
                Json(json!({"user":{"id":ACTOR,"email":"admin@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route(&format!("/v2{path}"), get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    assert_eq!(uri.query(), Some(QUERY));
                    Json(json!({"users":[{"id":"synthetic-user","name":"Synthetic","email":"synthetic@example.test","level":"basic","balance":0,"points":0,"active":true,"memberCode":"SYNTH","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z","apiKeyConfigured":false}],"currentPage":2,"totalPages":1,"totalUsers":1,"pageSize":1,"summary":{"totalMembers":1,"activeMembers":1,"inactiveMembers":0,"totalBalance":0}}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "users-list-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{path}?{QUERY}");
        let anonymous = client.get(&url).send().await.unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .get(&url)
            .bearer_auth("users-no-view")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        for token in ["users-view", "users-manage"] {
            let allowed = client.get(&url).bearer_auth(token).send().await.unwrap();
            assert_eq!(allowed.status(), StatusCode::OK);
            let body = allowed.json::<Value>().await.unwrap();
            assert_eq!(body["users"][0]["id"], "synthetic-user");
            assert_eq!(body["currentPage"], 2);
            assert_eq!(body["totalUsers"], 1);
            assert_eq!(body["summary"]["totalBalance"], 0);
        }
        let method_not_allowed = client
            .post(&url)
            .bearer_auth("users-view")
            .send()
            .await
            .unwrap();
        assert_eq!(method_not_allowed.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }
    #[test]
    fn team_admin_audit_logs_requires_manage_team() {
        assert_eq!(list_permission(TEAM_ADMIN_AUDIT_LOGS), Some("manageTeam"));
    }

    #[tokio::test]
    async fn audit_logs_requires_view_team_and_rejects_non_get() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/audit-logs");
                let permission = if headers[header::AUTHORIZATION] == "Bearer team" { "viewTeam" } else { "viewDashboard" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/audit-logs", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(uri.query(), Some("page=2&limit=1"));
                    Json(json!({"items":[{"id":"synthetic-audit-row"}]}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "audit-logs-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: AUDIT_LOGS,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, bearer: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/audit-logs?page=2&limit=1")
                .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, "dashboard-only").await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert!(call(Method::POST, "team").await.status().is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call(Method::GET, "team").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn manual_transactions_require_process_permission_forward_query_and_stream_large_lists() {
        const QUERY: &str = "page=3&limit=100&status=pending&source=api&search=A%2BB%26C";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "GET");
                assert_eq!(body["path"], "/transactions/manual");
                let permission = if headers[header::AUTHORIZATION] == "Bearer manual" { "processManualTransaction" } else { "viewTransactions" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/transactions/manual", get(move |headers: HeaderMap, uri: axum::http::Uri| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    assert_eq!(uri.query(), Some(QUERY));
                    let items = (0..100).map(|index| json!({"_id":format!("synthetic-manual-{index}"),"target":"x".repeat(11_000),"amount":0,"status":"pending","referenceId":format!("synthetic-ref-{index}"),"source":"api"})).collect::<Vec<_>>();
                    Json(json!({"items":items,"meta":{"page":3,"limit":100,"total":300,"totalPages":3},"summary":{"pending":100}}))
                }
            }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "manual-stream-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/transactions/manual",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |token: Option<&str>, method: Method| {
            let config = config.clone();
            let mut builder = Request::builder()
                .method(method)
                .uri(format!("/transactions/manual?{QUERY}"));
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let mut request = builder.body(axum::body::Body::empty()).unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(None, Method::GET).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            call(Some("viewer"), Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = call(Some("manual"), Method::GET).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), MAX_BODY * 8)
            .await
            .unwrap();
        assert!(body.len() > MAX_BODY);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["items"][99]["_id"], "synthetic-manual-99");
        assert_eq!(body["meta"]["page"], 3);
        assert_eq!(body["meta"]["total"], 300);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(call(Some("manual"), Method::POST)
            .await
            .status()
            .is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_transactions_require_view_permission_forward_filters_and_stream_large_lists() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let query = "page=2&limit=100&status=success&source=api&category=Game&brand=Brand&vendor=Vendor&startDate=2026-01-01&endDate=2026-01-31&search=A%2BB%26C";
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], "/transactions/admin");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer viewer" {
                        "viewTransactions"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/transactions/admin",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(uri.query(), Some(query));
                        let mut items = vec![json!({"_id":"synthetic-tx","target":"player","amount":0,"status":"success","message":"x".repeat(11_000)}) ; 100];
                        items[99]["_id"] = json!("synthetic-tx-last");
                        Json(json!({"items":items,"meta":{"page":2,"limit":100,"total":200,"totalPages":2},"summary":{"total":200,"pending":0,"processing":0,"success":200,"failed":0,"amountTotal":0}}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "admin-transactions-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/transactions/admin",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, token: Option<&str>| {
            let config = config.clone();
            let mut builder = Request::builder()
                .method(method)
                .uri(format!("/transactions/admin?{query}"));
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let mut request = builder.body(axum::body::Body::empty()).unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, None).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            call(Method::GET, Some("products")).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = call(Method::GET, Some("viewer")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), MAX_BODY * 8)
            .await
            .unwrap();
        assert!(body.len() > MAX_BODY);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["items"][99]["_id"], "synthetic-tx-last");
        assert_eq!(body["meta"]["totalPages"], 2);
        assert_eq!(body["summary"]["amountTotal"], 0);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(call(Method::POST, Some("viewer"))
            .await
            .status()
            .is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn guest_transaction_list_requires_view_permission_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "GET");
                assert_eq!(body["path"], "/guest-transactions");
                let permission = if headers[header::AUTHORIZATION] == "Bearer viewer" { "viewTransactions" } else { "processManualTransaction" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/guest-transactions", get(move |request: Request| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR); assert_eq!(request.uri().query(), Some("page=1&limit=1&scope=actionable")); Json(json!({"items":[]})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "guest-admin".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/guest-transactions",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/guest-transactions?page=1&limit=1&scope=actionable")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("manual").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("viewer").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn stuck_transactions_require_view_permission_and_forward_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/transactions/stuck");
                let permission = if headers[header::AUTHORIZATION] == "Bearer viewer" { "viewTransactions" } else { "processManualTransaction" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/transactions/stuck", get(move |request: Request| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR); assert_eq!(request.uri().query(), Some("thresholdMinutes=15&limit=5")); Json(json!({"items":[]})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "stuck".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/transactions/stuck",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(Method::GET)
                .uri("/transactions/stuck?thresholdMinutes=15&limit=5")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(call("manual").await.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("viewer").await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_stuck_transactions_require_view_permission_and_stream_large_lists() {
        const PATH: &str = "/transactions/admin/stuck";
        const QUERY: &str = "thresholdMinutes=120&limit=50";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permission = if headers[header::AUTHORIZATION] == "Bearer viewer" {
                        "viewTransactions"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/transactions/admin/stuck",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(uri.query(), Some(QUERY));
                        let items = vec![json!({"_id":"synthetic-stuck","target":"x".repeat(11_000),"amount":0,"status":"pending","referenceId":"synthetic-ref","vendorTrxId":"","customerRefId":"","source":"api","createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z","ageMinutes":120,"user":null,"product":null}); 100];
                        Json(json!({"thresholdMinutes":120,"total":100,"items":items}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "admin-stuck-transactions-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: PATH,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |method: Method, token: Option<&str>| {
            let config = config.clone();
            let mut builder = Request::builder()
                .method(method)
                .uri(format!("{PATH}?{QUERY}"));
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            let mut request = builder.body(axum::body::Body::empty()).unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call(Method::GET, None).await.status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            call(Method::GET, Some("products")).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = call(Method::GET, Some("viewer")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), MAX_BODY * 8)
            .await
            .unwrap();
        assert!(body.len() > MAX_BODY);
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["thresholdMinutes"], 120);
        assert_eq!(body["items"][99]["_id"], "synthetic-stuck");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(call(Method::POST, Some("viewer"))
            .await
            .status()
            .is_client_error());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }
    #[tokio::test]
    async fn admin_products_require_view_permission_and_forward_filters() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/products/admin/all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer viewer" { "viewProducts" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/products/admin/all", get(move |request: Request| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR); assert_eq!(request.uri().query(), Some("status=active&search=pulsa")); Json(json!({"items":[]})) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "products".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/products/admin/all",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/products/admin/all?status=active&search=pulsa")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("manager", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            call("viewer", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("viewer", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn category_admin_update_requires_manage_products_and_audits_category() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/categories/admin/{id}");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer products" {
                        "manageProducts"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/categories/admin/{id}",
                put(move |headers: HeaderMap, uri: axum::http::Uri, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.path(), "/v2/categories/admin/category-42");
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["name"], "Synthetic updated category");
                        (StatusCode::OK, Json(json!({"category":{"id":"category-42","name":"Synthetic updated category"}})))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Product Categories");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/categories/admin/category-42");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "category-update-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/categories/admin/category-42");
        let payload = json!({"name":"Synthetic updated category"});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["category"]["id"],
            "category-42"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn product_type_admin_update_requires_manage_products_and_audits_product_type() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/product-types/admin/{id}");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer products" {
                        "manageProducts"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/product-types/admin/{id}",
                put(move |headers: HeaderMap, uri: axum::http::Uri, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.path(), "/v2/product-types/admin/type-42");
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["name"], "Synthetic updated type");
                        Json(json!({"productType":{"id":"type-42","name":"Synthetic updated type"}}))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Product Types");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/product-types/admin/type-42");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "product-type-update-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/product-types/admin/type-42");
        let payload = json!({"name":"Synthetic updated type"});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["productType"]["id"],
            "type-42"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn product_type_sort_order_requires_manage_products_and_audits_product_type() {
        const OPERATOR_ID: &str = "12345678-1234-4234-8234-123456789abc";
        const FIRST_TYPE_ID: &str = "22345678-1234-4234-8234-123456789abc";
        const SECOND_TYPE_ID: &str = "32345678-1234-4234-8234-123456789abc";
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/product-types/admin/sort-order");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer products" {
                        "manageProducts"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/product-types/admin/sort-order",
                put(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["operatorId"], OPERATOR_ID);
                        assert_eq!(body["orders"][0]["id"], FIRST_TYPE_ID);
                        assert_eq!(body["orders"][1]["id"], SECOND_TYPE_ID);
                        Json(json!({"message":"Sort order updated successfully"}))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Product Types");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/product-types/admin/sort-order");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "product-type-sort-order-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/product-types/admin/sort-order");
        let payload = json!({"operatorId":OPERATOR_ID,"orders":[{"id":FIRST_TYPE_ID,"sortOrder":0},{"id":SECOND_TYPE_ID,"sortOrder":1}]});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["message"],
            "Sort order updated successfully"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn product_type_admin_create_requires_manage_products_and_audits_product_type() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "POST");
                    assert_eq!(body["path"], "/product-types/admin/create");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer products" {
                        "manageProducts"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/product-types/admin/create",
                post(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["name"], "Synthetic product type");
                        assert_eq!(body["operatorId"], "synthetic-operator");
                        (StatusCode::CREATED, Json(json!({"productType":{"id":"synthetic-product-type","name":"Synthetic product type"}})))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Product Types");
                        assert_eq!(body["action"], "create");
                        assert_eq!(body["path"], "/api/v2/product-types/admin/create");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "product-type-create-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/product-types/admin/create");
        let payload = json!({"name":"Synthetic product type","operatorId":"synthetic-operator","categoryId":"synthetic-category"});

        let anonymous = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::CREATED);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["productType"]["id"],
            "synthetic-product-type"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn category_admin_create_requires_manage_products_and_audits_category() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "POST");
                assert_eq!(body["path"], "/categories/admin/create");
                let permission = if headers[header::AUTHORIZATION] == "Bearer products" { "manageProducts" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/categories/admin/create", post(move |headers: HeaderMap, Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    assert_eq!(body["name"], "Synthetic category");
                    (StatusCode::CREATED, Json(json!({"message":"Category created successfully","category":{"id":"synthetic-category","name":"Synthetic category"}})))
                }
            }))
            .route("/v2/internal/audit", post(move |Json(body): Json<Value>| {
                let audit_seen = audit_seen.clone();
                async move {
                    audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(body["resource"], "Product Categories");
                    assert_eq!(body["action"], "create");
                    assert_eq!(body["path"], "/api/v2/categories/admin/create");
                    assert_eq!(body["outcome"], "success");
                    Json(json!({"id":1,"outcome":"success"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "category-create-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/categories/admin/create");
        let payload = json!({"name":"Synthetic category"});
        let anonymous = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .post(&url)
            .bearer_auth("viewer")
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .post(&url)
            .bearer_auth("products")
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::CREATED);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["category"]["id"],
            "synthetic-category"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn category_admin_list_requires_view_products_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/categories/admin/all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer products" { "viewProducts" } else { "viewTransactions" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/categories/admin/all", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!([{"name":"Games"}])) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "category-admin".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/categories/admin/all",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/categories/admin/all")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("transactions", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            call("products", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("products", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn digiflazz_pricelist_requires_vendor_view_and_forwards_filters() {
        check_staff_read(
            DIGIFLAZZ_PRICELIST,
            Some("page=2&limit=25&category=Games&brand=Acme&sku=SKU-1&search=promo"),
            "viewVendors",
            "viewProducts",
        )
        .await;
    }
    #[tokio::test]
    async fn digiflazz_settings_reads_require_vendor_view_and_forward_only_masked_key() {
        const PATH: &str = "/vendors/digiflazz/settings";
        assert_eq!(list_permission(PATH), Some("viewVendors"));
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], PATH);
                    let permissions = match headers[header::AUTHORIZATION].to_str().unwrap() {
                        "Bearer vendor-view" => vec!["viewVendors"],
                        "Bearer vendor-manage" => vec!["manageVendors"],
                        _ => vec!["viewProducts"],
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/digiflazz/settings",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(uri.query(), Some("source=admin"));
                        Json(json!({"configured":true,"vendorId":"synthetic-vendor","username":"fixture-user","apiKey":"abcd••••wxyz","status":true}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "digiflazz-settings-read-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?source=admin");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        for token in ["vendor-view", "vendor-manage"] {
            let response = client.get(&url).bearer_auth(token).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = response.json::<Value>().await.unwrap();
            assert_eq!(body["username"], "fixture-user");
            assert_eq!(body["apiKey"], "abcd••••wxyz");
            assert!(body["configured"].as_bool().unwrap());
            assert_eq!(body["status"], true);
            assert!(!body
                .to_string()
                .contains("fixture-secret-only-for-local-tests"));
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn digiflazz_webhook_config_requires_manage_vendors_and_returns_masked_secret() {
        assert_eq!(
            list_permission(DIGIFLAZZ_WEBHOOK_CONFIG),
            Some("manageVendors")
        );
        check_staff_read(
            DIGIFLAZZ_WEBHOOK_CONFIG,
            Some("source=admin"),
            "manageVendors",
            "viewProducts",
        )
        .await;
    }

    #[tokio::test]
    async fn tokovoucher_settings_reads_require_vendor_view_and_forward_only_masked_secret() {
        const PATH: &str = "/vendors/tokovoucher/settings";
        assert_eq!(list_permission(PATH), Some("viewVendors"));
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["path"], PATH);
                    let permissions = match headers[header::AUTHORIZATION].to_str().unwrap() {
                        "Bearer vendor-view" => vec!["viewVendors"],
                        "Bearer vendor-manage" => vec!["manageVendors"],
                        _ => vec!["viewProducts"],
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/tokovoucher/settings",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(uri.query(), Some("scope=admin"));
                        Json(json!({"configured":true,"vendorId":"synthetic-tokovoucher","memberCode":"MEM***42","secret":"ab••••yz","status":false}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "tokovoucher-settings-read-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?scope=admin");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        for token in ["vendor-view", "vendor-manage"] {
            let response = client.get(&url).bearer_auth(token).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = response.json::<Value>().await.unwrap();
            assert_eq!(body["memberCode"], "MEM***42");
            assert_eq!(body["secret"], "ab••••yz");
            assert_eq!(body["configured"], true);
            assert_eq!(body["status"], false);
            assert!(!body
                .to_string()
                .contains("fixture-secret-only-for-local-tests"));
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(
            client
                .post(&url)
                .bearer_auth("vendor-manage")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn vendor_health_requires_manage_vendors_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], "/vendors/health");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer vendors" {
                        "manageVendors"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/health",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("source=dashboard"));
                        Json(json!({"generatedAt":"2026-12-17T00:00:00Z","vendors":[]}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "vendor-health-read-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/vendors/health",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |token: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/vendors/health?source=dashboard")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("products", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("vendors", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            call("vendors", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn vendor_list_requires_manage_vendors_and_hides_credentials() {
        check_vendor_read("/vendors", Some("page=2&limit=5")).await;
    }

    const DETAIL_PATH: &str = "/vendors/6cb97ab4-a051-4467-ac00-e69d5d593622";

    #[tokio::test]
    async fn vendor_detail_requires_manage_vendors_and_hides_credentials() {
        check_vendor_read(DETAIL_PATH, Some("lang=id")).await;
    }

    #[tokio::test]
    async fn digiflazz_internal_purchases_requires_manage_vendors_and_forwards_limit() {
        check_vendor_read("/vendors/digiflazz/internal-purchases", Some("limit=7")).await;
    }

    #[tokio::test]
    async fn tokovoucher_categories_requires_manage_vendors_and_forwards_response() {
        check_vendor_read("/vendors/tokovoucher/categories", None).await;
    }

    #[tokio::test]
    async fn tokovoucher_operators_requires_manage_vendors_and_forwards_category_id() {
        check_vendor_read("/vendors/tokovoucher/operators", Some("categoryId=42")).await;
    }

    #[tokio::test]
    async fn tokovoucher_jenis_requires_manage_vendors_and_forwards_operator_id() {
        check_vendor_read("/vendors/tokovoucher/jenis", Some("operatorId=73")).await;
    }

    #[tokio::test]
    async fn tokovoucher_products_requires_manage_vendors_and_forwards_jenis_id() {
        check_vendor_read("/vendors/tokovoucher/products", Some("jenisId=95")).await;
    }

    #[tokio::test]
    async fn tokovoucher_search_requires_manage_vendors_and_forwards_kode() {
        check_vendor_read("/vendors/tokovoucher/search", Some("kode=SKU%2B42%26X")).await;
    }

    #[tokio::test]
    async fn digiflazz_balance_requires_manage_vendors_and_preserves_zero_balance() {
        check_vendor_read("/vendors/digiflazz/balance", None).await;
    }

    #[tokio::test]
    async fn tokovoucher_balance_requires_manage_vendors_and_preserves_zero_balance() {
        check_vendor_read("/vendors/tokovoucher/balance", None).await;
    }

    #[tokio::test]
    async fn tokovoucher_internal_purchases_requires_manage_vendors_and_forwards_limit() {
        check_vendor_read("/vendors/tokovoucher/internal-purchases", Some("limit=7")).await;
    }

    async fn check_vendor_read(path: &'static str, query: Option<&'static str>) {
        check_staff_read(path, query, "manageVendors", "viewVendors").await;
    }

    #[tokio::test]
    async fn digiflazz_seller_list_requires_view_transactions_and_forwards_filters() {
        check_staff_read(
            "/digiflazz-seller/orders/admin",
            Some("page=2&limit=100&status=pending&callback=due&startDate=2026-01-01&endDate=2026-01-31&search=A%2BB%26C"),
            "viewTransactions",
            "manageVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_seller_orders_export_requires_manage_vendors_and_streams_csv() {
        const PATH: &str = "/digiflazz-seller/orders/admin/export";
        const QUERY: &str = "status=success&search=synthetic";
        assert_eq!(list_permission(PATH), Some("manageVendors"));
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], PATH);
                    let permission = if headers[header::AUTHORIZATION] == "Bearer vendor" {
                        "manageVendors"
                    } else {
                        "viewTransactions"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"admin","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/digiflazz-seller/orders/admin/export",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(uri.query(), Some(QUERY));
                        let mut response_headers = HeaderMap::new();
                        response_headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
                        response_headers.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"seller-orders-fixture.csv\""));
                        (StatusCode::OK, response_headers, "reference,status\nfixture-order,success\n")
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "seller-export-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}{PATH}?{QUERY}");
        assert_eq!(
            client.get(&url).send().await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let denied = client
            .get(&url)
            .bearer_auth("transactions")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client.get(&url).bearer_auth("vendor").send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/csv; charset=utf-8"
        );
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"seller-orders-fixture.csv\""
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(
            response.text().await.unwrap(),
            "reference,status\nfixture-order,success\n"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn irs_seller_list_requires_view_transactions_and_forwards_identity() {
        check_staff_read(
            "/irs-seller/orders/admin",
            None,
            "viewTransactions",
            "manageVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn points_transactions_requires_manage_products_and_forwards_filters() {
        check_staff_read(
            "/points/transactions",
            Some("type=redeem&page=2&limit=100"),
            "manageProducts",
            "viewProducts",
        )
        .await;
    }

    #[tokio::test]
    async fn flash_sale_detail_requires_manage_products_and_forwards_id() {
        check_staff_read(
            "/flash-sales/admin/12345678-1234-4234-8234-123456789abc",
            Some("includeProducts=true"),
            "manageProducts",
            "viewProducts",
        )
        .await;
    }

    #[tokio::test]
    async fn catalog_audit_requires_manage_products_and_forwards_limit() {
        check_staff_read(
            "/products/admin/catalog-audit",
            Some("limit=25"),
            "manageProducts",
            "viewProducts",
        )
        .await;
    }

    #[tokio::test]
    async fn team_admin_list_requires_team_access_and_forwards_search() {
        for permission in ["viewTeam", "manageTeam"] {
            check_staff_read(
                "/teams/admin/list",
                Some("search=staff%2Bcs%40example.test"),
                permission,
                "viewUsers",
            )
            .await;
        }
    }

    #[tokio::test]
    async fn tokovoucher_webhook_config_requires_manage_vendors_and_preserves_protection() {
        check_staff_read(
            "/webhook/tokovoucher/config",
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn irs_seller_logs_require_manage_vendors_and_stream_history() {
        for denied in ["viewTransactions", "viewVendors"] {
            check_staff_read(
                "/irs-seller/logs",
                Some("source=admin"),
                "manageVendors",
                denied,
            )
            .await;
        }
    }

    #[tokio::test]
    async fn irs_seller_mappings_requires_manage_vendors_and_forwards_query() {
        check_staff_read(
            "/irs-seller/mappings",
            Some("page=2&limit=25&search=synthetic"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn irs_seller_settings_requires_manage_vendors_and_forwards_query() {
        check_staff_read(
            "/irs-seller/settings",
            Some("source=admin"),
            "manageVendors",
            "manageSettings",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_seller_logs_require_manage_vendors_and_stream_history() {
        check_staff_read(
            DIGIFLAZZ_SELLER_LOGS,
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_seller_mappings_requires_manage_vendors_and_forwards_query() {
        check_staff_read(
            "/digiflazz-seller/mappings",
            Some("page=2&limit=25&search=synthetic"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_seller_settings_requires_manage_vendors_and_forwards_query() {
        check_staff_read(
            "/digiflazz-seller/settings",
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_seller_root_read_requires_manage_vendors_and_forwards_query() {
        check_staff_read(
            "/digiflazz-seller/orders",
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_callback_scheduler_config_requires_manage_vendors_and_forwards_query() {
        check_staff_read(
            "/digiflazz-seller/orders/process-callback-retries/scheduler/config",
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn digiflazz_webhook_logs_require_manage_vendors_and_stream_history() {
        check_staff_read(
            "/webhook/digiflazz/logs",
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    #[tokio::test]
    async fn tokovoucher_webhook_logs_require_manage_vendors_and_stream_history() {
        check_staff_read(
            TOKOVOUCHER_WEBHOOK_LOGS,
            Some("source=admin"),
            "manageVendors",
            "viewVendors",
        )
        .await;
    }

    async fn check_staff_read(
        path: &'static str,
        query: Option<&'static str>,
        required: &'static str,
        insufficient: &'static str,
    ) {
        let large_list = matches!(path, TOKOVOUCHER_PRODUCTS | TOKOVOUCHER_SEARCH);
        let event_logs = matches!(
            path,
            IRS_SELLER_LOGS
                | DIGIFLAZZ_SELLER_LOGS
                | DIGIFLAZZ_WEBHOOK_LOGS
                | TOKOVOUCHER_WEBHOOK_LOGS
        );
        let balance_field = match path {
            DIGIFLAZZ_BALANCE => Some("username"),
            TOKOVOUCHER_BALANCE => Some("memberCode"),
            _ => None,
        };
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    let expected_path = match path {
                        DETAIL_PATH => VENDOR_DETAIL,
                        "/flash-sales/admin/12345678-1234-4234-8234-123456789abc" => FLASH_SALE_DETAIL,
                        _ => path,
                    };
                    assert_eq!(body["path"], expected_path);
                    let permissions = if headers[header::AUTHORIZATION] == "Bearer admitted" {
                        vec![required]
                    } else {
                        vec![insufficient]
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":permissions},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                &format!("/v2{path}"),
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), query);
                        if event_logs {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            let rows = (0..100).map(|index| json!({
                                "id": format!("log-{index}"), "timestamp": "2026-01-01T00:00:00Z",
                                "event": "financial_callback", "refId": format!("fixture-{index}"),
                                "status": "success", "message": "x".repeat(11_000), "verified": index != 99
                            })).collect::<Vec<_>>();
                            return Json(Value::Array(rows));
                        }
                        if path == TOKOVOUCHER_WEBHOOK_CONFIG {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            return Json(json!({"whitelistIP":"203.0.113.5","configured":true,"protected":true,"protectionMode":"signature"}));
                        }
                        if path == DIGIFLAZZ_WEBHOOK_CONFIG {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            return Json(json!({"secret":"********","configured":true,"whitelistIP":"203.0.113.4","protected":true,"protectionMode":"shared-secret"}));
                        }
                        if matches!(path, VENDOR_LIST | DETAIL_PATH) {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            let vendor = json!({
                                "_id": "vendor-1", "name": "Fixture", "status": false,
                                "lowBalanceThreshold": 0, "token": "private",
                                "createdAt": "2026-01-01", "updatedAt": "2026-01-02", "__v": 0,
                                "config": {"apiKey": "private", "nested": {"secret": "x".repeat(MAX_BODY + 1)}},
                                "apiBaseUrl": "https://user:private@example.test/private?key=private"
                            });
                            return Json(if path == VENDOR_LIST { json!([vendor]) } else { vendor });
                        }
                        if path == POINTS_TRANSACTIONS {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            let item = json!({"type":"redeem","points":-10,"description":"x".repeat(11_000),"relatedReward":null});
                            return Json(json!({"items":vec![item;100],"meta":{"page":2,"limit":100,"total":200,"totalPages":2}}));
                        }
                        if path == CATALOG_AUDIT {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            let issue = json!({"_id":"fixture","name":"x".repeat(45_000),"status":false,"issues":["missing_category_id"]});
                            return Json(json!({"summary":{"productsWithIssues":25},"issueCounts":{"missing_category_id":25},"examples":vec![issue;25],"emptyActiveCategories":[]}));
                        }
                        if path == TEAM_ADMIN_LIST {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            let member = json!({"role":"cs","active":false,"name":"x".repeat(128)});
                            let mut members = vec![member; 8192];
                            members[8191]["name"] = json!("Last staff");
                            return Json(json!({"members":members,"summary":{"total":8192,"active":0,"inactive":8192}}));
                        }
                        if matches!(path, IRS_SELLER_LIST | DIGIFLAZZ_SELLER_LIST) {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            let row = json!({"status":"pending","message":"x".repeat(11_000)});
                            if path == IRS_SELLER_LIST {
                                let mut items = vec![row; 100];
                                items[0]["id"] = json!("synthetic-irs-1");
                                items[0]["refId"] = json!("fixture-1");
                                items[99]["refId"] = json!("fixture-100");
                                return Json(json!({"items":items}));
                            }
                            return Json(json!({"items":vec![row;100],"meta":{"page":2,"limit":100,"total":200,"totalPages":2},"summary":{"pending":200,"amountTotal":0}}));
                        }
                        if matches!(path, DIGIFLAZZ_INTERNAL_PURCHASES | TOKOVOUCHER_INTERNAL_PURCHASES) {
                            let row = json!({"referenceId":"history-1","message":"x".repeat(160_000)});
                            return Json(json!({"success":true,"data":vec![row; 7]}));
                        }
                        if let Some(field) = balance_field {
                            assert_eq!(headers["x-webtopup-session-id"], SID);
                            return Json(json!({"success":true,"balance":0,(field):"AB***YZ"}));
                        }
                        if large_list {
                            let product = json!({"id":"synthetic-product","name":"x".repeat(128)});
                            return Json(json!({"success":true,"data":vec![product; 8192],"total":8192}));
                        }
                        Json(json!({"success":true,"data":[{"id":"synthetic-category","name":"Synthetic"}]}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "vendor-read-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let mut url = reqwest::Url::parse(&format!("{base}{path}")).unwrap();
        url.set_query(query);
        let url = url.as_str();
        let anonymous = client.get(url).send().await.unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .get(url)
            .bearer_auth("insufficient")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .get(url)
            .bearer_auth("admitted")
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let response = allowed.json::<Value>().await.unwrap();
        if event_logs {
            assert_eq!(response.as_array().unwrap().len(), 100);
            assert_eq!(response[0]["refId"], "fixture-0");
            assert_eq!(response[99]["id"], "log-99");
            assert_eq!(response[99]["verified"], false);
            assert_eq!(response[99]["message"].as_str().unwrap().len(), 11_000);
        } else if path == TOKOVOUCHER_WEBHOOK_CONFIG {
            assert_eq!(response["whitelistIP"], "203.0.113.5");
            assert_eq!(response["configured"], true);
            assert_eq!(response["protected"], true);
            assert_eq!(response["protectionMode"], "signature");
            assert!(response.get("secret").is_none());
        } else if path == DIGIFLAZZ_WEBHOOK_CONFIG {
            assert_eq!(response["secret"], "********");
            assert_eq!(response["configured"], true);
            assert_eq!(response["whitelistIP"], "203.0.113.4");
            assert_eq!(response["protected"], true);
            assert_eq!(response["protectionMode"], "shared-secret");
        } else if matches!(
            path,
            DIGIFLAZZ_INTERNAL_PURCHASES | TOKOVOUCHER_INTERNAL_PURCHASES
        ) {
            assert_eq!(response["success"], true);
            assert_eq!(response["data"][0]["referenceId"], "history-1");
            assert_eq!(
                response["data"][6]["message"].as_str().unwrap().len(),
                160_000
            );
        } else if matches!(path, VENDOR_LIST | DETAIL_PATH) {
            let expected = json!({
                "_id": "vendor-1", "name": "Fixture", "status": false,
                "createdAt": "2026-01-01", "updatedAt": "2026-01-02", "__v": 0,
                "lowBalanceThreshold": 0, "config": {}, "apiBaseUrl": "https://example.test"
            });
            if path == VENDOR_LIST {
                assert_eq!(response, json!([expected]));
            } else {
                assert_eq!(response, expected);
            }
        } else if path == POINTS_TRANSACTIONS {
            assert_eq!(response["items"][99]["points"], -10);
            assert_eq!(response["items"][99]["type"], "redeem");
            assert_eq!(response["meta"]["page"], 2);
            assert_eq!(response["meta"]["totalPages"], 2);
        } else if path == CATALOG_AUDIT {
            assert_eq!(response["examples"][24]["status"], false);
            assert_eq!(response["issueCounts"]["missing_category_id"], 25);
            assert_eq!(response["summary"]["productsWithIssues"], 25);
            assert_eq!(response["emptyActiveCategories"], json!([]));
        } else if path == TEAM_ADMIN_LIST {
            assert_eq!(response["members"][8191]["name"], "Last staff");
            assert_eq!(response["members"][0]["active"], false);
            assert_eq!(response["summary"]["total"], 8192);
            assert_eq!(response["summary"]["active"], 0);
        } else if path == IRS_SELLER_LIST {
            assert_eq!(response["items"][0]["id"], "synthetic-irs-1");
            assert_eq!(response["items"][0]["refId"], "fixture-1");
            assert_eq!(response["items"][99]["refId"], "fixture-100");
        } else if path == DIGIFLAZZ_SELLER_LIST {
            assert_eq!(response["meta"]["page"], 2);
            assert_eq!(response["summary"]["amountTotal"], 0);
            assert_eq!(response["items"][99]["status"], "pending");
        } else if path == DIGIFLAZZ_BALANCE {
            assert_eq!(
                response,
                json!({"success":true,"balance":0,"username":"AB***YZ"})
            );
        } else if path == TOKOVOUCHER_BALANCE {
            assert_eq!(
                response,
                json!({"success":true,"balance":0,"memberCode":"AB***YZ"})
            );
        } else if large_list {
            assert_eq!(response["success"], true);
            assert_eq!(response["total"], 8192);
            assert_eq!(response["data"][8191]["id"], "synthetic-product");
        } else {
            assert_eq!(
                response,
                json!({"success":true,"data":[{"id":"synthetic-category","name":"Synthetic"}]})
            );
        }
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let wrong_method = client
            .post(url)
            .bearer_auth("admitted")
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_method.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[test]
    fn digiflazz_internal_purchases_requires_manage_vendors() {
        assert_eq!(
            list_permission(DIGIFLAZZ_INTERNAL_PURCHASES),
            Some("manageVendors")
        );
    }

    #[test]
    fn tokovoucher_categories_requires_manage_vendors() {
        assert_eq!(
            list_permission(TOKOVOUCHER_CATEGORIES),
            Some("manageVendors")
        );
    }

    #[tokio::test]
    async fn vendor_health_snapshot_requires_manage_vendors_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], "/vendors/health-snapshot");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer vendors" {
                        "manageVendors"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/health-snapshot",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("scope=today"));
                        Json(json!({"ok":true,"vendors":[],"totals":{"vendors":0}}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "vendor-health-snapshot-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/vendors/health-snapshot",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |token: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/vendors/health-snapshot?scope=today")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("products", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("vendors", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            call("vendors", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn vendor_stats_requires_manage_vendors_and_forwards_identity_and_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], VENDOR_STATS);
                    let permission = if headers[header::AUTHORIZATION] == "Bearer vendors" {
                        "manageVendors"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/{id}/stats",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.path(), "/v2/vendors/123e4567-e89b-12d3-a456-426614174000/stats");
                        assert_eq!(uri.query(), Some("active=true"));
                        Json(json!({"vendorName":"Digiflazz","totalProducts":2,"activeProducts":1,"categories":["Game"],"status":true}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "vendor-stats-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let denied = client
            .get(format!(
                "{base}/vendors/123e4567-e89b-12d3-a456-426614174000/stats?active=true"
            ))
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(format!(
                "{base}/vendors/123e4567-e89b-12d3-a456-426614174000/stats?active=true"
            ))
            .bearer_auth("vendors")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!({"vendorName":"Digiflazz","totalProducts":2,"activeProducts":1,"categories":["Game"],"status":true})
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let wrong_method = client
            .post(format!(
                "{base}/vendors/123e4567-e89b-12d3-a456-426614174000/stats?active=true"
            ))
            .bearer_auth("vendors")
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_method.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn digiflazz_sync_settings_requires_manage_vendors_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "GET");
                    assert_eq!(body["path"], "/vendors/digiflazz/pricelist/sync-settings");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer vendors" {
                        "manageVendors"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/vendors/digiflazz/pricelist/sync-settings",
                get(move |headers: HeaderMap, uri: axum::http::Uri| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(uri.query(), Some("source=admin"));
                        Json(json!({"enabled":false,"intervalMinutes":30}))
                    }
                })
                .put(|| async { StatusCode::NO_CONTENT }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "digiflazz-sync-settings-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/vendors/digiflazz/pricelist/sync-settings?source=admin");
        let denied = client
            .get(&url)
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(&url)
            .bearer_auth("vendors")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!({"enabled":false,"intervalMinutes":30})
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let wrong_method = client
            .post(&url)
            .bearer_auth("vendors")
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_method.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn digiflazz_center_summary_requires_manage_vendors_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], DIGIFLAZZ_CENTER_SUMMARY);
                let permission = if headers[header::AUTHORIZATION] == "Bearer vendors" { "manageVendors" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/digiflazz-seller/center-summary", get(move |headers: HeaderMap, uri: axum::http::Uri| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); assert_eq!(uri.query(), Some("scope=summary")); Json(json!({"ok":true,"digiflazz":{"configured":false,"status":"needs_setup"},"mappings":{"total":0,"active":0}})) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "digiflazz-center-summary-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: DIGIFLAZZ_CENTER_SUMMARY,
            method: MethodFilter::GET,
            group: None,
        };
        let call = |token: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/digiflazz-seller/center-summary?scope=summary")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("products", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            call("vendors", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("vendors", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn margins_requires_view_products_permission_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/margins");
                let permission = if headers[header::AUTHORIZATION] == "Bearer products" { "viewProducts" } else { "viewTransactions" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/margins", get(move |headers: HeaderMap, uri: axum::http::Uri| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); assert_eq!(uri.query(), Some("page=2")); Json(json!({"items":[{"margin":5}]})) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "margins-admin".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/margins",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/margins?page=2")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("transactions", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            call("products", Method::POST).await.status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("products", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn operator_admin_update_requires_manage_products_and_audits_operator() {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/operators/admin/{id}");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer products" {
                        "manageProducts"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/operators/admin/{id}",
                put(move |headers: HeaderMap, uri: axum::http::Uri, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(uri.path(), "/v2/operators/admin/operator-42");
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["name"], "Synthetic updated operator");
                        Json(json!({"operator":{"id":"operator-42","name":"Synthetic updated operator"}}))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Product Operators");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/operators/admin/operator-42");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "operator-update-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/operators/admin/operator-42");
        let payload = json!({"name":"Synthetic updated operator"});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["operator"]["id"],
            "operator-42"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn operator_sort_order_requires_manage_products_and_audits_operator() {
        const CATEGORY_ID: &str = "12345678-1234-4234-8234-123456789abc";
        const FIRST_OPERATOR_ID: &str = "22345678-1234-4234-8234-123456789abc";
        const SECOND_OPERATOR_ID: &str = "32345678-1234-4234-8234-123456789abc";
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(body["method"], "PUT");
                    assert_eq!(body["path"], "/operators/admin/sort-order");
                    let permission = if headers[header::AUTHORIZATION] == "Bearer products" {
                        "manageProducts"
                    } else {
                        "viewProducts"
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }),
            )
            .route(
                "/v2/operators/admin/sort-order",
                put(move |headers: HeaderMap, Json(body): Json<Value>| {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                        assert_eq!(headers["x-webtopup-session-id"], SID);
                        assert_eq!(body["categoryId"], CATEGORY_ID);
                        assert_eq!(body["orders"][0]["id"], FIRST_OPERATOR_ID);
                        assert_eq!(body["orders"][1]["id"], SECOND_OPERATOR_ID);
                        Json(json!({"message":"Sort order updated successfully"}))
                    }
                }),
            )
            .route(
                "/v2/internal/audit",
                post(move |Json(body): Json<Value>| {
                    let audit_seen = audit_seen.clone();
                    async move {
                        audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        assert_eq!(body["resource"], "Product Operators");
                        assert_eq!(body["action"], "update");
                        assert_eq!(body["path"], "/api/v2/operators/admin/sort-order");
                        assert_eq!(body["outcome"], "success");
                        Json(json!({"id":1,"outcome":"success"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new(
                "redis://127.0.0.1:1",
                "operator-sort-order-test".into(),
                50,
            )
            .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/operators/admin/sort-order");
        let payload = json!({"categoryId":CATEGORY_ID,"orders":[{"id":FIRST_OPERATOR_ID,"sortOrder":0},{"id":SECOND_OPERATOR_ID,"sortOrder":1}]});

        let anonymous = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        let denied = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("viewer")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);

        let allowed = client
            .put(&url)
            .header(header::ORIGIN, "https://example.test")
            .bearer_auth("products")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["message"],
            "Sort order updated successfully"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn operator_admin_create_requires_manage_products_and_audits_operator() {
        const CATEGORY_ID: &str = "12345678-1234-4234-8234-123456789abc";
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let audit_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let audit_seen = audit_calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "POST");
                assert_eq!(body["path"], "/operators/admin/create");
                let permission = if headers[header::AUTHORIZATION] == "Bearer products" { "manageProducts" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/operators/admin/create", post(move |headers: HeaderMap, Json(body): Json<Value>| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    assert_eq!(headers["x-webtopup-session-id"], SID);
                    assert_eq!(body["name"], "Synthetic operator");
                    assert_eq!(body["categoryId"], CATEGORY_ID);
                    (StatusCode::CREATED, Json(json!({"message":"Operator created successfully","operator":{"id":"synthetic-operator","name":"Synthetic operator"}})))
                }
            }))
            .route("/v2/internal/audit", post(move |Json(body): Json<Value>| {
                let audit_seen = audit_seen.clone();
                async move {
                    audit_seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(body["resource"], "Product Operators");
                    assert_eq!(body["action"], "create");
                    assert_eq!(body["path"], "/api/v2/operators/admin/create");
                    assert_eq!(body["outcome"], "success");
                    Json(json!({"id":1,"outcome":"success"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "operator-create-test".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let url = format!("{base}/operators/admin/create");
        let payload = json!({"name":"Synthetic operator","categoryId":CATEGORY_ID});
        let anonymous = client
            .post(&url)
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .post(&url)
            .bearer_auth("viewer")
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let allowed = client
            .post(&url)
            .bearer_auth("products")
            .header(header::ORIGIN, "https://example.test")
            .json(&payload)
            .send()
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::CREATED);
        assert_eq!(
            allowed.json::<Value>().await.unwrap()["operator"]["id"],
            "synthetic-operator"
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(audit_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
        edge_task.abort();
    }

    #[tokio::test]
    async fn operator_admin_list_requires_view_products_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/operators/admin/all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer products" { "viewProducts" } else { "viewTransactions" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/operators/admin/all", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!([{"name":"Operator"}])) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "operator-admin".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/operators/admin/all",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/operators/admin/all")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("transactions", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("products", Method::GET).await.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        source_task.abort();
    }

    #[tokio::test]
    async fn product_type_admin_list_requires_view_products_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/product-types/admin/all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer products" { "viewProducts" } else { "viewTransactions" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/product-types/admin/all", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!([{"name":"Standard"}])) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "product-types".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let route = Route {
            path: "/product-types/admin/all",
            method: MethodFilter::GET,
            group: None,
        };
        let call = |role: &str, method: Method| {
            let config = config.clone();
            let mut request = Request::builder()
                .method(method)
                .uri("/product-types/admin/all")
                .header(header::AUTHORIZATION, format!("Bearer {role}"))
                .body(axum::body::Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(axum::extract::connect_info::ConnectInfo(
                    "127.0.0.1:9".parse::<SocketAddr>().unwrap(),
                ));
            handle(config, request, route)
        };
        assert_eq!(
            call("transactions", Method::GET).await.status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(call("products", Method::GET).await.status(), StatusCode::OK);
        source_task.abort();
    }

    #[tokio::test]
    async fn rewards_admin_list_requires_manage_products_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/rewards/admin/all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer rewards" { "manageProducts" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/rewards/admin/all", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!([{"name":"Reward"}])) } }).post(|| async { StatusCode::CREATED }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "rewards-admin".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let denied = client
            .get(format!("{base}/rewards/admin/all"))
            .bearer_auth("viewer")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let wrong_method = client
            .post(format!("{base}/rewards/admin/all"))
            .bearer_auth("rewards")
            .send()
            .await
            .unwrap();
        assert_eq!(wrong_method.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(format!("{base}/rewards/admin/all"))
            .bearer_auth("rewards")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!([{"name":"Reward"}])
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_settings_require_manage_settings_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["method"], "GET");
                let bearer = headers[header::AUTHORIZATION].to_str().unwrap();
                let (expected, permission) = match bearer {
                    "Bearer settings" => ("/settings/admin/all", "manageSettings"),
                    "Bearer viewer" => ("/settings/admin/all", "viewSettings"),
                    "Bearer detail-settings" => (SETTING_DETAIL, "manageSettings"),
                    "Bearer detail-viewer" => (SETTING_DETAIL, "viewSettings"),
                    _ => panic!("unexpected admission"),
                };
                assert_eq!(body["path"], expected);
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/settings/admin/{key}", get(move |request: Request| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR);
                    assert_eq!(request.headers()["x-webtopup-session-id"], SID);
                    match request.uri().path() {
                        "/v2/settings/admin/all" => Json(json!({"siteName":"Store","revision":7})).into_response(),
                        "/v2/settings/admin/maintenanceMode" => {
                            assert_eq!(request.uri().query(), Some("lang=id"));
                            Json(json!({"key":"maintenanceMode","value":false,"revision":7})).into_response()
                        }
                        _ => message(StatusCode::NOT_FOUND, "Setting not found"),
                    }
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "site-settings".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let denied = client
            .get(format!("{base}/settings/admin/all"))
            .bearer_auth("viewer")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let response = client
            .get(format!("{base}/settings/admin/all"))
            .bearer_auth("settings")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.json::<Value>().await.unwrap(),
            json!({"siteName":"Store","revision":7})
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let update = client
            .get(format!("{base}/settings/admin/update?lang=id"))
            .bearer_auth("detail-settings")
            .send()
            .await
            .unwrap();
        assert_eq!(update.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let url = format!("{base}/settings/admin/maintenanceMode?lang=id");
        let anonymous = client.get(&url).send().await.unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let denied = client
            .get(&url)
            .bearer_auth("detail-viewer")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        let head = client
            .head(&url)
            .bearer_auth("detail-settings")
            .send()
            .await
            .unwrap();
        assert_eq!(head.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let detail = client
            .get(&url)
            .bearer_auth("detail-settings")
            .send()
            .await
            .unwrap();
        assert_eq!(detail.status(), StatusCode::OK);
        assert_eq!(detail.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            detail.json::<Value>().await.unwrap(),
            json!({"key":"maintenanceMode","value":false,"revision":7})
        );
        let reserved = client
            .get(format!("{base}/settings/admin/__site_config_revision__"))
            .bearer_auth("detail-settings")
            .send()
            .await
            .unwrap();
        assert_eq!(reserved.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn user_balance_adjustments_requires_view_users_and_forwards_member_and_limit() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        const MEMBER: &str = "12345678-1234-4234-8234-123456789abe";
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/users/{id}/balance-adjustments");
                let (role, permission) = match headers[header::AUTHORIZATION].to_str().unwrap() {
                    "Bearer view" => ("cs", "viewUsers"),
                    "Bearer manage" => ("admin", "manageUsers"),
                    "Bearer member" => ("member", "viewUsers"),
                    _ => ("admin", "viewProducts"),
                };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":role,"permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route(&format!("/v2/users/{MEMBER}/balance-adjustments"), get(move |headers: HeaderMap, uri: axum::http::Uri| async move {
                seen.fetch_add(1, Ordering::SeqCst);
                assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                assert_eq!(headers["x-webtopup-session-id"], SID);
                assert_eq!(uri.query(), Some("limit=6"));
                Json(json!({"items":[{"user":MEMBER,"amount":7,"balanceBefore":7,"balanceAfter":0}]}))
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "user-adjustments".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!(
            "http://{}/users/{MEMBER}/balance-adjustments?limit=6",
            edge.local_addr().unwrap()
        );
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let anonymous = client.get(&url).send().await.unwrap();
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        for token in ["member", "products"] {
            let denied = client.get(&url).bearer_auth(token).send().await.unwrap();
            assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        for token in ["view", "manage"] {
            let response = client.get(&url).bearer_auth(token).send().await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body = response.json::<Value>().await.unwrap();
            assert_eq!(body["items"][0]["user"], MEMBER);
            assert_eq!(body["items"][0]["balanceAfter"], 0);
        }
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn admin_user_detail_requires_view_users_and_returns_only_projection() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(move |headers: HeaderMap, Json(body): Json<Value>| {
                async move {
                    assert_eq!(body["path"], "/users/{id}");
                    let permission = match headers[header::AUTHORIZATION].to_str().unwrap_or_default() {
                        "Bearer users" => "viewUsers",
                        "Bearer manage" => "manageUsers",
                        _ => "viewProducts",
                    };
                    Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"admin","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
                }
            }))
            .route("/v2/users/not-a-uuid", get(|| async { (StatusCode::BAD_REQUEST, Json(json!({"message":"ID user tidak valid"}))) }))
            .route("/v2/users/12345678-1234-4234-8234-123456789abe", get(move |headers: HeaderMap| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(headers["x-webtopup-user-id"], ACTOR);
                    Json(json!({"user":{"id":"12345678-1234-4234-8234-123456789abe","name":"Synthetic Member","email":"member@example.test","level":"basic","balance":7.0,"points":3,"active":true,"memberCode":"SYNTHETIC","hasOpenApiKey":true,"createdAt":"2025-01-01T00:00:00+00:00","updatedAt":"2025-01-02T00:00:00+00:00"}}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "user-detail".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let denied = client
            .get(format!("{base}/users/12345678-1234-4234-8234-123456789abe"))
            .bearer_auth("products")
            .send()
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let invalid = client
            .get(format!("{base}/users/not-a-uuid"))
            .bearer_auth("users")
            .send()
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let managed = client
            .get(format!("{base}/users/12345678-1234-4234-8234-123456789abe"))
            .bearer_auth("manage")
            .send()
            .await
            .unwrap();
        assert_eq!(managed.status(), StatusCode::OK);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);

        let response = client
            .get(format!(
                "{base}/users/12345678-1234-4234-8234-123456789abe?include=summary"
            ))
            .bearer_auth("users")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.json::<Value>().await.unwrap();
        assert_eq!(
            body,
            json!({
                "user": {
                    "id": "12345678-1234-4234-8234-123456789abe",
                    "name": "Synthetic Member",
                    "email": "member@example.test",
                    "level": "basic",
                    "balance": 7.0,
                    "points": 3,
                    "active": true,
                    "memberCode": "SYNTHETIC",
                    "hasOpenApiKey": true,
                    "createdAt": "2025-01-01T00:00:00+00:00",
                    "updatedAt": "2025-01-02T00:00:00+00:00"
                }
            })
        );
        assert!(body["user"].get("passwordHash").is_none());
        assert!(body["user"].get("resetToken").is_none());
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn points_stats_requires_manage_products_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/points/stats");
                let permission = if headers[header::AUTHORIZATION] == "Bearer rewards" { "manageProducts" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/points/stats", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!({"earned":2,"redeemed":1})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "points-stats".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            client
                .get(format!("{base}/points/stats"))
                .bearer_auth("viewer")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            client
                .get(format!("{base}/points/stats"))
                .bearer_auth("rewards")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn points_settings_requires_manage_products_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/points/settings");
                let permission = if headers[header::AUTHORIZATION] == "Bearer rewards" { "manageProducts" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/points/settings", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!({"pointsPerTransaction":100,"pointValueRate":1})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "points-settings".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            client
                .get(format!("{base}/points/settings"))
                .bearer_auth("viewer")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            client
                .get(format!("{base}/points/settings"))
                .bearer_auth("rewards")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn upload_list_admits_session_and_forwards_folder_query_read_only() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/upload/list");
                assert_eq!(headers[header::AUTHORIZATION], "Bearer member");
                Json(json!({"user":{"id":ACTOR,"email":"member@example.test","role":"member","permissions":[]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/upload/list", get(move |request: Request| {
                let seen = seen.clone();
                async move {
                    seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR);
                    assert_eq!(request.uri().query(), Some("type=icons"));
                    Json(json!({"success":true,"files":[],"folder":"icons"}))
                }
            }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "upload-list".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let response = client
            .get(format!("{base}/upload/list?type=icons"))
            .bearer_auth("member")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.json::<Value>().await.unwrap()["folder"], "icons");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let post = client
            .post(format!("{base}/upload/list?type=icons"))
            .bearer_auth("member")
            .send()
            .await
            .unwrap();
        assert_eq!(post.status(), StatusCode::NOT_FOUND);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn upload_list_rejects_failed_session_before_listing_files() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route(
                "/v2/internal/auth/admit",
                post(|| async {
                    (
                        StatusCode::UNAUTHORIZED,
                        Json(
                            json!({"error":{"code":"AUTH_TOKEN_INVALID","message":"Unauthorized"}}),
                        ),
                    )
                }),
            )
            .route(
                "/v2/upload/list",
                get(move || {
                    let seen = seen.clone();
                    async move {
                        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Json(json!({"success":true,"files":[],"folder":"icons"}))
                    }
                }),
            );
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "upload-list-denied".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let response = client
            .get(format!("{base}/upload/list?type=icons"))
            .bearer_auth("member")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn giveaway_list_requires_manage_vouchers_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/vouchers/giveaways");
                let permission = if headers[header::AUTHORIZATION] == "Bearer vouchers" { "manageVouchers" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/vouchers/giveaways", get(move |request: Request| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR); assert_eq!(request.uri().query(), Some("page=1&limit=30")); Json(json!({"giveaways":[],"pagination":{"page":1,"limit":30,"total":0,"pages":0}})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "giveaways".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            client
                .get(format!("{base}/vouchers/giveaways?page=1&limit=30"))
                .bearer_auth("products")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            client
                .get(format!("{base}/vouchers/giveaways?page=1&limit=30"))
                .bearer_auth("vouchers")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn giveaway_detail_requires_manage_vouchers_and_forwards_id() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/vouchers/giveaways/{id}");
                let permission = if headers[header::AUTHORIZATION] == "Bearer vouchers" { "manageVouchers" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/vouchers/giveaways/fixture-id", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!({"id":"fixture-id","winners":[]})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "giveaway-detail".into(), 50)
                .unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            client
                .get(format!("{base}/vouchers/giveaways/fixture-id"))
                .bearer_auth("products")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            client
                .get(format!("{base}/vouchers/giveaways/fixture-id"))
                .bearer_auth("vouchers")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }
    #[tokio::test]
    async fn vendor_admin_list_requires_manage_vendors_permission() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/vendors/admin/all");
                let permission = if headers[header::AUTHORIZATION] == "Bearer vendors" { "manageVendors" } else { "viewProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/vendors/admin/all", get(move |headers: HeaderMap| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(headers["x-webtopup-user-id"], ACTOR); Json(json!([])) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "vendor-admin".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            client
                .get(format!("{base}/vendors/admin/all"))
                .bearer_auth("products")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            client
                .get(format!("{base}/vendors/admin/all"))
                .bearer_auth("vendors")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }

    #[tokio::test]
    async fn voucher_list_requires_manage_vouchers_and_forwards_query() {
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", upstream.local_addr().unwrap());
        let app = Router::new()
            .route("/v2/internal/auth/admit", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                assert_eq!(body["path"], "/vouchers");
                let permission = if headers[header::AUTHORIZATION] == "Bearer vouchers" { "manageVouchers" } else { "manageProducts" };
                Json(json!({"user":{"id":ACTOR,"email":"staff@example.test","role":"cs","permissions":[permission]},"sessionId":SID,"admissionKind":"ordinary"}))
            }))
            .route("/v2/vouchers", get(move |request: Request| { let seen = seen.clone(); async move { seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst); assert_eq!(request.headers()["x-webtopup-user-id"], ACTOR); assert_eq!(request.uri().query(), Some("page=2&limit=10")); Json(json!({"items":[],"total":0})) } }));
        let source_task = tokio::spawn(async move { axum::serve(upstream, app).await.unwrap() });
        let config = Config(Arc::new(Settings {
            upstream: Upstream::new(&origin, "fixture-secret-only-for-local-tests").unwrap(),
            origins: vec!["https://example.test".into()],
            limiter: limit::Limiter::new("redis://127.0.0.1:1", "voucher-list".into(), 50).unwrap(),
            secure: true,
            trust_local_proxy: false,
            step_up_key: jsonwebtoken::DecodingKey::from_secret(KEY),
        }));
        let edge = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", edge.local_addr().unwrap());
        let edge_task = tokio::spawn(async move {
            axum::serve(
                edge,
                super::super::router(config).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap()
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(
            client
                .get(format!("{base}/vouchers?page=2&limit=10"))
                .bearer_auth("products")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(
            client
                .get(format!("{base}/vouchers?page=2&limit=10"))
                .bearer_auth("vouchers")
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        edge_task.abort();
        source_task.abort();
    }
}
