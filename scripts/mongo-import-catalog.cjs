'use strict';

// Catalog-only mapping. Call inside the orchestrator's transaction when applying.
// Dry runs resolve the same rows and conflicts, counting would-be inserts as inserted.
async function migrate(client, data, { apply, id, oid, report, maps }) {
    const collections = ['categories', 'operators', 'producttypes', 'products', 'vendors'];
    for (const name of collections) {
        maps[name] = new Map();
        report[name] = { source: (data[name] || []).length, inserted: 0, existing: 0, blocked: 0, reasons: [] };
    }
    const legacy = value => String(oid(value));
    const has = (object, key) => Object.prototype.hasOwnProperty.call(object, key);
    const reason = (collection, message) => {
        if (!report[collection].reasons.includes(message)) report[collection].reasons.push(message);
    };
    const integer = value => {
        if (value && typeof value === 'object') {
            if ('$numberLong' in value) value = value.$numberLong;
            else if ('$numberInt' in value) value = value.$numberInt;
            else if ('$numberDecimal' in value) value = value.$numberDecimal;
            else if ('high' in value && 'low' in value) {
                value = ((BigInt(value.high) << 32n) + BigInt(value.low >>> 0)).toString();
            }
        }
        if (typeof value === 'number' && !Number.isSafeInteger(value)) throw new Error('unsafe integer');
        if (!/^-?\d+$/.test(String(value))) throw new Error('invalid integer');
        const result = BigInt(value);
        if (result < -9223372036854775808n || result > 9223372036854775807n) throw new Error('integer outside BIGINT');
        return result.toString();
    };
    const numeric = value => {
        if (value && typeof value === 'object') {
            if ('$numberDecimal' in value) value = value.$numberDecimal;
            else return integer(value);
        }
        if (typeof value !== 'string' && typeof value !== 'number') throw new Error('invalid numeric');
        if (!/^-?\d+(?:\.\d+)?$/.test(String(value))) throw new Error('invalid numeric');
        return String(value).replace(/(\.\d*?)0+$/, '$1').replace(/\.$/, '');
    };
    const date = value => {
        const parsed = new Date(value && typeof value === 'object' && '$date' in value ? value.$date : value);
        if (!value || !Number.isFinite(parsed.getTime())) throw new Error('missing or invalid timestamp');
        return parsed.toISOString();
    };
    const canonical = value => {
        if (Array.isArray(value)) return value.map(canonical);
        if (value && typeof value === 'object') return Object.fromEntries(Object.keys(value).sort().map(k => [k, canonical(value[k])]));
        return value;
    };
    const field = (doc, source, fallback) => has(doc, source) ? doc[source] : fallback;
    const text = (doc, source, fallback = '') => {
        const value = field(doc, source, fallback);
        if (typeof value !== 'string') throw new Error(`invalid ${source}`);
        return value;
    };
    const bool = (doc, source, fallback) => {
        const value = field(doc, source, fallback);
        if (typeof value !== 'boolean') throw new Error(`invalid ${source}`);
        return value;
    };
    const common = doc => ({
        name: text(doc, 'name'), slug: text(doc, 'slug'),
        sort_order: integer(field(doc, 'sortOrder', 0)), status: bool(doc, 'status', true),
        created_at: date(doc.createdAt), updated_at: date(doc.updatedAt),
    });
    const ref = (collection, value, required = true) => {
        if (value == null && !required) return null;
        const resolved = maps[collection].get(legacy(value));
        if (!resolved) throw new Error(`unresolved ${collection} reference ${value == null ? '(missing)' : legacy(value)}`);
        return resolved;
    };
    const sourceById = Object.fromEntries(collections.map(name => [name, new Map((data[name] || []).map(doc => [legacy(doc._id), doc]))]));
    const jsonColumns = new Set(['server_options', 'popup_info', 'validation']);
    const integerColumns = new Set(['category_id_business', 'category_id', 'operator_id_business', 'operator_id', 'type_id', 'product_id', 'sort_order', 'reward_points', 'price_basic', 'price_gold', 'price_platinum', 'revision', 'low_balance_threshold']);
    const normalize = (key, value) => {
        if (value == null) return null;
        if (jsonColumns.has(key)) return JSON.stringify(canonical(typeof value === 'string' ? JSON.parse(value) : value));
        if (key === 'created_at' || key === 'updated_at') return date(value);
        if (key === 'cost_price') return numeric(value);
        // category_id/operator_id are UUIDs on dependent tables and integers on their own tables.
        if (integerColumns.has(key) && /^-?\d+$/.test(String(value))) return integer(value);
        return value;
    };
    let conflicts = 0;
    async function importRows(collection, table, keyGroups, makeRow) {
        const existing = (await client.query(`SELECT * FROM ${table}`)).rows;
        const seenSourceIds = new Set();
        const seenNaturalKeys = keyGroups.map(() => new Map());
        for (const doc of data[collection] || []) {
            const sourceId = legacy(doc._id).toLowerCase();
            if (!/^[0-9a-f]{24}$/.test(sourceId)) {
                report[collection].blocked++;
                conflicts++;
                reason(collection, 'Malformed or missing Mongo ObjectId; row identity is ambiguous');
                continue;
            }
            if (seenSourceIds.has(sourceId)) {
                report[collection].blocked++;
                conflicts++;
                reason(collection, 'Duplicate Mongo ObjectId in source collection; row identity is ambiguous');
                continue;
            }
            seenSourceIds.add(sourceId);
            let row;
            try {
                row = { id: id(collection, sourceId), ...makeRow(doc) };
            } catch (error) {
                report[collection].blocked++;
                reason(collection, `${sourceId}: ${error.message}`);
                continue;
            }
            let duplicateSourceNaturalKey = false;
            for (let index = 0; index < keyGroups.length; index++) {
                const keys = keyGroups[index];
                const signature = JSON.stringify(keys.map(key => key === 'name_lower'
                    ? String(row.name).toLowerCase()
                    : normalize(key, row[key])));
                const priorSourceId = seenNaturalKeys[index].get(signature);
                if (priorSourceId !== undefined && priorSourceId !== sourceId) {
                    duplicateSourceNaturalKey = true;
                    break;
                }
                seenNaturalKeys[index].set(signature, sourceId);
            }
            if (duplicateSourceNaturalKey) {
                report[collection].blocked++;
                conflicts++;
                reason(collection, 'Distinct source rows share a natural key; refusing ambiguous identity mapping');
                continue;
            }
            const matches = existing.filter(candidate => candidate.id === row.id || keyGroups.some(keys => keys.every(key => {
                if (key === 'name_lower') return candidate.name.toLowerCase() === row.name.toLowerCase();
                return normalize(key, candidate[key]) === normalize(key, row[key]);
            })));
            const incompatible = matches.length > 1 || (matches.length === 1 && Object.entries(row).some(([key, value]) => key !== 'id' && normalize(key, matches[0][key]) !== normalize(key, value)));
            if (incompatible) {
                report[collection].blocked++;
                conflicts++;
                reason(collection, `${sourceId}: conflicting existing or duplicate target identity/values; no overwrite permitted`);
                continue;
            }
            if (matches.length) {
                maps[collection].set(sourceId, matches[0].id);
                report[collection].existing++;
            } else {
                if (apply) {
                    const columns = Object.keys(row);
                    await client.query(`INSERT INTO ${table} (${columns.join(',')}) VALUES (${columns.map((_, i) => `$${i + 1}`).join(',')})`, columns.map(key => jsonColumns.has(key) ? JSON.stringify(row[key]) : row[key]));
                }
                existing.push(row);
                maps[collection].set(sourceId, row.id);
                report[collection].inserted++;
            }
        }
    }
    await importRows('categories', 'categories', [['slug'], ['category_id']], doc => ({
        ...common(doc), category_id: integer(doc.categoryId), icon: text(doc, 'icon', '📦'), is_active: bool(doc, 'isActive', false),
    }));
    const unmappedCategoryFields = ['description', 'tags', 'createdBy', 'updatedBy'].filter(key => (data.categories || []).some(doc => has(doc, key)));
    if (unmappedCategoryFields.length) reason('categories', `Target schema has no columns for source properties: ${unmappedCategoryFields.join(', ')}; these properties are not imported`);

    await importRows('operators', 'operators', [['category_id', 'slug'], ['operator_id']], doc => ({
        ...common(doc), operator_id: integer(doc.operatorId), category_id: ref('categories', doc.categoryId),
        icon: text(doc, 'icon'), instruction_image: text(doc, 'instructionImage'), check_username: bool(doc, 'checkUsername', false),
        username_label: text(doc, 'usernameLabel'), validation_type: text(doc, 'validationType', 'none'), description: text(doc, 'description'),
        is_custom_product: bool(doc, 'isCustomProduct', false), user_id_label: text(doc, 'userIdLabel', 'User ID'), user_id_type: text(doc, 'userIdType', 'number'),
        has_server_id: bool(doc, 'hasServerId', false), server_id_label: text(doc, 'serverIdLabel', 'Server ID'), server_id_dropdown: bool(doc, 'serverIdDropdown', false),
        server_id_type: text(doc, 'serverIdType', 'number'), server_options: field(doc, 'serverOptions', []),
    }));
    await importRows('producttypes', 'product_types', [['operator_id', 'slug'], ['type_id']], doc => {
        const category = ref('categories', doc.categoryId);
        const operator = ref('operators', doc.operatorId);
        const sourceOperator = sourceById.operators.get(legacy(doc.operatorId));
        if (legacy(sourceOperator.categoryId) !== legacy(doc.categoryId)) throw new Error('operator/category reference mismatch');
        return {
            ...common(doc), type_id: integer(doc.typeId), category_id: category, operator_id: operator,
            icon: text(doc, 'icon'), cover: text(doc, 'cover'), open_time: text(doc, 'openTime', '00:00'), close_time: text(doc, 'closeTime', '23:59'),
            open_24_hours: bool(doc, 'open24Hours', true), estimated_delivery: text(doc, 'estimatedDelivery'), process_type: text(doc, 'processType', 'auto'),
            description: text(doc, 'description'), popup_info: field(doc, 'popupInfo', { title: '', content: '', image: '', buttonText: '', buttonLink: '', enabled: false }),
        };
    });
    await importRows('vendors', 'vendors', [['slug'], ['name_lower']], doc => {
        const name = text(doc, 'name');
        const slug = has(doc, 'slug') ? text(doc, 'slug') : name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
        if (!slug) throw new Error('missing vendor slug and name has no slug representation');
        return { name, slug, api_base_url: text(doc, 'apiBaseUrl'), status: bool(doc, 'status', true), created_at: date(doc.createdAt), updated_at: date(doc.updatedAt) };
    });
    if ((data.vendors || []).some(doc => Object.keys(doc.config || {}).length)) reason('vendors', 'Provider credential config intentionally excluded; metadata imported without copying secrets');

    await importRows('products', 'products', [['code'], ['product_id']], doc => {
        const category = ref('categories', doc.categoryId, false);
        const operator = ref('operators', doc.operatorId, false);
        const productType = ref('producttypes', doc.productTypeId, false);
        if (doc.operatorId != null && doc.categoryId != null && legacy(sourceById.operators.get(legacy(doc.operatorId)).categoryId) !== legacy(doc.categoryId)) throw new Error('operator/category reference mismatch');
        if (doc.productTypeId != null) {
            const type = sourceById.producttypes.get(legacy(doc.productTypeId));
            if ((doc.categoryId != null && legacy(type.categoryId) !== legacy(doc.categoryId)) || (doc.operatorId != null && legacy(type.operatorId) !== legacy(doc.operatorId))) throw new Error('product type/category/operator reference mismatch');
        }
        const paymentType = text(doc, 'paymentType', 'prabayar');
        if (!['prabayar', 'pascabayar'].includes(paymentType)) throw new Error('unsupported payment type');
        const productId = integer(doc.productId);
        if (BigInt(productId) <= 0n || BigInt(productId) > 9007199254740991n) throw new Error('productId outside target range');
        const prices = {};
        for (const tier of ['basic', 'gold', 'platinum']) {
            prices[`price_${tier}`] = integer(doc.price?.[tier]);
            if (BigInt(prices[`price_${tier}`]) < 0n) throw new Error('negative product price');
        }
        return {
            product_id: productId, code: text(doc, 'code'), name: text(doc, 'name'), category_id: category, operator_id: operator, product_type_id: productType,
            category: text(doc, 'category'), brand: text(doc, 'brand'), payment_type: paymentType, icon: field(doc, 'icon', null),
            reward_points: integer(field(doc, 'rewardPoints', 0)), cost_price: numeric(field(doc, 'costPrice', 0)), ...prices,
            vendor_name: text(doc.vendor || {}, 'name'), vendor_sku: text(doc.vendor || {}, 'sku'), sort_order: integer(field(doc, 'sortOrder', 0)),
            status: bool(doc, 'status', true), active: bool(doc, 'status', true), validation: field(doc, 'validation', { enabled: false }),
            revision: 1, created_at: date(doc.createdAt), updated_at: date(doc.updatedAt),
        };
    });
    if (conflicts) throw new Error(`Catalog migration found ${conflicts} conflicting row(s); see collection reports`);
}

module.exports = { migrate };
