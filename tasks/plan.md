# Plan: isolated Rust browser member identity

Status: approved for disposable preview implementation only. Task checklist: `tasks/todo.md`. Specification: `docs/project/SPEC-identity.md`. Production rollout and production anti-bot policy changes remain unapproved.

## Authorization boundary

The user retained zero browser JavaScript and requested continuation after the proposal. Proceed with planning an isolated preview; this is not approval for public rollout, removing production Turnstile, or accepting the proposed account-throttle denial-of-service tradeoff in production. Keep all existing routes and runtime configuration unchanged during planning.

## Source findings and reuse

- SQL auth currently belongs to the main binary (`src/main.rs`), not the library (`src/lib.rs`). `AppState` and `sql_auth` need a single shared library owner before a second binary can reuse them. Do not duplicate modules with `#[path]` in the preview or introduce a second auth store.
- `AppState` includes slider readiness, but its default can be used in the isolated auth binary; that binary must not invoke the production scheduler, managed-asset recovery or public/admin route router.
- Auth JSON handlers are wired in `routes/mod.rs:55-103`. `security.rs`, optional member admission, audit/deposit/report/vendor/payment/settings/team/user handlers also consume SQL auth types/helpers. Preserve their existing signatures or migrate all callers atomically. Rust LSP was unavailable in the preceding investigation; retry symbol references before exported changes and fall back to repository search only if unavailable.
- `issuance::issue` has three outcomes: installed session, pending OTP from login, or device selection. The current JSON envelopes are `Value`; HTML must not infer auth state from optional JSON keys.
- Refresh rotation stores predecessor recovery material, denies races for 5 seconds, allows recovery for up to 60 seconds, and durably revokes reused consumed refresh credentials. Preserve this behavior, including error commits.
- OTP seed consumption is encrypted and single-use. Ordinary member enrollment is not exposed by current staff-only factor handlers; tests may provision an encrypted synthetic member fixture directly, never imply a new enrollment feature exists.
- Existing migration runner is Node (`tools/postgres-migration/migrate.mjs`). It confirms disposable database names and checksums. It is evidence for fixture safeguards, not a Rust-only tool. New identity fixture tooling must be Rust; existing tooling is not removed in this slice.

## Implementation decisions

1. Separate `identity_preview` binary, loopback-only at 127.0.0.1:19011. Explicit database name `webtopup_ci_identity_<random>` and connected-target equality, no `.env` fallback or customer/dashboard database. Generate per-run test secrets; do not reuse deployed JWT/session/rotation keys.
2. Separate preview policy capability constructed only after isolated-target verification. Existing JSON login retains Turnstile checks before shared credential verification. Preview uses the proposed no-script limiter profile and refuses an effective Turnstile-required policy rather than turning it off. No general-purpose public bot-policy bypass flag.
3. Shared application outcomes: `LoginOutcome::Authenticated(SessionEnvelope)`, `TwoFactorRequired(LoginChallenge)`, `DeviceSelectionRequired(DeviceChallenge)`. Typed envelopes hold access/refresh/recovery credentials and existing public user/session DTOs. Preserve the exact JSON serialization for existing consumers, including optional outcome fields and device summaries; no second JSON-to-type parser in HTML.
4. Typed operations for password login, OTP completion, device selection, refresh and logout. JSON transport retains proxy validation; HTML transport supplies validated member audience and security context after its own boundary checks. User/session locking, audit events, expiry, slot limits and replay transactions remain in the shared operations.
5. Anonymous and pending challenge cookies reference bounded server-side Redis records with five-minute pending challenge TTL. Only pending challenge records hold encrypted/sensitive challenge material; device/OTP pages are not authenticated account pages. Limit pending records globally and per browser; credential proof cannot be transferred through URLs or hidden bearer fields.
6. MAC-bound CSRF hidden proofs use distinct purposes and browser secret, with sid or pending handle binding after login. Do not bind ordinary forms to a refresh generation: that would make safe multi-tab continuation impossible. Bound proof lifetime is 30 minutes; rotate browser CSRF secret when crossing anonymous/challenge/authenticated boundaries.
7. All forms use bounded URL-encoded parsing, duplicate field rejection, no password echo, canonical origin/Host checks, no-store and no-script CSP. No API route is newly exposed by the preview.
8. Login/OTP/device buckets: 10 attempts/15 minutes, block 15 minutes; independent IP and normalized-account or challenge HMAC keys. Refresh retains 300/IP and 30/credential per 15 minutes. Count applicable buckets atomically and fail closed. Password admission uses a bounded immediate permit acquisition, not an unbounded waiter queue. Preserve current JSON login timing behavior.
9. Access cookies expire logically at JWT expiry; browser receives a continuation form without protected data and POST rotates credentials. Rotation race returns a safe retry form without clearing newer cookies; terminal invalid/revoked credentials require login. Logout revokes before success. No GET mutation or background refresh.

## Dependency order and checkpoints

A. Shared auth extraction and JSON contract proof → B. isolated fixture lifecycle and binary → C. complete password login/account/continuation/logout flow → D. OTP/device challenge flow → E. security matrix and browser proof.

A and B may be designed independently, but shared code is integrated by one owner. C depends on A/B. D depends on C's browser context and typed outcomes. E verifies the entire requested member slice. No intermediate phase is reported as a complete member login feature.

## Proof commands to establish during implementation

```sh
cargo test --manifest-path rust-api/Cargo.toml --bin webtopup-rust-api sql_auth
cargo build --manifest-path rust-api/Cargo.toml --bins
```

After shared ownership moves SQL auth to the library, move—not duplicate—its focused tests:

```sh
cargo test --manifest-path rust-api/Cargo.toml --lib sql_auth
cargo test --manifest-path rust-api/Cargo.toml --test browser_identity -- --test-threads=1
cargo run --manifest-path rust-api/Cargo.toml --bin identity_preview
```

The last two targets do not exist yet; they are planned deliverables, not commands claimed run. Integration tests must take an explicit isolated-fixture opt-in and refuse all other targets. Browser verification uses actual Chromium with JavaScript disabled at 390 and 1440 pixels; tooling language must be reported honestly, not counted as Rust application logic.

## Risks and release exclusions

- Shared auth extraction affects privileged API consumers: freeze wire behavior and verify existing JSON admission before HTML work.
- Account throttling can deny legitimate logins temporarily; distributed low-volume attacks remain possible. Preview proof demonstrates enforcement only, not Turnstile equivalence.
- Cross-tab credential rotation and failed responses can lose cookies: retain existing race/recovery semantics and exercise lost-response and logout races.
- Cookie namespace alone does not isolate trust: require unique secrets and a disposable DB, and verify production API rejects preview credentials.
## Latest verification result

- Rust focused `browser_identity` and `sql_auth` tests, fixture integration, and builds for `identity_preview` plus `webtopup-rust-api` passed.
- JavaScript-disabled Chromium verified password/TOTP/device/logout, expired-access continuation, and HTTPS login/logout over a temporary loopback TLS proxy. Browser-observed cookies used the `__Host-` prefix with Secure, HttpOnly, Path=/, SameSite=Lax. Logout cleared credential cookies and retained an anonymous CSRF cookie.
- Direct-child preview SIGTERM run exited 0 and removed its owned fixture. The supervised TLS-preview wrapper reported exit 1 despite successful HTTP login/logout; the cause was not reproduced with direct-child shutdown. All TLS fixture DBs, Redis keys, reports, listeners and temporary certificate/proxy files were verified removed.

## Production decision gate

No production routing/config/session/data changes. Keep existing Turnstile active. Approval remains required for a zero-JavaScript anti-automation policy and explicit acceptance of distributed-attack and targeted-denial risks before any public rollout.
