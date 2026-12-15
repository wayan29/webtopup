'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { parseArguments, targetAccepted, PRODUCTION_TARGET } = require('./mongo-to-postgres-catalog-import.js');

test('importer arguments: one mode, optional --skip collections', () => {
    assert.deepEqual(parseArguments([]), { mode: '--dry-run', skipped: new Set() });
    assert.deepEqual(parseArguments(['--apply', '--skip=vouchers,flashsales']), { mode: '--apply', skipped: new Set(['vouchers', 'flashsales']) });
    assert.throws(() => parseArguments(['--trial', '--apply']), /Usage/);
    assert.throws(() => parseArguments(['--apply-live']), /Usage/);
    assert.throws(() => parseArguments(['--skip=Vouchers']), /Invalid --skip/);
});

test('importer target: production name is refused unless the production mode and confirmation agree', () => {
    const ci = 'webtopup_ci_rehearsal';
    assert.equal(targetAccepted('--dry-run', ci, ci, undefined), true);
    assert.equal(targetAccepted('--apply', ci, ci, undefined), true);
    assert.equal(targetAccepted('--apply', ci, 'webtopup_pg_dev', undefined), false, 'PGDATABASE must match the target');
    assert.equal(targetAccepted('--apply', PRODUCTION_TARGET, PRODUCTION_TARGET, undefined), false, 'disposable mode never touches production');
    assert.equal(targetAccepted('--apply-production', ci, ci, undefined), false, 'production mode never touches a disposable name');
    assert.equal(targetAccepted('--apply-production', PRODUCTION_TARGET, PRODUCTION_TARGET, undefined), false, 'confirmation variable required');
    assert.equal(targetAccepted('--apply-production', PRODUCTION_TARGET, PRODUCTION_TARGET, 'yes'), false, 'confirmation must name the target');
    assert.equal(targetAccepted('--apply-production', PRODUCTION_TARGET, PRODUCTION_TARGET, PRODUCTION_TARGET), true);
});
