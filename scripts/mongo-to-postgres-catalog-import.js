#!/usr/bin/env node
'use strict';
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const { createRequire } = require('node:module');
const path = require('node:path');
const { Client } = createRequire(path.resolve(__dirname, '../server/package.json'))('pg');

const PRODUCTION_TARGET = 'webtopup_pg_dev';
const MODES = { '--dry-run': 'DRY_RUN', '--trial': 'ROLLBACK_TRIAL', '--apply': 'APPLIED', '--apply-production': 'APPLIED_PRODUCTION' };
const USAGE = 'Usage: importer [--dry-run|--trial|--apply|--apply-production] [--skip=collection,...]';

function parseArguments(args) {
    const chosen = args.filter(arg => MODES.hasOwnProperty(arg));
    const other = args.filter(arg => !MODES.hasOwnProperty(arg) && !arg.startsWith('--skip='));
    if (chosen.length > 1 || other.length) throw Error(USAGE);
    const skipped = new Set();
    for (const arg of args.filter(arg => arg.startsWith('--skip='))) {
        for (const name of arg.slice('--skip='.length).split(',')) {
            if (!/^[a-z][a-z0-9_]*$/.test(name)) throw Error(`Invalid --skip collection: ${name}`);
            skipped.add(name);
        }
    }
    return { mode: chosen[0] || '--dry-run', skipped };
}

// Production is the only non-disposable target, and only behind an explicit confirmation variable.
function targetAccepted(mode, target, pgDatabase, confirm) {
    if (!target || pgDatabase !== target) return false;
    if (mode === '--apply-production') return target === PRODUCTION_TARGET && confirm === PRODUCTION_TARGET;
    return /^webtopup_ci_[a-z0-9_]+$/.test(target);
}

function oid(value) { return value?.$oid || value?._id?.$oid || (value == null ? null : String(value)); }
function id(collection, value) {
    const bytes = createHash('sha256').update(`pobb:${collection}:${value}`).digest().subarray(0,16);
    bytes[6] = (bytes[6] & 15) | 80; bytes[8] = (bytes[8] & 63) | 128;
    const hex = bytes.toString('hex');
    return `${hex.slice(0,8)}-${hex.slice(8,12)}-${hex.slice(12,16)}-${hex.slice(16,20)}-${hex.slice(20)}`;
}
function exportSource() {
    // Credentials stay inside the container; never put them in Docker's argument list.
    const script = `const d=db.getSiblingDB('POBB');const out={};for(const n of d.getCollectionNames()){out[n]=d.getCollection(n).find({}).toArray();}print(EJSON.stringify(out,{relaxed:true}));`;
    const escaped = script.replaceAll("'", "'\\''");
    const r = spawnSync('docker', ['exec','mongodb','sh','-lc',`mongosh --quiet --username "$MONGO_INITDB_ROOT_USERNAME" --password "$MONGO_INITDB_ROOT_PASSWORD" --authenticationDatabase admin --eval '${escaped}'`], {encoding:'utf8',timeout:120000,maxBuffer:64*1024*1024});
    if (r.status !== 0) throw Error('Read-only legacy export failed; diagnostic payload suppressed');
    return JSON.parse(r.stdout);
}
async function main() {
    const { mode, skipped } = parseArguments(process.argv.slice(2));
    const target = process.env.MIGRATION_DATABASE;
    if (!targetAccepted(mode, target, process.env.PGDATABASE, process.env.PRODUCTION_IMPORT_CONFIRM)) throw Error(mode === '--apply-production'
        ? `Production apply requires MIGRATION_DATABASE=PGDATABASE=${PRODUCTION_TARGET} and PRODUCTION_IMPORT_CONFIRM=${PRODUCTION_TARGET}`
        : 'Target must be an explicitly matching disposable webtopup_ci_* database');
    const committing = mode === '--apply' || mode === '--apply-production';
    const data = exportSource();
    const sourceCounts = Object.fromEntries(Object.entries(data).map(([name, rows]) => [name, rows.length]));
    for (const name of skipped) data[name] = [];
    const report = {};
    const ctx = { apply: committing, id, oid, maps: {}, report };
    const client = new Client();
    await client.connect();
    let open = false;
    try {
        if ((await client.query('SELECT current_database() AS name')).rows[0].name !== target) throw Error('Connected database differs from target');
        // Everything commits together or not at all; a failure after BEGIN still rolls back.
        await client.query(committing ? 'BEGIN' : 'BEGIN READ ONLY');
        open = true;
        await require('./mongo-import-members.cjs').migrate(client,data,ctx);
        await require('./mongo-import-catalog.cjs').migrate(client,data,ctx);
        await require('./mongo-import-business.cjs').migrate(client,data,ctx);
        await require('./mongo-import-history.cjs').migrate(client,data,ctx);
        for (const [collection, count] of Object.entries(sourceCounts)) {
            if (skipped.has(collection)) { report[collection] = { source: count, inserted: 0, blocked: 0, skipped: true, reasons: ['Skipped by operator; source rows left untouched'] }; continue; }
            if (!report[collection]) report[collection] = { source: count, inserted: 0, existing: 0, blocked: count, reasons: count ? ['No verified target mapping; source unchanged'] : [] };
        }
        await client.query(committing ? 'COMMIT' : 'ROLLBACK');
        open = false;
        console.log(JSON.stringify({ mode: MODES[mode], target, committed: committing, skipped: [...skipped], collections: report },null,2));
    } finally {
        if (open) await client.query('ROLLBACK').catch(() => {});
        await client.end();
    }
}
module.exports = { parseArguments, targetAccepted, PRODUCTION_TARGET };
if (require.main === module) main().catch(error => { console.error(`ETL stopped: ${error.code || 'validation failure'}; no data committed`); process.exitCode = 1; });
