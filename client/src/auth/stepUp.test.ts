import assert from 'node:assert/strict';
import test from 'node:test';
import {
  clearAllStepUpGrants,
  parseStepUpRequired,
  storeStepUpGrant,
} from './stepUp.ts';
import { createStepUpOrchestrator } from './withStepUp.ts';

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

test('opens step-up and retries Blob export with the bound grant header', async () => {
  clearAllStepUpGrants();
  const sid = 'test-session-id';
  const orchestrator = createStepUpOrchestrator({
    getSid: () => sid,
    requestGrant: async (actionGroup) => {
      storeStepUpGrant({
        token: 'session-bound-export-grant',
        actionGroup,
        sid,
        expiresAt: Math.floor(Date.now() / 1000) + 300,
      });
    },
  });
  const retryConfigs: Array<{ responseType?: string; headers?: Record<string, unknown> }> = [];
  let attempts = 0;
  const result = orchestrator.run(
    'exports.sensitive',
    async (config) => {
      attempts += 1;
      if (attempts === 1) {
        throw {
          response: {
            status: 403,
            data: new Blob(
              [JSON.stringify({ error: { code: 'AUTH_STEP_UP_REQUIRED', actionGroup: 'exports.sensitive' } })],
              { type: 'application/json' },
            ),
          },
        };
      }
      retryConfigs.push(config);
      return 'synthetic CSV response';
    },
    { responseType: 'blob' } as never,
  );

  let resolveDialogOpened!: () => void;
  const dialogOpened = new Promise<void>((resolve) => {
    resolveDialogOpened = resolve;
  });
  const unsubscribe = orchestrator.subscribe((snapshot) => {
    if (snapshot.open) resolveDialogOpened();
  });
  await dialogOpened;
  unsubscribe();

  assert.equal(orchestrator.getDialog().actionGroup, 'exports.sensitive');
  assert.equal(attempts, 1);
  await orchestrator.completeWithCredentials('synthetic-password', '123456');
  assert.equal(await result, 'synthetic CSV response');
  assert.equal(attempts, 2);
  assert.equal(retryConfigs[0]?.responseType, 'blob');
  assert.equal(retryConfigs[0]?.headers?.['X-Step-Up-Token'], 'session-bound-export-grant');
  assert.equal(orchestrator.getDialog().open, false);
  clearAllStepUpGrants();
});

test('does not open step-up for a Blob challenge bound to another action group', async () => {
  clearAllStepUpGrants();
  let grantRequests = 0;
  const originalError = {
    response: {
      status: 403,
      data: new Blob(
        [JSON.stringify({ error: { code: 'AUTH_STEP_UP_REQUIRED', actionGroup: 'security.password' } })],
        { type: 'application/json' },
      ),
    },
  };
  const orchestrator = createStepUpOrchestrator({
    getSid: () => 'test-session-id',
    requestGrant: async () => { grantRequests += 1; },
  });

  await assert.rejects(
    orchestrator.run('exports.sensitive', async () => { throw originalError; }),
    (error) => error === originalError,
  );
  assert.equal(orchestrator.getDialog().open, false);
  assert.equal(grantRequests, 0);
  clearAllStepUpGrants();
});
