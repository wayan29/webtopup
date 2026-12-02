import assert from 'node:assert/strict';
import test from 'node:test';
import { getAuthCoordinator, initAuthSessionRuntime, parseValidatedRefreshResponse, parseValidatedUnlockResponse } from './sessionRuntime.ts';
import { accessTokenStore } from './accessToken.ts';

const sid = '12345678-1234-4234-8234-123456789abc';
const id = '12345678-1234-4234-8234-123456789abd';
const exp = 4102444800;
function envelope(overrides: Record<string, unknown> = {}) {
    const payload = { tokenType: 'access', sid, sub: id, role: 'cs', iat: exp - 300, exp, jti: 'test-token', ...overrides };
    return {
        accessToken: `header.${btoa(JSON.stringify(payload))}.signature`,
        user: { id, name: 'Staff', email: 'staff@example.invalid', role: 'cs' },
        session: { sid, roleClass: 'staff', accessExpiresAt: new Date(exp * 1000).toISOString() },
    };
}

test('login/refresh/unlock preserve full canonical UUID identities', () => {
    assert.equal(parseValidatedRefreshResponse(envelope()).policy.sid, sid);
    assert.equal(parseValidatedUnlockResponse(envelope()).user.id, id);
});

test('auth envelopes reject truncated, uppercase and mismatched UUID bindings', () => {
    for (const invalid of [sid.replaceAll('-', '').slice(0, 24), sid.toUpperCase(), 'other-session']) {
        assert.throws(() => parseValidatedRefreshResponse(envelope({ sid: invalid })), /binding/);
    }
    assert.throws(() => parseValidatedRefreshResponse(envelope({ sub: sid })), /binding/);
    assert.throws(() => parseValidatedRefreshResponse(envelope({ role: 'owner' })), /binding/);
});

test('auth envelopes never manufacture expiry or substitute missing session policy', () => {
    assert.throws(() => parseValidatedRefreshResponse(envelope({ exp: undefined })), /expiry/);
    const missingPolicy = envelope();
    assert.throws(() => parseValidatedRefreshResponse({ ...missingPolicy, session: undefined }), /session/);
    assert.throws(() => parseValidatedRefreshResponse({ ...missingPolicy, session: { ...missingPolicy.session, accessExpiresAt: '2098-01-01T00:00:00.000Z' } }), /expiry mismatch/);
    assert.throws(() => parseValidatedRefreshResponse({ ...missingPolicy, session: { ...missingPolicy.session, roleClass: 'member' } }), /role class mismatch/);
});

test('anonymous bootstrap skips refresh but cookie presence alone cannot authenticate', async () => {
    for (const hasSession of [false, true]) {
        accessTokenStore.clear();
        const requests: string[] = [];
        const invalidSession = { response: { status: 401, data: { error: { code: 'AUTH_TOKEN_INVALID' } } } };
        const terminalCodes: string[] = [];
        const dispose = initAuthSessionRuntime({
            async get(path: string) { requests.push(path); return { data: { hasSession } }; },
            async post(path: string) { requests.push(path); throw invalidSession; },
        } as never, {
            setPhase() {},
            acceptRemote: () => false,
            onAuthenticated() { assert.fail('Presence must never authenticate a session'); },
            onTerminal(code) { terminalCodes.push(code); },
        }, { channel: { post() {}, subscribe: () => () => {}, close() {} } });
        try {
            await assert.rejects(getAuthCoordinator()!.bootstrapSession(), (error: unknown) => {
                if (hasSession) assert.equal(error, invalidSession);
                assert.equal((error as typeof invalidSession).response.data.error.code, 'AUTH_TOKEN_INVALID');
                return true;
            });
            assert.deepEqual(requests, hasSession ? ['/auth/session-presence', '/auth/refresh'] : ['/auth/session-presence']);
            assert.deepEqual(terminalCodes, ['AUTH_TOKEN_INVALID']);
        } finally {
            dispose();
            accessTokenStore.clear();
        }
    }
});
