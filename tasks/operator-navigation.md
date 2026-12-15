# Operator → catalog navigation (read-only preview)

Implemented and browser-verified in the catalog-only loopback fixture.

- Product cards link to `/products?search=<URL-encoded operator name>` and preserve `category` when selected.
- Reuses existing parameterized product search (`name`, `code`, legacy `brand`); no new route, database write, purchase control or client JavaScript.
- Renderer tests verify encoded operator text and category retention. Chromium with JS disabled verified homepage/catalog to operator-filtered list, the fixture product match, and no console errors.
- Product-type detail remains behind visible status-filtered slug links; hidden products/types are not linked. Do not use the legacy broad product DTO.

## Fixture/process notes

Catalog uses `CatalogFixture`, with no users, passwords, bcrypt hashes, or sessions. Final verified cleanup left 0 `webtopup_ci_identity_*` DBs and 0 preview Redis keys.

Two prior supervised helper runs reported exit code 1 even though the child logged readiness and the service listener had stopped; fixture DBs remained and were inspected/removed. A later rebuilt direct-child run exited 0 and cleaned correctly. Browser work continued only on that run. This historical wrapper/process anomaly is noted, not attributed to server code without a reproduced cause.

Production routes, site data, Cloudflare/WAF/Turnstile settings, and `webtopup_ci_dashboard` were not modified. Rust login remains local-only pending the owner’s Cloudflare zone audit.
