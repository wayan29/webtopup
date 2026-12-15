# Identity: Rust server-rendered browser contract

Status: implemented and verified in isolated loopback preview only. No production routing, database, session, or Turnstile configuration was changed. The alternative bot controls in this document remain a proposal, not an authorization to serve public traffic without Turnstile.

## Objective and boundary

Provide member login, configured login-2FA, device-slot selection, authenticated identity display, session continuation, and logout using server-rendered HTML/CSS and standard forms. No JavaScript, TypeScript, or Wasm. Implement on a separate loopback preview with synthetic accounts in a dedicated disposable PostgreSQL database and an isolated Redis namespace. Do not use customer credentials or mutate existing dashboard/production accounts or sessions.

Staff login/privileged pages, 2FA enrollment/disable/reset, password reset, registration, member account edits, remember-me, checkout, and production cutover are outside the implemented slice. Configured member TOTP already challenges at login; members without configured TOTP follow the existing SQL auth contract and are not silently forced into a new enrollment policy.

## Existing implementation evidence

- `rust-api/src/sql_auth.rs:82-97`: proxy-authenticated JSON login, Turnstile enforcement, timing-equalized password checking, locked user revalidation, 2FA or issuance, audit writes. Login is not read-only.
- `rust-api/src/sql_auth/issuance.rs`: member/staff slot ceilings 5/2; member absolute lifetime 1 day or 30 days with remember-me; staff 8 hours and 30-minute idle deadline. Access JWT lifetime is 15/5 minutes respectively. Full slots produce a device-selection challenge, not a session.
- `rust-api/src/sql_auth/factors.rs:25-46`: 5-minute login challenge, maximum 5 attempts, atomic OTP consumption, user/session/security-generation and audience checks before issuance.
- `rust-api/src/sql_auth/sessions.rs`: admission checks database session state, user status, audience/role, session/security generations and expiry; refresh rotates credentials with replay handling; logout revokes server state.
- `server/src/utils/authCookies.ts`: current gateway owns refresh/recovery cookies and JSON/header-based CSRF. These are not an HTML form contract.
- `server/src/middlewares/authRateLimit.ts`: gateway throttles ordinary auth routes to 10 attempts per 15 minutes, blocking 15 minutes; refresh tiers are 300/IP and 30/credential. Direct browser Rust routes must not bypass these controls.
- `rust-api/src/postgres_auth.rs` and `src/bin/postgres_auth_smoke.rs`: separate smoke-oriented store, not a substitute for the full `sql_auth` lifecycle.
- `client/src/components/TurnstileField.tsx:4`: existing Turnstile integration loads third-party JavaScript. `services/bot_protection.rs:36-54` requires a token when effective protection is enabled. This conflicts with the approved zero-JavaScript browser boundary.

These findings began as static source inspection; implementation was then verified against fresh disposable fixtures. Browser verification used synthetic identities only.

## Proposed implementation seam

Implementation seam verified: `sql_auth` and `state` are library-owned once; the existing JSON router calls typed shared password/OTP/device/session operations. JSON proxy verification and Turnstile enforcement remain on their current handlers. `PreviewPolicy` is private-constructible and rechecks the connected `webtopup_ci_identity_*` database and bot setting on login, OTP, device selection, and refresh. Logout rechecks only the isolated database so durable sign-out still works if the login policy changes. Shared existing session generation, OTP single-use, device-slot, audit, rotation and replay operations are reused.
The browser adapter is `rust-api/src/browser_identity.rs`, served only from `rust-api/src/bin/identity_preview.rs` at loopback 127.0.0.1:19011. `Fixture::create` creates fresh synthetic-only PostgreSQL and Redis namespace state; launcher deletes owned Redis keys, owned database and optional credential report after graceful shutdown. No live account lookups or customer credentials were used.

## Implemented preview routes

| Route | Input / result | Security boundary |
|---|---|---|
| `GET /login` | Form and pre-auth CSRF proof; no session issuance | No-store, escaped fields; never echo password |
| `POST /login` | Email/password and CSRF; 303 to account, OTP, or device selection | Origin/Host, CSRF, bounds, limiter, bot policy, password timing |
| `GET /auth/otp` | OTP form for bound pending challenge | Pending challenge is not an authenticated session |
| `POST /auth/otp` | OTP and CSRF; advance only on successful consumption | Existing challenge expiry/attempt/replay rules and limiter |
| `GET /auth/devices` | Owned-device choice after valid login proof | No unrestricted session listing; bound challenge only |
| `POST /auth/devices` | Selected owned session and CSRF | Atomic replacement; existing idempotent challenge semantics |
| `GET /account` | Minimal member identity, no account mutations | Database-backed admission every request; member audience only |
| `POST /auth/continue` | CSRF; rotate session and 303 to fixed account URL | Existing refresh/recovery/replay checks; no rotation on GET |
| `POST /logout` | CSRF; durable revoke then clear browser credentials | Revocation before reporting success; no GET logout |

Only the preview HTML supports these routes. Existing production JSON paths remain unchanged.

## Implemented security behavior and limits

- Login, OTP/device challenge and refresh count IP and identifier HMAC buckets in a dedicated Redis namespace: 10 attempts per 15-minute window with a 15-minute block; refresh uses 300/IP and 30/session. The Redis Lua operation updates every applicable bucket even when another blocks. Redis failure returns 503. Password verification has immediate bounded semaphore admission and a 1.5-second response-time floor; saturation returns 503.
- Pending OTP/device records use AEAD encryption, browser-bound CSRF secret MAC, 5-minute Redis TTL and an atomic cap of 1024 live challenges. The per-request adapter never trusts a bearer token from the URL or a hidden session field.
- Invalid access with session cookies displays a continuation form without account information. POST continuation rotates cookies. `AUTH_REFRESH_RACE` keeps cookies and yields a retry form; durable logout remains available after the bot policy changes.
- Regression review found and fixed three errors: committed OTP/device session cookies are not discarded when old pending-state cleanup fails; configured origin is canonicalized; logout checks the isolated DB without enforcing the login bot gate. Fixture/report cleanup is idempotent and the preview observes SIGTERM for orderly teardown.
- This is a credential-throttled preview, not a human-verification challenge. No effective anti-automation alternative to Turnstile has been approved; the current preview refuses login when its Turnstile policy is enabled. Production Turnstile has not been disabled or bypassed.

## Bot-policy decision gate

Cloudflare's [widget setup](https://developers.cloudflare.com/turnstile/get-started/client-side-rendering/) documents a browser script for both implicit and explicit rendering. Its [server validation](https://developers.cloudflare.com/turnstile/get-started/server-side-validation/) requires a token generated by the client, and describes the token as expiring after 300 seconds and intended for single use. There is no documented server-only/no-script mode. The user elected to preserve no JavaScript; that choice does not approve a Turnstile bypass. Production remains gated from any Rust login deployment until anti-automation policy is explicitly approved.
Expired access with recoverable session cookies renders the implemented continuation form without protected data. No background refresh or JavaScript timer. Session/database failure denies access. Cookie-derived roles and permissions are never trusted. Redirects are fixed; arbitrary return URLs are not accepted.

## Implemented cookies, CSRF, and response behavior

- Local preview uses distinct `dev_identity_*` cookies with Path=/, HttpOnly and SameSite=Lax. The browser adapter supports Secure `__Host-` names for HTTPS, but no public TLS preview was deployed/tested. No gateway auth cookies are reused.
61:- Pre-auth CSRF cookie holds a 32-byte random nonce, timestamp, and domain-separated MAC. Hidden form proofs are bound to purpose and context, use constant-time comparison, and expire after 30 minutes. Pending challenge ciphertext is browser-bound by MACing the CSRF cookie into its encrypted record. Account mutations bind CSRF context to the stable session ID. Transitions rotate the CSRF cookie.
- Host and canonical Origin are required. Missing/`null` Origin only passes with exact same-origin Referer and valid form proof. Proxy/forwarded IP headers are ignored; the direct peer address is used for preview limiting.
- URL-encoded body limit 4 KiB; field names ≤64 bytes, values ≤2048 bytes, duplicate fields rejected. Password field is not trimmed or echoed.
- Responses set no-store, same-origin Referrer-Policy, restrictive no-script CSP, nosniff, and DENY framing. An expected invalid/expired access credential returns a 401 continuation form with no account data.
- All HTML is rendered by Rust and escaped at dynamic text fields. Chromium with JavaScript disabled observed no script tags. This proves the tested HTML output, not every route/asset in the application.

## Shared-session and privacy behavior

Reuse existing OTP single-use and device challenge replay behavior, session generation checks and user-before-session lock order. Logout revokes the database session before clearing cookies; deleting cookies alone is insufficient. Disabled account, changed role/security generation, expired/revoked session, and wrong audience deny protected data. A browser 401 continuation page reveals no account data.
Preserve required auth audit events and exclude passwords, OTP, CSRF, cookie values, raw tokens and full submitted forms from logs. Fixtures use synthetic identities, per-run secrets, an owned random database and Redis namespace. Graceful shutdown cleans owned databases, Redis keys and credential reports. No customer identities were queried.

## Turnstile conflict and policy decision

Do not disable Turnstile, use its kill switch, silently skip verification, or issue dummy tokens to make forms work. The existing widget cannot be carried over unchanged while honoring zero browser JavaScript.

User decision: retain the zero-JavaScript browser boundary; no Turnstile script exception. This approves the isolated preview implementation only. It does not approve a production Turnstile bypass or deployment of the layered limiter as equivalent human verification.

### Proposed alternative anti-automation controls — not approved for production

The loopback preview uses layered IP and normalized-account/session HMAC throttles as an abuse control, not a CAPTCHA and not security-equivalent to Turnstile. The profile is limited to the isolated preview, refuses login when the Turnstile policy is effective, and keeps production Turnstile enabled. Any production transfer of this profile needs a separate risk decision.

- The preview uses 10 attempts/15 minutes and a 15-minute block for IP plus normalized account on login/OTP; refresh uses 300/IP and 30/session per 15 minutes. Every applicable bucket is counted atomically even when another is blocked, and Redis failure denies admission.
- Password verification obtains an immediate bounded semaphore permit; overload is rejected rather than accumulated as queued bcrypt work. Admitted login responses use the shared password timing floor and generic unknown/disabled/wrong-role failure.
- Per-account buckets can be abused for temporary targeted login denial; low-and-slow attacks distributed across different accounts can evade these thresholds. The limiter only demonstrates rate enforcement, not detection of humans/bots. This residual risk is unaccepted for production.
- OTP is required only for members already configured with TOTP. Existing member auth allows sessions for members without it; no new member enrollment policy was introduced. Staff-specific 2FA enrollment, forced-member MFA, CAPTCHA alternatives, fingerprinting, edge challenge and third-party risk APIs remain out of scope.

Primary-source findings: [Cloudflare widget setup](https://developers.cloudflare.com/turnstile/get-started/client-side-rendering/) documents both implicit and explicit rendering through a browser script; [Siteverify](https://developers.cloudflare.com/turnstile/get-started/server-side-validation/) requires a client-generated token, says it expires after 300 seconds and is intended for one use. Neither source documents server-only Turnstile without a browser widget. [OWASP credential stuffing guidance](https://cheatsheetseries.owasp.org/cheatsheets/Credential_Stuffing_Prevention_Cheat_Sheet.html) states CAPTCHA is imperfect and recommends layered controls; IP-only limits are evadable by distributed sources.
Additional Cloudflare edge findings (primary docs):

- [Interstitial Challenge Pages](https://developers.cloudflare.com/cloudflare-challenges/challenge-types/challenge-pages/) support normal browser requests and can be triggered by WAF custom or rate-limit rules. Managed Challenge dynamically selects checks from browser signals and can require interaction. Non-Interactive Challenge explicitly uses injected JavaScript. Challenge Pages do not solve the application's own auth rules: they meter/condition requests at the edge and may affect mobile/API traffic.
- [Bot Fight Mode](https://developers.cloudflare.com/bots/get-started/bot-fight-mode/) is domain-wide and uncustomizable; Cloudflare says JavaScript Detections is automatically enabled and cannot be disabled for Bot Fight Mode customers. It is unsuitable for a firm zero-JavaScript guarantee without first testing deployed zone behavior.
- [Cloudflare Rate Limiting](https://developers.cloudflare.com/waf/rate-limiting-rules/) can limit request volume and may offer a challenge action depending on feature/plan, but counters can lag by seconds and availability/characteristics differ by plan. It cannot verify a human or replace app-level account/session protections.
- [Clearance cookies](https://developers.cloudflare.com/cloudflare-challenges/concepts/clearance/) represent completion of a client-side challenge. They are visitor/device bound and can pre-clear challenges; they are not a Turnstile Siteverify token and are not sufficient evidence for skipping application verification.

Repository inventory: last read-only deployment note records `botProtectionEnabled=false` and no site key, while Rust login enforces Turnstile when configured. No Cloudflare token/zone export is configured on this host; current account plan, active WAF rules, DNS proxying and Bot Fight/Managed Challenge status therefore remain unverified. No API credentials were read; no dashboard or edge settings were changed.
## Owner-only Cloudflare verification (read-only)

Public deployment inventory identifies `danayasa.com` as canonical origin and `www.danayasa.com` as alias. Local Nginx listens on public TLS for apex/`www`, trusts the maintained Cloudflare IPv4/IPv6 CIDR include, selects `CF-Connecting-IP`, forwards a rewritten client IP, and strips inbound client-IP headers. Read-only DNS resolves to Cloudflare addresses and a public GET returned `server: cloudflare`; neither observation proves proxy status or WAF policy.

The last deployment note records Cloudflare proxy enabled, TLS Full (strict), site setting `botProtectionEnabled=false` and an empty Turnstile site key. This is a dated historical observation, not current dashboard verification. A separate `danayasa.biz.id` Caddyfile exists; do not assume it is the active application zone. No Cloudflare dashboard/API credentials are available to the test host and no Cloudflare settings were changed.

Before reconsidering public Rust login, the zone owner must inspect and record, read-only:

| Check | Owner evidence needed | Safety purpose |
|---|---|---|
| Account and plan | Cloudflare account and current plan for the actual proxied `danayasa.com` zone; list feature availability for Bot Fight, custom rules, and Rate Limiting | WAF rule capabilities and counters vary by plan |
| DNS/proxy/TLS | Confirm apex and `www` A/AAAA/CNAME records are proxied, origin `danayasa.com.conf` is the active vhost, and SSL mode is Full (strict) | Exclude unproxied routes or direct-origin bypass |
| Login endpoints | Enumerate current public member/staff login, registration, and any Rust preview paths, methods and expected content types | Rule scope must not challenge unrelated app or JSON/API traffic |
| Security rule order | Record all custom rules, managed rules, Bot Fight/Super Bot Fight settings and Skip/Allow exceptions before/after login match | Avoid broad allow/skip or shadowed challenge rules |
| Rate limit | Record login-path expression, counting key/fields, period, threshold, action, mitigation duration and enforcement delay | Distinguish IP-only throttling from account-level resistance; account fields may not be supported on current plan |
| Challenge behavior | Establish exact Managed Challenge/Challenge Page behavior with JS disabled, accessibility tools and retry flow for ordinary form POSTs | Challenge page may run JS, require interaction, or disrupt body replay; Non-Interactive is explicitly JavaScript-based |
| Origin bypass | Confirm origin firewall permits only Cloudflare CIDRs and required operator access; verify CIDR include freshness/automation and test direct-origin Host spoofing from an external non-Cloudflare source | The global Nginx real-IP trust means any reachable trusted relay can supply an asserted address; origin bypass can evade edge controls |
| Turnstile state | Inspect widget hostnames, site key presence, botProtectionEnabled, kill-switch env status, and login/registration/checkout token verification paths | Do not infer active enforcement from CSP, a public 200, or old setting reads |
| Evidence and owner | Save screenshots/exported rule expressions, timestamp, zone id (redact account secrets) and named security approver | Make security policy reviewable and reversible |

Do not create, enable, edit, skip, reorder, or delete rules during this inspection. Provide the checklist results and current browser constraint to the application/security owner for a separate decision. Until that decision: Rust login remains loopback-only; existing production authentication and Turnstile settings remain untouched.

Primary references: [Cloudflare interstitial Challenge Pages](https://developers.cloudflare.com/cloudflare-challenges/challenge-types/challenge-pages/), [Custom rules](https://developers.cloudflare.com/waf/custom-rules/), [Rate limiting and plan availability](https://developers.cloudflare.com/waf/rate-limiting-rules/), [Bot Fight Mode limits](https://developers.cloudflare.com/bots/get-started/bot-fight-mode/), [Nginx real-IP module](https://nginx.org/en/docs/http/ngx_http_realip_module.html).

## Verification and production gate

Verified on fresh fixture databases with only synthetic accounts. Focused unit suites and build:

- `cargo test --manifest-path rust-api/Cargo.toml --lib browser_identity` — passed.
- `cargo test --manifest-path rust-api/Cargo.toml --lib sql_auth` — passed.
- `cargo build --manifest-path rust-api/Cargo.toml --bin identity_preview --bin webtopup-rust-api` — passed before the final SIGTERM registration adjustment; `cargo build --manifest-path rust-api/Cargo.toml --bin identity_preview` passed after that adjustment.
- Explicit ignored fixture integration on loopback PostgreSQL and dedicated Redis DB 1 — passed. Covered synthetic credential outcomes, configured TOTP challenge, device-slot replacement, refresh rotation/race, logout revocation, independent limiter buckets, Redis failure, bot-policy transition, browser-bound challenge encryption and Origin canonicalization.
- Chromium with JavaScript disabled tested login, TOTP, device replacement, logout and expired-access continuation (no account data exposed). Cookies were HttpOnly/SameSite; mobile/desktop had no horizontal overflow; no script elements. The expected continuation 401 was a console resource error.
- Chromium with JavaScript disabled verified login/logout over HTTPS through an ephemeral loopback Nginx proxy and self-signed localhost certificate. Cookies were `__Host-identity_*` with Secure, HttpOnly, Path=/ and SameSite=Lax; logout cleared credentials while retaining fresh anonymous CSRF. No scripts or browser console errors.
The HTTPS session test passed in Chromium with JavaScript disabled through an ephemeral loopback TLS proxy: `__Host-identity_*` cookies were Secure/HttpOnly/Path=/; SameSite=Lax. Logout cleared credentials while retaining a fresh anonymous CSRF cookie. Direct and wrapped SIGTERM controls subsequently exited 0 and removed fixtures; the prior wrapper exit 1 could not be reproduced. All preview DBs, Redis keys, credential reports, listeners and temporary TLS material were confirmed absent. Production routes, settings, sessions and data were not changed.
Production remains gated until the owner verifies the Cloudflare plan and active zone settings, chooses an accepted challenge/no-JS boundary, accepts residual distributed-account abuse and denial risks, and approves a staged deployment/rollback. Never route production traffic to `identity_preview` or disable Turnstile by assumption.
User decision: keep Rust login local-only until the owner verifies the Cloudflare plan and active zone rules. This preserves existing production login/Turnstile behavior and blocks deployment of the preview without configuration changes.

Primary sources checked during design:

- [Cloudflare Turnstile client rendering](https://developers.cloudflare.com/turnstile/get-started/client-side-rendering/): both implicit and explicit rendering load `api.js`; implicit rendering is not a no-JavaScript alternative.
- [OWASP Credential Stuffing Prevention](https://cheatsheetseries.owasp.org/cheatsheets/Credential_Stuffing_Prevention_Cheat_Sheet.html): recommend layered controls/MFA; IP throttles are evadable through distributed sources, CAPTCHA is imperfect, and multi-step forms alone only add friction.

## Final scope boundary

The preview is implemented; these tests do not authorize a production bot-policy change or cutover. Keep Turnstile enabled in production. No new member TOTP enrollment policy was added: configured member TOTP is challenged; members without configured TOTP follow existing SQL auth behavior. Staff login/enrollment, account settings, registration, password reset, checkout and public rollout remain out of this preview.

Required deterministic cases in an isolated fixture database:

- Login success; unknown/disabled/wrong-role account and wrong password generic failure; account change between verification and issuance denied.
- Pre-auth CSRF, cross-origin login/logout, missing/duplicate proof, spoofed Host/forwarded IP, expired challenge, oversized fields, and safe fixed redirects.
- OTP required means no ordinary session before verification; invalid/replayed/expired OTP and sixth attempt denied. Device limit includes challenge binding and concurrent/repeated replacement.
- Revoked/expired/policy-changed sessions fail admission; logout durably revokes; Redis/DB outage fails closed; all rate-limit buckets remain independent.
- Refresh concurrency/replay preserves existing SQL semantics and cannot resurrect a revoked session. Expired-access continuation does not disclose protected data or mutate on GET.
- Real browser with JavaScript disabled: navigation, all forms, back/reload, validation/retry, logout, cookie attributes, no script/Wasm assets, no secrets in URLs/page source/logs, responsive 390px/1440px layouts.
- Existing API JSON auth contracts remain unchanged. Cleanup only owned fixture records and temporary keys after tests.

Verification now completed against disposable fixture accounts. `cargo test --manifest-path rust-api/Cargo.toml --lib browser_identity`, `cargo test --manifest-path rust-api/Cargo.toml --lib sql_auth`, `cargo build --manifest-path rust-api/Cargo.toml --bin identity_preview --bin webtopup-rust-api`, and the ignored fixture integration `browser_identity::tests::isolated_member_lifecycle_and_security_matrix` passed. The integration exercised synthetic normal/disabled/staff/OTP/full-slot outcomes, generic credential errors, refresh rotation and race, durable logout/revocation, independent limiter buckets, Redis unavailable and policy change.
Chromium tested password login, configured TOTP challenge, device replacement and logout with JavaScript disabled. An invalid access credential returned the expected HTTP 401 continuation form without account email; its refresh form rotated the cookie. Cookie HttpOnly/SameSite, mobile and desktop no-overflow, and no script tags were verified. Expected 401 appeared as a Chromium console resource error in the continuation test; successful-page/form flows had no unexpected browser errors.
## Implementation command baseline

Existing project commands (run only against appropriate isolated fixtures):

```sh
cargo test --manifest-path rust-api/Cargo.toml --lib browser_identity
cargo test --manifest-path rust-api/Cargo.toml --lib sql_auth
cargo build --manifest-path rust-api/Cargo.toml --bin identity_preview --bin webtopup-rust-api
IDENTITY_FIXTURE_ADMIN_URL=<loopback PostgreSQL admin URL> IDENTITY_FIXTURE_REDIS_URL=<loopback isolated Redis URL> cargo test --manifest-path rust-api/Cargo.toml --lib browser_identity::tests::isolated_member_lifecycle_and_security_matrix -- --ignored
```

Fixture integration is ignored unless explicitly run and refuses non-loopback services. Preview launcher listens on loopback and requires the isolated migration fixture.
