import assert from 'node:assert/strict';
import test from 'node:test';
import {
    browserDeviceLabel,
    formatSessionTimestamp,
    normalizeSessionEntry,
} from './sessionDisplay.ts';

test('session list contract maps Rust fields without Invalid Date', () => {
    const entry = normalizeSessionEntry({
        sessionId: 'session-1',
        deviceName: 'Chrome di Android',
        userAgent: 'Mozilla/5.0 (Linux; Android 14)',
        ipAddress: '203.0.113.10',
        createdAt: 1760000000000,
        lastSeenAt: '1760000100000',
        isCurrent: true,
    });

    assert.equal(entry?.sessionId, 'session-1');
    assert.equal(entry?.deviceName, 'Chrome di Android');
    assert.equal(entry?.detail, 'Mozilla/5.0 (Linux; Android 14) · 203.0.113.10');
    assert.equal(entry?.current, true);
    assert.notEqual(entry?.lastSeenLabel, 'Tidak diketahui');
    assert.notEqual(entry?.createdLabel, 'Tidak diketahui');
    assert.doesNotMatch(entry?.lastSeenLabel ?? '', /Invalid Date/u);
});

test('missing device evidence stays truthful and malformed rows are dropped', () => {
    const entry = normalizeSessionEntry({
        sessionId: 'session-2',
        deviceName: 'Unknown device',
        userAgent: '',
        ipAddress: '',
        createdAt: 'not-a-date',
        lastSeenAt: null,
    });

    assert.equal(entry?.deviceName, 'Perangkat tidak diketahui');
    assert.equal(entry?.detail, 'Informasi perangkat tidak tercatat');
    assert.equal(entry?.lastSeenLabel, 'Tidak diketahui');
    assert.equal(entry?.createdLabel, 'Tidak diketahui');
    assert.equal(entry?.current, false);
    assert.equal(normalizeSessionEntry({ deviceName: 'No id' }), null);
    assert.equal(normalizeSessionEntry(null), null);
});

test('browser labels record the browser and platform used at login', () => {
    assert.equal(browserDeviceLabel('Mozilla/5.0 (Windows NT 10.0) AppleWebKit Chrome/120 Safari/537.36 Edg/120'), 'Microsoft Edge di Windows');
    assert.equal(browserDeviceLabel('Mozilla/5.0 (Linux; Android 14) Gecko Firefox/121.0'), 'Firefox di Android');
    assert.equal(browserDeviceLabel('Mozilla/5.0 (iPhone; CPU iPhone OS 17_0) Safari/604.1'), 'Safari di iOS');
    assert.equal(browserDeviceLabel(''), 'Perangkat ini');
    assert.equal(formatSessionTimestamp(undefined), 'Tidak diketahui');
});
