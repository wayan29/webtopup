#!/usr/bin/env node

const fs = require('fs');
const path = require('path');

const source = fs.readFileSync(path.join(process.cwd(), 'server/src/routes/apiV2ProxyRoutes.ts'), 'utf8');

const assertions = [
  ...[
    ['Open API profile', "app.get('/api/profile', proxyRequest)"],
    ['Open API key read', "app.get('/api/key', { preHandler: [authenticate] }, proxyRequest)"],
    ['Open API key generation', "app.post('/api/key/generate', { preHandler: [authenticate] }, proxyRequest)"],
    ['Open API key revocation', "app.delete('/api/key/revoke', { preHandler: [authenticate] }, proxyRequest)"],
    ['Upload multipart proxy', "app.post('/upload', { preHandler: [authenticate, authorizeUploadFolder] }, proxyUploadRequest)"],
    ['Upload list authorization', "app.get('/upload/list', { preHandler: [authenticate, authorizeUploadFolder] }, proxyRequest)"],
  ].map(([name, before]) => ({ name, before })),
  {
    name: 'Public provider callbacks before webhook wildcard',
    before: "app.post('/webhook/digiflazz'",
    after: "app.all('/webhook/*'",
  },
  {
    name: 'Transaction member route before transaction wildcard',
    before: "app.all('/transactions'",
    after: "app.all('/transactions/*'",
  },
];

let failed = false;
// Unmatched API paths are handled by app.ts, not proxied by this plugin.
if (/^\s*app\.(?:all|get|post|put|delete|patch|head|options)\(\s*['"`]\/\*['"`]/mu.test(source)) {
  failed = true;
  console.error('fail API v2 proxy must not register a global wildcard');
}
for (const assertion of assertions) {
  const beforeIndex = source.indexOf(assertion.before);
  const afterIndex = assertion.after === undefined ? source.length : source.indexOf(assertion.after);
  if (beforeIndex < 0 || afterIndex < 0 || beforeIndex > afterIndex) {
    failed = true;
    console.error(`fail ${assertion.name}`);
    continue;
  }
  console.log(`ok ${assertion.name}`);
}

if (failed) {
  process.exit(1);
}
