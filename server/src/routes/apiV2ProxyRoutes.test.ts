import test from 'node:test';
import assert from 'node:assert/strict';
import {
    CRITICAL_IDEMPOTENT_ROUTE_PATTERNS,
    isCriticalIdempotentMutation,
    normalizeGatewayIdempotencyKey,
    requireCriticalIdempotencyKey,
    credentialResponseRequiresCookies,
    sessionPresence,
    requireRefreshCookies,
} from './apiV2ProxyRoutes';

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


test('session presence reports only paired cookies and never authenticates them', async () => {
    for (const [cookies, expected] of [
        [{}, false],
        [{ [REFRESH_COOKIE]: 'refresh-only' }, false],
        [{ [RECOVERY_COOKIE]: 'recovery-only' }, false],
        [{ [REFRESH_COOKIE]: 'unvalidated', [RECOVERY_COOKIE]: 'unvalidated' }, true],
    ] as const) {
        const reply = {
            headers: {} as Record<string, string>,
            body: undefined as unknown,
            header(name: string, value: string) { this.headers[name] = value; return this; },
            send(body: unknown) { this.body = body; return this; },
        };
        await sessionPresence({ cookies, headers: {} } as never, reply as never);
        assert.deepEqual(reply.body, { hasSession: expected });
        assert.equal(reply.headers['Cache-Control'], 'no-store');
    }
});

test('session presence denies cross-site fetch and refresh still rejects missing credentials', async () => {
    const reply = {
        statusCode: 200,
        body: undefined as unknown,
        header() { return this; },
        status(code: number) { this.statusCode = code; return this; },
        send(body: unknown) { this.body = body; return this; },
    };
    await sessionPresence({ cookies: {}, headers: { 'sec-fetch-site': 'cross-site' } } as never, reply as never);
    assert.equal(reply.statusCode, 403);
    await requireRefreshCookies({ cookies: {} } as never, reply as never);
    assert.equal(reply.statusCode, 401);
    assert.deepEqual(reply.body, { error: { code: 'AUTH_TOKEN_INVALID', message: 'Invalid refresh token' } });
});
