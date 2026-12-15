'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { migrate: migrateCatalog } = require('./mongo-import-catalog.cjs');

const emptyData = () => ({ categories: [], operators: [], producttypes: [], products: [], vendors: [] });
const category = (_id, overrides = {}) => ({
    _id,
    categoryId: 10,
    name: 'Pulsa',
    slug: 'pulsa',
    sortOrder: 1,
    status: true,
    createdAt: '2026-01-01T00:00:00.000Z',
    updatedAt: '2026-01-01T00:00:00.000Z',
    ...overrides,
});
function fakeClient(onQuery = () => ({ rows: [], rowCount: 0 })) {
    const queries = [];
    return {
        queries,
        async query(sql, parameters) {
            queries.push({ sql, parameters });
            return onQuery(sql, parameters);
        },
    };
}
function context(apply = false) {
    return {
        apply,
        id: (collection, key) => `${collection}:${key}`,
        oid: value => value,
        report: {},
        maps: {},
    };
}

test('catalog importer rejects malformed source ObjectIds before writes', async () => {
    const client = fakeClient();
    const ctx = context();
    const data = emptyData();
    data.categories.push(category('not-an-object-id'));

    await assert.rejects(migrateCatalog(client, data, ctx), /conflicting row/);
    assert.equal(ctx.report.categories.blocked, 1);
    assert.equal(ctx.maps.categories.size, 0);
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});

test('catalog importer rejects duplicate source ObjectIds instead of aliasing rows', async () => {
    const client = fakeClient();
    const ctx = context();
    const data = emptyData();
    const sourceId = '0123456789abcdef01234567';
    data.categories.push(category(sourceId), category(sourceId));

    await assert.rejects(migrateCatalog(client, data, ctx), /conflicting row/);
    assert.equal(ctx.report.categories.blocked, 1);
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});

test('catalog importer rejects distinct source rows sharing a natural key', async () => {
    const client = fakeClient();
    const ctx = context();
    const data = emptyData();
    data.categories.push(
        category('0123456789abcdef01234567'),
        category('89abcdef0123456701234567'),
    );

    await assert.rejects(migrateCatalog(client, data, ctx), /conflicting row/);
    assert.equal(ctx.report.categories.blocked, 1);
    assert.equal(ctx.maps.categories.size, 1);
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});

test('catalog importer rejects ambiguous existing natural keys in the target', async () => {
    const client = fakeClient(sql => sql === 'SELECT * FROM categories' ? ({
        rows: [
            { id: 'target-a', category_id: '10', name: 'Pulsa', slug: 'pulsa', sort_order: '1', status: true, created_at: '2026-01-01T00:00:00.000Z', updated_at: '2026-01-01T00:00:00.000Z', icon: '📦', is_active: false },
            { id: 'target-b', category_id: '11', name: 'Pulsa', slug: 'pulsa', sort_order: '1', status: true, created_at: '2026-01-01T00:00:00.000Z', updated_at: '2026-01-01T00:00:00.000Z', icon: '📦', is_active: false },
        ],
    }) : ({ rows: [], rowCount: 0 }));
    const ctx = context();
    const data = emptyData();
    data.categories.push(category('0123456789abcdef01234567'));

    await assert.rejects(migrateCatalog(client, data, ctx), /conflicting row/);
    assert.equal(ctx.report.categories.blocked, 1);
    assert.equal(ctx.maps.categories.size, 0);
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});

test('business importer aborts ambiguous duplicate payment-category natural keys', async () => {
    const { migrate } = require('./mongo-import-business.cjs');
    const client = fakeClient();
    const ctx = context();
    const row = _id => ({ _id, status: 'active', name: 'Bank', slug: 'bank', order: 1, icon: '', createdAt: '2026-01-01T00:00:00.000Z', updatedAt: '2026-01-01T00:00:00.000Z' });

    await assert.rejects(migrate(client, { paymentcategories: [row('0123456789abcdef01234567'), row('89abcdef0123456701234567')] }, ctx), /Business import conflicts/);
    assert.equal(ctx.report.paymentcategories.blocked, 1);
    assert.equal(ctx.maps.paymentcategories.size, 1);
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});

test('member importer blocks duplicate normalized emails before database writes', async () => {
    const { migrate } = require('./mongo-import-members.cjs');
    const client = fakeClient();
    const ctx = context();
    const member = (_id, email) => ({ _id, role: 'member', email, password: '$2b$12$aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', balance: 0, points: 0, createdAt: '2026-01-01T00:00:00.000Z', updatedAt: '2026-01-01T00:00:00.000Z' });

    await assert.rejects(migrate(client, { users: [member('0123456789abcdef01234567', 'member@example.test'), member('89abcdef0123456701234567', ' Member@Example.test ')] }, ctx), /Member import conflicts/);
    assert.equal(ctx.report.users.blocked, 1);
    assert.ok(ctx.report.users.reasons.includes('Duplicate normalized member email in source'));
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});


test('business importer rejects payment-category slug collisions independently of names', async () => {
    const { migrate } = require('./mongo-import-business.cjs');
    const client = fakeClient();
    const ctx = context();
    const row = (_id, name) => ({
        _id, status: 'active', name, slug: 'same-slug', order: 1, icon: '',
        createdAt: '2026-01-01T00:00:00.000Z', updatedAt: '2026-01-01T00:00:00.000Z',
    });

    await assert.rejects(migrate(client, { paymentcategories: [
        row('0123456789abcdef01234567', 'Bank A'),
        row('89abcdef0123456701234567', 'Bank B'),
    ] }, ctx), /Business import conflicts/);
    assert.equal(ctx.report.paymentcategories.blocked, 1);
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});
test('history importer blocks duplicate invoice numbers before database writes', async () => {
    const { migrate } = require('./mongo-import-history.cjs');
    const client = fakeClient();
    const ctx = context();
    ctx.maps.products = new Map([['p', 'product-id']]);
    ctx.maps.paymentmethods = new Map([['m', 'method-id']]);
    const row = _id => ({ _id, invoiceNumber: 'INV-ONE', product: 'p', paymentMethod: 'm', transactionStatus: 'success', paymentStatus: 'paid', amount: 10000, adminFee: 0, uniqueCode: 0, totalAmount: 10000, expiredAt: '2026-01-02T00:00:00.000Z', target: '081234567890', whatsapp: '081234567890', createdAt: '2026-01-01T00:00:00.000Z' });

    await assert.rejects(migrate(client, { guesttransactions: [row('0123456789abcdef01234567'), row('89abcdef0123456701234567')] }, ctx), /History import conflicts/);
    assert.equal(ctx.report.guesttransactions.blocked, 1);
    assert.ok(ctx.report.guesttransactions.reasons.includes('Duplicate guest invoice number in source'));
    assert.equal(client.queries.some(query => query.sql.startsWith('INSERT')), false);
});
