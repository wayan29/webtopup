'use strict';

async function migrate(client, data, ctx) {
    const { apply, id, oid, maps, report } = ctx;
    const rows = data.users || [];
    const result = report.users = { source: rows.length, inserted: 0, existing: 0, blocked: 0, excluded: 0, reasons: [] };
    maps.users = new Map();
    const sourceIds = new Set();
    const sourceEmails = new Set();
    const conflicts = [];
    for (const user of rows) {
        if (user.role !== 'member') { result.excluded++; continue; }
        const legacyId = String(oid(user._id)).toLowerCase();
        const email = String(user.email || '').trim();
        if (!/^[0-9a-f]{24}$/.test(legacyId)) { result.blocked++; result.reasons.push('Malformed or missing member ObjectId'); continue; }
        if (sourceIds.has(legacyId)) { result.blocked++; result.reasons.push('Duplicate member ObjectId in source'); conflicts.push('users'); continue; }
        sourceIds.add(legacyId);
        if (!email) { result.blocked++; result.reasons.push('Member has no email'); continue; }
        const normalizedEmail = email.toLowerCase();
        if (sourceEmails.has(normalizedEmail)) { result.blocked++; result.reasons.push('Duplicate normalized member email in source'); conflicts.push('users'); continue; }
        sourceEmails.add(normalizedEmail);
        const existing = await client.query('SELECT id,role,balance,points FROM users WHERE normalized_email=lower(btrim($1)) OR id=$2', [email, id('users', legacyId)]);
        if (existing.rowCount) {
            const match = existing.rows[0];
            if (existing.rowCount !== 1 || match.role !== 'member') {
                result.blocked++; result.reasons.push('Member identity collides with another role or multiple accounts'); continue;
            }
            if (BigInt(match.balance) !== BigInt(user.balance || 0) || BigInt(match.points) !== BigInt(user.points || 0)) {
                result.blocked++; result.reasons.push('Existing member wallet differs from legacy wallet; no overwrite performed'); continue;
            }
            maps.users.set(legacyId, match.id); result.existing++; continue;
        }
        // Old MFA material is not compatible with the encrypted SQL authentication contract.
        if (user.twoFactorEnabled || !/^\$2[aby]\$\d{2}\$[./A-Za-z0-9]{53}$/.test(String(user.password || ''))) {
            result.blocked++; result.reasons.push('Member requires credential/MFA migration before account activation'); continue;
        }
        const balance = Number(user.balance || 0), points = Number(user.points || 0);
        if (!Number.isSafeInteger(balance) || balance < 0 || !Number.isSafeInteger(points) || points < 0) {
            result.blocked++; result.reasons.push('Member wallet has invalid integer amount'); continue;
        }
        if (balance !== 0 || points !== 0) {
            result.blocked++; result.reasons.push('Nonzero opening wallet needs explicit ledger reconciliation'); continue;
        }
        const target = id('users', legacyId);
        maps.users.set(legacyId, target);
        if (apply) {
            const created = user.createdAt?.$date || user.createdAt;
            const updated = user.updatedAt?.$date || user.updatedAt || created;
            await client.query(`INSERT INTO users(id,email,password_hash,name,role,active,role_updated_at,policy_updated_at,created_at,updated_at,phone,address,avatar_url,level,preferences)
                VALUES($1,$2,$3,$4,'member',$5,$6,$7,$6,$7,$8,$9,$10,$11,$12)`,
                [target,email,user.password,user.name || '',user.active !== false,created,updated,user.phone || '',user.address || '',user.avatarUrl || '',user.level || 'member',JSON.stringify(user.preferences || {})]);
        }
        result.inserted++;
    }
    if (conflicts.length) throw new Error(`Member import conflicts in ${[...new Set(conflicts)].join(', ')}; refusing ambiguous identity mapping`);
}
module.exports = { migrate };
