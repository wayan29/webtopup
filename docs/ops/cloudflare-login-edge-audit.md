# Owner checklist: Cloudflare login-edge audit (read-only)

**Purpose:** verify the live Cloudflare boundary before reconsidering Rust member login. This is an inspection worksheet, not an instruction to enable a challenge or change production settings.

**Current decision:** keep Rust `identity_preview` local-only. The owner chose to retain the no-JavaScript app boundary. No Cloudflare/WAF/Turnstile configuration change is approved.

**Do not:** create/edit/enable/disable/reorder/skip/delete rules, change DNS proxy state, SSL mode, Bot Fight Mode, Turnstile or challenge passage; create API tokens; share secrets, site keys or customer credentials. If the dashboard prompts to save/apply, cancel.

## Read-only dashboard walk-through

1. Sign in using the zone owner's normal authenticated session. Open **Websites** and select **`danayasa.com`**. Do not infer the production zone from the separate `danayasa.biz.id` Caddyfile or `ai.danayasa.com` vhost.
2. **Overview / zone details:** record the displayed zone name, status (active/pending), account plan, and who owns security changes. Screenshot with account email/zone IDs redacted if needed.
3. **DNS → Records:** inspect `danayasa.com` and `www`. Record record type/name, proxy status (orange/gray cloud), and whether any additional A/AAAA/CNAME for these web hostnames are DNS-only. Do not copy origin IP values into chat/tickets. Also inspect CNAME targets only as needed to understand proxy chaining.
4. **SSL/TLS → Overview:** record current mode and compare with the deployment note's expected **Full (strict)**. Inspect edge redirect behavior read-only. Do not change certificate, mode, redirects, HSTS or TLS settings.
5. **Security → Events / Analytics:** select a read-only period and filter for `/api/v2/auth/member/login`, `/api/v2/auth/staff/login`, `/v2/auth/member/login`, `/v2/auth/staff/login`, `/login`, `/register`, and `/auth/*` as available. Record which paths were requested, action/service (WAF custom, rate-limit, Bot Fight, Managed Challenge, Turnstile), match rule, timestamp and aggregate counts. Exclude IPs, cookies, usernames, request bodies and tokens.
6. **Security → WAF → Custom rules:** inspect all expressions in order. Record rules that match the login/register paths, their actions, and any earlier Skip/Allow/Block rule which can shadow a later challenge. Do not edit or test by changing a live rule.
7. **Security → WAF → Rate limiting rules:** inspect matching path/method expressions, counting characteristics, period, threshold, mitigation duration, action, and plan limitations displayed by the dashboard. Note whether the counter is IP-only or uses a supported account/session field. Cloudflare documents counter propagation delays; do not treat an edge threshold as an exact limit or the application account bucket.
8. **Security → Settings → Bot traffic:** record Bot Fight Mode / Super Bot Fight Mode state and any Managed Challenge controls. Check whether the deployed feature injects JavaScript into HTML or can challenge API/mobile routes. Bot Fight Mode is domain-wide and cannot be customized through WAF Skip rules; do not enable it as an experiment.
9. **Turnstile dashboard:** inspect existing widget hostnames (do not reveal/copy site or secret keys), actions/hostname restrictions if configured, and whether any widget maps to the production host. A CSP allowance or presence of a script URL is not proof that server verification is enabled.
10. **Origin protection review:** compare the current DNS state with `/etc/nginx/conf.d/danayasa.com.conf` and `/etc/nginx/conf.d/cloudflare.conf`. Verify externally with the infrastructure owner whether the origin firewall allows only maintained Cloudflare source CIDRs plus a documented operator path. The local vhost uses `CF-Connecting-IP`; the global include trusts Cloudflare CIDRs for `X-Forwarded-For`. Do not publish origin IPs, and do not probe/bypass firewall controls from an unapproved host.

## Record findings (non-secret only)

```text
Audit date/time (UTC):
Auditing owner/role:
Zone name:
Zone status and plan:
Apex/www proxy state (yes/no/unknown):
TLS mode (yes/no/unknown):
Login/register endpoint paths observed:
Matching rules and actions (redacted expressions):
Rate limit characteristics/threshold/action (no IPs or account values):
Bot Fight / Super Bot Fight state:
Turnstile widget hostname present (yes/no/unknown; never copy keys):
Origin Cloudflare-CIDR-only firewall confirmed by owner (yes/no/unknown):
No-JavaScript challenge behavior verified on non-production host (yes/no/not tested):
Unexpected production login/registration paths or bypasses:
Owner approver for next decision:
Evidence artifact locations (screenshots redacted):
```

## Interpretation boundary

- DNS resolving to Cloudflare anycast IPs and `Server: cloudflare` on a public response show that the sampled request traversed Cloudflare; they do not reveal active WAF, plan, Bot Fight, Turnstile or rule-order settings.
- Cloudflare Managed Challenge is an interstitial for browser navigation. It may require interaction; Non-Interactive Challenge explicitly uses injected JavaScript. Do not assume an edge challenge can safely resume every form POST or is accessible to every user without testing on a non-production zone.
- Rate limiting is useful layered mitigation, not human verification. Cloudflare documents plan-dependent characteristics and possible counter delay. The local app limiter can also cause temporary targeted account denial, while low-volume distributed credential attacks can evade per-account limits.
- Cloudflare clearance is not a Turnstile Siteverify token. Keep application authentication and origin access controls; never skip them because the edge issued a cookie.
- If dashboard evidence is incomplete, conflicting or shows an origin-bypass path, record **unknown/blocking** and stop. Do not invent a configuration change.

## References

- [Cloudflare DNS proxy status](https://developers.cloudflare.com/dns/proxy-status/)
- [Cloudflare Custom Rules and order](https://developers.cloudflare.com/waf/custom-rules/)
- [Cloudflare Rate Limiting rules and plan availability](https://developers.cloudflare.com/waf/rate-limiting-rules/)
- [Cloudflare Interstitial Challenge Pages](https://developers.cloudflare.com/cloudflare-challenges/challenge-types/challenge-pages/)
- [Cloudflare Bot Fight Mode and limitations](https://developers.cloudflare.com/bots/get-started/bot-fight-mode/)
- [Cloudflare clearance semantics](https://developers.cloudflare.com/cloudflare-challenges/concepts/clearance/)
- [Nginx Real IP module](https://nginx.org/en/docs/http/ngx_http_realip_module.html)
