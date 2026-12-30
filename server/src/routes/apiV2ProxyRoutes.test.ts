import test from 'node:test';
import assert from 'node:assert/strict';
import Fastify from 'fastify';
import cookie from '@fastify/cookie';
import jwt from 'jsonwebtoken';
import {
    CRITICAL_IDEMPOTENT_ROUTE_PATTERNS,
    isCriticalIdempotentMutation,
    normalizeGatewayIdempotencyKey,
    requireCriticalIdempotencyKey,
    credentialResponseRequiresCookies,
    requireRefreshCookies,
} from './apiV2ProxyRoutes';
import apiV2ProxyRoutes from './apiV2ProxyRoutes';
import { REFRESH_COOKIE, RECOVERY_COOKIE } from '../utils/authCookies';
test('critical idempotency contract recognizes giveaway POST routes only', () => {
    assert.equal(CRITICAL_IDEMPOTENT_ROUTE_PATTERNS.has('/vouchers/giveaways'), true);
    assert.equal(CRITICAL_IDEMPOTENT_ROUTE_PATTERNS.has('/api/v2/vouchers/giveaways'), true);
    assert.equal(
        isCriticalIdempotentMutation({
            method: 'POST',
            url: '/vouchers/giveaways',
            routeOptions: { url: '/vouchers/giveaways' },
        } as never),
        true,
    );
    assert.equal(
        isCriticalIdempotentMutation({
            method: 'GET',
            url: '/vouchers/giveaways',
            routeOptions: { url: '/vouchers/giveaways' },
        } as never),
        false,
    );
});

test('gateway idempotency key normalization is bounded and rejects duplicates', async () => {
    assert.equal(normalizeGatewayIdempotencyKey('  giveaway-2026-01  '), 'giveaway-2026-01');
    assert.equal(normalizeGatewayIdempotencyKey('short'), null);
    assert.equal(normalizeGatewayIdempotencyKey('invalid key'), null);
    assert.equal(normalizeGatewayIdempotencyKey('a'.repeat(129)), null);

    const missingRequest = {
        method: 'POST',
        url: '/vouchers/giveaways',
        routeOptions: { url: '/vouchers/giveaways' },
        headers: {},
    };
    const missingReply = {
        statusCode: 0,
        body: undefined as unknown,
        status(code: number) { this.statusCode = code; return this; },
        send(body: unknown) { this.body = body; return this; },
    };
    await requireCriticalIdempotencyKey(missingRequest as never, missingReply as never);
    assert.equal(missingReply.statusCode, 400);
    assert.equal((missingReply.body as { error?: { code?: string } })?.error?.code, 'IDEMPOTENCY_KEY_REQUIRED');

    const duplicateRequest = {
        method: 'POST',
        url: '/vouchers/giveaways',
        routeOptions: { url: '/vouchers/giveaways' },
        headers: { 'idempotency-key': ['giveaway-2026-01', 'giveaway-2026-01'] },
    };
    const duplicateReply = {
        statusCode: 0,
        status(code: number) { this.statusCode = code; return this; },
        send() { return this; },
    };
    await requireCriticalIdempotencyKey(duplicateRequest as never, duplicateReply as never);
    assert.equal(duplicateReply.statusCode, 400);

    const validRequest = {
        method: 'POST',
        url: '/vouchers/giveaways',
        routeOptions: { url: '/vouchers/giveaways' },
        headers: { 'idempotency-key': ' giveaway-2026-01 ' },
    };
    await requireCriticalIdempotencyKey(validRequest as never, duplicateReply as never);
    assert.equal(validRequest.headers['idempotency-key'], 'giveaway-2026-01');
});

test('device selection challenge never installs credentials or accepts mixed envelopes', () => {
    const challenge = {
        requiresDeviceSelection: true,
        challengeToken: 'signed-device-selection-challenge',
        sessions: [{ sessionId: 'session-a' }, { sessionId: 'session-b' }],
    };
    assert.equal(credentialResponseRequiresCookies(challenge), false);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, accessToken: 'unexpected' }), true);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, refreshToken: 'unexpected' }), true);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, challengeToken: '' }), true);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, sessions: [] }), true);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, sessions: [{ deviceLabel: 'missing-id' }] }), true);
});

test('canonical Rust 2FA challenge reaches login without cookies; mixed envelopes fail closed', () => {
    const challenge = { requiresTwoFactor: true, challengeToken: 'signed-2fa-login-challenge' };
    const legacy = { ...challenge, message: 'Two-factor verification required' };
    assert.equal(credentialResponseRequiresCookies(challenge), false);
    assert.equal(credentialResponseRequiresCookies(legacy), false);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, accessToken: 'unexpected' }), true);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, refreshToken: 'unexpected' }), true);
    assert.equal(credentialResponseRequiresCookies({ ...challenge, challengeToken: '' }), true);
    assert.equal(credentialResponseRequiresCookies({ challengeToken: 'signed-2fa-login-challenge' }), true);
    assert.equal(credentialResponseRequiresCookies({ requiresTwoFactor: true }), true);
});

test('session presence forwards sanitized cookie markers to Rust and rejects spoofed headers', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    process.env.API_V2_PROXY_SECRET = 'session-presence-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    const forwarded: Array<{ url: string; headers: Headers }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const headers = new Headers(init?.headers);
        forwarded.push({ url: String(input), headers });
        return new Response(JSON.stringify({
            hasSession: headers.get('x-webtopup-refresh-cookie-present') === '1'
                && headers.get('x-webtopup-recovery-cookie-present') === '1',
        }), {
            status: 200,
            headers: { 'content-type': 'application/json', 'cache-control': 'no-store' },
        });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, { prefix: '/api/v2' });

    const paired = await app.inject({
        method: 'GET',
        url: '/api/v2/auth/session-presence',
        headers: {
            cookie: `${REFRESH_COOKIE}=raw-refresh-secret; ${RECOVERY_COOKIE}=raw-recovery-secret; unrelated=not-forwarded`,
            'sec-fetch-site': 'same-origin',
        },
    });
    assert.equal(paired.statusCode, 200);
    assert.deepEqual(paired.json(), { hasSession: true });
    assert.equal(paired.headers['cache-control'], 'no-store');
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/auth/session-presence');
    assert.equal(forwarded[0].headers.has('cookie'), false);
    assert.equal(forwarded[0].headers.get('x-webtopup-refresh-cookie-present'), '1');
    assert.equal(forwarded[0].headers.get('x-webtopup-recovery-cookie-present'), '1');
    assert.equal([...forwarded[0].headers.values()].some((value) => value.includes('raw-refresh-secret') || value.includes('raw-recovery-secret') || value.includes('not-forwarded')), false);

    const missing = await app.inject({
        method: 'GET',
        url: '/api/v2/auth/session-presence',
        headers: {
            'x-webtopup-refresh-cookie-present': '1',
            'x-webtopup-recovery-cookie-present': '1',
        },
    });
    assert.equal(missing.statusCode, 200);
    assert.deepEqual(missing.json(), { hasSession: false });
    assert.equal(forwarded[1].headers.has('x-webtopup-refresh-cookie-present'), false);
    assert.equal(forwarded[1].headers.has('x-webtopup-recovery-cookie-present'), false);

    const crossSite = await app.inject({
        method: 'GET',
        url: '/api/v2/auth/session-presence',
        headers: { 'sec-fetch-site': 'cross-site' },
    });
    assert.equal(crossSite.statusCode, 403);
    assert.equal(forwarded.length, 2);
});
test('2FA setup forwards the generated QR payload from Rust unchanged', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    process.env.API_V2_PROXY_SECRET = 'two-factor-qr-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    const payload = {
        secret: 'JBSWY3DPEHPK3PXP',
        otpauthUrl: 'otpauth://totp/PPOB%20Admin:test%40example.test?secret=JBSWY3DPEHPK3PXP&issuer=PPOB%20Admin',
        qrCodeDataUrl: 'data:image/png;base64,generated-by-rust',
    };
    const forwarded: Array<{ url: string; headers: Headers }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const headers = new Headers(init?.headers);
        if (url.endsWith('/v2/internal/auth/admit')) {
            return new Response(JSON.stringify({
                user: { id: '12345678-1234-4234-8234-123456789abc', email: 'staff@example.test', role: 'admin', permissions: [] },
                sessionId: '12345678-1234-4234-8234-123456789abd',
                admissionKind: 'ordinary',
            }), { status: 200, headers: { 'content-type': 'application/json' } });
        }
        forwarded.push({ url, headers });
        return new Response(JSON.stringify(payload), {
            status: 200,
            headers: { 'content-type': 'application/json', 'cache-control': 'no-store' },
        });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, {
        prefix: '/api/v2',
        authRateLimit: async () => undefined,
    });

    const response = await app.inject({
        method: 'POST',
        url: '/api/v2/auth/2fa/setup',
        headers: {
            authorization: 'Bearer test-access-token',
            origin: 'http://localhost:9006',
            'content-type': 'application/json',
        },
        payload: {},
    });
    assert.equal(response.statusCode, 200);
    assert.deepEqual(response.json(), payload);
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/auth/2fa/setup');
    assert.equal(forwarded[0].headers.has('cookie'), false);
    assert.equal(forwarded[0].headers.get('x-api-v2-proxy-secret'), 'two-factor-qr-gateway-secret-for-test');
});
test('single-setting update denial is forwarded to Rust after the gateway permission check', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    process.env.API_V2_PROXY_SECRET = 'settings-single-update-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    let admissionPermissions = ['manageSettings'];
    const forwarded: Array<{ url: string; headers: Headers }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v2/internal/auth/admit')) {
            return new Response(JSON.stringify({
                user: { id: '12345678-1234-4234-8234-123456789abc', email: 'staff@example.test', role: 'admin', permissions: admissionPermissions },
                sessionId: '12345678-1234-4234-8234-123456789abd',
                admissionKind: 'ordinary',
            }), { status: 200, headers: { 'content-type': 'application/json' } });
        }
        forwarded.push({ url, headers: new Headers(init?.headers) });
        return new Response(JSON.stringify({
            message: 'Mutasi single-setting dinonaktifkan; gunakan bulk update ber-revisi',
            error: {
                code: 'SETTINGS_SINGLE_MUTATION_DISABLED',
                message: 'Mutasi single-setting dinonaktifkan; gunakan bulk update ber-revisi',
            },
        }), { status: 405, headers: { 'content-type': 'application/json' } });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, { prefix: '/api/v2', authRateLimit: async () => undefined });

    const headers = {
        authorization: 'Bearer test-access-token',
        origin: 'http://localhost:9006',
        'content-type': 'application/json',
    };
    const response = await app.inject({
        method: 'PUT',
        url: '/api/v2/settings/admin/siteName',
        headers,
        payload: { value: 'ignored' },
    });
    assert.equal(response.statusCode, 405);
    assert.equal(response.json().error.code, 'SETTINGS_SINGLE_MUTATION_DISABLED');
    assert.equal(forwarded.length, 1);
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/settings/admin/siteName');
    assert.equal(forwarded[0].headers.get('x-api-v2-proxy-secret'), 'settings-single-update-gateway-secret-for-test');
    assert.equal(JSON.parse(forwarded[0].headers.get('x-webtopup-user-permissions') ?? '{}').manageSettings, true);

    admissionPermissions = [];
    const forbidden = await app.inject({ method: 'PUT', url: '/api/v2/settings/admin/siteName', headers, payload: { value: 'ignored' } });
    assert.equal(forbidden.statusCode, 403);
    assert.equal(forwarded.length, 1);
});
test('legacy slider reorder denial comes from Rust and keeps manageSettings gateway guard', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    process.env.API_V2_PROXY_SECRET = 'legacy-slider-reorder-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    let admissionPermissions = ['manageSettings'];
    const forwarded: Array<{ url: string; headers: Headers }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v2/internal/auth/admit')) {
            return new Response(JSON.stringify({
                user: { id: '12345678-1234-4234-8234-123456789abc', email: 'staff@example.test', role: 'admin', permissions: admissionPermissions },
                sessionId: '12345678-1234-4234-8234-123456789abd',
                admissionKind: 'ordinary',
            }), { status: 200, headers: { 'content-type': 'application/json' } });
        }
        forwarded.push({ url, headers: new Headers(init?.headers) });
        return new Response(JSON.stringify({
            message: 'Urutan slider lama tidak tersedia',
            error: {
                code: 'SLIDER_LEGACY_REORDER_DISABLED',
                message: 'Urutan slider lama tidak tersedia',
            },
        }), { status: 405, headers: { 'content-type': 'application/json' } });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, { prefix: '/api/v2', authRateLimit: async () => undefined });

    const headers = {
        authorization: 'Bearer test-access-token',
        origin: 'http://localhost:9006',
        'content-type': 'application/json',
    };
    const response = await app.inject({
        method: 'PUT',
        url: '/api/v2/sliders/admin/sort-order',
        headers,
        payload: { sliders: [] },
    });
    assert.equal(response.statusCode, 405);
    assert.equal(response.json().error.code, 'SLIDER_LEGACY_REORDER_DISABLED');
    assert.equal(forwarded.length, 1);
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/sliders/admin/sort-order');
    assert.equal(forwarded[0].headers.get('x-api-v2-proxy-secret'), 'legacy-slider-reorder-gateway-secret-for-test');
    assert.equal(JSON.parse(forwarded[0].headers.get('x-webtopup-user-permissions') ?? '{}').manageSettings, true);

    admissionPermissions = [];
    const forbidden = await app.inject({ method: 'PUT', url: '/api/v2/sliders/admin/sort-order', headers, payload: { sliders: [] } });
    assert.equal(forbidden.statusCode, 403);
    assert.equal(forwarded.length, 1);
});
test('slider hard-delete denial comes from Rust and retains the gateway permission check', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    process.env.API_V2_PROXY_SECRET = 'slider-hard-delete-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    let admissionPermissions = ['manageSettings'];
    const forwarded: Array<{ url: string; headers: Headers }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v2/internal/auth/admit')) {
            return new Response(JSON.stringify({
                user: { id: '12345678-1234-4234-8234-123456789abc', email: 'staff@example.test', role: 'admin', permissions: admissionPermissions },
                sessionId: '12345678-1234-4234-8234-123456789abd',
                admissionKind: 'ordinary',
            }), { status: 200, headers: { 'content-type': 'application/json' } });
        }
        forwarded.push({ url, headers: new Headers(init?.headers) });
        return new Response(JSON.stringify({
            message: 'Penghapusan permanen slider tidak tersedia',
            error: {
                code: 'SLIDER_HARD_DELETE_DISABLED',
                message: 'Penghapusan permanen slider tidak tersedia',
            },
        }), { status: 405, headers: { 'content-type': 'application/json' } });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, { prefix: '/api/v2', authRateLimit: async () => undefined });

    const headers = {
        authorization: 'Bearer test-access-token',
        origin: 'http://localhost:9006',
    };
    const response = await app.inject({
        method: 'DELETE',
        url: '/api/v2/sliders/admin/12345678-1234-4234-8234-123456789abc',
        headers,
    });
    assert.equal(response.statusCode, 405);
    assert.equal(response.json().error.code, 'SLIDER_HARD_DELETE_DISABLED');
    assert.equal(forwarded.length, 1);
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/sliders/admin/12345678-1234-4234-8234-123456789abc');
    assert.equal(forwarded[0].headers.get('x-api-v2-proxy-secret'), 'slider-hard-delete-gateway-secret-for-test');
    assert.equal(JSON.parse(forwarded[0].headers.get('x-webtopup-user-permissions') ?? '{}').manageSettings, true);

    admissionPermissions = [];
    const forbidden = await app.inject({
        method: 'DELETE',
        url: '/api/v2/sliders/admin/12345678-1234-4234-8234-123456789abc',
        headers,
    });
    assert.equal(forbidden.statusCode, 403);
    assert.equal(forwarded.length, 1);
});
test('step-up gateway forwards actionGroup unchanged for Rust validation', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    const originalOrigins = process.env.CORS_ORIGINS;
    process.env.API_V2_PROXY_SECRET = 'step-up-forwarding-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    process.env.CORS_ORIGINS = 'http://localhost:9006';
    const forwarded: Array<{ url: string; headers: Headers; body: unknown }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const headers = new Headers(init?.headers);
        if (url.endsWith('/v2/internal/auth/admit')) {
            return new Response(JSON.stringify({
                user: { id: '12345678-1234-4234-8234-123456789abc', email: 'staff@example.test', role: 'admin', permissions: [] },
                sessionId: '12345678-1234-4234-8234-123456789abd',
                admissionKind: 'ordinary',
            }), { status: 200, headers: { 'content-type': 'application/json' } });
        }
        const body = typeof init?.body === 'string' ? JSON.parse(init.body) : undefined;
        forwarded.push({ url, headers, body });
        return new Response(JSON.stringify({ error: { code: 'AUTH_STEP_UP_INVALID', message: 'Invalid action group' } }), {
            status: 400,
            headers: { 'content-type': 'application/json' },
        });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
        if (originalOrigins === undefined) delete process.env.CORS_ORIGINS;
        else process.env.CORS_ORIGINS = originalOrigins;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, { prefix: '/api/v2', authRateLimit: async () => undefined });

    const response = await app.inject({
        method: 'POST',
        url: '/api/v2/auth/step-up',
        headers: {
            authorization: 'Bearer test-access-token',
            origin: 'http://localhost:9006',
            'content-type': 'application/json',
            'x-step-up-token': 'untrusted-browser-grant',
            'x-step-up-group': 'finance.refund',
            'x-webtopup-step-up-token': 'forged-trusted-grant',
            'x-webtopup-step-up-group': 'finance.refund',
        },
        payload: { password: 'test-password', otp: '123456', actionGroup: ' unknown-group ' },
    });

    assert.equal(response.statusCode, 400);
    assert.equal(response.json().error.code, 'AUTH_STEP_UP_INVALID');
    assert.equal(forwarded.length, 1);
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/auth/step-up');
    assert.deepEqual(forwarded[0].body, {
        password: 'test-password',
        otp: '123456',
        actionGroup: ' unknown-group ',
    });
    for (const header of ['x-step-up-token', 'x-step-up-group', 'x-webtopup-step-up-token', 'x-webtopup-step-up-group']) {
        assert.equal(forwarded[0].headers.has(header), false, header);
    }
});

test('transaction export requires session-bound sensitive step-up in the Bun fallback', async (t) => {
    const originalFetch = globalThis.fetch;
    const originalSecret = process.env.API_V2_PROXY_SECRET;
    const originalUpstream = process.env.API_V2_UPSTREAM_URL;
    const originalOrigins = process.env.CORS_ORIGINS;
    const originalJwtSecret = process.env.JWT_SECRET;
    const jwtSecret = 'transaction-export-step-up-secret-for-test-only';
    const actor = '12345678-1234-4234-8234-123456789abc';
    const sid = '12345678-1234-4234-8234-123456789abd';
    process.env.API_V2_PROXY_SECRET = 'transaction-export-gateway-secret-for-test';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:9010';
    process.env.CORS_ORIGINS = 'http://localhost:9006';
    process.env.JWT_SECRET = jwtSecret;
    let permissions = ['viewTransactions'];
    const forwarded: Array<{ url: string; headers: Headers }> = [];
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const headers = new Headers(init?.headers);
        if (url.endsWith('/v2/internal/auth/admit')) {
            return new Response(JSON.stringify({
                user: { id: actor, email: 'staff@example.test', role: 'admin', permissions },
                sessionId: sid,
                admissionKind: 'ordinary',
            }), { status: 200, headers: { 'content-type': 'application/json' } });
        }
        forwarded.push({ url, headers });
        return new Response('\uFEFFinvoice,status\nfixture-invoice,pending\n', {
            status: 200,
            headers: {
                'content-type': 'text/csv; charset=utf-8',
                'content-disposition': 'attachment; filename="admin-transactions-fixture.csv"',
            },
        });
    }) as typeof fetch;

    const app = Fastify({ logger: false });
    t.after(async () => {
        await app.close();
        globalThis.fetch = originalFetch;
        if (originalSecret === undefined) delete process.env.API_V2_PROXY_SECRET;
        else process.env.API_V2_PROXY_SECRET = originalSecret;
        if (originalUpstream === undefined) delete process.env.API_V2_UPSTREAM_URL;
        else process.env.API_V2_UPSTREAM_URL = originalUpstream;
        if (originalOrigins === undefined) delete process.env.CORS_ORIGINS;
        else process.env.CORS_ORIGINS = originalOrigins;
        if (originalJwtSecret === undefined) delete process.env.JWT_SECRET;
        else process.env.JWT_SECRET = originalJwtSecret;
    });
    await app.register(cookie);
    await app.register(apiV2ProxyRoutes, { prefix: '/api/v2', authRateLimit: async () => undefined });

    const signGrant = (grantSid = sid, actionGroup = 'exports.sensitive') => jwt.sign({
        sub: actor,
        sid: grantSid,
        actionGroup,
        purpose: 'step-up',
    }, jwtSecret, { algorithm: 'HS256', expiresIn: '5m', jwtid: 'fixture-transaction-export-step-up' });
    const url = '/api/v2/transactions/admin/export?status=pending&search=fixture';
    const baseHeaders = { authorization: 'Bearer fixture-access-token', origin: 'http://localhost:9006' };

    const noGrant = await app.inject({ method: 'GET', url, headers: baseHeaders });
    assert.equal(noGrant.statusCode, 403);
    assert.equal(noGrant.json().error.code, 'AUTH_STEP_UP_REQUIRED');
    assert.equal(forwarded.length, 0);

    const wrongGroup = await app.inject({
        method: 'GET', url,
        headers: { ...baseHeaders, 'x-step-up-token': signGrant(sid, 'finance.refund') },
    });
    assert.equal(wrongGroup.statusCode, 403);
    assert.equal(forwarded.length, 0);

    const wrongSession = await app.inject({
        method: 'GET', url,
        headers: { ...baseHeaders, 'x-step-up-token': signGrant(actor) },
    });
    assert.equal(wrongSession.statusCode, 403);
    assert.equal(forwarded.length, 0);

    permissions = [];
    const noPermission = await app.inject({
        method: 'GET', url,
        headers: { ...baseHeaders, 'x-step-up-token': signGrant() },
    });
    assert.equal(noPermission.statusCode, 403);
    assert.equal(forwarded.length, 0);

    permissions = ['viewTransactions'];
    const validGrant = signGrant();
    const allowed = await app.inject({
        method: 'GET', url,
        headers: { ...baseHeaders, 'x-step-up-token': validGrant },
    });
    assert.equal(allowed.statusCode, 200);
    assert.equal(allowed.headers['content-type'], 'text/csv; charset=utf-8');
    assert.equal(allowed.headers['content-disposition'], 'attachment; filename="admin-transactions-fixture.csv"');
    assert.match(allowed.body, /fixture-invoice,pending/);
    assert.equal(forwarded.length, 1);
    assert.equal(forwarded[0].url, 'http://127.0.0.1:9010/v2/transactions/admin/export?status=pending&search=fixture');
    assert.equal(forwarded[0].headers.get('x-webtopup-step-up-group'), 'exports.sensitive');
    assert.equal(forwarded[0].headers.has('x-step-up-token'), false);
    assert.equal(forwarded[0].headers.has('x-webtopup-step-up-token'), false);
});
