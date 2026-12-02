import assert from 'node:assert/strict';
import test from 'node:test';
import { buildApp } from './app';

test('gateway distinguishes SPA documents, missing assets, and missing API routes', async (t) => {
    process.env.CORS_ORIGINS = 'http://127.0.0.1';
    process.env.API_V2_PROXY_SECRET = 'routing-test-fixture-only-not-a-secret';
    process.env.API_V2_UPSTREAM_URL = 'http://127.0.0.1:1';
    const app = await buildApp();
    t.after(() => app.close());
    const home = await app.inject('/');
    assert.equal(home.statusCode, 200);
    assert.match(String(home.headers['content-type']), /^text\/html/);

    for (const url of ['/articles/fixture?source=test', '/order/operator/type/', '/security/sessions', '/admin/product-types/edit/fixture']) {
        const response = await app.inject(url);
        assert.equal(response.statusCode, 200, url);
        assert.equal(response.body, home.body, url);
    }

    const unknown = await app.inject('/unknown-document?filename=test.js');
    assert.equal(unknown.statusCode, 404);
    assert.match(String(unknown.headers['content-type']), /^text\/html/);
    assert.equal(unknown.body, home.body);

    const missingAsset = await app.inject('/assets/missing-fixture.js');
    assert.equal(missingAsset.statusCode, 404);
    assert.match(String(missingAsset.headers['content-type']), /^text\/plain/);

    const favicon = await app.inject('/danayasa-favicon.svg');
    assert.equal(favicon.statusCode, 200);
    assert.match(String(favicon.headers['content-type']), /^image\/svg\+xml/);

    const missingApi = await app.inject('/api/v2/missing-fixture');
    assert.equal(missingApi.statusCode, 404);
    assert.match(String(missingApi.headers['content-type']), /^application\/json/);
    assert.deepEqual(missingApi.json(), { message: 'API route not found' });
});
