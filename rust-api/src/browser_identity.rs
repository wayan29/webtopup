use crate::{sql_auth, state::AppState};
use axum::{
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, Mac};
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{collections::HashMap, net::SocketAddr, sync::Arc};
use subtle::ConstantTimeEq;

type WebResult<T> = Result<T, Response>;
fn is_loopback_host(host: Option<&str>) -> bool {
    matches!(host, Some("127.0.0.1" | "localhost" | "::1" | "[::1]"))
}

fn parse_preview_origin(origin: &str) -> anyhow::Result<url::Url> {
    let url = url::Url::parse(origin)?;
    anyhow::ensure!(
        is_loopback_host(url.host_str())
            && matches!(url.scheme(), "http" | "https")
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none()
            && url.username().is_empty()
            && url.password().is_none(),
        "identity preview origin must be loopback"
    );
    Ok(url)
}

fn parse_preview_redis_url(redis_url: &str) -> anyhow::Result<url::Url> {
    let url = url::Url::parse(redis_url)?;
    anyhow::ensure!(
        url.scheme() == "redis" && is_loopback_host(url.host_str()),
        "preview Redis must be loopback"
    );
    Ok(url)
}

#[derive(Clone)]
pub struct BrowserIdentity {
    pub auth: Arc<AppState>,
    pub redis_url: String,
    pub namespace: String,
    pub origin: String,
    pub secure: bool,
}
impl BrowserIdentity {
    pub async fn new(
        auth: Arc<AppState>,
        redis_url: String,
        namespace: String,
        origin: String,
    ) -> anyhow::Result<Self> {
        let url = parse_preview_origin(&origin)?;
        anyhow::ensure!(
            namespace.starts_with("webtopup:ci:identity:") && namespace.len() < 128,
            "invalid preview namespace"
        );
        let database: String = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&auth.pg_pool)
            .await?;
        anyhow::ensure!(
            database.starts_with("webtopup_ci_identity_"),
            "identity preview database rejected"
        );
        parse_preview_redis_url(&redis_url)?;
        sql_auth::PreviewPolicy::verify(&auth)
            .await
            .map_err(|e| anyhow::anyhow!(e.code))?;
        let secure = url.scheme() == "https";
        Ok(Self {
            auth,
            redis_url,
            namespace,
            origin: url.origin().ascii_serialization(),
            secure,
        })
    }
    fn cookie_name(&self, kind: &str) -> String {
        format!(
            "{}identity_{}",
            if self.secure { "__Host-" } else { "dev_" },
            kind
        )
    }
    fn cookie(&self, kind: &str, value: &str) -> String {
        format!(
            "{}={}; Path=/; HttpOnly; SameSite=Lax{}",
            self.cookie_name(kind),
            value,
            if self.secure { "; Secure" } else { "" }
        )
    }
    fn clear_cookie(&self, kind: &str) -> String {
        format!("{}; Max-Age=0", self.cookie(kind, ""))
    }
    fn key(&self, suffix: &str) -> String {
        format!("{}:{suffix}", self.namespace)
    }
    fn mac(&self, domain: &str, value: &str) -> String {
        let mut m = Hmac::<Sha256>::new_from_slice(self.auth.session_token_hash_secret.as_bytes())
            .expect("HMAC key");
        m.update(domain.as_bytes());
        m.update(&[0]);
        m.update(value.as_bytes());
        URL_SAFE_NO_PAD.encode(m.finalize().into_bytes())
    }
    async fn redis(&self) -> WebResult<redis::aio::MultiplexedConnection> {
        redis::Client::open(self.redis_url.as_str())
            .map_err(|_| unavailable())?
            .get_multiplexed_async_connection()
            .await
            .map_err(|_| unavailable())
    }
}
pub fn router(state: BrowserIdentity) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { axum::response::Redirect::to("/login") }),
        )
        .route("/favicon.ico", get(|| async { StatusCode::NO_CONTENT }))
        .route("/login", get(login_page).post(login_post))
        .route("/account", get(account))
        .route("/auth/otp", get(otp_page).post(otp_post))
        .route("/auth/devices", get(devices_page).post(devices_post))
        .route("/auth/continue", axum::routing::post(continue_post))
        .route("/logout", axum::routing::post(logout_post))
        .layer(DefaultBodyLimit::max(4096))
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .with_state(Arc::new(state))
}
async fn security_headers_middleware(
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> Response {
    let mut response = next.run(request).await;
    apply_security_headers(response.headers_mut());
    response
}
fn apply_security_headers(headers: &mut HeaderMap) {
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
}
fn random() -> String {
    let mut b = [0; 32];
    OsRng.fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}
fn valid_32_byte_base64url(handle: &str) -> bool {
    handle.len() == 43
        && handle
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        && URL_SAFE_NO_PAD
            .decode(handle)
            .is_ok_and(|decoded| decoded.len() == 32)
}
fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
fn eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn response(status: StatusCode, title: &str, body: &str) -> Response {
    let html=format!("<!doctype html><html lang=\"id\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{}</style></head><body><header><a href=\"/login\">Danayasa</a><span>Preview Rust · akun uji</span></header><main><h1>{}</h1>{}</main><footer>Preview terisolasi — bukan layanan produksi.</footer></body></html>",escape(title),STYLE,escape(title),body);
    let mut r = (status, Html(html)).into_response();
    apply_security_headers(r.headers_mut());
    r
}
fn error(status: StatusCode, message: &str) -> Response {
    response(
        status,
        "Autentikasi",
        &format!(
            "<p role=\"alert\">{}</p><a href=\"/login\">Kembali ke login</a>",
            escape(message)
        ),
    )
}
fn unavailable() -> Response {
    error(
        StatusCode::SERVICE_UNAVAILABLE,
        "Layanan autentikasi sedang tidak tersedia.",
    )
}
fn auth_error(e: sql_auth::AuthError) -> Response {
    error(
        e.status,
        if e.status == StatusCode::SERVICE_UNAVAILABLE {
            "Layanan autentikasi sedang tidak tersedia."
        } else {
            "Verifikasi gagal atau sesi telah berakhir. Silakan ulangi."
        },
    )
}
fn set_cookie(r: &mut Response, value: String) {
    r.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&value).expect("generated cookie"),
    );
}
fn pending_challenge_response(
    s: &BrowserIdentity,
    path: &'static str,
    handle: &str,
    csrf: &str,
) -> Response {
    let mut response = redirect(path);
    for kind in ["access", "refresh", "recovery"] {
        set_cookie(&mut response, s.clear_cookie(kind));
    }
    set_cookie(&mut response, s.cookie("pending", handle));
    set_cookie(&mut response, s.cookie("csrf", csrf));
    response
}
fn redirect(path: &'static str) -> Response {
    let mut r = response(
        StatusCode::SEE_OTHER,
        "Lanjutkan",
        "<p>Melanjutkan navigasi.</p>",
    );
    r.headers_mut()
        .insert(header::LOCATION, HeaderValue::from_static(path));
    r
}
const MAX_AUTH_COOKIE_VALUE_BYTES: usize = 4096;
const MAX_COOKIE_HEADER_BYTES: usize = 8192;

fn valid_cookie_value(value: &str) -> bool {
    value.bytes().all(|byte| {
        byte == 0x21
            || (0x23..=0x2b).contains(&byte)
            || (0x2d..=0x3a).contains(&byte)
            || (0x3c..=0x5b).contains(&byte)
            || (0x5d..=0x7e).contains(&byte)
    })
}

fn cookies(s: &BrowserIdentity, h: &HeaderMap) -> WebResult<HashMap<String, String>> {
    let prefix = if s.secure {
        "__Host-identity_"
    } else {
        "dev_identity_"
    };
    let cookie_headers = h.get_all(header::COOKIE);
    if cookie_headers
        .iter()
        .map(HeaderValue::as_bytes)
        .map(<[u8]>::len)
        .sum::<usize>()
        > MAX_COOKIE_HEADER_BYTES
    {
        return Err(error(StatusCode::BAD_REQUEST, "Cookie tidak valid."));
    }
    let mut out = HashMap::new();
    for raw in cookie_headers {
        let raw = raw
            .to_str()
            .map_err(|_| error(StatusCode::BAD_REQUEST, "Cookie tidak valid."))?;
        for p in raw.split(';') {
            let pair = p.trim();
            let (raw_name, v) = pair.split_once('=').unwrap_or((pair, ""));
            let name = raw_name.trim();
            let is_auth_cookie = name.strip_prefix(prefix).is_some_and(|kind| {
                matches!(kind, "access" | "refresh" | "recovery" | "pending" | "csrf")
            });
            if !is_auth_cookie {
                continue;
            }
            if !pair.contains('=') || raw_name != name {
                return Err(error(StatusCode::BAD_REQUEST, "Cookie tidak valid."));
            }
            if v.is_empty() || v.len() > MAX_AUTH_COOKIE_VALUE_BYTES || !valid_cookie_value(v) {
                return Err(error(StatusCode::BAD_REQUEST, "Cookie tidak valid."));
            }
            if out.insert(name.to_owned(), v.to_owned()).is_some() {
                return Err(error(StatusCode::BAD_REQUEST, "Cookie ganda ditolak."));
            }
        }
    }
    Ok(out)
}
fn read_cookie<'a>(
    s: &BrowserIdentity,
    c: &'a HashMap<String, String>,
    kind: &str,
) -> Option<&'a str> {
    c.get(&s.cookie_name(kind)).map(String::as_str)
}
fn csrf_cookie(s: &BrowserIdentity, c: &HashMap<String, String>) -> String {
    if let Some(v) = read_cookie(s, c, "csrf") {
        if valid_csrf_cookie(s, v) {
            return v.into();
        }
    }
    let data = format!("{}.{}", random(), now());
    format!("{}.{}", data, s.mac("csrf-cookie", &data))
}
fn valid_csrf_cookie(s: &BrowserIdentity, v: &str) -> bool {
    valid_csrf_cookie_at(s, v, now())
}

fn valid_csrf_cookie_at(s: &BrowserIdentity, v: &str, current: i64) -> bool {
    let Some((data, signature)) = v.rsplit_once('.') else {
        return false;
    };
    let Some((nonce, time)) = data.split_once('.') else {
        return false;
    };
    let Ok(time) = time.parse::<i64>() else {
        return false;
    };
    if time > current {
        return false;
    }
    let Some(age) = current.checked_sub(time) else {
        return false;
    };
    valid_32_byte_base64url(nonce) && age < 1800 && eq(signature, &s.mac("csrf-cookie", data))
}
fn proof(s: &BrowserIdentity, cookie: &str, purpose: &str, context: &str) -> String {
    s.mac("csrf-form", &format!("{cookie}\0{purpose}\0{context}"))
}
fn hidden(s: &BrowserIdentity, cookie: &str, purpose: &str, context: &str) -> String {
    format!(
        "<input type=\"hidden\" name=\"csrf\" value=\"{}\">",
        proof(s, cookie, purpose, context)
    )
}
fn context(s: &BrowserIdentity, c: &HashMap<String, String>) -> String {
    read_cookie(s, c, "pending")
        .or_else(|| read_cookie(s, c, "refresh").and_then(|v| v.split_once('.').map(|(id, _)| id)))
        .unwrap_or("anonymous")
        .into()
}
fn form_component_is_valid(component: &[u8]) -> bool {
    let mut decoded = Vec::with_capacity(component.len());
    let mut index = 0;
    while index < component.len() {
        match component[index] {
            b'+' => decoded.push(b' '),
            b'%' if index + 2 < component.len() => {
                let Some(high) = (component[index + 1] as char).to_digit(16) else {
                    return false;
                };
                let Some(low) = (component[index + 2] as char).to_digit(16) else {
                    return false;
                };
                decoded.push(((high << 4) | low) as u8);
                index += 2;
            }
            b'%' => return false,
            byte => decoded.push(byte),
        }
        index += 1;
    }
    std::str::from_utf8(&decoded).is_ok()
}

fn form_encoding_is_valid(body: &[u8]) -> bool {
    body.split(|byte| *byte == b'&').all(|pair| {
        let (key, value) = pair
            .iter()
            .position(|byte| *byte == b'=')
            .map_or((pair, &[][..]), |separator| {
                (&pair[..separator], &pair[separator + 1..])
            });
        form_component_is_valid(key) && form_component_is_valid(value)
    })
}

fn is_urlencoded_form_content_type(value: &str) -> bool {
    let mut components = value.split(';');
    if !components.next().is_some_and(|media_type| {
        media_type
            .trim()
            .eq_ignore_ascii_case("application/x-www-form-urlencoded")
    }) {
        return false;
    }

    let mut has_charset = false;
    for parameter in components {
        let Some((name, value)) = parameter.split_once('=') else {
            return false;
        };
        let name = name.trim();
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .unwrap_or(value);
        if has_charset
            || !name.eq_ignore_ascii_case("charset")
            || !value.eq_ignore_ascii_case("utf-8")
        {
            return false;
        }
        has_charset = true;
    }
    true
}

fn form(
    s: &BrowserIdentity,
    h: &HeaderMap,
    body: &[u8],
    purpose: &str,
) -> WebResult<(HashMap<String, String>, HashMap<String, String>)> {
    if h.get_all(header::HOST).iter().count() != 1
        || h.get_all(header::ORIGIN).iter().count() > 1
        || h.get_all(header::REFERER).iter().count() > 1
    {
        return Err(error(StatusCode::FORBIDDEN, "Asal permintaan ditolak."));
    }
    let canonical = url::Url::parse(&s.origin).expect("verified origin");
    let host_matches = h
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .and_then(|host| url::Url::parse(&format!("{}://{host}/", canonical.scheme())).ok())
        .is_some_and(|candidate| {
            candidate.username().is_empty()
                && candidate.password().is_none()
                && candidate.path() == "/"
                && candidate.query().is_none()
                && candidate.fragment().is_none()
                && candidate.origin() == canonical.origin()
        });
    if !host_matches {
        return Err(error(StatusCode::FORBIDDEN, "Asal permintaan ditolak."));
    }
    if h.get_all(header::CONTENT_TYPE).iter().count() != 1 {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Gunakan satu Content-Type form HTML.",
        ));
    }
    let origin = h.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let referer = h
        .get(header::REFERER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| url::Url::parse(v).ok());
    let ref_ok = referer.is_some_and(|r| r.origin().ascii_serialization() == s.origin);
    if !match origin {
        Some(o) if o != "null" => o == s.origin,
        _ => ref_ok,
    } {
        return Err(error(StatusCode::FORBIDDEN, "Asal permintaan ditolak."));
    }
    if !h
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(is_urlencoded_form_content_type)
    {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Gunakan form HTML.",
        ));
    }
    if body.split(|byte| *byte == b'&').count() > MAX_FORM_FIELDS {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Field form tidak valid atau ganda.",
        ));
    }
    if !form_encoding_is_valid(body) {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Field form tidak valid atau ganda.",
        ));
    }
    let mut fields = HashMap::new();
    for (k, v) in url::form_urlencoded::parse(body) {
        if k.len() > 64 || v.len() > 2048 || fields.insert(k.into_owned(), v.into_owned()).is_some()
        {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Field form tidak valid atau ganda.",
            ));
        }
    }
    let c = cookies(s, h)?;
    let csrf = read_cookie(s, &c, "csrf")
        .filter(|v| valid_csrf_cookie(s, v))
        .ok_or_else(|| {
            error(
                StatusCode::FORBIDDEN,
                "Form kedaluwarsa. Muat ulang halaman.",
            )
        })?;
    if !fields
        .get("csrf")
        .is_some_and(|v| eq(v, &proof(s, csrf, purpose, &context(s, &c))))
    {
        return Err(error(StatusCode::FORBIDDEN, "Verifikasi form gagal."));
    }
    Ok((fields, c))
}
const MAX_FORM_FIELDS: usize = 16;

const RATE_SCRIPT: &str = r#"local retry=0
for i,key in ipairs(KEYS) do
 local blocked=redis.call('TTL',key..':blocked')
 if blocked>retry then retry=blocked end
 local n=redis.call('INCR',key)
 if n==1 then redis.call('EXPIRE',key,900) end
 local limit=tonumber(ARGV[i])
 if n>limit and blocked<0 then redis.call('SET',key..':blocked','1','EX',900); retry=900 end
end
return retry"#;
async fn rate(s: &BrowserIdentity, ip: &str, purpose: &str, identifier: &str) -> WebResult<()> {
    let mut con = s.redis().await?;
    let a = s.key(&format!("rate:{purpose}:ip:{}", s.mac("rate-ip", ip)));
    let b = s.key(&format!(
        "rate:{purpose}:subject:{}",
        s.mac("rate-subject", identifier)
    ));
    let (ipmax, subjectmax) = if purpose == "continue" {
        (300, 30)
    } else {
        (10, 10)
    };
    let retry: i64 = redis::Script::new(RATE_SCRIPT)
        .key(a)
        .key(b)
        .arg(ipmax)
        .arg(subjectmax)
        .invoke_async(&mut con)
        .await
        .map_err(|_| unavailable())?;
    if retry > 0 {
        let mut r = error(
            StatusCode::TOO_MANY_REQUESTS,
            "Terlalu banyak percobaan. Coba lagi nanti.",
        );
        r.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from_str(&retry.to_string()).unwrap(),
        );
        return Err(r);
    }
    Ok(())
}
#[derive(Serialize, Deserialize)]
struct Pending {
    kind: String,
    token: String,
    devices: serde_json::Value,
    browser_binding: String,
}
fn pending_seal(s: &BrowserIdentity, handle: &str, p: &Pending) -> WebResult<Vec<u8>> {
    use chacha20poly1305::{
        aead::{Aead, Payload},
        KeyInit, XChaCha20Poly1305, XNonce,
    };
    let (_, key) = s.auth.recovery_encryption_keys.active();
    let mut nonce = [0; 24];
    OsRng.fill_bytes(&mut nonce);
    let bytes = serde_json::to_vec(p).map_err(|_| unavailable())?;
    let mut result = nonce.to_vec();
    result.extend(
        XChaCha20Poly1305::new_from_slice(key)
            .map_err(|_| unavailable())?
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &bytes,
                    aad: handle.as_bytes(),
                },
            )
            .map_err(|_| unavailable())?,
    );
    Ok(result)
}
fn pending_open(s: &BrowserIdentity, handle: &str, data: &[u8]) -> WebResult<Pending> {
    use chacha20poly1305::{
        aead::{Aead, Payload},
        KeyInit, XChaCha20Poly1305, XNonce,
    };
    if data.len() < 40 {
        return Err(unavailable());
    }
    let (_, key) = s.auth.recovery_encryption_keys.active();
    let bytes = XChaCha20Poly1305::new_from_slice(key)
        .map_err(|_| unavailable())?
        .decrypt(
            XNonce::from_slice(&data[..24]),
            Payload {
                msg: &data[24..],
                aad: handle.as_bytes(),
            },
        )
        .map_err(|_| unavailable())?;
    serde_json::from_slice(&bytes).map_err(|_| unavailable())
}
async fn pending(
    s: &BrowserIdentity,
    c: &HashMap<String, String>,
    kind: &str,
) -> WebResult<(String, Pending)> {
    let handle = read_cookie(s, c, "pending")
        .filter(|handle| valid_32_byte_base64url(handle))
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Tantangan telah berakhir."))?;
    let mut con = s.redis().await?;
    let data: Option<Vec<u8>> = redis::cmd("GET")
        .arg(s.key(&format!("pending:{handle}")))
        .query_async(&mut con)
        .await
        .map_err(|_| unavailable())?;
    let data = data.ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Tantangan telah berakhir."))?;
    let p = pending_open(s, handle, &data)?;
    let csrf = read_cookie(s, c, "csrf")
        .filter(|v| valid_csrf_cookie(s, v))
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Tantangan telah berakhir."))?;
    if p.kind != kind || !eq(&p.browser_binding, &s.mac("pending-browser", csrf)) {
        return Err(error(StatusCode::FORBIDDEN, "Tantangan tidak sesuai."));
    }
    Ok((handle.into(), p))
}
const STYLE: &str = r#":root{color-scheme:dark}*{box-sizing:border-box}body{margin:0;background:#10111a;color:#f4f4f5;font:16px/1.5 system-ui,sans-serif}header{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;padding:18px max(16px,calc((100vw - 960px)/2));border-bottom:1px solid #34374d}header a{color:inherit;font-weight:750;text-decoration:none}header span,footer{color:#b5b9cb;font-size:.85rem}main{max-width:560px;margin:40px auto;padding:0 16px}h1{font-size:1.8rem;line-height:1.2}form{display:grid;gap:12px;padding:24px;background:#1c1e2c;border:1px solid #34374d;border-radius:12px;margin:24px 0}input{font:inherit;color:inherit;background:#10111a;border:1px solid #626780;border-radius:6px;padding:10px;width:100%}button{font:inherit;font-weight:700;background:#fb923c;color:#27160b;border:0;border-radius:6px;padding:10px 18px;justify-self:start;cursor:pointer}a{color:#fdba74}input:focus-visible,button:focus-visible,a:focus-visible{outline:2px solid #fbbf24;outline-offset:3px}[role=alert]{border-left:3px solid #fca5a5;padding:12px;background:#3a171c}label{display:block}label:has(input[type=radio]){display:flex;gap:12px;align-items:start}input[type=radio]{width:auto;margin-top:7px}footer{padding:24px 16px;text-align:center;border-top:1px solid #34374d;overflow-wrap:anywhere}main p{overflow-wrap:anywhere}@media(max-width:520px){main{margin:28px auto}form{padding:18px}header span{font-size:.75rem}}"#;
async fn finish(
    s: &BrowserIdentity,
    c: &HashMap<String, String>,
    outcome: sql_auth::LoginOutcome,
) -> WebResult<Response> {
    let csrf = csrf_cookie(s, &HashMap::new());
    let (mut r, csrf_already_set) = match outcome {
        sql_auth::LoginOutcome::Authenticated(envelope) => {
            let mut r = redirect("/account");
            for (kind, value) in [
                ("access", envelope.access_token),
                ("refresh", envelope.refresh_token),
                ("recovery", envelope.recovery_token),
            ] {
                set_cookie(&mut r, s.cookie(kind, &value));
            }
            set_cookie(&mut r, s.clear_cookie("pending"));
            (r, false)
        }
        outcome => {
            let (kind, token, devices, path) = match outcome {
                sql_auth::LoginOutcome::TwoFactorRequired { challenge_token } => {
                    ("otp", challenge_token, serde_json::Value::Null, "/auth/otp")
                }
                sql_auth::LoginOutcome::DeviceSelectionRequired {
                    challenge_token,
                    sessions,
                } => (
                    "devices",
                    challenge_token,
                    serde_json::to_value(sessions).map_err(|_| unavailable())?,
                    "/auth/devices",
                ),
                _ => unreachable!(),
            };
            let handle = random();
            let record = Pending {
                kind: kind.into(),
                token,
                devices,
                browser_binding: s.mac("pending-browser", &csrf),
            };
            let mut con = s.redis().await?;
            let data = pending_seal(s, &handle, &record)?;
            let stored:i64=redis::Script::new("redis.call('ZREMRANGEBYSCORE',KEYS[1],'-inf',ARGV[1]); if redis.call('ZCARD',KEYS[1])>=1024 then return 0 end; redis.call('SET',KEYS[2],ARGV[3],'EX',300); redis.call('ZADD',KEYS[1],ARGV[2],KEYS[2]); redis.call('EXPIRE',KEYS[1],300); return 1").key(s.key("pending-index")).key(s.key(&format!("pending:{handle}"))).arg(now()).arg(now()+300).arg(data).invoke_async(&mut con).await.map_err(|_|unavailable())?;
            if stored != 1 {
                return Err(unavailable());
            }
            (pending_challenge_response(s, path, &handle, &csrf), true)
        }
    };
    // Expiring pending records are cleanup only: never lose already-committed session cookies.
    if let Some(old) = read_cookie(s, c, "pending") {
        if let Ok(mut con) = s.redis().await {
            let key = s.key(&format!("pending:{old}"));
            let _: Result<(), _> = redis::pipe()
                .cmd("DEL")
                .arg(&key)
                .ignore()
                .cmd("ZREM")
                .arg(s.key("pending-index"))
                .arg(&key)
                .ignore()
                .query_async(&mut con)
                .await;
        }
    }
    if !csrf_already_set {
        set_cookie(&mut r, s.cookie("csrf", &csrf));
    }
    Ok(r)
}
async fn login_page(State(s): State<Arc<BrowserIdentity>>, h: HeaderMap) -> Response {
    match login_get(&s, &h).await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn login_get(s: &BrowserIdentity, h: &HeaderMap) -> WebResult<Response> {
    let c = cookies(s, h)?;
    let csrf = csrf_cookie(s, &c);
    let mut r=response(StatusCode::OK,"Masuk akun",&format!("<p>Gunakan akun sintetis dari fixture preview. Tidak ada akun pelanggan di layanan ini.</p><form method=\"post\" action=\"/login\">{}<label for=\"email\">Email</label><input id=\"email\" name=\"email\" type=\"email\" maxlength=\"254\" autocomplete=\"username\" required><label for=\"password\">Password</label><input id=\"password\" name=\"password\" type=\"password\" maxlength=\"72\" autocomplete=\"current-password\" required><button type=\"submit\">Masuk</button></form>",hidden(s,&csrf,"login",&context(s,&c))));
    set_cookie(&mut r, s.cookie("csrf", &csrf));
    Ok(r)
}
async fn login_post(
    State(s): State<Arc<BrowserIdentity>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    b: Bytes,
) -> Response {
    match login_submit(&s, peer, &h, &b).await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn login_submit(
    s: &BrowserIdentity,
    peer: SocketAddr,
    h: &HeaderMap,
    b: &[u8],
) -> WebResult<Response> {
    let (f, c) = form(s, h, b, "login")?;
    let email = f
        .get("email")
        .map(|v| v.trim().to_lowercase())
        .unwrap_or_default();
    let password = f.get("password").cloned().unwrap_or_default();
    if email.is_empty() || email.len() > 254 || password.is_empty() || password.len() > 72 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Email atau password tidak valid.",
        ));
    }
    rate(s, &peer.ip().to_string(), "login", &email).await?;
    let policy = sql_auth::PreviewPolicy::verify(&s.auth)
        .await
        .map_err(auth_error)?;
    let result = sql_auth::browser_login(
        &s.auth,
        &policy,
        email,
        password,
        "Rust browser preview".into(),
    )
    .await
    .map_err(auth_error)?;
    finish(s, &c, result).await
}
async fn account(State(s): State<Arc<BrowserIdentity>>, h: HeaderMap) -> Response {
    match account_get(&s, &h).await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn account_get(s: &BrowserIdentity, h: &HeaderMap) -> WebResult<Response> {
    let c = cookies(s, h)?;
    let token = read_cookie(s, &c, "access").unwrap_or("");
    let csrf = csrf_cookie(s, &c);
    let user = sql_auth::admit_access(
        &s.auth.pg_pool,
        token,
        &s.auth.jwt_secret,
        chrono::Utc::now(),
    )
    .await;
    let mut r=match user{Ok(u)if u.role=="member"=>{response(StatusCode::OK,"Akun saya",&format!("<p>Anda masuk sebagai <strong>{}</strong>.</p><form method=\"post\" action=\"/logout\">{}<button type=\"submit\">Keluar</button></form>",escape(&u.email),hidden(s,&csrf,"logout",&context(s,&c))))},Ok(_)=>return Err(error(StatusCode::FORBIDDEN,"Hanya akun member.")),Err(e)if read_cookie(s,&c,"refresh").is_some()&& matches!(e.code,"AUTH_TOKEN_INVALID"|"AUTH_SESSION_EXPIRED")=>response(StatusCode::UNAUTHORIZED,"Lanjutkan sesi",&format!("<p>Sesi perlu diverifikasi ulang. Tidak ada informasi akun ditampilkan.</p><form method=\"post\" action=\"/auth/continue\">{}<button type=\"submit\">Lanjutkan</button></form>",hidden(s,&csrf,"continue",&context(s,&c)))),Err(e)=>return Err(auth_error(e))};
    set_cookie(&mut r, s.cookie("csrf", &csrf));
    Ok(r)
}
async fn otp_page(State(s): State<Arc<BrowserIdentity>>, h: HeaderMap) -> Response {
    match challenge_page(&s, &h, "otp").await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn devices_page(State(s): State<Arc<BrowserIdentity>>, h: HeaderMap) -> Response {
    match challenge_page(&s, &h, "devices").await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn challenge_page(s: &BrowserIdentity, h: &HeaderMap, kind: &str) -> WebResult<Response> {
    let c = cookies(s, h)?;
    let (handle, p) = pending(s, &c, kind).await?;
    let csrf = csrf_cookie(s, &c);
    let mut body = hidden(s, &csrf, kind, &handle);
    let (title, path) = if kind == "otp" {
        body.push_str("<label for=\"code\">Kode autentikator</label><input id=\"code\" name=\"code\" inputmode=\"numeric\" autocomplete=\"one-time-code\" pattern=\"[0-9]{6}\" maxlength=\"6\" required><button type=\"submit\">Verifikasi</button>");
        ("Verifikasi dua faktor", "/auth/otp")
    } else {
        for device in p.devices.as_array().ok_or_else(unavailable)? {
            let id = device
                .get("sessionId")
                .and_then(|v| v.as_str())
                .ok_or_else(unavailable)?;
            let name = device
                .get("deviceLabel")
                .and_then(|v| v.as_str())
                .unwrap_or("Perangkat");
            body.push_str(&format!("<label><input type=\"radio\" name=\"sessionId\" value=\"{}\" required><span>{}</span></label>",escape(id),escape(name)));
        }
        body.push_str("<button type=\"submit\">Ganti perangkat</button>");
        ("Pilih perangkat untuk keluar", "/auth/devices")
    };
    let mut r=response(StatusCode::OK,title,&format!("<p>Verifikasi belum selesai. Tantangan berlaku maksimal lima menit.</p><form method=\"post\" action=\"{path}\">{body}</form>"));
    set_cookie(&mut r, s.cookie("csrf", &csrf));
    Ok(r)
}
async fn otp_post(
    State(s): State<Arc<BrowserIdentity>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    b: Bytes,
) -> Response {
    match challenge_post(&s, peer, &h, &b, "otp").await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn devices_post(
    State(s): State<Arc<BrowserIdentity>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    b: Bytes,
) -> Response {
    match challenge_post(&s, peer, &h, &b, "devices").await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn challenge_post(
    s: &BrowserIdentity,
    peer: SocketAddr,
    h: &HeaderMap,
    b: &[u8],
    kind: &str,
) -> WebResult<Response> {
    let (f, c) = form(s, h, b, kind)?;
    let (handle, p) = pending(s, &c, kind).await?;
    rate(s, &peer.ip().to_string(), kind, &handle).await?;
    let policy = sql_auth::PreviewPolicy::verify(&s.auth)
        .await
        .map_err(auth_error)?;
    let result = if kind == "otp" {
        let code = f.get("code").map(String::as_str).unwrap_or("");
        if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(error(StatusCode::BAD_REQUEST, "Kode OTP harus enam digit."));
        }
        sql_auth::browser_verify_otp(&s.auth, &policy, &p.token, code).await
    } else {
        let target = f.get("sessionId").map(String::as_str).unwrap_or("");
        sql_auth::browser_select_device(&s.auth, &policy, &p.token, target).await
    }
    .map_err(auth_error)?;
    finish(s, &c, result).await
}
async fn continue_post(
    State(s): State<Arc<BrowserIdentity>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    b: Bytes,
) -> Response {
    match continuation(&s, peer, &h, &b).await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn continuation(
    s: &BrowserIdentity,
    peer: SocketAddr,
    h: &HeaderMap,
    b: &[u8],
) -> WebResult<Response> {
    let (_, c) = form(s, h, b, "continue")?;
    let refresh = read_cookie(s, &c, "refresh")
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Silakan masuk kembali."))?;
    let recovery = read_cookie(s, &c, "recovery")
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Silakan masuk kembali."))?;
    rate(s, &peer.ip().to_string(), "continue", refresh).await?;
    let policy = sql_auth::PreviewPolicy::verify(&s.auth)
        .await
        .map_err(auth_error)?;
    match sql_auth::browser_refresh(&s.auth,&policy,refresh,recovery).await{Ok(e)=>{let mut r=redirect("/account");for(k,v)in[("access",e.access_token),("refresh",e.refresh_token),("recovery",e.recovery_token)]{set_cookie(&mut r,s.cookie(k,&v));}Ok(r)},Err(e)if e.code=="AUTH_REFRESH_RACE"=>Ok(response(StatusCode::CONFLICT,"Sesi sedang diperbarui",&format!("<p>Coba kembali setelah pembaruan selesai.</p><form method=\"post\" action=\"/auth/continue\">{}<button type=\"submit\">Coba lagi</button></form>",hidden(s,read_cookie(s,&c,"csrf").unwrap(),"continue",&context(s,&c))))),Err(e)=>Err(auth_error(e))}
}
async fn logout_post(State(s): State<Arc<BrowserIdentity>>, h: HeaderMap, b: Bytes) -> Response {
    match logout_submit(&s, &h, &b).await {
        Ok(r) => r,
        Err(r) => r,
    }
}
async fn logout_submit(s: &BrowserIdentity, h: &HeaderMap, b: &[u8]) -> WebResult<Response> {
    let (_, c) = form(s, h, b, "logout")?;
    let refresh = read_cookie(s, &c, "refresh")
        .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Silakan masuk kembali."))?;
    let policy = sql_auth::PreviewPolicy::verify_target(&s.auth)
        .await
        .map_err(auth_error)?;
    sql_auth::browser_logout(&s.auth, &policy, refresh)
        .await
        .map_err(auth_error)?;
    let mut r = redirect("/login");
    for kind in ["access", "refresh", "recovery", "pending", "csrf"] {
        set_cookie(&mut r, s.clear_cookie(kind));
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parsed_url_loopback_validation_accepts_ipv4_localhost_and_ipv6() {
        for origin in [
            "http://127.0.0.1:19011",
            "https://localhost",
            "http://[::1]:19011",
        ] {
            assert!(parse_preview_origin(origin).is_ok(), "rejected {origin}");
        }
        for origin in [
            "http://127.0.0.2:19011",
            "http://[::2]:19011",
            "http://localhost.example.test:19011",
            "http://user@localhost:19011",
            "http://localhost:19011/path",
        ] {
            assert!(parse_preview_origin(origin).is_err(), "accepted {origin}");
        }

        for redis_url in [
            "redis://127.0.0.1:6379",
            "redis://localhost:6379",
            "redis://[::1]:6379",
        ] {
            assert!(
                parse_preview_redis_url(redis_url).is_ok(),
                "rejected {redis_url}"
            );
        }
        for redis_url in [
            "redis://127.0.0.2:6379",
            "redis://[::2]:6379",
            "redis://localhost.example.test:6379",
            "rediss://localhost:6379",
        ] {
            assert!(
                parse_preview_redis_url(redis_url).is_err(),
                "accepted {redis_url}"
            );
        }
    }

    fn state() -> BrowserIdentity {
        let ring = crate::state::RotationKeyRing::parse(
            "test",
            &format!("test:{}", URL_SAFE_NO_PAD.encode([7; 32])),
        )
        .unwrap();
        BrowserIdentity {
            auth: Arc::new(AppState {
                pg_pool: sqlx::postgres::PgPoolOptions::new()
                    .acquire_timeout(std::time::Duration::from_millis(100))
                    .connect_lazy("postgres://test:test@127.0.0.1/webtopup_ci_identity_unit")
                    .unwrap(),
                proxy_secret: "p".repeat(32),
                jwt_secret: "j".repeat(32),
                session_token_hash_secret: "h".repeat(32),
                rotation_keys: ring.clone(),
                recovery_encryption_keys: ring,
                slider_mutation_readiness: Default::default(),
            }),
            redis_url: "redis://127.0.0.1:1".into(),
            namespace: "identity-preview:unit".into(),
            origin: "http://127.0.0.1:19011".into(),
            secure: false,
        }
    }
    #[tokio::test]
    async fn pending_challenge_clears_stale_auth_cookies_and_keeps_challenge_cookies() {
        let s = state();
        let handle = random();
        let csrf = csrf_cookie(&s, &HashMap::new());
        let response = pending_challenge_response(&s, "/auth/otp", &handle, &csrf);
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/auth/otp");
        let cookies = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .collect::<Vec<_>>();
        for kind in ["access", "refresh", "recovery"] {
            assert!(cookies.iter().any(|value| {
                cookie_pair(value, &s.cookie_name(kind)).as_deref() == Some("")
                    && value
                        .split(';')
                        .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
            }));
        }
        assert!(cookies.iter().any(|value| {
            cookie_pair(value, &s.cookie_name("pending")).as_deref() == Some(handle.as_str())
        }));
        assert!(cookies.iter().any(|value| {
            cookie_pair(value, &s.cookie_name("csrf")).as_deref() == Some(csrf.as_str())
        }));
    }
    #[test]
    fn dynamic_html_text_escapes_markup_and_preserves_unicode() {
        assert_eq!(
            escape("\"><script>alert(1)</script>&'"),
            "&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;&amp;&#39;"
        );
        assert_eq!(escape("Danayasa 日本語 ✅"), "Danayasa 日本語 ✅");
    }

    #[tokio::test]
    async fn auth_errors_preserve_status_without_exposing_internal_details() {
        for (status, expected_message) in [
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Layanan autentikasi sedang tidak tersedia.",
            ),
            (
                StatusCode::UNAUTHORIZED,
                "Verifikasi gagal atau sesi telah berakhir. Silakan ulangi.",
            ),
            (
                StatusCode::FORBIDDEN,
                "Verifikasi gagal atau sesi telah berakhir. Silakan ulangi.",
            ),
        ] {
            let response = auth_error(sql_auth::AuthError::new(
                status,
                "SECRET_INTERNAL_CODE",
                "postgres://private-host/password=secret",
            ));
            assert_eq!(response.status(), status);
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let body = String::from_utf8(body.to_vec()).unwrap();
            assert!(body.contains(expected_message));
            assert!(!body.contains("SECRET_INTERNAL_CODE"));
            assert!(!body.contains("private-host"));
            assert!(!body.contains("secret"));
        }
    }
    #[tokio::test]
    async fn logout_backend_failure_preserves_browser_session_cookies() {
        let s = state();
        let refresh = "synthetic-session.synthetic-refresh";
        let mut cookies = HashMap::new();
        let csrf = csrf_cookie(&s, &cookies);
        cookies.insert(s.cookie_name("csrf"), csrf.clone());
        cookies.insert(s.cookie_name("refresh"), refresh.into());
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19011"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:19011"),
        );
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:19011/account"),
        );
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!(
                "{}={csrf}; {}={refresh}",
                s.cookie_name("csrf"),
                s.cookie_name("refresh")
            ))
            .unwrap(),
        );
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("csrf", &proof(&s, &csrf, "logout", &context(&s, &cookies)))
            .finish();

        let response = logout_submit(&s, &headers, body.as_bytes())
            .await
            .unwrap_err();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let set_cookies = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .collect::<Vec<_>>();
        for kind in ["access", "refresh", "recovery"] {
            assert!(!set_cookies.iter().any(|cookie| {
                cookie.starts_with(&format!("dev_identity_{kind}=")) && cookie.contains("Max-Age=0")
            }));
        }
    }

    #[tokio::test]
    async fn successful_login_rotates_pre_authentication_csrf_cookie() {
        let s = state();
        let old_csrf = csrf_cookie(&s, &HashMap::new());
        let mut cookies = HashMap::new();
        cookies.insert(s.cookie_name("csrf"), old_csrf.clone());
        cookies.insert(s.cookie_name("pending"), random());
        let envelope = sql_auth::SessionEnvelope {
            access_token: "synthetic-access".into(),
            refresh_token: "synthetic-refresh".into(),
            recovery_token: "synthetic-recovery".into(),
            refresh_cookie_max_age_seconds: 3600,
            recovery_cookie_max_age_seconds: 3600,
            refresh_cookie_persistent: false,
            user: serde_json::json!({}),
            session: serde_json::json!({}),
        };

        let response = finish(
            &s,
            &cookies,
            sql_auth::LoginOutcome::Authenticated(envelope),
        )
        .await
        .unwrap();

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(response.headers()[header::LOCATION], "/account");
        let response_cookies = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .collect::<Vec<_>>();
        assert!(response_cookies.iter().any(|value| {
            cookie_pair(value, &s.cookie_name("pending")).as_deref() == Some("")
                && value
                    .split(';')
                    .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
        }));
        let new_csrf = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find_map(|value| cookie_pair(value, &s.cookie_name("csrf")))
            .expect("successful login emits a CSRF cookie");
        assert_ne!(new_csrf, old_csrf);
    }
    #[tokio::test]
    async fn cookie_parser_bounds_aggregate_cookie_header_bytes() {
        const MAX_HEADER_BYTES: usize = 8192;
        let s = state();

        let mut headers = HeaderMap::new();
        let exact_limit = format!("a={}", "x".repeat(MAX_HEADER_BYTES - 2));
        headers.insert(header::COOKIE, HeaderValue::from_str(&exact_limit).unwrap());
        assert!(cookies(&s, &headers).is_ok());

        let over_limit = format!("a={}", "x".repeat(MAX_HEADER_BYTES - 1));
        headers.insert(header::COOKIE, HeaderValue::from_str(&over_limit).unwrap());
        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );

        let mut headers = HeaderMap::new();
        for index in 0..32 {
            headers.append(
                header::COOKIE,
                HeaderValue::from_str(&format!("unrelated_{index}={}", "x".repeat(255))).unwrap(),
            );
        }
        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn cookie_parser_ignores_unknown_and_unrelated_cookies() {
        let s = state();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static(
                "dev_identity_access=synthetic; dev_identity_unrecognized=value; unrelated=value",
            ),
        );

        let parsed = cookies(&s, &headers).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(read_cookie(&s, &parsed, "access"), Some("synthetic"));
    }

    #[tokio::test]
    async fn cookie_parser_bounds_identity_cookie_values() {
        let s = state();
        let mut headers = HeaderMap::new();
        let maximum = 4096;
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("dev_identity_access={}", "a".repeat(maximum))).unwrap(),
        );
        assert_eq!(
            read_cookie(&s, &cookies(&s, &headers).unwrap(), "access")
                .unwrap()
                .len(),
            maximum
        );

        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("dev_identity_access={}", "a".repeat(maximum + 1)))
                .unwrap(),
        );
        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );
    }
    #[tokio::test]
    async fn cookie_parser_rejects_bare_auth_cookie_names() {
        let s = state();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_access; dev_identity_access=valid-looking"),
        );

        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn cookie_parser_rejects_whitespace_around_auth_cookie_separator() {
        let s = state();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_access =ambiguous"),
        );

        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn cookie_parser_rejects_invalid_auth_cookie_value_octets() {
        let s = state();
        let mut headers = HeaderMap::new();
        for value in [
            "token,shadow",
            "token with-space",
            "token\\\"quoted",
            "token\\\\slash",
        ] {
            headers.insert(
                header::COOKIE,
                HeaderValue::from_str(&format!("dev_identity_access={value}")).unwrap(),
            );
            assert_eq!(
                cookies(&s, &headers).unwrap_err().status(),
                StatusCode::BAD_REQUEST,
                "accepted invalid auth cookie value"
            );
        }

        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_access=eyJhbGciOiJIUzI1NiJ9.a-b_Cs.abc123"),
        );
        assert_eq!(
            read_cookie(&s, &cookies(&s, &headers).unwrap(), "access"),
            Some("eyJhbGciOiJIUzI1NiJ9.a-b_Cs.abc123")
        );
    }

    #[tokio::test]
    async fn cookie_parser_rejects_empty_auth_cookie_values() {
        let s = state();
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_refresh="),
        );

        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn cookie_parser_rejects_duplicate_identity_cookie_across_header_lines() {
        let s = state();
        let mut headers = HeaderMap::new();
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_access=first"),
        );
        headers.append(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_csrf=second"),
        );
        let parsed = cookies(&s, &headers).unwrap();
        assert_eq!(read_cookie(&s, &parsed, "access"), Some("first"));
        assert_eq!(read_cookie(&s, &parsed, "csrf"), Some("second"));

        headers.append(
            header::COOKIE,
            HeaderValue::from_static("dev_identity_access=third"),
        );
        assert_eq!(
            cookies(&s, &headers).unwrap_err().status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn secure_preview_cookies_use_host_prefix_and_keep_attributes_when_cleared() {
        let mut s = state();
        s.secure = true;

        let cookie = s.cookie("access", "synthetic-token");
        assert!(cookie.starts_with("__Host-identity_access=synthetic-token;"));
        assert!(cookie.split(';').any(|part| part.trim() == "Path=/"));
        assert!(cookie.split(';').any(|part| part.trim() == "HttpOnly"));
        assert!(cookie.split(';').any(|part| part.trim() == "SameSite=Lax"));
        assert!(cookie.split(';').any(|part| part.trim() == "Secure"));
        assert!(!cookie.to_ascii_lowercase().contains("domain="));

        let cleared = s.clear_cookie("access");
        assert!(cleared.starts_with("__Host-identity_access=;"));
        for attribute in ["Path=/", "HttpOnly", "SameSite=Lax", "Secure", "Max-Age=0"] {
            assert!(
                cleared.split(';').any(|part| part.trim() == attribute),
                "cleared host cookie must keep {attribute}"
            );
        }
        assert!(!cleared.to_ascii_lowercase().contains("domain="));

        let development_cookie = state().cookie("access", "synthetic-token");
        assert!(development_cookie.starts_with("dev_identity_access="));
        assert!(!development_cookie
            .split(';')
            .any(|part| part.trim() == "Secure"));
    }
    fn submission(s: &BrowserIdentity) -> (HeaderMap, String) {
        let cookie = csrf_cookie(s, &HashMap::new());
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19011"));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:19011"),
        );
        h.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:19011/login"),
        );
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
        h.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("{}={cookie}", s.cookie_name("csrf"))).unwrap(),
        );
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("csrf", &proof(s, &cookie, "login", "anonymous"))
            .append_pair("email", "member@example.test")
            .append_pair("password", "test-only")
            .finish();
        (h, body)
    }
    #[tokio::test]
    async fn state_changing_auth_routes_reject_safe_or_unrelated_methods() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, router(state())).await });

        let result = async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            for (method, path) in [
                (reqwest::Method::GET, "/logout"),
                (reqwest::Method::GET, "/auth/continue"),
                (reqwest::Method::POST, "/account"),
            ] {
                let response = client
                    .request(method, format!("http://{address}{path}"))
                    .send()
                    .await?;
                anyhow::ensure!(
                    response.status() == StatusCode::METHOD_NOT_ALLOWED,
                    "unexpected method accepted for {path}"
                );
                let headers = response.headers();
                anyhow::ensure!(headers[header::CACHE_CONTROL] == "no-store");
                anyhow::ensure!(headers[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
                anyhow::ensure!(headers[header::X_FRAME_OPTIONS] == "DENY");
                anyhow::ensure!(headers[header::CONTENT_SECURITY_POLICY]
                    .to_str()?
                    .contains("frame-ancestors 'none'"));
                let content_type = headers
                    .get(header::CONTENT_TYPE)
                    .map(|value| value.to_str().map(str::to_owned))
                    .transpose()?;
                let body = response.bytes().await?;
                if !body.is_empty() {
                    anyhow::ensure!(content_type
                        .as_deref()
                        .is_some_and(|value| value.starts_with("text/plain; charset=utf-8")));
                }
                anyhow::ensure!(!String::from_utf8_lossy(&body).contains("member@example.test"));
            }
            let not_found = client
                .get(format!("http://{address}/missing"))
                .send()
                .await?;
            anyhow::ensure!(not_found.status() == StatusCode::NOT_FOUND);
            anyhow::ensure!(not_found.headers()[header::CACHE_CONTROL] == "no-store");
            anyhow::ensure!(not_found.headers()[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
            anyhow::ensure!(not_found.headers()[header::X_FRAME_OPTIONS] == "DENY");
            anyhow::ensure!(not_found.headers()[header::CONTENT_SECURITY_POLICY]
                .to_str()?
                .contains("frame-ancestors 'none'"));
            let not_found_content_type = not_found
                .headers()
                .get(header::CONTENT_TYPE)
                .map(|value| value.to_str().map(str::to_owned))
                .transpose()?;
            let not_found_body = not_found.bytes().await?;
            if !not_found_body.is_empty() {
                anyhow::ensure!(not_found_content_type
                    .as_deref()
                    .is_some_and(|value| value.starts_with("text/plain; charset=utf-8")));
            }
            let root = client.get(format!("http://{address}/")).send().await?;
            anyhow::ensure!(root.status() == StatusCode::SEE_OTHER);
            anyhow::ensure!(root.headers()[header::LOCATION] == "/login");
            anyhow::ensure!(root.headers()[header::CACHE_CONTROL] == "no-store");
            anyhow::ensure!(root.headers()[header::CONTENT_SECURITY_POLICY]
                .to_str()?
                .contains("frame-ancestors 'none'"));
            anyhow::ensure!(root.headers()[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
            anyhow::ensure!(root.headers()[header::X_FRAME_OPTIONS] == "DENY");

            let favicon = client
                .get(format!("http://{address}/favicon.ico"))
                .send()
                .await?;
            anyhow::ensure!(favicon.status() == StatusCode::NO_CONTENT);
            anyhow::ensure!(favicon.headers()[header::CACHE_CONTROL] == "no-store");
            anyhow::ensure!(favicon.headers()[header::CONTENT_SECURITY_POLICY]
                .to_str()?
                .contains("frame-ancestors 'none'"));
            anyhow::ensure!(favicon.headers()[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
            anyhow::ensure!(favicon.headers()[header::X_FRAME_OPTIONS] == "DENY");
            anyhow::ensure!(favicon.bytes().await?.is_empty());
            Ok::<(), anyhow::Error>(())
        }
        .await;

        server.abort();
        let _ = server.await;
        result.unwrap();
    }
    #[tokio::test]
    async fn login_page_sets_no_store_and_restrictive_security_headers() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, router(state())).await });

        let result = async {
            let response = reqwest::Client::new()
                .get(format!("http://{address}/login"))
                .send()
                .await?;
            anyhow::ensure!(response.status() == StatusCode::OK);
            let headers = response.headers();
            anyhow::ensure!(headers[header::CACHE_CONTROL] == "no-store");
            anyhow::ensure!(headers[header::CONTENT_SECURITY_POLICY]
                .to_str()?
                .contains("form-action 'self'"));
            anyhow::ensure!(headers[header::CONTENT_SECURITY_POLICY]
                .to_str()?
                .contains("frame-ancestors 'none'"));
            anyhow::ensure!(headers[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
            anyhow::ensure!(headers[header::X_FRAME_OPTIONS] == "DENY");
            anyhow::ensure!(headers[header::REFERRER_POLICY] == "same-origin");
            anyhow::ensure!(headers[header::CONTENT_TYPE]
                .to_str()?
                .starts_with("text/html; charset=utf-8"));
            Ok::<(), anyhow::Error>(())
        }
        .await;

        server.abort();
        let _ = server.await;
        result.unwrap();
    }

    #[tokio::test]
    async fn account_route_rejects_duplicate_identity_cookies_without_database_access() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state()).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });

        let result = async {
            let response = reqwest::Client::new()
                .get(format!("http://{address}/account"))
                .header(
                    header::COOKIE,
                    "dev_identity_access=first; dev_identity_access=second",
                )
                .send()
                .await?;
            let status = response.status();
            let body = response.text().await?;
            anyhow::ensure!(status == StatusCode::BAD_REQUEST);
            anyhow::ensure!(body.contains("Cookie ganda ditolak."));
            anyhow::ensure!(!body.contains("member@example.test"));
            Ok::<(), anyhow::Error>(())
        }
        .await;

        server.abort();
        let _ = server.await;
        result.unwrap();
    }
    #[tokio::test]
    async fn login_route_rejects_mismatched_host_before_database_access() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state()).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });

        let result = async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            let page = client.get(format!("http://{address}/login")).send().await?;
            anyhow::ensure!(page.status() == StatusCode::OK);
            let csrf_cookie = page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF cookie"))?;
            let html = page.text().await?;
            let proof = html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF proof"))?;
            let body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("csrf", &proof)
                .append_pair("email", "synthetic-member@example.test")
                .append_pair("password", "synthetic-password")
                .finish();
            let response = client
                .post(format!("http://{address}/login"))
                .header(header::HOST, "attacker.example")
                .header(header::ORIGIN, "http://127.0.0.1:19011")
                .header(header::REFERER, "http://127.0.0.1:19011/login")
                .header(header::COOKIE, format!("dev_identity_csrf={csrf_cookie}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(body)
                .send()
                .await?;
            anyhow::ensure!(response.status() == StatusCode::FORBIDDEN);
            anyhow::ensure!(response.headers()[header::CONTENT_TYPE]
                .to_str()?
                .starts_with("text/html; charset=utf-8"));
            let error_body = response.text().await?;
            anyhow::ensure!(error_body.contains("Asal permintaan ditolak."));
            anyhow::ensure!(!error_body.contains("synthetic-member@example.test"));
            Ok::<(), anyhow::Error>(())
        }
        .await;

        server.abort();
        let _ = server.await;
        result.unwrap();
    }

    #[tokio::test]
    async fn login_route_rejects_oversized_form_before_database_access() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state()).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });

        let result = async {
            let response = reqwest::Client::new()
                .post(format!("http://{address}/login"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body("x".repeat(4097))
                .send()
                .await?;
            anyhow::ensure!(response.status() == StatusCode::PAYLOAD_TOO_LARGE);
            anyhow::ensure!(response.headers()[header::CACHE_CONTROL] == "no-store");
            anyhow::ensure!(response.headers()[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
            anyhow::ensure!(response.headers()[header::X_FRAME_OPTIONS] == "DENY");
            anyhow::ensure!(response.headers()[header::CONTENT_SECURITY_POLICY]
                .to_str()?
                .contains("frame-ancestors 'none'"));
            let content_type = response
                .headers()
                .get(header::CONTENT_TYPE)
                .map(|value| value.to_str().map(str::to_owned))
                .transpose()?;
            let body = response.text().await?;
            if !body.is_empty() {
                anyhow::ensure!(content_type
                    .as_deref()
                    .is_some_and(|value| value.starts_with("text/plain; charset=utf-8")));
            }
            anyhow::ensure!(!body.contains("member@example.test"));
            Ok::<(), anyhow::Error>(())
        }
        .await;

        server.abort();
        let _ = server.await;
        result.unwrap();
    }
    #[tokio::test]
    async fn login_route_accepts_body_at_exact_limit_before_auth_processing() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let state = state();
        let router_state = state.clone();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router(router_state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });

        let result = async {
            let (headers, body) = submission(&state);
            let fixed_body = format!("{body}&note={}", "x".repeat(2048));
            let padding_length = 4096 - fixed_body.len() - "&tail=".len();
            anyhow::ensure!(padding_length <= 2048);
            let body = format!("{fixed_body}&tail={}", "y".repeat(padding_length));
            anyhow::ensure!(body.len() == 4096);
            let response = reqwest::Client::new()
                .post(format!("http://{address}/login"))
                .headers(headers)
                .body(body)
                .send()
                .await?;
            anyhow::ensure!(
                response.status() == StatusCode::SERVICE_UNAVAILABLE,
                "exact-limit body should reach auth processing; got {}",
                response.status()
            );
            anyhow::ensure!(response.headers()[header::CACHE_CONTROL] == "no-store");
            anyhow::ensure!(response.headers()[header::X_CONTENT_TYPE_OPTIONS] == "nosniff");
            anyhow::ensure!(response.headers()[header::X_FRAME_OPTIONS] == "DENY");
            Ok::<(), anyhow::Error>(())
        }
        .await;

        server.abort();
        let _ = server.await;
        result.unwrap();
    }

    #[tokio::test]
    async fn login_route_rejects_chunked_oversized_form_before_database_access() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state()).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });

        let body = "x".repeat(4097);
        let request = format!(
            "POST /login HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/x-www-form-urlencoded\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:X}\r\n{body}\r\n0\r\n\r\n",
            body.len()
        );
        let response = tokio::task::spawn_blocking(move || {
            use std::io::{Read, Write};

            let mut stream = std::net::TcpStream::connect(address)?;
            stream.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
            stream.write_all(request.as_bytes())?;
            let mut response = Vec::new();
            stream.read_to_end(&mut response)?;
            Ok::<_, std::io::Error>(response)
        })
        .await
        .unwrap()
        .unwrap();
        let response = String::from_utf8_lossy(&response).to_ascii_lowercase();
        assert!(response.starts_with("http/1.1 413"), "{response}");
        assert!(response.contains("cache-control: no-store"), "{response}");
        assert!(
            response.contains("x-content-type-options: nosniff"),
            "{response}"
        );
        assert!(response.contains("x-frame-options: deny"), "{response}");

        server.abort();
        let _ = server.await;
    }

    #[tokio::test]
    async fn form_rejects_malformed_url_encoded_bytes() {
        let s = state();
        let (headers, body) = submission(&s);
        let malformed_percent = format!("{body}&note=%ZZ");
        let invalid_utf8 = format!("{body}&note=%FF");
        let valid_unicode = format!("{body}&note=%E2%9C%85");

        for malformed in [malformed_percent.as_bytes(), invalid_utf8.as_bytes()] {
            assert_eq!(
                form(&s, &headers, malformed, "login").unwrap_err().status(),
                StatusCode::BAD_REQUEST
            );
        }
        assert!(form(&s, &headers, valid_unicode.as_bytes(), "login").is_ok());
    }
    #[tokio::test]
    async fn form_enforces_decoded_key_and_value_byte_limits() {
        let s = state();
        let (headers, body) = submission(&s);

        let value_at_limit = format!("{body}&note={}", "x".repeat(2048));
        assert!(form(&s, &headers, value_at_limit.as_bytes(), "login").is_ok());
        let value_over_limit = format!("{body}&note={}", "x".repeat(2049));
        assert_eq!(
            form(&s, &headers, value_over_limit.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::BAD_REQUEST
        );

        let multibyte_value_at_limit = format!("{body}&note={}", "✅".repeat(682));
        assert!(form(&s, &headers, multibyte_value_at_limit.as_bytes(), "login").is_ok());
        let multibyte_value_over_limit = format!("{body}&note={}", "✅".repeat(683));
        assert_eq!(
            form(&s, &headers, multibyte_value_over_limit.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::BAD_REQUEST
        );

        let key_at_limit = format!("{body}&{}=x", "k".repeat(64));
        assert!(form(&s, &headers, key_at_limit.as_bytes(), "login").is_ok());
        let key_over_limit = format!("{body}&{}=x", "k".repeat(65));
        assert_eq!(
            form(&s, &headers, key_over_limit.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::BAD_REQUEST
        );
    }
    #[tokio::test]
    async fn form_limits_field_pair_count_before_decoding() {
        let s = state();
        let (headers, body) = submission(&s);
        let at_limit = (0..13).fold(body.clone(), |body, index| format!("{body}&extra{index}=1"));
        let over_limit = (0..14).fold(body, |body, index| format!("{body}&extra{index}=1"));

        assert!(form(&s, &headers, at_limit.as_bytes(), "login").is_ok());
        assert_eq!(
            form(&s, &headers, over_limit.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::BAD_REQUEST
        );
    }
    #[tokio::test]
    async fn form_rejects_duplicate_keys_after_url_decoding() {
        let s = state();
        let (headers, body) = submission(&s);
        let duplicate_csrf = format!("{body}&%63srf=attacker-value");

        assert_eq!(
            form(&s, &headers, duplicate_csrf.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn form_rejects_ambiguous_content_type_headers() {
        let s = state();
        let (mut headers, body) = submission(&s);
        headers.append(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));

        assert_eq!(
            form(&s, &headers, body.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE
        );
    }
    #[tokio::test]
    async fn form_rejects_unsupported_or_duplicate_charset_parameters() {
        let s = state();
        let (mut headers, body) = submission(&s);

        for content_type in [
            "application/x-www-form-urlencoded; charset=iso-8859-1",
            "application/x-www-form-urlencoded; charset=utf-8; charset=utf-8",
            "application/x-www-form-urlencoded; boundary=ambiguous",
        ] {
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            assert_eq!(
                form(&s, &headers, body.as_bytes(), "login")
                    .unwrap_err()
                    .status(),
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "accepted {content_type}"
            );
        }

        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded; charset=UTF-8"),
        );
        assert!(form(&s, &headers, body.as_bytes(), "login").is_ok());
    }
    #[tokio::test]
    async fn form_accepts_canonical_bracketed_ipv6_host_only() {
        let mut s = state();
        s.origin = "http://[::1]:19011".into();
        let (mut headers, body) = submission(&s);
        headers.insert(header::HOST, HeaderValue::from_static("[::1]:19011"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://[::1]:19011"),
        );
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("http://[::1]:19011/login"),
        );
        assert!(form(&s, &headers, body.as_bytes(), "login").is_ok());

        for host in ["::1:19011", "[::1]", "[::1]:19012"] {
            headers.insert(header::HOST, HeaderValue::from_static(host));
            assert_eq!(
                form(&s, &headers, body.as_bytes(), "login")
                    .unwrap_err()
                    .status(),
                StatusCode::FORBIDDEN,
                "accepted non-canonical IPv6 Host {host}"
            );
        }
    }

    #[tokio::test]
    async fn form_accepts_default_http_port_when_authority_matches_origin() {
        let mut s = state();
        s.origin = "http://127.0.0.1:80".into();
        let (mut headers, body) = submission(&s);
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:80"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:80"),
        );
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:80/login"),
        );

        assert!(form(&s, &headers, body.as_bytes(), "login").is_ok());
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:81"));
        assert_eq!(
            form(&s, &headers, body.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn csrf_rejects_cross_origin_purpose_replay_and_duplicate_fields() {
        let s = state();
        let (mut h, body) = submission(&s);
        assert!(form(&s, &h, body.as_bytes(), "login").is_ok());
        h.insert(header::HOST, HeaderValue::from_static("attacker.example"));
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        h.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19011"));
        assert!(form(&s, &h, body.as_bytes(), "login").is_ok());
        h.remove(header::HOST);
        h.append(header::HOST, HeaderValue::from_static("attacker.example"));
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        h.remove(header::HOST);
        h.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19011"));
        assert!(form(&s, &h, body.as_bytes(), "login").is_ok());
        h.append(
            header::ORIGIN,
            HeaderValue::from_static("https://foreign.example"),
        );
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        h.remove(header::ORIGIN);
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:19011"),
        );
        h.append(
            header::REFERER,
            HeaderValue::from_static("https://foreign.example/login"),
        );
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        h.remove(header::REFERER);
        h.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:19011/login"),
        );
        h.remove(header::HOST);
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        h.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19011"));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://foreign.example"),
        );
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        h.insert(header::ORIGIN, HeaderValue::from_static("null"));
        assert!(form(&s, &h, body.as_bytes(), "login").is_ok());
        h.remove(header::REFERER);
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
        let (h, body) = submission(&s);
        assert_eq!(
            form(&s, &h, body.as_bytes(), "logout")
                .unwrap_err()
                .status(),
            403
        );
        assert_eq!(
            form(&s, &h, format!("{body}&password=other").as_bytes(), "login")
                .unwrap_err()
                .status(),
            400
        );
        assert_eq!(
            form(&s, &h, b"email=member%40example.test", "login")
                .unwrap_err()
                .status(),
            403
        );
    }
    #[test]
    fn challenge_handle_matches_generated_base64url_format() {
        let generated = random();
        assert!(valid_32_byte_base64url(&generated));
        for handle in [
            "a".repeat(42),
            "a".repeat(43) + "=",
            "a".repeat(42) + "!",
            "a".repeat(42) + "b",
        ] {
            assert!(!valid_32_byte_base64url(&handle), "accepted {handle}");
        }

        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut noncanonical = generated.into_bytes();
        let last = noncanonical.last_mut().unwrap();
        let alphabet_index = alphabet
            .iter()
            .position(|candidate| candidate == last)
            .unwrap();
        assert_eq!(
            alphabet_index % 4,
            0,
            "32-byte base64url has two unused trailing bits"
        );
        *last = alphabet[alphabet_index + 1];
        let noncanonical = String::from_utf8(noncanonical).unwrap();
        assert!(!valid_32_byte_base64url(&noncanonical));
    }

    #[tokio::test]
    async fn malformed_challenge_handle_is_rejected_before_redis_lookup() {
        let s = state();
        let mut cookies = HashMap::new();
        cookies.insert(s.cookie_name("pending"), format!("{}!", "a".repeat(42)));
        match pending(&s, &cookies, "otp").await {
            Err(response) => assert_eq!(response.status(), StatusCode::UNAUTHORIZED),
            Ok(_) => panic!("malformed challenge handle was accepted"),
        }
    }

    #[tokio::test]
    async fn challenge_ciphertext_cannot_transfer_to_another_browser_handle() {
        let s = state();
        let p = Pending {
            kind: "otp".into(),
            token: "synthetic-secret".into(),
            devices: serde_json::Value::Null,
            browser_binding: "synthetic-binding".into(),
        };
        let data = pending_seal(&s, "browser-a", &p).unwrap();
        assert_eq!(pending_open(&s, "browser-a", &data).unwrap().kind, "otp");
        assert!(pending_open(&s, "browser-b", &data).is_err());
        let mut tampered = data;
        tampered[30] ^= 1;
        assert!(pending_open(&s, "browser-a", &tampered).is_err());
    }
    #[tokio::test]
    async fn csrf_cookie_rejects_signed_nonce_outside_generated_base64url_format() {
        let s = state();
        let current = 1_700_000_000;
        let malformed_nonce = format!("{}!", "n".repeat(42));
        let data = format!("{malformed_nonce}.{current}");
        let token = format!("{}.{}", data, s.mac("csrf-cookie", &data));
        assert!(!valid_csrf_cookie_at(&s, &token, current));

        let valid_data = format!("{}.{}", random(), current);
        let valid_token = format!("{}.{}", valid_data, s.mac("csrf-cookie", &valid_data));
        assert!(valid_csrf_cookie_at(&s, &valid_token, current));
    }

    #[tokio::test]
    async fn csrf_cookie_timestamp_boundaries_are_deterministic() {
        let s = state();
        let current = 1_700_000_000;
        let nonce = random();
        for timestamp in [i64::MIN, i64::MAX, current + 1, current - 1800] {
            let data = format!("{nonce}.{timestamp}");
            let token = format!("{}.{}", data, s.mac("csrf-cookie", &data));
            assert!(
                !valid_csrf_cookie_at(&s, &token, current),
                "accepted timestamp {timestamp}"
            );
        }

        for timestamp in [current, current - 1799] {
            let data = format!("{nonce}.{timestamp}");
            let token = format!("{}.{}", data, s.mac("csrf-cookie", &data));
            assert!(valid_csrf_cookie_at(&s, &token, current));
        }
    }

    #[tokio::test]
    async fn expired_and_wrong_context_form_proofs_are_denied() {
        let s = state();
        let data = format!("{}.{}", random(), now() - 1801);
        let expired = format!("{}.{}", data, s.mac("csrf-cookie", &data));
        assert!(!valid_csrf_cookie(&s, &expired));
        let (mut h, body) = submission(&s);
        let cookie = h.get(header::COOKIE).unwrap().to_str().unwrap().to_owned();
        h.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!(
                "{cookie}; {}={}",
                s.cookie_name("pending"),
                random()
            ))
            .unwrap(),
        );
        assert_eq!(
            form(&s, &h, body.as_bytes(), "login").unwrap_err().status(),
            403
        );
    }
    #[tokio::test]
    async fn csrf_form_proof_is_bound_to_refresh_session_context() {
        let s = state();
        let csrf = csrf_cookie(&s, &HashMap::new());
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, HeaderValue::from_static("127.0.0.1:19011"));
        headers.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:19011"),
        );
        headers.insert(
            header::REFERER,
            HeaderValue::from_static("http://127.0.0.1:19011/login"),
        );
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-www-form-urlencoded"),
        );
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!(
                "{}={csrf}; {}=session-a.token",
                s.cookie_name("csrf"),
                s.cookie_name("refresh")
            ))
            .unwrap(),
        );
        let body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("csrf", &proof(&s, &csrf, "login", "session-a"))
            .append_pair("email", "member@example.test")
            .append_pair("password", "test-only")
            .finish();

        assert!(form(&s, &headers, body.as_bytes(), "login").is_ok());

        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!(
                "{}={csrf}; {}=session-b.token",
                s.cookie_name("csrf"),
                s.cookie_name("refresh")
            ))
            .unwrap(),
        );
        assert_eq!(
            form(&s, &headers, body.as_bytes(), "login")
                .unwrap_err()
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    #[tokio::test]
    #[ignore = "requires explicitly configured disposable fixture admin and Redis"]
    async fn isolated_member_lifecycle_and_security_matrix() {
        let admin =
            std::env::var("IDENTITY_FIXTURE_ADMIN_URL").expect("explicit fixture admin URL");
        let redis = std::env::var("IDENTITY_FIXTURE_REDIS_URL").expect("explicit fixture Redis");
        let fixture = crate::identity_fixture::Fixture::create(&admin, &redis)
            .await
            .unwrap();
        let result = integration(&fixture).await;
        fixture.cleanup().await.unwrap();
        result.unwrap();
    }
    async fn integration(f: &crate::identity_fixture::Fixture) -> anyhow::Result<()> {
        let s = BrowserIdentity::new(
            f.app_state(),
            f.redis_url.clone(),
            f.redis_namespace.clone(),
            "http://127.0.0.1:19011".into(),
        )
        .await?;
        let policy = sql_auth::PreviewPolicy::verify(&s.auth)
            .await
            .map_err(|e| anyhow::anyhow!(e.code))?;
        let first = sql_auth::browser_login(
            &s.auth,
            &policy,
            f.normal.email.clone(),
            f.normal.password.clone(),
            "integration".into(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::Authenticated(session) = first else {
            anyhow::bail!("normal login did not issue session")
        };
        let canonical = BrowserIdentity::new(
            f.app_state(),
            f.redis_url.clone(),
            f.redis_namespace.clone(),
            "http://LOCALHOST:80".into(),
        )
        .await?;
        assert_eq!(canonical.origin, "http://localhost");
        let mut failed_cleanup = s.clone();
        failed_cleanup.redis_url = "redis://127.0.0.1:1".into();
        let mut old = HashMap::new();
        old.insert(s.cookie_name("pending"), random());
        let delivered = finish(
            &failed_cleanup,
            &old,
            sql_auth::LoginOutcome::Authenticated(session.clone()),
        )
        .await
        .map_err(|_| anyhow::anyhow!("cleanup lost session"))?;
        assert_eq!(delivered.status(), 303);
        assert!(delivered
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .any(|v| v.to_str().unwrap().starts_with("dev_identity_refresh=")));
        let admitted = sql_auth::admit_access(
            &s.auth.pg_pool,
            &session.access_token,
            &s.auth.jwt_secret,
            chrono::Utc::now(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        assert_eq!(admitted.id, f.normal.id);
        for (email, password) in [
            (f.disabled.email.clone(), f.disabled.password.clone()),
            (f.staff.email.clone(), f.staff.password.clone()),
            ("unknown@example.test".into(), "wrong".into()),
            (f.normal.email.clone(), "wrong".into()),
        ] {
            let e =
                sql_auth::browser_login(&s.auth, &policy, email, password, "integration".into())
                    .await
                    .err()
                    .expect("invalid login denied");
            assert_eq!(e.code, "AUTH_INVALID_CREDENTIALS");
        }
        let rotated = sql_auth::browser_refresh(
            &s.auth,
            &policy,
            &session.refresh_token,
            &session.recovery_token,
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        assert_ne!(rotated.refresh_token, session.refresh_token);
        assert_eq!(
            sql_auth::browser_refresh(
                &s.auth,
                &policy,
                &session.refresh_token,
                &session.recovery_token
            )
            .await
            .err()
            .unwrap()
            .code,
            "AUTH_REFRESH_RACE"
        );
        sql_auth::browser_logout(&s.auth, &policy, &rotated.refresh_token)
            .await
            .map_err(|e| anyhow::anyhow!(e.code))?;
        assert!(sql_auth::admit_access(
            &s.auth.pg_pool,
            &rotated.access_token,
            &s.auth.jwt_secret,
            chrono::Utc::now()
        )
        .await
        .is_err());
        assert!(sql_auth::browser_refresh(
            &s.auth,
            &policy,
            &rotated.refresh_token,
            &rotated.recovery_token
        )
        .await
        .is_err());
        let otp = sql_auth::browser_login(
            &s.auth,
            &policy,
            f.otp.email.clone(),
            f.otp.password.clone(),
            "integration".into(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::TwoFactorRequired { challenge_token } = otp else {
            anyhow::bail!("OTP not required")
        };
        let code = test_otp(&f.otp_seed);
        let verified = sql_auth::browser_verify_otp(&s.auth, &policy, &challenge_token, &code)
            .await
            .map_err(|e| anyhow::anyhow!(e.code))?;
        assert!(matches!(verified, sql_auth::LoginOutcome::Authenticated(_)));
        assert!(
            sql_auth::browser_verify_otp(&s.auth, &policy, &challenge_token, &code)
                .await
                .is_err()
        );
        let devices = sql_auth::browser_login(
            &s.auth,
            &policy,
            f.full_slots.email.clone(),
            f.full_slots.password.clone(),
            "replacement".into(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::DeviceSelectionRequired {
            challenge_token,
            sessions,
        } = devices
        else {
            anyhow::bail!("device limit not enforced")
        };
        assert!(sql_auth::browser_select_device(
            &s.auth,
            &policy,
            &challenge_token,
            &uuid::Uuid::new_v4().to_string()
        )
        .await
        .is_err());
        let selected_target = sessions[0].session_id;
        let conflicting_target = sessions[1].session_id;
        let selected = sql_auth::browser_select_device(
            &s.auth,
            &policy,
            &challenge_token,
            &selected_target.to_string(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::Authenticated(selected) = selected else {
            anyhow::bail!("device replacement did not issue a session")
        };
        let replay = sql_auth::browser_select_device(
            &s.auth,
            &policy,
            &challenge_token,
            &selected_target.to_string(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::Authenticated(replayed) = replay else {
            anyhow::bail!("same-target replay did not return the original session")
        };
        assert_eq!(replayed.access_token, selected.access_token);
        assert_eq!(replayed.refresh_token, selected.refresh_token);
        assert_eq!(replayed.recovery_token, selected.recovery_token);
        assert_eq!(replayed.session["sessionId"], selected.session["sessionId"]);

        let conflicting_replay = sql_auth::browser_select_device(
            &s.auth,
            &policy,
            &challenge_token,
            &conflicting_target.to_string(),
        )
        .await
        .expect_err("a completed challenge cannot be rebound to another device");
        assert_eq!(conflicting_replay.code, "AUTH_CHALLENGE_CONFLICT");
        let (stored_target, has_result): (Option<uuid::Uuid>, bool) = sqlx::query_as(
            "SELECT target_session_id,(result_ciphertext IS NOT NULL) FROM auth_device_challenges WHERE user_id=$1 ORDER BY expires_at DESC LIMIT 1",
        )
        .bind(f.full_slots.id)
        .fetch_one(&s.auth.pg_pool)
        .await?;
        assert_eq!(stored_target, Some(selected_target));
        assert!(has_result);
        let selected_state: (String, bool) =
            sqlx::query_as("SELECT state,owns_slot FROM auth_sessions WHERE id=$1")
                .bind(selected_target)
                .fetch_one(&s.auth.pg_pool)
                .await?;
        assert_eq!(selected_state, ("revoked".into(), false));
        let other_device_active: bool = sqlx::query_scalar(
            "SELECT state='active' AND owns_slot FROM auth_sessions WHERE id=$1",
        )
        .bind(conflicting_target)
        .fetch_one(&s.auth.pg_pool)
        .await?;
        assert!(other_device_active);
        let active_slots: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM auth_sessions WHERE user_id=$1 AND state='active' AND owns_slot",
        )
        .bind(f.full_slots.id)
        .fetch_one(&s.auth.pg_pool)
        .await?;
        assert_eq!(active_slots, 5);

        let invalidated = sql_auth::browser_login(
            &s.auth,
            &policy,
            f.full_slots.email.clone(),
            f.full_slots.password.clone(),
            "stale security challenge".into(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::DeviceSelectionRequired {
            challenge_token: stale_challenge,
            sessions: stale_sessions,
        } = invalidated
        else {
            anyhow::bail!("full-slot member did not receive another device challenge")
        };
        let stale_target = stale_sessions[0].session_id;
        let stale_challenge_id: uuid::Uuid = sqlx::query_scalar(
            "SELECT id FROM auth_device_challenges WHERE user_id=$1 ORDER BY expires_at DESC LIMIT 1",
        )
        .bind(f.full_slots.id)
        .fetch_one(&s.auth.pg_pool)
        .await?;
        let version_bump = sqlx::query(
            "UPDATE users SET session_version=session_version+1,security_generation=security_generation+1 WHERE id=$1",
        )
        .bind(f.full_slots.id)
        .execute(&s.auth.pg_pool)
        .await?;
        assert_eq!(version_bump.rows_affected(), 1);
        let stale_selection = sql_auth::browser_select_device(
            &s.auth,
            &policy,
            &stale_challenge,
            &stale_target.to_string(),
        )
        .await
        .expect_err("security version change must invalidate an outstanding device challenge");
        assert_eq!(stale_selection.code, "AUTH_TOKEN_INVALID");
        let (stale_target_record, stale_result): (Option<uuid::Uuid>, Option<Vec<u8>>) =
            sqlx::query_as(
                "SELECT target_session_id,result_ciphertext FROM auth_device_challenges WHERE id=$1",
            )
            .bind(stale_challenge_id)
            .fetch_one(&s.auth.pg_pool)
            .await?;
        assert!(stale_target_record.is_none() && stale_result.is_none());
        let stale_device_unchanged: bool = sqlx::query_scalar(
            "SELECT state='active' AND owns_slot FROM auth_sessions WHERE id=$1 AND user_id=$2",
        )
        .bind(stale_target)
        .bind(f.full_slots.id)
        .fetch_one(&s.auth.pg_pool)
        .await?;
        assert!(stale_device_unchanged);
        let slots_after_stale_attempt: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM auth_sessions WHERE user_id=$1 AND state='active' AND owns_slot",
        )
        .bind(f.full_slots.id)
        .fetch_one(&s.auth.pg_pool)
        .await?;
        assert_eq!(slots_after_stale_attempt, 5);

        for _ in 0..10 {
            rate(&s, "127.0.0.1", "test", "a@example.test")
                .await
                .map_err(|_| anyhow::anyhow!("early throttle"))?;
        }
        assert_eq!(
            rate(&s, "127.0.0.1", "test", "a@example.test")
                .await
                .unwrap_err()
                .status(),
            429
        );
        for i in 0..11 {
            let _ = rate(&s, &format!("192.0.2.{}", i + 1), "test", "b@example.test").await;
        }
        assert_eq!(
            rate(&s, "192.0.2.99", "test", "b@example.test")
                .await
                .unwrap_err()
                .status(),
            429
        );
        let mut unavailable_state = s.clone();
        unavailable_state.redis_url = "redis://127.0.0.1:1".into();
        assert_eq!(
            rate(&unavailable_state, "127.0.0.1", "test", "unknown")
                .await
                .unwrap_err()
                .status(),
            503
        );
        let logout_session = sql_auth::browser_login(
            &s.auth,
            &policy,
            f.normal.email.clone(),
            f.normal.password.clone(),
            "logout-policy-change".into(),
        )
        .await
        .map_err(|e| anyhow::anyhow!(e.code))?;
        let sql_auth::LoginOutcome::Authenticated(logout_session) = logout_session else {
            anyhow::bail!("missing logout session")
        };
        let updated = sqlx::query(
            "UPDATE site_settings SET value='true'::jsonb WHERE key='botProtectionEnabled'",
        )
        .execute(&s.auth.pg_pool)
        .await?;
        anyhow::ensure!(
            updated.rows_affected() == 1,
            "fixture bot policy setting is missing"
        );
        assert!(sql_auth::PreviewPolicy::verify(&s.auth).await.is_err());
        let target = sql_auth::PreviewPolicy::verify_target(&s.auth)
            .await
            .map_err(|e| anyhow::anyhow!(e.code))?;
        sql_auth::browser_logout(&s.auth, &target, &logout_session.refresh_token)
            .await
            .map_err(|e| anyhow::anyhow!(e.code))?;
        assert!(sql_auth::admit_access(
            &s.auth.pg_pool,
            &logout_session.access_token,
            &s.auth.jwt_secret,
            chrono::Utc::now()
        )
        .await
        .is_err());
        Ok(())
    }
    #[tokio::test]
    #[ignore = "requires explicitly configured disposable fixture admin and Redis"]
    async fn isolated_router_login_rejects_bad_csrf_and_issues_member_session() {
        let admin = std::env::var("IDENTITY_FIXTURE_ADMIN_URL").expect("fixture admin URL");
        let redis_url = std::env::var("IDENTITY_FIXTURE_REDIS_URL").expect("fixture Redis URL");
        let fixture = crate::identity_fixture::Fixture::create(&admin, &redis_url)
            .await
            .unwrap();
        let result = router_login_http_flow(&fixture).await;
        fixture.cleanup().await.unwrap();
        result.unwrap();
    }

    #[tokio::test]
    #[ignore = "requires explicitly configured disposable fixture admin and Redis"]
    async fn isolated_router_login_rate_limit_returns_retry_after() {
        let admin = std::env::var("IDENTITY_FIXTURE_ADMIN_URL").expect("fixture admin URL");
        let redis_url = std::env::var("IDENTITY_FIXTURE_REDIS_URL").expect("fixture Redis URL");
        let fixture = crate::identity_fixture::Fixture::create(&admin, &redis_url)
            .await
            .unwrap();
        let result = router_login_rate_limit_http_flow(&fixture).await;
        fixture.cleanup().await.unwrap();
        result.unwrap();
    }

    async fn router_login_rate_limit_http_flow(
        fixture: &crate::identity_fixture::Fixture,
    ) -> anyhow::Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let origin = format!("http://{address}");
        let state = BrowserIdentity::new(
            fixture.app_state(),
            fixture.redis_url.clone(),
            fixture.redis_namespace.clone(),
            origin.clone(),
        )
        .await?;
        let identifier = fixture.normal.email.trim().to_lowercase();
        let subject_key = state.key(&format!(
            "rate:login:subject:{}",
            state.mac("rate-subject", &identifier)
        ));
        let mut redis = state
            .redis()
            .await
            .map_err(|_| anyhow::anyhow!("fixture Redis unavailable"))?;
        let _: String = redis::cmd("SET")
            .arg(&subject_key)
            .arg(10)
            .arg("EX")
            .arg(900)
            .query_async(&mut redis)
            .await?;
        let server_task = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });
        let result = async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            let page = client.get(format!("{origin}/login")).send().await?;
            anyhow::ensure!(page.status() == StatusCode::OK);
            let csrf_cookie = page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF cookie"))?;
            let html = page.text().await?;
            let proof = html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('\"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF proof"))?;
            let body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("csrf", &proof)
                .append_pair("email", &fixture.normal.email)
                .append_pair("password", &fixture.normal.password)
                .finish();
            let response = client
                .post(format!("{origin}/login"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/login"))
                .header(header::COOKIE, format!("dev_identity_csrf={csrf_cookie}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(body)
                .send()
                .await?;
            anyhow::ensure!(
                response.status() == StatusCode::TOO_MANY_REQUESTS,
                "login at the configured subject limit must return 429"
            );
            let retry_after = response
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<u64>().ok())
                .ok_or_else(|| anyhow::anyhow!("throttled login omitted Retry-After"))?;
            anyhow::ensure!(
                (1..=900).contains(&retry_after),
                "Retry-After must match the bounded 15-minute rate window"
            );
            let body = response.text().await?;
            anyhow::ensure!(
                body.contains("Terlalu banyak percobaan") && !body.contains(&fixture.normal.email),
                "rate-limit response must be generic and must not disclose the submitted member"
            );
            let sessions: i64 =
                sqlx::query_scalar("SELECT count(*) FROM auth_sessions WHERE user_id=$1")
                    .bind(fixture.normal.id)
                    .fetch_one(&fixture.pool)
                    .await?;
            anyhow::ensure!(sessions == 0, "throttled login must not create a session");
            Ok::<(), anyhow::Error>(())
        }
        .await;
        server_task.abort();
        let _ = server_task.await;
        result
    }

    #[tokio::test]
    #[ignore = "requires explicitly configured disposable fixture admin and Redis"]
    async fn isolated_router_device_selection_replaces_only_selected_session() {
        let admin = std::env::var("IDENTITY_FIXTURE_ADMIN_URL").expect("fixture admin URL");
        let redis_url = std::env::var("IDENTITY_FIXTURE_REDIS_URL").expect("fixture Redis URL");
        let fixture = crate::identity_fixture::Fixture::create(&admin, &redis_url)
            .await
            .unwrap();
        let result = router_device_selection_flow(&fixture).await;
        fixture.cleanup().await.unwrap();
        result.unwrap();
    }

    async fn router_device_selection_flow(
        fixture: &crate::identity_fixture::Fixture,
    ) -> anyhow::Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let origin = format!("http://{address}");
        let state = BrowserIdentity::new(
            fixture.app_state(),
            fixture.redis_url.clone(),
            fixture.redis_namespace.clone(),
            origin.clone(),
        )
        .await?;
        let policy = sql_auth::PreviewPolicy::verify(&state.auth)
            .await
            .map_err(|error| anyhow::anyhow!(error.code))?;
        let old_session = sql_auth::browser_login(
            &state.auth,
            &policy,
            fixture.normal.email.clone(),
            fixture.normal.password.clone(),
            "existing browser session".into(),
        )
        .await
        .map_err(|error| anyhow::anyhow!(error.code))?;
        let sql_auth::LoginOutcome::Authenticated(old_session) = old_session else {
            anyhow::bail!("seed member login did not create a session")
        };
        let old_session_id: uuid::Uuid = sqlx::query_scalar(
            "SELECT id FROM auth_sessions WHERE user_id=$1 AND state='active' ORDER BY created_at DESC LIMIT 1",
        )
        .bind(fixture.normal.id)
        .fetch_one(&fixture.pool)
        .await?;
        let old_auth_cookies = format!(
            "dev_identity_access={}; dev_identity_refresh={}; dev_identity_recovery={}",
            old_session.access_token, old_session.refresh_token, old_session.recovery_token
        );
        let server_task = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });
        let result = async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            let login_page = client
                .get(format!("{origin}/login"))
                .header(header::COOKIE, &old_auth_cookies)
                .send()
                .await?;
            anyhow::ensure!(login_page.status() == StatusCode::OK);
            let login_cookies = login_page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let login_csrf = login_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF cookie"))?;
            let login_proof = login_page
                .text()
                .await?
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF proof"))?;
            let login_body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("csrf", &login_proof)
                .append_pair("email", &fixture.full_slots.email)
                .append_pair("password", &fixture.full_slots.password)
                .finish();
            let challenge = client
                .post(format!("{origin}/login"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/login"))
                .header(
                    header::COOKIE,
                    format!("{old_auth_cookies}; dev_identity_csrf={login_csrf}"),
                )
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(login_body)
                .send()
                .await?;
            anyhow::ensure!(
                challenge.status() == StatusCode::SEE_OTHER
                    && challenge
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/auth/devices"),
                "full-slot login must redirect to device selection"
            );
            let challenge_cookies = challenge
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            for kind in ["access", "refresh", "recovery"] {
                anyhow::ensure!(
                    challenge_cookies.iter().any(|value| {
                        cookie_pair(value, &format!("dev_identity_{kind}")).as_deref() == Some("")
                            && value.split(';').any(|attribute| {
                                attribute.trim().eq_ignore_ascii_case("max-age=0")
                            })
                    }),
                    "pending challenge must expire old {kind} cookie"
                );
            }
            let old_session_still_active: bool = sqlx::query_scalar(
                "SELECT state='active' FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(old_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                old_session_still_active,
                "challenge must clear browser cookies without revoking the prior server session"
            );
            let pending = challenge_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_pending"))
                .ok_or_else(|| anyhow::anyhow!("device challenge omitted pending cookie"))?;
            let csrf = challenge_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("device challenge omitted CSRF cookie"))?;
            let challenge_cookie = format!(
                "dev_identity_pending={pending}; dev_identity_csrf={csrf}"
            );
            let page = client
                .get(format!("{origin}/auth/devices"))
                .header(header::COOKIE, &challenge_cookie)
                .send()
                .await?;
            anyhow::ensure!(page.status() == StatusCode::OK);
            let page_html = page.text().await?;
            let proof = page_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("device page omitted CSRF proof"))?;
            let session_ids = page_html
                .split("name=\"sessionId\" value=\"")
                .skip(1)
                .filter_map(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .map(|value| uuid::Uuid::parse_str(&value))
                .collect::<Result<Vec<_>, _>>()?;
            anyhow::ensure!(session_ids.len() == 5, "device page must list all five slots");
            let selected = session_ids[0];
            let selected_before: (i32, String, bool) = sqlx::query_as(
                "SELECT slot,state,owns_slot FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(selected)
            .bind(fixture.full_slots.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                selected_before.1 == "active" && selected_before.2,
                "selected device must own an active session slot before replacement"
            );
            let device_challenge: uuid::Uuid = sqlx::query_scalar(
                "SELECT id FROM auth_device_challenges WHERE user_id=$1 ORDER BY expires_at DESC LIMIT 1",
            )
            .bind(fixture.full_slots.id)
            .fetch_one(&fixture.pool)
            .await?;
            let submit = |csrf_proof: &str, target: &str| {
                let body = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("csrf", csrf_proof)
                    .append_pair("sessionId", target)
                    .finish();
                client
                    .post(format!("{origin}/auth/devices"))
                    .header(header::ORIGIN, &origin)
                    .header(header::REFERER, format!("{origin}/auth/devices"))
                    .header(header::COOKIE, &challenge_cookie)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(body)
            };
            let bad_csrf = submit("invalid-device-csrf", &selected.to_string())
                .send()
                .await?;
            anyhow::ensure!(
                bad_csrf.status() == StatusCode::FORBIDDEN,
                "device selection must reject invalid CSRF"
            );
            let foreign_target = submit(&proof, &uuid::Uuid::new_v4().to_string())
                .send()
                .await?;
            anyhow::ensure!(
                foreign_target.status() == StatusCode::UNAUTHORIZED,
                "device selection must reject a session not owned by this member"
            );
            let untouched: (Option<uuid::Uuid>, Option<Vec<u8>>) = sqlx::query_as(
                "SELECT target_session_id,result_ciphertext FROM auth_device_challenges WHERE id=$1",
            )
            .bind(device_challenge)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                untouched.0.is_none() && untouched.1.is_none(),
                "invalid selection must leave device challenge unused"
            );
            let slots_after_rejections: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM auth_sessions WHERE user_id=$1 AND state='active' AND owns_slot",
            )
            .bind(fixture.full_slots.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                slots_after_rejections == 5,
                "invalid selection must not revoke any active device slot"
            );
            let accepted = submit(&proof, &selected.to_string()).send().await?;
            anyhow::ensure!(
                accepted.status() == StatusCode::SEE_OTHER
                    && accepted
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/account"),
                "valid selection must replace the selected device"
            );
            let response_cookies = accepted
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let access = response_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_access"))
                .ok_or_else(|| anyhow::anyhow!("device selection omitted access cookie"))?;
            let refresh = response_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_refresh"))
                .ok_or_else(|| anyhow::anyhow!("device selection omitted refresh cookie"))?;
            anyhow::ensure!(
                response_cookies.iter().any(|value| {
                    cookie_pair(value, "dev_identity_pending").as_deref() == Some("")
                        && value
                            .split(';')
                            .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
                }),
                "device selection must clear pending challenge cookie"
            );
            let (old_state, old_owns_slot): (String, bool) = sqlx::query_as(
                "SELECT state,owns_slot FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(selected)
            .bind(fixture.full_slots.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                old_state == "revoked" && !old_owns_slot,
                "only the selected old session must be revoked"
            );
            let new_session: uuid::Uuid = sqlx::query_scalar(
                "SELECT id FROM auth_sessions WHERE user_id=$1 AND slot=$2 AND state='active' AND owns_slot AND device_id='Rust browser preview'",
            )
            .bind(fixture.full_slots.id)
            .bind(selected_before.0)
            .fetch_one(&fixture.pool)
            .await?;
            let owned_slots: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM auth_sessions WHERE user_id=$1 AND state='active' AND owns_slot",
            )
            .bind(fixture.full_slots.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(owned_slots == 5, "replacement must preserve the five-slot limit");
            let remaining_original_slots: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM auth_sessions WHERE user_id=$1 AND state='active' AND owns_slot AND id<>$2 AND device_id LIKE 'Synthetic fixture device %'",
            )
            .bind(fixture.full_slots.id)
            .bind(selected)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                remaining_original_slots == 4,
                "replacement must preserve the four unselected original devices"
            );
            let replay = submit(&proof, &selected.to_string()).send().await?;
            anyhow::ensure!(
                replay.status() == StatusCode::UNAUTHORIZED,
                "completed browser device challenge must not be replayable"
            );
            let active_new_session: bool = sqlx::query_scalar(
                "SELECT state='active' AND owns_slot FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(new_session)
            .bind(fixture.full_slots.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(active_new_session);
            let account = client
                .get(format!("{origin}/account"))
                .header(
                    header::COOKIE,
                    format!("dev_identity_access={access}; dev_identity_refresh={refresh}"),
                )
                .send()
                .await?;
            anyhow::ensure!(
                account.status() == StatusCode::OK
                    && account.text().await?.contains(&fixture.full_slots.email),
                "replacement session must access the member account"
            );
            Ok::<(), anyhow::Error>(())
        }
        .await;
        server_task.abort();
        let _ = server_task.await;
        result
    }

    #[tokio::test]
    #[ignore = "requires explicitly configured disposable fixture admin and Redis"]
    async fn isolated_router_otp_challenge_completes_member_login() {
        let admin = std::env::var("IDENTITY_FIXTURE_ADMIN_URL").expect("fixture admin URL");
        let redis_url = std::env::var("IDENTITY_FIXTURE_REDIS_URL").expect("fixture Redis URL");
        let fixture = crate::identity_fixture::Fixture::create(&admin, &redis_url)
            .await
            .unwrap();
        let result = router_otp_http_flow(&fixture).await;
        fixture.cleanup().await.unwrap();
        result.unwrap();
    }

    async fn router_otp_http_flow(
        fixture: &crate::identity_fixture::Fixture,
    ) -> anyhow::Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let origin = format!("http://{address}");
        let state = BrowserIdentity::new(
            fixture.app_state(),
            fixture.redis_url.clone(),
            fixture.redis_namespace.clone(),
            origin.clone(),
        )
        .await?;
        let server_task = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });
        let result = async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            let login_page = client.get(format!("{origin}/login")).send().await?;
            anyhow::ensure!(login_page.status() == StatusCode::OK);
            let csrf_cookie = login_page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF cookie"))?;
            let login_html = login_page.text().await?;
            let login_proof = login_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF proof"))?;
            let login_body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("csrf", &login_proof)
                .append_pair("email", &fixture.otp.email)
                .append_pair("password", &fixture.otp.password)
                .finish();
            let challenge = client
                .post(format!("{origin}/login"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/login"))
                .header(header::COOKIE, format!("dev_identity_csrf={csrf_cookie}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(login_body.clone())
                .send()
                .await?;
            anyhow::ensure!(
                challenge.status() == StatusCode::SEE_OTHER
                    && challenge
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|v| v.to_str().ok())
                        == Some("/auth/otp"),
                "OTP member login must issue challenge redirect"
            );
            let challenge_cookies = challenge
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let pending_cookie = challenge_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_pending"))
                .ok_or_else(|| anyhow::anyhow!("login omitted pending challenge cookie"))?;
            let challenge_csrf = challenge_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("challenge omitted bound CSRF cookie"))?;
            let otp_cookie = format!(
                "dev_identity_pending={pending_cookie}; dev_identity_csrf={challenge_csrf}"
            );
            let otp_page = client
                .get(format!("{origin}/auth/otp"))
                .header(header::COOKIE, &otp_cookie)
                .send()
                .await?;
            anyhow::ensure!(
                otp_page.status() == StatusCode::OK,
                "OTP challenge page must load"
            );
            let otp_html = otp_page.text().await?;
            let otp_proof = otp_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("OTP page omitted CSRF proof"))?;
            let submit_otp = |cookie: &str, proof: &str, code: &str| {
                let body = url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("csrf", proof)
                    .append_pair("code", code)
                    .finish();
                client
                    .post(format!("{origin}/auth/otp"))
                    .header(header::ORIGIN, &origin)
                    .header(header::REFERER, format!("{origin}/auth/otp"))
                    .header(header::COOKIE, cookie)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(body)
            };
            let wrong_browser = client
                .get(format!("{origin}/auth/otp"))
                .header(
                    header::COOKIE,
                    format!(
                        "dev_identity_pending={pending_cookie}; dev_identity_csrf={}",
                        random()
                    ),
                )
                .send()
                .await?;
            anyhow::ensure!(
                wrong_browser.status() == StatusCode::UNAUTHORIZED,
                "pending challenge must be bound to its original browser CSRF cookie"
            );
            let invalid_csrf = submit_otp(&otp_cookie, "invalid-csrf-proof", "000000")
                .send()
                .await?;
            anyhow::ensure!(
                invalid_csrf.status() == StatusCode::FORBIDDEN,
                "OTP submit must reject invalid CSRF"
            );
            for attempt in 0..5 {
                let wrong_code = wrong_test_otp(&fixture.otp_seed);
                let wrong_otp = submit_otp(&otp_cookie, &otp_proof, &wrong_code)
                    .send()
                    .await?;
                anyhow::ensure!(
                    wrong_otp.status() == StatusCode::UNAUTHORIZED,
                    "wrong OTP attempt {} must be rejected",
                    attempt + 1
                );
            }
            let exhausted = submit_otp(
                &otp_cookie,
                &otp_proof,
                &test_otp(&fixture.otp_seed),
            )
            .send()
            .await?;
            anyhow::ensure!(
                exhausted.status() == StatusCode::UNAUTHORIZED,
                "valid OTP must not bypass the five-attempt challenge limit"
            );
            let (attempts, consumed_at): (i32, Option<chrono::DateTime<chrono::Utc>>) =
                sqlx::query_as(
                    "SELECT attempts, consumed_at FROM auth_factor_challenges WHERE user_id=$1 ORDER BY expires_at DESC LIMIT 1",
                )
                .bind(fixture.otp.id)
                .fetch_one(&fixture.pool)
                .await?;
            anyhow::ensure!(
                attempts == 5 && consumed_at.is_none(),
                "exhausted challenge must remain unconsumed at exactly five attempts"
            );
            let last_otp_counter: Option<i64> =
                sqlx::query_scalar("SELECT last_otp_counter FROM users WHERE id=$1")
                    .bind(fixture.otp.id)
                    .fetch_one(&fixture.pool)
                    .await?;
            anyhow::ensure!(
                last_otp_counter.is_none(),
                "blocked OTP must not consume the user's TOTP counter"
            );
            let retry_challenge = client
                .post(format!("{origin}/login"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/login"))
                .header(header::COOKIE, format!("dev_identity_csrf={csrf_cookie}"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(login_body.clone())
                .send()
                .await?;
            anyhow::ensure!(
                retry_challenge.status() == StatusCode::SEE_OTHER
                    && retry_challenge
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/auth/otp"),
                "a new login must create a new OTP challenge after lockout"
            );
            let retry_cookies = retry_challenge
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let retry_pending = retry_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_pending"))
                .ok_or_else(|| anyhow::anyhow!("retry login omitted pending challenge cookie"))?;
            let retry_csrf = retry_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("retry login omitted bound CSRF cookie"))?;
            let retry_otp_cookie = format!(
                "dev_identity_pending={retry_pending}; dev_identity_csrf={retry_csrf}"
            );
            let retry_page = client
                .get(format!("{origin}/auth/otp"))
                .header(header::COOKIE, &retry_otp_cookie)
                .send()
                .await?;
            anyhow::ensure!(retry_page.status() == StatusCode::OK);
            let retry_html = retry_page.text().await?;
            let retry_proof = retry_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("retry OTP page omitted CSRF proof"))?;
            let successful_counter = chrono::Utc::now().timestamp() / 30;
            let (successful_code, expected_counter) =
                unique_test_otp_at(&fixture.otp_seed, successful_counter);
            let retry_challenge_id: uuid::Uuid =
                sqlx::query_scalar(
                    "SELECT id FROM auth_factor_challenges WHERE user_id=$1 ORDER BY expires_at DESC LIMIT 1",
                )
                .bind(fixture.otp.id)
                .fetch_one(&fixture.pool)
                .await?;
            let verified = submit_otp(
                &retry_otp_cookie,
                &retry_proof,
                &successful_code,
            )
                .send()
            .await?;
            anyhow::ensure!(
                verified.status() == StatusCode::SEE_OTHER
                    && verified
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|v| v.to_str().ok())
                        == Some("/account"),
                "a fresh challenge must allow valid OTP after the prior challenge is exhausted"
            );
            let session_cookies = verified
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let access = session_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_access"))
                .ok_or_else(|| anyhow::anyhow!("OTP verification omitted access cookie"))?;
            let refresh = session_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_refresh"))
                .ok_or_else(|| anyhow::anyhow!("OTP verification omitted refresh cookie"))?;
            anyhow::ensure!(
                session_cookies.iter().any(|value| {
                    cookie_pair(value, "dev_identity_pending").as_deref() == Some("")
                        && value
                            .split(';')
                            .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
                }),
                "OTP success must clear pending challenge cookie"
            );
            let account = client
                .get(format!("{origin}/account"))
                .header(
                    header::COOKIE,
                    format!("dev_identity_access={access}; dev_identity_refresh={refresh}"),
                )
                .send()
                .await?;
            anyhow::ensure!(account.status() == StatusCode::OK);
            anyhow::ensure!(account.text().await?.contains(&fixture.otp.email));

            let consumed_challenge: (i32, Option<chrono::DateTime<chrono::Utc>>) =
                sqlx::query_as(
                    "SELECT attempts, consumed_at FROM auth_factor_challenges WHERE id=$1",
                )
                .bind(retry_challenge_id)
                .fetch_one(&fixture.pool)
                .await?;
            anyhow::ensure!(
                consumed_challenge.0 == 1 && consumed_challenge.1.is_some(),
                "successful OTP must consume its challenge exactly once"
            );
            let consumed_counter: i64 = sqlx::query_scalar(
                "SELECT last_otp_counter FROM users WHERE id=$1",
            )
            .bind(fixture.otp.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                consumed_counter == expected_counter,
                "successful OTP must persist the exact matched TOTP counter"
            );

            let challenge_replay = submit_otp(
                &retry_otp_cookie,
                &retry_proof,
                &successful_code,
            )
            .send()
            .await?;
            anyhow::ensure!(
                challenge_replay.status() == StatusCode::UNAUTHORIZED,
                "a consumed OTP challenge must reject replay"
            );
            let replay_state: (i32, Option<chrono::DateTime<chrono::Utc>>) =
                sqlx::query_as(
                    "SELECT attempts, consumed_at FROM auth_factor_challenges WHERE id=$1",
                )
                .bind(retry_challenge_id)
                .fetch_one(&fixture.pool)
                .await?;
            anyhow::ensure!(
                replay_state == consumed_challenge,
                "replaying a consumed challenge must not mutate its state"
            );

            let session_csrf = session_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("OTP verification omitted CSRF cookie"))?;
            let new_login_page = client
                .get(format!("{origin}/login"))
                .header(header::COOKIE, format!("dev_identity_csrf={session_csrf}"))
                .send()
                .await?;
            anyhow::ensure!(new_login_page.status() == StatusCode::OK);
            let new_login_proof = new_login_page
                .text()
                .await?
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("fresh login page omitted CSRF proof"))?;
            let new_login_body = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("csrf", &new_login_proof)
                .append_pair("email", &fixture.otp.email)
                .append_pair("password", &fixture.otp.password)
                .finish();
            let new_challenge = client
                .post(format!("{origin}/login"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/login"))
                .header(
                    header::COOKIE,
                    format!("dev_identity_csrf={session_csrf}"),
                )
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(new_login_body)
                .send()
                .await?;
            anyhow::ensure!(
                new_challenge.status() == StatusCode::SEE_OTHER
                    && new_challenge
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/auth/otp"),
                "a fresh login must issue a new OTP challenge"
            );
            let new_challenge_cookies = new_challenge
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let new_pending = new_challenge_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_pending"))
                .ok_or_else(|| anyhow::anyhow!("fresh challenge omitted pending cookie"))?;
            let new_csrf = new_challenge_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("fresh challenge omitted CSRF cookie"))?;
            let new_otp_cookie =
                format!("dev_identity_pending={new_pending}; dev_identity_csrf={new_csrf}");
            let new_otp_page = client
                .get(format!("{origin}/auth/otp"))
                .header(header::COOKIE, &new_otp_cookie)
                .send()
                .await?;
            anyhow::ensure!(new_otp_page.status() == StatusCode::OK);
            let new_otp_proof = new_otp_page
                .text()
                .await?
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("fresh OTP page omitted CSRF proof"))?;
            let reused_code = submit_otp(
                &new_otp_cookie,
                &new_otp_proof,
                &successful_code,
            )
            .send()
            .await?;
            anyhow::ensure!(
                reused_code.status() == StatusCode::UNAUTHORIZED,
                "a TOTP code already accepted by a prior challenge must not authenticate again"
            );
            let counter_after_replay: i64 = sqlx::query_scalar(
                "SELECT last_otp_counter FROM users WHERE id=$1",
            )
            .bind(fixture.otp.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                counter_after_replay == consumed_counter,
                "rejected OTP replay must not change the consumed TOTP counter"
            );
            let rejected_challenge: (i32, Option<chrono::DateTime<chrono::Utc>>) =
                sqlx::query_as(
                    "SELECT attempts, consumed_at FROM auth_factor_challenges WHERE id=(SELECT id FROM auth_factor_challenges WHERE user_id=$1 ORDER BY expires_at DESC LIMIT 1)",
                )
                .bind(fixture.otp.id)
                .fetch_one(&fixture.pool)
                .await?;
            anyhow::ensure!(
                rejected_challenge.0 == 1 && rejected_challenge.1.is_none(),
                "reused OTP must count as one failed attempt without consuming the new challenge"
            );
            Ok::<(), anyhow::Error>(())
        }
        .await;
        server_task.abort();
        let _ = server_task.await;
        result
    }

    async fn router_login_http_flow(
        fixture: &crate::identity_fixture::Fixture,
    ) -> anyhow::Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let origin = format!("http://{address}");
        let auth_state = fixture.app_state();
        let state = BrowserIdentity::new(
            auth_state.clone(),
            fixture.redis_url.clone(),
            fixture.redis_namespace.clone(),
            origin.clone(),
        )
        .await?;
        let server_task = tokio::spawn(async move {
            axum::serve(
                listener,
                router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
        });
        let result = async {
            let client = reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?;
            let login_page = client.get(format!("{origin}/login")).send().await?;
            anyhow::ensure!(
                login_page.status() == StatusCode::OK,
                "login page must load through the router"
            );
            let csrf_cookie = login_page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("login page omitted CSRF cookie"))?;
            let page = login_page.text().await?;
            let proof = page
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("login page omitted form CSRF proof"))?;
            let body_for = |csrf: &str| {
                url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("csrf", csrf)
                    .append_pair("email", &fixture.normal.email)
                    .append_pair("password", &fixture.normal.password)
                    .finish()
            };
            let post = |csrf: &str| {
                client
                    .post(format!("{origin}/login"))
                    .header(header::ORIGIN, &origin)
                    .header(header::REFERER, format!("{origin}/login"))
                    .header(header::COOKIE, format!("dev_identity_csrf={csrf_cookie}"))
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(body_for(csrf))
            };
            let rejected = post("invalid-csrf-proof").send().await?;
            anyhow::ensure!(
                rejected.status() == StatusCode::FORBIDDEN,
                "invalid CSRF proof must be rejected"
            );

            let login = post(&proof).send().await?;
            anyhow::ensure!(
                login.status() == StatusCode::SEE_OTHER,
                "valid member login should redirect"
            );
            anyhow::ensure!(
                login
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    == Some("/account"),
                "successful login must redirect to account"
            );
            let cookies = login
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let rotated_csrf = cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("successful login omitted rotated CSRF cookie"))?;
            anyhow::ensure!(
                rotated_csrf != csrf_cookie,
                "successful login must rotate the pre-authentication CSRF cookie"
            );
            let access = cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_access"))
                .ok_or_else(|| anyhow::anyhow!("login omitted access cookie"))?;
            let refresh = cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_refresh"))
                .ok_or_else(|| anyhow::anyhow!("login omitted refresh cookie"))?;
            anyhow::ensure!(
                cookies.iter().any(|value| {
                    cookie_pair(value, "dev_identity_pending").as_deref() == Some("")
                        && value
                            .split(';')
                            .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
                }),
                "successful login must clear pending challenge cookie"
            );

            let mut account_cookie =
                format!("dev_identity_access={access}; dev_identity_refresh={refresh}");
            let account_page = client
                .get(format!("{origin}/account"))
                .header(header::COOKIE, &account_cookie)
                .send()
                .await?;
            anyhow::ensure!(
                account_page.status() == StatusCode::OK,
                "issued session cookies must authorize account page"
            );
            let mut account_csrf_cookie = account_page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("account page omitted CSRF cookie"))?;
            let mut account_html = account_page.text().await?;
            anyhow::ensure!(
                account_html.contains(&fixture.normal.email),
                "account page should show the synthetic member"
            );

            let stale_access_cookie = format!(
                "dev_identity_access=invalid-access; dev_identity_refresh={refresh}; dev_identity_recovery={}; dev_identity_csrf={account_csrf_cookie}",
                cookies
                    .iter()
                    .find_map(|value| cookie_pair(value, "dev_identity_recovery"))
                    .ok_or_else(|| anyhow::anyhow!("login omitted recovery cookie"))?
            );
            let continue_page = client
                .get(format!("{origin}/account"))
                .header(header::COOKIE, &stale_access_cookie)
                .send()
                .await?;
            anyhow::ensure!(continue_page.status() == StatusCode::UNAUTHORIZED);
            let continue_html = continue_page.text().await?;
            anyhow::ensure!(
                continue_html.contains("Sesi perlu diverifikasi ulang")
                    && !continue_html.contains(&fixture.normal.email),
                "stale access must show a generic continuation page without member data"
            );
            let continue_proof = continue_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('\"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("continuation page omitted CSRF proof"))?;
            let continue_body = |proof: &str| {
                url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("csrf", proof)
                    .finish()
            };
            let submit_continue = |proof: &str| {
                client
                    .post(format!("{origin}/auth/continue"))
                    .header(header::ORIGIN, &origin)
                    .header(header::REFERER, format!("{origin}/account"))
                    .header(header::COOKIE, &stale_access_cookie)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(continue_body(proof))
            };
            let rejected_continue = submit_continue("invalid-continuation-csrf")
                .send()
                .await?;
            anyhow::ensure!(
                rejected_continue.status() == StatusCode::FORBIDDEN,
                "session continuation must reject invalid CSRF"
            );
            let (first_refresh, second_refresh) = tokio::join!(
                submit_continue(&continue_proof).send(),
                submit_continue(&continue_proof).send(),
            );
            let first_refresh = first_refresh?;
            let second_refresh = second_refresh?;
            let first_status = first_refresh.status();
            let second_status = second_refresh.status();
            anyhow::ensure!(
                (first_status == StatusCode::SEE_OTHER
                    && second_status == StatusCode::CONFLICT)
                    || (first_status == StatusCode::CONFLICT
                        && second_status == StatusCode::SEE_OTHER),
                "simultaneous refreshes must yield one rotation and one conflict, received {first_status} and {second_status}"
            );
            let (continued, competing_refresh) = if first_status == StatusCode::SEE_OTHER {
                (first_refresh, second_refresh)
            } else {
                (second_refresh, first_refresh)
            };
            let conflict_body = competing_refresh.text().await?;
            anyhow::ensure!(
                conflict_body.contains("Coba kembali setelah pembaruan selesai.")
                    && !conflict_body.contains(&fixture.normal.email),
                "competing refresh must show a safe retry response without account data"
            );
            let retry_proof = conflict_body
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("refresh conflict page omitted retry CSRF proof"))?;
            anyhow::ensure!(
                continued
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    == Some("/account"),
                "winning refresh must redirect to account"
            );
            let continued_cookies = continued
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let continued_access = continued_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_access"))
                .ok_or_else(|| anyhow::anyhow!("continuation omitted access cookie"))?;
            let continued_refresh = continued_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_refresh"))
                .ok_or_else(|| anyhow::anyhow!("continuation omitted refresh cookie"))?;
            let continued_recovery = continued_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_recovery"))
                .ok_or_else(|| anyhow::anyhow!("continuation omitted recovery cookie"))?;
            let original_recovery = cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_recovery"))
                .ok_or_else(|| anyhow::anyhow!("login omitted recovery cookie"))?;
            anyhow::ensure!(
                continued_refresh != refresh && continued_recovery != original_recovery,
                "continuation must rotate refresh and recovery credentials"
            );
            let rotated_session_id = uuid::Uuid::parse_str(
                continued_refresh.split_once('.').map(|(id, _)| id).unwrap_or(""),
            )?;
            let generation_after_rotation: i64 = sqlx::query_scalar(
                "SELECT generation FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(rotated_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            let old_refresh_replay = submit_continue(&retry_proof).send().await?;
            anyhow::ensure!(
                old_refresh_replay.status() == StatusCode::CONFLICT
                    && !old_refresh_replay.text().await?.contains(&fixture.normal.email),
                "an immediate stale refresh retry must report a safe conflict"
            );
            tokio::time::sleep(std::time::Duration::from_secs(6)).await;
            let recovered = submit_continue(&retry_proof).send().await?;
            anyhow::ensure!(
                recovered.status() == StatusCode::SEE_OTHER
                    && recovered
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/account"),
                "retry after the race grace must recover a refresh response lost by the browser"
            );
            let recovered_cookies = recovered
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            for name in ["dev_identity_refresh", "dev_identity_recovery"] {
                anyhow::ensure!(
                    recovered_cookies
                        .iter()
                        .find_map(|value| cookie_pair(value, name))
                        == continued_cookies
                            .iter()
                            .find_map(|value| cookie_pair(value, name)),
                    "lost-response recovery must restore the same rotated {name}"
                );
            }
            let recovered_access = recovered_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_access"))
                .ok_or_else(|| anyhow::anyhow!("recovery omitted access cookie"))?;
            let recovered_account = client
                .get(format!("{origin}/account"))
                .header(
                    header::COOKIE,
                    format!(
                        "dev_identity_access={recovered_access}; dev_identity_refresh={continued_refresh}; dev_identity_recovery={continued_recovery}"
                    ),
                )
                .send()
                .await?;
            anyhow::ensure!(
                recovered_account.status() == StatusCode::OK
                    && recovered_account.text().await?.contains(&fixture.normal.email),
                "recovered access cookie must authorize the same account"
            );
            let generation_after_recovery: i64 = sqlx::query_scalar(
                "SELECT generation FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(rotated_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                generation_after_recovery == generation_after_rotation,
                "recovering a lost response must not rotate the session a second time"
            );
            let expire_recovery = sqlx::query(
                "UPDATE auth_sessions SET predecessor = jsonb_set(predecessor, '{recovery_expires_at}', to_jsonb('2000-01-01T00:00:00Z'::text)) WHERE id=$1 AND user_id=$2",
            )
            .bind(rotated_session_id)
            .bind(fixture.normal.id)
            .execute(&fixture.pool)
            .await?;
            anyhow::ensure!(expire_recovery.rows_affected() == 1);
            let recovery_expired: bool = sqlx::query_scalar(
                "SELECT (predecessor->>'recovery_expires_at')::timestamptz < now() FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(rotated_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(recovery_expired, "fixture recovery deadline must be expired");
            let expired_recovery = submit_continue(&continue_proof).send().await?;
            let expired_status = expired_recovery.status();
            let expired_body = expired_recovery.text().await?;
            anyhow::ensure!(
                expired_status == StatusCode::UNAUTHORIZED,
                "expired recovery must return 401, received {expired_status}"
            );
            anyhow::ensure!(
                !expired_body.contains(&fixture.normal.email),
                "expired recovery response must not expose account data"
            );
            let session_after_expired_recovery: (String, i64) = sqlx::query_as(
                "SELECT state,generation FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(rotated_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                session_after_expired_recovery == ("active".into(), generation_after_rotation),
                "expired recovery must not revoke or re-rotate the current session"
            );
            let current_account = client
                .get(format!("{origin}/account"))
                .header(
                    header::COOKIE,
                    format!(
                        "dev_identity_access={continued_access}; dev_identity_refresh={continued_refresh}; dev_identity_recovery={continued_recovery}"
                    ),
                )
                .send()
                .await?;
            anyhow::ensure!(
                current_account.status() == StatusCode::OK
                    && current_account.text().await?.contains(&fixture.normal.email),
                "current rotated credentials must remain valid after old recovery expires"
            );
            account_cookie = format!(
                "dev_identity_access={continued_access}; dev_identity_refresh={continued_refresh}; dev_identity_recovery={continued_recovery}"
            );
            let refreshed_account = client
                .get(format!("{origin}/account"))
                .header(header::COOKIE, &account_cookie)
                .send()
                .await?;
            anyhow::ensure!(
                refreshed_account.status() == StatusCode::OK,
                "rotated session cookies must retain account access"
            );
            let refreshed_cookies = refreshed_account
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            account_csrf_cookie = refreshed_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("refreshed account page omitted CSRF cookie"))?;
            account_html = refreshed_account.text().await?;
            anyhow::ensure!(account_html.contains(&fixture.normal.email));

            let logout_proof = account_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("account page omitted logout CSRF proof"))?;
            let logout_body = |proof: &str| {
                url::form_urlencoded::Serializer::new(String::new())
                    .append_pair("csrf", proof)
                    .finish()
            };
            let logout = |proof: &str| {
                client
                    .post(format!("{origin}/logout"))
                    .header(header::ORIGIN, &origin)
                    .header(header::REFERER, format!("{origin}/account"))
                    .header(
                        header::COOKIE,
                        format!("{account_cookie}; dev_identity_csrf={account_csrf_cookie}"),
                    )
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(logout_body(proof))
            };
            let rejected_logout = logout("invalid-csrf-proof").send().await?;
            anyhow::ensure!(
                rejected_logout.status() == StatusCode::FORBIDDEN,
                "logout must reject invalid CSRF proof"
            );
            let rejected_cookies = rejected_logout
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            anyhow::ensure!(
                ["access", "refresh", "recovery"].iter().all(|name| {
                    !rejected_cookies.iter().any(|cookie| {
                        cookie.starts_with(&format!("dev_identity_{name}="))
                            && cookie.contains("Max-Age=0")
                    })
                }),
                "invalid CSRF logout must not clear active session cookies"
            );
            let logged_out = logout(&logout_proof).send().await?;
            anyhow::ensure!(
                logged_out.status() == StatusCode::SEE_OTHER
                    && logged_out
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/login"),
                "valid logout must redirect to login"
            );
            let cleared = logged_out
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            for name in [
                "dev_identity_access",
                "dev_identity_refresh",
                "dev_identity_recovery",
                "dev_identity_pending",
                "dev_identity_csrf",
            ] {
                anyhow::ensure!(
                    cleared.iter().any(|value| {
                        cookie_pair(value, name).as_deref() == Some("")
                            && value
                                .split(';')
                                .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
                    }),
                    "logout did not clear cookie {name}"
                );
            }
            let logout_retry = logout(&logout_proof).send().await?;
            anyhow::ensure!(
                logout_retry.status() == StatusCode::SEE_OTHER
                    && logout_retry
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        == Some("/login"),
                "retrying logout after a lost response must still redirect to login"
            );
            let retry_cleared = logout_retry
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok().map(str::to_owned))
                .collect::<Vec<_>>();
            let retry_body = logout_retry.text().await?;
            anyhow::ensure!(
                !retry_body.contains(&fixture.normal.email),
                "logout retry must not disclose account data"
            );
            for name in [
                "dev_identity_access",
                "dev_identity_refresh",
                "dev_identity_recovery",
                "dev_identity_pending",
                "dev_identity_csrf",
            ] {
                anyhow::ensure!(
                    retry_cleared.iter().any(|value| {
                        cookie_pair(value, name).as_deref() == Some("")
                            && value
                                .split(';')
                                .any(|attribute| attribute.trim().eq_ignore_ascii_case("max-age=0"))
                    }),
                    "logout retry did not clear cookie {name}"
                );
            }
            let revoked = client
                .get(format!("{origin}/account"))
                .header(header::COOKIE, account_cookie)
                .send()
                .await?;
            anyhow::ensure!(
                revoked.status() == StatusCode::UNAUTHORIZED,
                "revoked member session must no longer access account"
            );
            anyhow::ensure!(
                !revoked.text().await?.contains(&fixture.normal.email),
                "account response must not disclose member identity after logout"
            );

            let second_login = post(&proof).send().await?;
            anyhow::ensure!(second_login.status() == StatusCode::SEE_OTHER);
            let second_login_cookies = second_login
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .collect::<Vec<_>>();
            let second_refresh = second_login_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_refresh"))
                .ok_or_else(|| anyhow::anyhow!("second synthetic login omitted refresh cookie"))?;
            let second_recovery = second_login_cookies
                .iter()
                .find_map(|value| cookie_pair(value, "dev_identity_recovery"))
                .ok_or_else(|| anyhow::anyhow!("second synthetic login omitted recovery cookie"))?;
            let second_session_id = uuid::Uuid::parse_str(
                second_refresh.split_once('.').map(|(id, _)| id).unwrap_or(""),
            )?;
            let pending_continuation_cookie = format!(
                "dev_identity_access=invalid-access; dev_identity_refresh={second_refresh}; dev_identity_recovery={second_recovery}"
            );
            let recovery_page = client
                .get(format!("{origin}/account"))
                .header(header::COOKIE, &pending_continuation_cookie)
                .send()
                .await?;
            anyhow::ensure!(recovery_page.status() == StatusCode::UNAUTHORIZED);
            let recovery_csrf_cookie = recovery_page
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| cookie_pair(value, "dev_identity_csrf"))
                .ok_or_else(|| anyhow::anyhow!("second continuation page omitted CSRF cookie"))?;
            let recovery_html = recovery_page.text().await?;
            let recovery_proof = recovery_html
                .split("name=\"csrf\" value=\"")
                .nth(1)
                .and_then(|tail| tail.split_once('\"').map(|(value, _)| value.to_owned()))
                .ok_or_else(|| anyhow::anyhow!("second continuation page omitted CSRF proof"))?;
            let policy = sql_auth::PreviewPolicy::verify(&auth_state)
                .await
                .map_err(|error| anyhow::anyhow!(error.code))?;
            let rotated_again = sql_auth::browser_refresh(
                &auth_state,
                &policy,
                &second_refresh,
                &second_recovery,
            )
            .await
            .map_err(|error| anyhow::anyhow!(error.code))?;
            let current_generation: i64 = sqlx::query_scalar(
                "SELECT generation FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(second_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            let bad_recovery = format!(
                "{}.{}",
                second_session_id,
                URL_SAFE_NO_PAD.encode([0x5b; 32])
            );
            let current_mismatch_cookie = format!(
                "dev_identity_access=invalid-access; dev_identity_refresh={}; dev_identity_recovery={bad_recovery}; dev_identity_csrf={recovery_csrf_cookie}",
                rotated_again.refresh_token
            );
            let rejected_current_pair = client
                .post(format!("{origin}/auth/continue"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/account"))
                .header(header::COOKIE, &current_mismatch_cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(continue_body(&recovery_proof))
                .send()
                .await?;
            anyhow::ensure!(
                rejected_current_pair.status() == StatusCode::UNAUTHORIZED
                    && !rejected_current_pair
                        .text()
                        .await?
                        .contains(&fixture.normal.email),
                "a current refresh with mismatched recovery must be rejected safely"
            );
            let state_after_current_mismatch: (String, bool, i64) = sqlx::query_as(
                "SELECT state,owns_slot,generation FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(second_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                state_after_current_mismatch == ("active".into(), true, current_generation),
                "a recovery mismatch on the current refresh must not revoke or rotate the session"
            );
            let bad_recovery = format!(
                "{}.{}",
                second_session_id,
                URL_SAFE_NO_PAD.encode([0x5a; 32])
            );
            let mismatched_pair_cookie = format!(
                "dev_identity_access=invalid-access; dev_identity_refresh={second_refresh}; dev_identity_recovery={bad_recovery}; dev_identity_csrf={recovery_csrf_cookie}"
            );
            let mismatched_pair_body = continue_body(&recovery_proof);
            let reused_refresh = client
                .post(format!("{origin}/auth/continue"))
                .header(header::ORIGIN, &origin)
                .header(header::REFERER, format!("{origin}/account"))
                .header(header::COOKIE, mismatched_pair_cookie)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(mismatched_pair_body)
                .send()
                .await?;
            anyhow::ensure!(
                reused_refresh.status() == StatusCode::UNAUTHORIZED
                    && !reused_refresh.text().await?.contains(&fixture.normal.email),
                "a consumed refresh with mismatched recovery must fail without disclosing the member"
            );
            let revoked_after_reuse: (String, bool, i64) = sqlx::query_as(
                "SELECT state,owns_slot,generation FROM auth_sessions WHERE id=$1 AND user_id=$2",
            )
            .bind(second_session_id)
            .bind(fixture.normal.id)
            .fetch_one(&fixture.pool)
            .await?;
            anyhow::ensure!(
                revoked_after_reuse == ("revoked".into(), false, current_generation),
                "refresh reuse must revoke only the matching synthetic session slot"
            );
            let current_cookie = format!(
                "dev_identity_access={}; dev_identity_refresh={}; dev_identity_recovery={}",
                rotated_again.access_token, rotated_again.refresh_token, rotated_again.recovery_token
            );
            let revoked_current = client
                .get(format!("{origin}/account"))
                .header(header::COOKIE, current_cookie)
                .send()
                .await?;
            anyhow::ensure!(
                revoked_current.status() == StatusCode::UNAUTHORIZED
                    && !revoked_current.text().await?.contains(&fixture.normal.email),
                "refresh reuse must invalidate the current session credentials"
            );
            Ok::<(), anyhow::Error>(())
        }
        .await;
        server_task.abort();
        let _ = server_task.await;
        result
    }

    #[test]
    fn generated_successful_test_otp_is_unique_across_adjacent_windows() {
        let seed = [9; 20];
        let counter = 1_000_000;
        let (code, matched_counter) = unique_test_otp_at(&seed, counter);
        let matches = (-2..=10)
            .filter(|offset| test_otp_at(&seed, counter + offset) == code)
            .count();

        assert_eq!(matches, 1);
        assert_eq!(test_otp_at(&seed, matched_counter), code);
        assert!((-2..=2).contains(&(matched_counter - counter)));
    }

    #[test]
    fn generated_wrong_test_otp_is_outside_the_verifier_window() {
        let seed = [7; 20];
        let counter = chrono::Utc::now().timestamp() / 30;
        let wrong = wrong_test_otp(&seed);

        assert!((-3..=3).all(|offset| test_otp_at(&seed, counter + offset) != wrong));
    }

    fn cookie_pair(value: &str, name: &str) -> Option<String> {
        value
            .split(';')
            .next()?
            .trim()
            .strip_prefix(&format!("{name}="))
            .map(str::to_owned)
    }
    fn unique_test_otp_at(seed: &[u8], counter: i64) -> (String, i64) {
        (-2..=2)
            .map(|offset| (counter + offset, test_otp_at(seed, counter + offset)))
            .find(|(_, code)| {
                (-2..=10)
                    .filter(|window_offset| test_otp_at(seed, counter + window_offset) == *code)
                    .count()
                    == 1
            })
            .map(|(matched_counter, code)| (code, matched_counter))
            .expect("TOTP window contains a code unique across the upcoming replay window")
    }

    fn test_otp(seed: &[u8]) -> String {
        test_otp_at(seed, chrono::Utc::now().timestamp() / 30)
    }

    fn test_otp_at(seed: &[u8], counter: i64) -> String {
        use hmac::Mac;
        let mut m = Hmac::<sha1::Sha1>::new_from_slice(seed).unwrap();
        m.update(&(counter as u64).to_be_bytes());
        let b = m.finalize().into_bytes();
        let offset = (b[19] & 15) as usize;
        let n = u32::from_be_bytes(b[offset..offset + 4].try_into().unwrap()) & 0x7fffffff;
        format!("{:06}", n % 1_000_000)
    }

    fn wrong_test_otp(seed: &[u8]) -> String {
        let counter = chrono::Utc::now().timestamp() / 30;
        let accepted = (-3..=3)
            .map(|offset| test_otp_at(seed, counter + offset))
            .collect::<Vec<_>>();
        (0..1_000_000)
            .map(|candidate| format!("{candidate:06}"))
            .find(|candidate| !accepted.contains(candidate))
            .expect("the six-digit OTP space contains a code outside the verifier window")
    }
}
