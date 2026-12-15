 # Catalog product-type detail preview: completed verification

Status: implemented and verified in a fixture-owned loopback `homepage_preview`; production routes/data were not changed.

## Recovery

- During an earlier edit, `rust-api/src/homepage_preview.rs` was accidentally emptied. The exact prior file snapshot was recovered from the session change journal, restored, and the existing product, transaction, and new renderer tests passed.
- `homepage_preview` does not accept `DATABASE_URL` or an existing database based on its name. Startup requires explicit fixture-admin PostgreSQL and Redis URLs; `CatalogFixture::create` validates both as loopback services and creates a fresh random database and Redis namespace owned by that process.
- The preview seeds only synthetic catalog data into its owned database and scopes transaction-lookup rate-limit keys to its owned Redis namespace. It awaits cleanup of that exact database and namespace on shutdown; it never scans or cleans a shared namespace.

## Detail projection

- `/products/types/{identifier}` resolves a bounded UUID or slug against `catalog_product_types`.
- SQL selects explicit public fields only, using the existing `status AND parents_visible` visibility rule. Description goes through the same shared sanitizer as public product-type JSON.
- Product cards link only when joined type is visible. Legacy products without a type have no detail link.
The catalog-only launcher now uses `CatalogFixture::create`, which creates a fresh guarded DB, applies migrations, and seeds only synthetic catalog rows. It does not create accounts, bcrypt hashes, sessions, or read the dashboard DB. Auth-free behavior and cleanup are verified.
- No image routes, outbound requests, JS/Wasm or mutations are introduced.

## Verification

- Product-type-detail renderer, product list, shared sanitizer, database guard, preview binary test compilation and build passed.
- Explicit ignored catalog integration passed: UUID/slug resolution, hidden/not-found 404, sanitized output, and sensitive product fields absent. The integration seeds its own catalog rows in `CatalogFixture` and cleans on completion.
- Chromium with JavaScript disabled navigated `/products` → visible detail; tested expected text, sanitizer, omitted validation/vendor/cost/tier/image fields, no purchase action, and no overflow at 390px/1440px.
- Hidden type returned generic 404. No page exceptions; Chromium logs the expected resource-status error for this 404.
- SIGTERM returned 0. Final cleanup removed catalog-only fixture databases, matching Redis keys, and listeners; verification observed no accounts/sessions in the catalog-only fixture before deletion.

Production identity remains local-only pending owner verification of Cloudflare plan and active zone rules. No edge or production config changes.

## Public product-type index preview: completed

- Added read-only `/product-types` with visible category/operator filters, bounded type results, escaped detail links, and honest empty state. Uses `status AND parents_visible`; no purchase/mutation route or JavaScript.
- Verification: renderer tests passed; ignored catalog fixture contract passed for visible/hidden types and combined filters; JS-disabled Chromium verified HTTP 200, GET filter navigation, no console errors and no mobile overflow. Build and cleanup checks passed; existing fixture DB inventory remained at its baseline.
- Capability detail: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Fifth vertical slice.



## Homepage public slider projection: completed

- Homepage preview reads the active public slider set (maximum eight), retains name/link only, and discards image URLs. Internal links use strict validation; external, protocol-relative, backslash, control-character, malformed-percent, and dot-segment paths render as text.
- Fixture and renderer tests verify active/disabled visibility, no images, preserved safe local query link, and rejection of unsafe link forms. JavaScript-disabled Chromium at 390px and 1440px confirmed the fixture local link works, no unsafe anchors/errors/overflow; shutdown exited 0 and cleanup returned DB inventory to baseline.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Homepage public slider projection and link validation.

## Homepage slider URL validation hardening: completed

- Replaced slash-prefix-only anchor decision with strict preview-local path validation matching the shared slider mutation policy’s internal-link constraints: reject `//`, backslashes, controls, malformed escapes, encoded slash/backslash/dot, and dot segments. Only safe internal paths are links; other values remain text.
- Regression test failed on a backslash path before the fix and passes now; safe local link test, preview build, and JS-disabled Chromium passed. No production routes or settings changed.

## Public article index preview: completed

- Added read-only `/articles`, listing published title/excerpt/category only (newest-first, max 50). Text is escaped; article HTML and images are omitted. Published titles link to the allowlist-sanitized article detail page.
- Index/detail renderer and fixture integration tests pass for published-only visibility, draft omission/404, escaped metadata, safe HTML allowlist, and image/content omission. Chromium with JavaScript disabled at 390px/1440px verified navigation and no image/script requests or overflow; expected console 404 status on draft route only. Preview cleanup returned DB count to baseline; no Redis keys/listener remained.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public article index and detail.

## Active flash sale preview: completed

- Added `/flash-sales` with active-window, available-stock, visible-catalog filtering; displays only sale/product names, basic price and shared-calculation offer price. No stock counts, tier pricing, images, or purchase controls.
- Fixture integration verified active, future, sold-out, and invalid-parent filtering plus exact percentage price. Renderer tests/build passed; JS-disabled Chromium at 390px/1440px verified no console errors, image/script requests, or overflow. Preview exited 0 and fixture inventory remained at the ten-DB baseline.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Active flash sale preview.

## Public payment category preview: completed

- Added `/payment-categories`, active categories only in public sort order, capped at 100. Only name/icon are displayed; no payment methods or account details are loaded.
- Renderer test, fixture integration, and preview build passed. JS-disabled Chromium at 390px/1440px verified active/inactive visibility, no images/scripts/errors/overflow. SIGTERM exited 0; identity DB count returned to ten, no fixture Redis keys or listener remained.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public payment category list.

## Public reward preview: completed

- Added `/rewards` with active rewards only, sorted by required points and capped at 100. Shows escaped name/description/category/points, links to active-only `/rewards/{id}`, and omits stock, image URL, and redemption actions.
- Fixture integration verifies active/inactive visibility, detail-only active ID, inactive/missing 404, and field omissions; renderer tests/build passed. JS-disabled Chromium at 390px/1440px verified index → detail, no image/script requests or overflow; only the expected 404 console status was observed. Cleanup returned DB count to ten with no Redis/listener.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public reward index.

## Public reward detail: completed

- Added `/rewards/{id}`: canonical positive numeric ID, active-only read projection of name/description/category/points; generic 404 for inactive, malformed, and missing IDs. Metadata escaped; image and stock fields omitted; no redemption action.
- Renderer and fixture integration verified active detail and inactive/missing 404. JS-disabled Chromium at 390px/1440px verified index-to-detail and no image/script requests or overflow. Expected console 404 status only; fixture DB count stayed ten, no Redis keys/listener.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public reward detail.

## Homepage preview navigation: completed

- Added six accessible standard links from the Rust homepage to catalog, product types, articles, flash sales, payment categories, and rewards.
- Renderer regression and JS-disabled Chromium at 390px/1440px verified each link and HTTP 200 route, with no console errors or overflow. Preview exited cleanly; DB inventory returned to ten with no Redis keys/listener.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Preview navigation links.

## Reward claim exposure assessment: completed (no remediation applied)

- `/v2/rewards/sql/claim` still accepts caller-supplied `userRef` without Rust auth middleware; wallet code checks member role/balance/stock and serializes/idempotently fences writes, but a claim key does not authenticate the caller.
- Read-only host evidence: Rust listener is bound to `127.0.0.1:9010`; UFW default-deny INPUT has no 9010 rule; gateway exposes no claim proxy route. Network exposure was not observed. Local-process/future-config exposure remains a trust risk.
- No claim endpoint was called and no reward/user/points data was changed. No route, service, firewall, or runtime configuration was modified. Require a reviewed authenticated-member contract before any browser redemption or exposure change.
- Capability analysis: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Reward claim current deployment reachability assessment.

## Public operator detail preview: completed

- Homepage operator cards link to `/operators/{slug}`. Detail uses active-operator/visible-category filtering and only renders the existing public card fields: name, icon, and category. No validation settings, server options, instruction image, products, or purchase actions.
- Renderer and fixture integration passed for escaping, visible/missing detail, and sensitive configuration omission. JavaScript-disabled Chromium at 390px/1440px verified card-to-detail navigation with no scripts, image requests, console errors, or overflow.
- Preview SIGTERM exited 0; database inventory returned to ten with no Redis keys/listener. No production change. Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public operator detail.

## Public operator directory preview: completed

- Added `/operators` with active operators, visible categories, public ordering, a 500-item cap, and category slug filter. Displays only name/icon/category; detail links preserve selected category and do not expose validation configuration.
- Renderer and fixture tests passed for escaping, visible operators, category filtering, and detail links. JS-disabled Chromium at 390px/1440px verified directory → filter → detail, with no hidden settings, scripts, images, console errors, or overflow.
- Preview exited 0; fixture DB inventory returned to ten with no Redis keys/listener. No production changes. Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public operator directory.

## Operator directory invalid filter fix: completed

- Unknown category slugs no longer silently remove the filter and show all operators. They remain invalid selected state, produce no operator rows, and show an explicit category-not-found message; valid category filtering is unchanged.
- Fixture regression reproduced the prior broadening and now passes. JavaScript-disabled Chromium at 390px/1440px verified valid filtering and invalid-filter non-broadening, no console errors or overflow. No production changes.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Operator directory invalid-filter behavior.

## Public footer settings preview: completed

- Homepage reads only public-allowlisted footer text, terms URL, and privacy URL through a single revisioned settings snapshot. Text is escaped; safe internal links are clickable, external URLs remain non-clickable text.
- Renderer and fixture integration passed. JavaScript-disabled Chromium at 390px/1440px verified escaped copy, internal terms link, external privacy text, no console errors, and no overflow. Preview cleanup returned DB inventory to ten with no Redis keys/listener.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Public footer settings on homepage preview.

## Homepage slider presentation polish: completed

- Active slider text list now has spacing, long-title wrapping, underlined links, and visible keyboard focus; link validation and no-image policy are unchanged.
- Slider renderer/safety tests and preview build pass. Chromium verified the safe local slider link; no horizontal overflow at tested widths after the operator search-row fix. Preview cleanup left no fixture DB, Redis keys, or listener.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Homepage slider presentation polish.

## Homepage keyboard navigation audit: completed

- Chromium with JavaScript disabled tabbed through homepage links; slider focus shows a visible 2px accent outline and the local promo href is correct. Other anchors retain the browser focus ring.
- Initial audit found a 320px overflow in the separate operator search row; the fix is recorded below. Chromium with JavaScript disabled now reports no horizontal overflow at 320/360/390/768/1024/1440px. Preview exited 0; DB count ten, no Redis keys/listener.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Keyboard navigation audit.

## Homepage search row 320px overflow fix: completed

- Added `.search-row{min-width:0}` and fixed the button flex basis so the search input shrinks within the panel.
- CSS regression failed before the rule and passed afterward. JavaScript-disabled Chromium verified no horizontal overflow at 320, 360, 390, 768, 1024, and 1440px; HTTP 200 and no console errors. Preview exited 0 and fixtures cleaned.
- Capability map: `docs/project/RUST_REWRITE_CAPABILITY_MAP.md`, Homepage search row 320px overflow fix.
