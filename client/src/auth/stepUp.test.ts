import assert from 'node:assert/strict';
import test from 'node:test';
import { parseStepUpRequired } from './stepUp.ts';

test('parses a Blob-wrapped step-up challenge from an export response', async () => {
  const error = {
    response: {
      status: 403,
      data: new Blob(
        [JSON.stringify({ error: { code: 'AUTH_STEP_UP_REQUIRED', actionGroup: 'exports.sensitive' } })],
        { type: 'application/json' },
      ),
    },
  };

  assert.equal(await parseStepUpRequired(error), 'exports.sensitive');
});

test('keeps object step-up errors working and ignores malformed Blob bodies', async () => {
  assert.equal(
    await parseStepUpRequired({
      response: {
        status: 403,
        data: { error: { code: 'AUTH_STEP_UP_REQUIRED', actionGroup: 'exports.sensitive' } },
      },
    }),
    'exports.sensitive',
  );

  assert.equal(
    await parseStepUpRequired({
      response: { status: 403, data: new Blob(['not-json'], { type: 'application/json' }) },
    }),
    null,
  );
});
