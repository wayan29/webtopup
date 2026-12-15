'use strict';
const { createHash } = require('node:crypto');
const date = x => x?.$date || x || null;
const number = x => Number(x?.$numberLong ?? x?.$numberDecimal ?? x ?? 0);
async function migrate(client,data,ctx) {
    const {apply,id,oid,maps,report}=ctx;
    const rows=data.guesttransactions || [];
    const result=report.guesttransactions={source:rows.length,inserted:0,existing:0,blocked:0,reasons:[],omittedStaffAttributions:0};
    const sourceIds = new Set();
    const invoiceNumbers = new Set();
    const conflicts = [];
    for(const row of rows) {
        const key=String(oid(row._id)).toLowerCase();
        if (!/^[0-9a-f]{24}$/.test(key)) { result.blocked++; result.reasons.push('Malformed or missing guest transaction ObjectId'); continue; }
        if (sourceIds.has(key)) { result.blocked++; result.reasons.push('Duplicate guest transaction ObjectId in source'); conflicts.push('guesttransactions'); continue; }
        sourceIds.add(key);
        const invoice = String(row.invoiceNumber || '').trim();
        if (!invoice) { result.blocked++; result.reasons.push('Guest invoice number missing'); continue; }
        if (invoiceNumbers.has(invoice)) { result.blocked++; result.reasons.push('Duplicate guest invoice number in source'); conflicts.push('guesttransactions'); continue; }
        invoiceNumbers.add(invoice);
        const product=maps.products?.get(String(oid(row.product)));
        const payment=maps.paymentmethods?.get(String(oid(row.paymentMethod)));
        if(!product || !payment) {result.blocked++;result.reasons.push('Guest product/payment mapping unresolved');continue;}
        if(!['success','failed','cancelled'].includes(row.transactionStatus) || !['paid','cancelled','expired'].includes(row.paymentStatus)) {result.blocked++;result.reasons.push('Active legacy guest order requires provider reconciliation');continue;}
        const target=id('guesttransactions',key);
        const existing=await client.query('SELECT id FROM guest_transactions WHERE id=$1 OR invoice_number=$2',[target,invoice]);
        if(existing.rowCount) {
            if(existing.rowCount!==1 || existing.rows[0].id!==target) {result.blocked++;result.reasons.push('Guest invoice collision');continue;}
            result.existing++;continue;
        }
        const amounts=[number(row.amount),number(row.adminFee),number(row.uniqueCode),number(row.totalAmount)];
        if(amounts.some(n=>!Number.isSafeInteger(n)||n<0) || !row.invoiceNumber || !row.expiredAt || !row.target || !row.whatsapp) {result.blocked++;result.reasons.push('Guest required field or monetary value invalid');continue;}
        if(row.statusUpdatedBy) result.omittedStaffAttributions++;
        if(apply) await client.query(`INSERT INTO guest_transactions(id,invoice_number,idempotency_key,payload_digest,product_id,payment_method_id,target,server_id,whatsapp,email,amount,admin_fee,unique_code,total_amount,payment_status,transaction_status,expired_at,vendor_trx_id,sn,paid_at,status_updated_at,status_update_note,created_at,updated_at)
            VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24)`,
            [target,row.invoiceNumber,`legacy-mongo:${key}`,createHash('sha256').update(`legacy-mongo:${key}`).digest('hex'),product,payment,row.target,row.serverId||null,row.whatsapp,row.email||null,...amounts,row.paymentStatus,row.transactionStatus,date(row.expiredAt),row.vendorTrxId||null,row.sn||null,date(row.paidAt),date(row.statusUpdatedAt),row.statusUpdateNote||null,date(row.createdAt),date(row.updatedAt||row.createdAt)]);
        result.inserted++;
    }
    if (conflicts.length) throw new Error(`History import conflicts in ${[...new Set(conflicts)].join(', ')}; refusing ambiguous invoice identity`);
}
module.exports={migrate};
