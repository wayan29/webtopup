'use strict';

// Runtime tables, not the retired BIGSERIAL sliders table or history payload blobs.
async function migrate(client, data, { apply, id, oid, report, maps }) {
    maps ||= {};
    const conflicts = [];
    const planned = new Map();
    const seenSourceIds = new Map();
    const seenNaturalKeys = new Map();
    const staff = new Set(['owner', 'admin', 'cs', 'customer_service', 'staff', 'superadmin']);
    const users = new Map((data.users || []).map(row => [String(oid(row._id)), row]));
    const collections = ['sliders', 'paymentcategories', 'paymentmethods', 'flashsales', 'articles', 'vouchers'];
    for (const collection of collections) {
        maps[collection] = new Map();
        report[collection] = { source: (data[collection] || []).length, inserted: 0, existing: 0, blocked: 0, planned: 0, reasons: [] };
    }
    function invalid(reason) { const error = new Error(reason); error.sourceInvalid = true; throw error; }
    function text(value, field, empty = true) {
        if (typeof value !== 'string' || (!empty && !value.trim())) invalid(`Invalid ${field}`);
        return value;
    }
    function boolean(value, field) {
        if (typeof value !== 'boolean') invalid(`Invalid ${field}`);
        return value;
    }
    function number(value, field, integer = false, min = 0, max = Infinity) {
        if (value && typeof value === 'object') {
            const encoded = value.$numberLong ?? value.$numberDecimal ?? value.$numberInt ?? value.$numberDouble;
            if (encoded !== undefined) value = Number(encoded);
        }
        if (typeof value !== 'number' || !Number.isFinite(value) || (integer && !Number.isSafeInteger(value)) || value < min || value > max) invalid(`Invalid ${field}`);
        return value;
    }
    function date(value, field) {
        const encoded = value instanceof Date ? value : value?.$date ?? value;
        const raw = encoded && typeof encoded === 'object' && '$numberLong' in encoded ? Number(encoded.$numberLong) : encoded;
        const result = new Date(raw);
        if (raw == null || !Number.isFinite(result.getTime())) invalid(`Invalid ${field}`);
        return result;
    }
    function ref(collection, value, field) {
        const target = maps[collection]?.get(String(oid(value)));
        if (!target) invalid(`Unresolved ${field}`);
        return target;
    }
    function actor(value, collection, field) {
        if (value == null) return null;
        const legacy = String(oid(value));
        const source = users.get(legacy);
        if (source && staff.has(String(source.role).toLowerCase())) {
            const counts = report[collection].omittedStaffAttribution ||= {};
            counts[field] = (counts[field] || 0) + 1;
            return null;
        }
        return ref('users', value, field);
    }
    function timestamps(source) {
        return { created_at: date(source.createdAt, 'createdAt'), updated_at: date(source.updatedAt, 'updatedAt') };
    }
    function equal(actual, expected) {
        if (expected instanceof Date) return new Date(actual).getTime() === expected.getTime();
        if (Array.isArray(expected)) return Array.isArray(actual) && actual.length === expected.length && actual.every((v, i) => equal(v, expected[i]));
        if (typeof expected === 'number') return actual != null && Number(actual) === expected;
        return actual === expected;
    }
    function conflict(collection, reason) {
        report[collection].blocked++;
        report[collection].reasons.push(reason);
        conflicts.push(collection);
        const error = new Error(reason);
        error.importConflict = true;
        throw error;
    }
    async function store(collection, table, source, values, natural = []) {
        const legacy = String(oid(source._id)).toLowerCase();
        if (!/^[0-9a-f]{24}$/.test(legacy)) conflict(collection, 'Malformed or missing Mongo ObjectId; row identity is ambiguous');
        const sourceIds = seenSourceIds.get(collection) || new Set();
        if (sourceIds.has(legacy)) conflict(collection, 'Duplicate Mongo ObjectId in source collection; row identity is ambiguous');
        sourceIds.add(legacy);
        seenSourceIds.set(collection, sourceIds);
        const target = id(collection, legacy);
        const row = { id: target, ...values };
        const keyGroups = natural.map(keys => Array.isArray(keys) ? keys : [keys]);
        const keysForCollection = seenNaturalKeys.get(collection) || new Map();
        for (const keys of keyGroups) {
            const signature = JSON.stringify(keys.map(field => field === 'name' && table === 'payment_categories'
                ? String(row[field]).toLowerCase()
                : row[field]));
            const priorSourceId = keysForCollection.get(signature);
            if (priorSourceId !== undefined && priorSourceId !== legacy) conflict(collection, 'Distinct source rows share a natural key; refusing ambiguous identity mapping');
            keysForCollection.set(signature, legacy);
        }
        if (keyGroups.length) seenNaturalKeys.set(collection, keysForCollection);
        const columns = Object.keys(row);
        const clauses = ['id = $1'];
        const parameters = [target];
        for (const keys of keyGroups) {
            const parts = keys.map(key => {
                parameters.push(row[key]);
                const placeholder = `$${parameters.length}`;
                return key === 'name' && table === 'payment_categories' ? `lower(name) = lower(${placeholder})` : `${key} = ${placeholder}`;
            });
            clauses.push(`(${parts.join(' AND ')})`);
        }
        const result = await client.query(`SELECT * FROM ${table} WHERE ${clauses.join(' OR ')}`, parameters);
        const pending = planned.get(table) || [];
        const matches = [...result.rows, ...pending.filter(other => other.id === target || keyGroups.some(keys => keys.every(key => key === 'name' && table === 'payment_categories' ? other.name.toLowerCase() === row.name.toLowerCase() : other[key] === row[key])))];
        const unique = [...new Map(matches.map(match => [match.id, match])).values()];
        if (unique.length > 1) conflict(collection, 'Conflicting target ID and natural keys');
        if (unique.length) {
            const existing = unique[0];
            if (!Object.entries(values).every(([key, value]) => equal(existing[key], value))) conflict(collection, 'Existing target values differ; no overwrite permitted');
            maps[collection].set(legacy, existing.id);
            report[collection].existing++;
            return existing.id;
        }
        if (apply) await client.query(`INSERT INTO ${table} (${columns.join(',')}) VALUES (${columns.map((_, i) => `$${i + 1}`).join(',')})`, Object.values(row));
        pending.push(row);
        planned.set(table, pending);
        maps[collection].set(legacy, target);
        report[collection].planned++;
        if (apply) report[collection].inserted++;
        return target;
    }
    async function each(collection, run) {
        for (const source of data[collection] || []) {
            try { await run(source); }
            catch (error) {
                if (error.importConflict) throw new Error(`Business import conflicts in ${collection}; refusing ambiguous identity mapping`, { cause: error });
                if (!error.sourceInvalid) throw new Error(`Business mapping failed in ${collection}; database details suppressed`, { cause: error });
                report[collection].blocked++;
                if (!report[collection].reasons.includes(error.message)) report[collection].reasons.push(error.message);
            }
        }
    }

    await each('sliders', async source => {
        const lifecycle = source.lifecycle ?? 'active';
        if (!['active', 'archived'].includes(lifecycle)) invalid('Invalid lifecycle');
        const archivedBy = actor(source.archivedBy, 'sliders', 'archived_by');
        await store('sliders', 'content_sliders', source, {
            name: text(source.name, 'name', false), image: text(source.image, 'image', false),
            link: text(source.link ?? '', 'link'), status: boolean(source.status, 'status'), lifecycle,
            sort_order: number(source.sortOrder, 'sortOrder', true, -Number.MAX_SAFE_INTEGER),
            ...timestamps(source), archived_at: source.archivedAt == null ? null : date(source.archivedAt, 'archivedAt'),
            archived_by: archivedBy, revision: number(source.revision ?? 1, 'revision', true, 1),
        });
    });
    await each('paymentcategories', async source => {
        if (!['active', 'inactive'].includes(source.status)) invalid('Invalid status');
        await store('paymentcategories', 'payment_categories', source, {
            name: text(source.name, 'name', false), slug: text(source.slug, 'slug', false), icon: text(source.icon ?? '', 'icon'),
            sort_order: number(source.order, 'order', true, 1), status: source.status, ...timestamps(source),
        }, [['slug'], ['name']]);
    });
    await each('paymentmethods', async source => {
        if (!['active', 'inactive'].includes(source.status)) invalid('Invalid status');
        const min = number(source.minAmount, 'minAmount');
        const start = text(source.operationalStart, 'operationalStart');
        const end = text(source.operationalEnd, 'operationalEnd');
        if (![start, end].every(time => /^(?:[01]\d|2[0-3]):[0-5]\d$/.test(time))) invalid('Invalid operational hours');
        await store('paymentmethods', 'payment_methods', source, {
            name: text(source.name, 'name', false), category_id: ref('paymentcategories', source.category, 'category'),
            account_number: text(source.accountNumber, 'accountNumber'), account_name: text(source.accountName, 'accountName'),
            icon: text(source.icon ?? '', 'icon'), min_amount: min, max_amount: number(source.maxAmount, 'maxAmount', false, min),
            admin_fee: number(source.adminFee, 'adminFee'), admin_percent: number(source.adminPercent, 'adminPercent', false, 0, 100),
            operational_start: start, operational_end: end, use_unique_code: boolean(source.useUniqueCode, 'useUniqueCode'),
            status: source.status, ...timestamps(source),
        });
    });
    await each('flashsales', async source => {
        const start = date(source.startDate, 'startDate'), end = date(source.endDate, 'endDate');
        if (end <= start) invalid('Invalid flash-sale window');
        if (!Array.isArray(source.products)) invalid('Invalid flash-sale products');
        const products = source.products.map(product => {
            if (!['fixed', 'percentage'].includes(product.discountType)) invalid('Invalid discountType');
            const stock = number(product.stock, 'stock', true, 1);
            return {
                product_id: ref('products', product.productId, 'flash-sale product'), discount_type: product.discountType,
                discount_value: number(product.discountValue, 'discountValue', true, 1), stock,
                sold_count: number(product.soldCount, 'soldCount', true, 0, stock),
            };
        });
        if (new Set(products.map(product => product.product_id)).size !== products.length) invalid('Duplicate flash-sale product');
        const target = id('flashsales', String(oid(source._id)));
        const existing = await client.query('SELECT * FROM content_flash_products WHERE flash_sale_id=$1', [target]);
        const header = await client.query('SELECT id FROM content_flash_sales WHERE id=$1', [target]);
        if (header.rows.length && existing.rows.length !== products.length) conflict('flashsales', 'Existing flash-sale product set differs; no overwrite permitted');
        if (existing.rows.some(row => !products.some(product => product.product_id === row.product_id && Object.entries(product).every(([key, value]) => equal(row[key], value))))) conflict('flashsales', 'Existing flash-sale products differ; no overwrite permitted');
        const sale = await store('flashsales', 'content_flash_sales', source, {
            name: text(source.name, 'name', false), description: text(source.description ?? '', 'description'),
            start_date: start, end_date: end, is_active: boolean(source.isActive, 'isActive'), banner: text(source.banner ?? '', 'banner'), ...timestamps(source),
        });
        for (const product of products) {
            if (existing.rows.some(row => row.product_id === product.product_id)) continue;
            if (apply) await client.query('INSERT INTO content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock,sold_count) VALUES($1,$2,$3,$4,$5,$6)', [sale, ...Object.values(product)]);
        }
    });
    await each('articles', async source => {
        if (!['draft', 'published'].includes(source.status)) invalid('Invalid article status');
        await store('articles', 'content_articles', source, {
            title: text(source.title, 'title', false), slug: text(source.slug, 'slug', false), excerpt: text(source.excerpt, 'excerpt'),
            content: text(source.content, 'content'), category: text(source.category, 'category'), status: source.status,
            image: text(source.image ?? '', 'image'), created_by: actor(source.createdBy, 'articles', 'created_by'), ...timestamps(source),
        }, [['slug']]);
    });
    await each('vouchers', async source => {
        // Legacy balance vouchers are single-use. A consumed balance voucher must be
        // reconciled with its ledger before it can become executable runtime state.
        const redeemed = boolean(source.isRedeemed, 'isRedeemed');
        if (redeemed) invalid('Redeemed balance voucher requires ledger reconciliation and verified balance-before/after evidence; not imported');
        if (source.kind != null && source.kind !== 'balance') invalid('Unsupported voucher kind');
        const archived = boolean(source.isArchived ?? false, 'isArchived');
        if (source.redeemedBy != null || source.redeemedAt != null) invalid('Unredeemed voucher carries redemption evidence');
        if (archived && source.archivedAt == null) invalid('Archived voucher missing archivedAt');
        const created = date(source.createdAt, 'createdAt');
        await store('vouchers', 'vouchers', source, {
            code: text(source.code, 'code', false), kind: 'balance', amount: number(source.amount, 'amount', true),
            discount_type: null, discount_value: null, max_uses: 1, used_count: 0, min_purchase: 0, max_discount: 0,
            one_per_user: true, starts_at: null, expires_at: null, product_ids: [], category_ids: [], operator_ids: [], redeemed_by_users: [],
            is_archived: archived, is_redeemed: false, redeemed_at: null, redeemed_by: null,
            redeemed_balance_before: null, redeemed_balance_after: null,
            created_by: actor(source.createdBy, 'vouchers', 'created_by'), archived_by: actor(source.archivedBy, 'vouchers', 'archived_by'),
            archive_reason: source.archiveReason == null ? null : text(source.archiveReason, 'archiveReason'),
            archived_at: source.archivedAt == null ? null : date(source.archivedAt, 'archivedAt'),
            created_at: created, updated_at: source.updatedAt == null ? created : date(source.updatedAt, 'updatedAt'),
        }, [['code']]);
    });
    // Parent owns financial/member import. These source logs have no verified
    // field-preserving runtime migration and are explicitly not generic JSON blobs.
    for (const collection of ['adminauditlogs', 'teamauditlogs', 'auditlogs', 'webhookeventlogs', 'loginlogs', 'authsecurityaudits']) {
        if (report[collection]?.inserted || report[collection]?.existing) continue;
        const source = (data[collection] || []).length;
        report[collection] = { source, inserted: 0, existing: 0, blocked: source, reasons: source ? ['Unsupported legacy audit/security history: no verified field-preserving runtime schema mapping; no log payload or secrets copied'] : [] };
    }
    if (conflicts.length) throw new Error(`Business import conflicts in ${[...new Set(conflicts)].join(', ')}; refusing overwrite`);
}

module.exports = { migrate };
