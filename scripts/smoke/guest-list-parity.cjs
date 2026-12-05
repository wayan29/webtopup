const a = require('node:assert/strict'), fs = require('node:fs'), net = require('node:net'), crypto = require('node:crypto');
const {spawn} = require('node:child_process'), {once} = require('node:events'), {randomBytes} = require('node:crypto');
const {FIXTURE_ROOT: root, FIXTURE_BIN: bin, DATABASE_URL, REDIS_URL} = process.env;
a.match(DATABASE_URL, /^postgres:\/\/postgres:fixture@127\.0\.0\.1:\d+\/webtopup_ci_guest_list$/);
a.match(REDIS_URL, /^redis:\/\/127\.0\.0\.1:\d+\/0$/);
const {Client} = require(`${root}/server/node_modules/pg`), db = new Client({connectionString:DATABASE_URL,connectionTimeoutMillis:3000,query_timeout:5000});
const key = () => randomBytes(32).toString('base64url'), jobs = [];
const env = {PATH:process.env.PATH,DATABASE_URL,REDIS_URL,SQL_DATABASE:'webtopup_ci_guest_list',REDIS_NAMESPACE:'guest-list',NODE_ENV:'test',OTEL_ENABLED:'false',PROVIDER_MODE:'sandbox',PROVIDER_OUTBOX_ENABLED:'false',PROVIDER_SANDBOX_DIGIFLAZZ_BASE_URL:'http://127.0.0.1:1',PROVIDER_SANDBOX_TOKOVOUCHER_BASE_URL:'http://127.0.0.1:1',API_V2_PROXY_SECRET:key(),JWT_SECRET:key(),SESSION_TOKEN_HASH_SECRET:key(),SESSION_ROTATION_ACTIVE_KEY_ID:'fixture',SESSION_ROTATION_KEYS:`fixture:${key()}`,SESSION_RECOVERY_ENCRYPTION_ACTIVE_KEY_ID:'fixture',SESSION_RECOVERY_ENCRYPTION_KEYS:`fixture:${key()}`,OPEN_API_ENCRYPTION_KEY:key(),WEBHOOK_SHARED_SECRET:key(),UPLOAD_DIR:`${process.cwd()}/uploads`};
async function port(){const server=net.createServer();server.listen(0,'127.0.0.1');await once(server,'listening');const value=server.address().port;server.close();await once(server,'close');return value;}
function base32Decode(value){const alphabet='ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';let bits=0,acc=0;const bytes=[];for(const ch of value.replace(/=+$/u,'').toUpperCase()){const digit=alphabet.indexOf(ch);a.notEqual(digit,-1,'invalid TOTP seed');acc=(acc<<5)|digit;bits+=5;if(bits>=8){bits-=8;bytes.push((acc>>bits)&255);}}return Buffer.from(bytes);}
function totp(seed,counter){const message=Buffer.alloc(8);message.writeBigUInt64BE(BigInt(counter));const digest=crypto.createHmac('sha1',seed).update(message).digest();const offset=digest[19]&15;return String((digest.readUInt32BE(offset)&0x7fffffff)%1_000_000).padStart(6,'0');}
async function nextOtp(email,seed){for(let attempt=0;attempt<65;attempt++){const {rows}=await db.query('SELECT last_otp_counter FROM users WHERE normalized_email=$1',[email]);const last=rows[0].last_otp_counter===null?-1:Number(rows[0].last_otp_counter);const current=Math.floor(Date.now()/30000),counter=Math.max(current-2,last+1);if(counter<=current+2)return totp(seed,counter);await new Promise(resolve=>setTimeout(resolve,1000));}throw Error('no available TOTP counter');}
async function stopChild(child){if(!child||child.exitCode!==null||child.signalCode!==null||child.pid===undefined)return;const closed=once(child,'close');child.kill('SIGTERM');await Promise.race([closed,new Promise(resolve=>setTimeout(resolve,3000))]);if(child.exitCode===null&&child.signalCode===null){child.kill('SIGKILL');await Promise.race([closed,new Promise(resolve=>setTimeout(resolve,3000))]);}}
async function boot(name,cmd,args,extra,health){
  const fd=fs.openSync(`${name}.log`,'w');
  const child=spawn(cmd,args,{env:{...env,...extra},stdio:['ignore',fd,fd]});fs.closeSync(fd);jobs.push(child);
  const spawnError=new Promise((_,reject)=>child.once('error',reject));
  try{for(let i=0;i<100;i++){if(child.exitCode!==null||child.signalCode!==null)throw Error(`${name} exited (${child.exitCode??child.signalCode}): ${fs.readFileSync(`${name}.log`,'utf8').slice(-1800)}`);try{if((await fetch(health,{signal:AbortSignal.timeout(400)})).ok)return child;}catch{}await Promise.race([new Promise(resolve=>setTimeout(resolve,100)),spawnError]);}throw Error(`${name} did not become ready: ${fs.readFileSync(`${name}.log`,'utf8').slice(-1800)}`);}catch(error){await stopChild(child);throw error;}
}
async function main(){await db.connect();a.equal((await db.query('select current_database() name')).rows[0].name,'webtopup_ci_guest_list');
const password='Fixture-Staff-Only-42!';for(const [name,permissions] of [['denied',['viewProducts','viewPayment']],['allowed',['viewTransactions']],['manual',['processManualTransaction','manageProducts']],['giveaway-step-up',['manageVouchers']]]) await db.query("insert into users(email,password_hash,name,role,active,permissions,role_updated_at,policy_updated_at) values($1,crypt($2,gen_salt('bf', 10)),$3,'cs',true,$4,now(),now())",[name+'@fixture.test',password,name,permissions]);
await db.query("insert into users(email,password_hash,name,role,active,permissions,role_updated_at,policy_updated_at) select 'dashboard@fixture.test',password_hash,'dashboard','cs',true,ARRAY['viewDashboard','viewReports','manageVouchers'],now(),now() from users where email='allowed@fixture.test'");
await db.query("insert into users(email,password_hash,name,role,active,permissions,role_updated_at,policy_updated_at) select 'deposits@fixture.test',password_hash,'deposits','cs',true,ARRAY['viewDeposits'],now(),now() from users where email='allowed@fixture.test'");
await db.query("insert into users(email,password_hash,name,role,active,role_updated_at,policy_updated_at) values('giveaway-member@fixture.test',crypt($1,gen_salt('bf', 10)),'giveaway member','member',true,now(),now())",[password]);
const giveawayFixture = (await db.query("insert into promo_giveaways(created_by,name,note,participant_filter,emails,winner_count,total_pool,min_amount,max_amount,seed,participant_count,status) select id,'Historical fixture giveaway','fixture note','members','[]'::jsonb,1,100,100,100,'historical-seed',1,'completed' from users where email='dashboard@fixture.test' returning id")).rows[0];
await db.query("insert into promo_giveaway_winners(giveaway_id,user_id,amount,position,balance_after,points_after) select $1,id,100,1,balance,points from users where email='giveaway-member@fixture.test'",[giveawayFixture.id]);
await db.query(`insert into products(code,name,price_basic,status,vendor_name) values('FIXTURE','Fixture Product',500,true,'tokovoucher'); insert into payment_categories(name,slug) values('Fixture Bank','fixture'); insert into payment_methods(name,category_id) select 'BCA',id from payment_categories where slug='fixture'; insert into payment_methods(name,category_id,status,operational_start,operational_end) select 'Closed fixture',id,'active','00:00','00:01' from payment_categories where slug='fixture'; insert into guest_transactions(invoice_number,idempotency_key,payload_digest,product_id,payment_method_id,target,whatsapp,amount,total_amount,expired_at,created_at,payment_status,transaction_status) select 'GUEST-'||i,'key-'||i,'digest',p.id,m.id,'target-'||i,'080000000',500,500,'2030-01-01','2026-02-01'::date+i,case when i=1 then 'waiting_payment' else 'paid' end,case when i=1 then 'pending' when i=2 then 'failed' else 'success' end from generate_series(1,3) i,products p,payment_methods m where p.code='FIXTURE' and m.name='BCA'`);
await db.query("insert into deposits(reference,payment_method_id,user_id,amount,status,assigned_to) select 'DEP-'||i,m.id,u.id,1000*i,case when i=1 then 'pending' else 'approved' end,case when i=1 then u.id end from payment_methods m,users u,generate_series(1,2) i where u.email='deposits@fixture.test' and m.name='BCA'");
await db.query("insert into products(code,name,price_basic,status,vendor_name) values('OFFLINE','Inactive fixture',500,false,'tokovoucher')");
await db.query("insert into vouchers(code,kind,amount,max_uses,created_by,created_at,updated_at) select 'FIXTURE-VOUCHER-'||i,'balance',1000*i,1,u.id,now()+i*interval '1 second',now()+i*interval '1 second' from generate_series(1,2) i cross join users u where u.email='allowed@fixture.test'");
await db.query(`insert into financial_transactions(reference_id,user_id,product_id,kind,amount,status,snapshot,target,created_at)
  select 'MANUAL-'||i,u.id,p.id,case when i=4 then 'guest' else 'member' end,100*i,
    (array['pending','failed','success','processing'])[i],'{}','manual-target-'||i,date '2026-02-01'+i
  from generate_series(1,4) i cross join products p cross join users u
  where p.code='FIXTURE' and u.email='allowed@fixture.test'`);
await db.query("update financial_transactions set updated_at=now() where reference_id in ('MANUAL-1','MANUAL-2','MANUAL-3','MANUAL-4')");
const api=await port(),bun=await port(),axum=await port(),directAxum=await port(), url=p=>`http://127.0.0.1:${p}`, upstream=url(api), origins=[url(bun),url(axum)];env.CORS_ORIGINS=origins.join(','); env.API_V2_UPSTREAM_URL=upstream;
await boot('api',`${bin}/webtopup-rust-api`,[],{API_V2_HOST:'127.0.0.1',API_V2_PORT:String(api)},upstream+'/health');
const axumApi=url(directAxum);
await boot('axum-api',`${bin}/webtopup-rust-api`,[],{API_V2_HOST:'127.0.0.1',API_V2_PORT:String(directAxum)},axumApi+'/health');
await boot('bun','bun',['--no-env-file',`${root}/server/src/index.ts`],{HOST:'127.0.0.1',PORT:String(bun)},origins[0]+'/api/v2/health');
await boot('axum',`${bin}/document_gateway`,[],{GATEWAY_AUTH_ENABLED:'true',GATEWAY_DOCUMENT_PORT:String(axum),GATEWAY_CLIENT_DIST:`${root}/rust-api/target/routing-parity/client/dist`,GATEWAY_UPLOAD_DIR:env.UPLOAD_DIR},origins[1]+'/api/v2/health');
async function login(name){const r=await fetch(origins[0]+'/api/v2/auth/staff/login',{method:'POST',headers:{origin:origins[0],'content-type':'application/json'},body:JSON.stringify({email:name+'@fixture.test',password})});const body=await r.json();a.equal(r.status,200,body.message);a.equal(body.user.role,'cs');a.ok(body.accessToken);return body.accessToken;}
const denied=await login('denied'),allowed=await login('allowed'),manual=await login('manual');
const dashboard=await login('dashboard');
const deposits=await login('deposits');
const productViewer=denied;
const axumHeaders = {'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,authorization:`Bearer ${dashboard}`};
const memberLoginHeaders = {'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,'content-type':'application/json'};
const memberLoginResponse = await fetch(axumApi+'/v2/auth/member/login',{method:'POST',headers:memberLoginHeaders,body:JSON.stringify({email:'giveaway-member@fixture.test',password})});
const memberLogin = await memberLoginResponse.json();a.equal(memberLoginResponse.status,200,JSON.stringify(memberLogin));a.ok(memberLogin.accessToken);
const rewardSqlMemberToken=memberLogin.accessToken;
const rewardSqlMemberId=String((await db.query("select id from users where email='giveaway-member@fixture.test'")).rows[0].id);
const rewardSqlForeignRef='00000000-0000-0000-0000-000000000001';
const rewardSqlPaths=['/v2/rewards/sql','/v2/rewards/sql/claim','/v2/rewards/sql/refund','/v2/rewards/sql/delete'];
for(const path of rewardSqlPaths){
  const response=await fetch(axumApi+path,{method:'POST',headers:{...memberLoginHeaders},body:'{}',signal:AbortSignal.timeout(5000)});
  a.equal(response.status,401,`rewards/sql ${path} unauthenticated: ${await response.text()}`);
}
const rewardSqlClaimBody=JSON.stringify({userRef:rewardSqlForeignRef,rewardId:999999,claimKey:'smoke-auth'});
const rewardSqlRefundBody=JSON.stringify({userRef:rewardSqlForeignRef,claimKey:'smoke-auth'});
for(const [path,body] of [['/v2/rewards/sql/claim',rewardSqlClaimBody],['/v2/rewards/sql/refund',rewardSqlRefundBody]]){
  const response=await fetch(axumApi+path,{method:'POST',headers:{...memberLoginHeaders,authorization:`Bearer ${rewardSqlMemberToken}`},body,signal:AbortSignal.timeout(5000)});
  a.equal(response.status,403,`rewards/sql ${path} identity mismatch: ${await response.text()}`);
}
for(const path of ['/v2/rewards/sql','/v2/rewards/sql/delete']){
  const response=await fetch(axumApi+path,{method:'POST',headers:{...memberLoginHeaders,authorization:`Bearer ${rewardSqlMemberToken}`},body:'{}',signal:AbortSignal.timeout(5000)});
  a.equal(response.status,403,`rewards/sql ${path} member permission: ${await response.text()}`);
}
const rewardSqlStaffBody=JSON.stringify({});
for(const path of ['/v2/rewards/sql','/v2/rewards/sql/delete']){
  const response=await fetch(axumApi+path,{method:'POST',headers:{...memberLoginHeaders,authorization:`Bearer ${manual}`},body:rewardSqlStaffBody,signal:AbortSignal.timeout(5000)});
  a.equal(response.status,400,`rewards/sql ${path} staff invalid payload: ${await response.text()}`);
}
const rewardSqlOwnClaimBody=JSON.stringify({userRef:rewardSqlMemberId,rewardId:999999,claimKey:'smoke-auth'});
const rewardSqlOwnRefundBody=JSON.stringify({userRef:rewardSqlMemberId,claimKey:'smoke-auth'});
for(const [path,body] of [['/v2/rewards/sql/claim',rewardSqlOwnClaimBody],['/v2/rewards/sql/refund',rewardSqlOwnRefundBody]]){
  const response=await fetch(axumApi+path,{method:'POST',headers:{...memberLoginHeaders,authorization:`Bearer ${rewardSqlMemberToken}`},body,signal:AbortSignal.timeout(5000)});
  a.equal(response.status,404,`rewards/sql ${path} authenticated missing reward: ${await response.text()}`);
}
if(process.env.REWARDS_SQL_AUTH_ONLY==='1'){console.log('rewards/sql auth smoke passed');return;}
const giveawayListUrl='/vouchers/giveaways?page=1&limit=30';
const directListResponse=await fetch(axumApi+`/v2${giveawayListUrl}`,{headers:axumHeaders,signal:AbortSignal.timeout(5000)});
a.equal(directListResponse.status,200);
const directList=await directListResponse.json();
a.equal(directList.items.length,1);
a.deepEqual([directList.items[0]._id,directList.items[0].name,directList.items[0].createdBy.name,directList.items[0].createdBy.email,directList.items[0].seed,directList.items[0].winnerCount,directList.items[0].participantCount,directList.items[0].status],[giveawayFixture.id,'Historical fixture giveaway','dashboard','dashboard@fixture.test','historical-seed',1,1,'completed']);
a.equal(directList.executionAvailable,false);
a.deepEqual(directList.meta,{page:1,limit:30,total:1,totalPages:1});
for(const [label,origin,token,status] of [['Bun anonymous',origins[0],null,401],['Bun denied',origins[0],denied,403]]){const response=await fetch(origin+'/api/v2'+giveawayListUrl,{headers:token?{authorization:`Bearer ${token}`}:{},signal:AbortSignal.timeout(5000)});a.equal(response.status,status,label);}
const bunListResponse=await fetch(origins[0]+'/api/v2'+giveawayListUrl,{headers:{authorization:`Bearer ${dashboard}`},signal:AbortSignal.timeout(5000)});
a.equal(bunListResponse.status,200);const bunList=await bunListResponse.json();a.deepEqual(bunList,directList,'giveaway list Bun proxy parity');
const publicGatewayGiveawayResponse=await fetch(origins[1]+'/api/v2'+giveawayListUrl,{signal:AbortSignal.timeout(5000)});
a.equal(publicGatewayGiveawayResponse.status,404,'document gateway deliberately excludes private giveaway routes');
const giveawayPayload = {name:'Fixture giveaway',totalPool:100,winnerCount:1,minAmount:100,maxAmount:100,note:'',participantFilter:'members',seed:'fixture-giveaway-seed'};
const jsonHeaders={'content-type':'application/json'};
const previewPath='/vouchers/giveaways/preview';
const directPreviewResponse=await fetch(axumApi+`/v2${previewPath}`,{method:'POST',headers:{...axumHeaders,...jsonHeaders},body:JSON.stringify(giveawayPayload),signal:AbortSignal.timeout(5000)});
a.equal(directPreviewResponse.status,200);const directPreview=await directPreviewResponse.json();
a.deepEqual([directPreview.name,directPreview.totalPool,directPreview.winnerCount,directPreview.minAmount,directPreview.maxAmount,directPreview.note,directPreview.eligibleMembers,directPreview.allocatedTotal,directPreview.seed,directPreview.executionAvailable],['Fixture giveaway',100,1,100,100,'',1,100,'fixture-giveaway-seed',false]);
const giveawayMemberId=String((await db.query("select id from users where email='giveaway-member@fixture.test'")).rows[0].id);
a.deepEqual(directPreview.winners.map(w=>[w.userId,w.email,w.name,w.amount]),[[giveawayMemberId,'giveaway-member@fixture.test','giveaway member',100]]);
for(const [label,origin,token,status] of [['Bun preview anonymous',origins[0],null,401],['Bun preview denied',origins[0],denied,403]]){const response=await fetch(origin+'/api/v2'+previewPath,{method:'POST',headers:{origin:origins[0],...(token?{authorization:`Bearer ${token}`}:{ }),...jsonHeaders},body:JSON.stringify(giveawayPayload),signal:AbortSignal.timeout(5000)});const body=await response.text();a.equal(response.status,status,`${label}: ${body}`);}
const bunPreviewResponse=await fetch(origins[0]+'/api/v2'+previewPath,{method:'POST',headers:{origin:origins[0],authorization:`Bearer ${dashboard}`,...jsonHeaders},body:JSON.stringify(giveawayPayload),signal:AbortSignal.timeout(5000)});
a.equal(bunPreviewResponse.status,200);a.deepEqual(await bunPreviewResponse.json(),directPreview,'giveaway preview Bun proxy parity');
const detailPath=`/vouchers/giveaways/${giveawayFixture.id}`;
const directDetailResponse=await fetch(axumApi+`/v2${detailPath}`,{headers:axumHeaders,signal:AbortSignal.timeout(5000)});
a.equal(directDetailResponse.status,200);const directDetail=await directDetailResponse.json();
a.deepEqual([directDetail._id,directDetail.createdBy.name,directDetail.createdBy.email,directDetail.seed,directDetail.allocatedTotal,directDetail.winners.length,directDetail.winners[0].userId,directDetail.winners[0].email,directDetail.winners[0].name,directDetail.winners[0].amount,directDetail.executionAvailable],[giveawayFixture.id,'dashboard','dashboard@fixture.test','historical-seed',100,1,giveawayMemberId,'giveaway-member@fixture.test','giveaway member',100,false]);
for(const [label,origin,token,status] of [['Bun detail anonymous',origins[0],null,401],['Bun detail denied',origins[0],denied,403]]){const response=await fetch(origin+'/api/v2'+detailPath,{headers:token?{authorization:`Bearer ${token}`}:{},signal:AbortSignal.timeout(5000)});a.equal(response.status,status,label);}
const bunDetailResponse=await fetch(origins[0]+'/api/v2'+detailPath,{headers:{authorization:`Bearer ${dashboard}`},signal:AbortSignal.timeout(5000)});
a.equal(bunDetailResponse.status,200);a.deepEqual(await bunDetailResponse.json(),directDetail,'giveaway detail Bun proxy parity');
const stepUserResponse=await fetch(axumApi+'/v2/auth/staff/login',{method:'POST',headers:{...axumHeaders,'content-type':'application/json'},body:JSON.stringify({email:'giveaway-step-up@fixture.test',password})});
const initialStepUser=await stepUserResponse.json();a.equal(stepUserResponse.status,200,JSON.stringify(initialStepUser));a.ok(initialStepUser.accessToken);a.ok(initialStepUser.session?.sessionId);
const stepHeaders={'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,authorization:`Bearer ${initialStepUser.accessToken}`,'x-webtopup-session-id':initialStepUser.session.sessionId};
const setupResponse=await fetch(axumApi+'/v2/auth/2fa/setup',{method:'POST',headers:stepHeaders});
const setup=await setupResponse.json();a.equal(setupResponse.status,200,JSON.stringify(setup));
const seed=base32Decode(setup.secret);
const confirmResponse=await fetch(axumApi+'/v2/auth/2fa/confirm',{method:'POST',headers:{...stepHeaders,'content-type':'application/json'},body:JSON.stringify({code:await nextOtp('giveaway-step-up@fixture.test',seed),recoveryToken:initialStepUser.recoveryToken})});
const confirmed=await confirmResponse.json();a.equal(confirmResponse.status,200,JSON.stringify(confirmed));a.equal(confirmed.enabled,true);a.ok(confirmed.accessToken);
const challengeResponse=await fetch(axumApi+'/v2/auth/staff/login',{method:'POST',headers:{...axumHeaders,'content-type':'application/json'},body:JSON.stringify({email:'giveaway-step-up@fixture.test',password})});
const challenge=await challengeResponse.json();a.equal(challengeResponse.status,200,JSON.stringify(challenge));a.equal(challenge.requiresTwoFactor,true);
const loginVerifyResponse=await fetch(axumApi+'/v2/auth/2fa/login-verify',{method:'POST',headers:{...axumHeaders,'content-type':'application/json'},body:JSON.stringify({challengeToken:challenge.challengeToken,code:await nextOtp('giveaway-step-up@fixture.test',seed)})});
const authenticated=await loginVerifyResponse.json();a.equal(loginVerifyResponse.status,200,JSON.stringify(authenticated));a.ok(authenticated.accessToken);a.ok(authenticated.session?.sessionId);
const csrfFixture='fixture-csrf-token-1234567890';
const bunAuthHeaders={origin:origins[0],'content-type':'application/json',authorization:`Bearer ${authenticated.accessToken}`,cookie:`wb_refresh=${authenticated.refreshToken}; wb_rotation_recovery=${authenticated.recoveryToken}; wb_csrf=${csrfFixture}`,'x-csrf-token':csrfFixture};
const grantResponse=await fetch(origins[0]+'/api/v2/auth/step-up',{method:'POST',headers:bunAuthHeaders,body:JSON.stringify({password,otp:await nextOtp('giveaway-step-up@fixture.test',seed),actionGroup:'finance.adjust_balance'})});
const grant=await grantResponse.json();a.equal(grantResponse.status,200,JSON.stringify(grant));a.equal(grant.actionGroup,'finance.adjust_balance');a.ok(grant.stepUpToken);
const authenticatedHeaders={origin:origins[0],'content-type':'application/json',authorization:`Bearer ${authenticated.accessToken}`};
const giveawayStepHeaders={...authenticatedHeaders,'x-step-up-token':grant.stepUpToken,'idempotency-key':'giveaway-disabled-valid-step-up'};
const noStepUpResponse=await fetch(origins[0]+'/api/v2/vouchers/giveaways',{method:'POST',headers:{...authenticatedHeaders,origin:origins[0],'idempotency-key':'giveaway-missing-step-up'},body:JSON.stringify(giveawayPayload),signal:AbortSignal.timeout(5000)});
a.equal(noStepUpResponse.status,403);a.equal((await noStepUpResponse.json()).error.code,'AUTH_STEP_UP_REQUIRED');
const spoofedStepUpResponse=await fetch(origins[0]+'/api/v2/vouchers/giveaways',{method:'POST',headers:{...authenticatedHeaders,origin:origins[0],'idempotency-key':'giveaway-spoofed-step-up','x-step-up-token':'not-a-signed-grant','x-webtopup-step-up-group':'finance.adjust_balance'},body:JSON.stringify(giveawayPayload),signal:AbortSignal.timeout(5000)});
a.equal(spoofedStepUpResponse.status,403);a.equal((await spoofedStepUpResponse.json()).error.code,'AUTH_STEP_UP_REQUIRED');
const beforeSideEffects=await db.query("select (select balance from users where email='giveaway-member@fixture.test') balance,(select count(*) from promo_giveaways)::int campaigns,(select count(*) from promo_giveaway_winners)::int winners,(select count(*) from promo_giveaway_claims)::int claims,(select count(*) from ledger_entries)::int ledger,(select count(*) from financial_audits)::int audits");
const disabledExecutionResponse=await fetch(origins[0]+'/api/v2/vouchers/giveaways',{method:'POST',headers:{...giveawayStepHeaders,origin:origins[0]},body:JSON.stringify(giveawayPayload),signal:AbortSignal.timeout(5000)});
const disabledExecutionBody=await disabledExecutionResponse.json();a.equal(disabledExecutionResponse.status,503,JSON.stringify(disabledExecutionBody));a.equal(disabledExecutionBody.error.code,'GIVEAWAY_TRANSACTIONS_UNAVAILABLE');
const afterSideEffects=await db.query("select (select balance from users where email='giveaway-member@fixture.test') balance,(select count(*) from promo_giveaways)::int campaigns,(select count(*) from promo_giveaway_winners)::int winners,(select count(*) from promo_giveaway_claims)::int claims,(select count(*) from ledger_entries)::int ledger,(select count(*) from financial_audits)::int audits");
a.deepEqual(afterSideEffects.rows,beforeSideEffects.rows,'disabled execute must not change financial or giveaway state');
await db.query("insert into payment_categories(name,slug,status,sort_order) values('Offline Bank','offline-bank','inactive',2)");
await db.query("insert into payment_methods(name,category_id,account_number,account_name,status) select 'Offline fixture',id,'000123','Fixture receiver','inactive' from payment_categories where slug='offline-bank'");
await db.query("insert into categories(name,slug,status,is_active,sort_order) values('Second','second',false,false,2),('First','first',true,true,1)");
await db.query("insert into operators(category_id,name,slug,sort_order) select id, 'Operator '||name,slug,sort_order from categories where slug in ('first','second')");
await db.query("insert into product_types(category_id,operator_id,name,slug,sort_order,status) select category_id,id,'Type '||slug,slug,sort_order,slug='first' from operators where slug in ('first','second')");
const sortingScope=(await db.query("select category_id,operator_id,id from product_types where slug='first'")).rows[0];
await db.query("update products set category_id=$1,operator_id=$2,product_type_id=$3,sort_order=7,created_at=case code when 'OFFLINE' then date '2025-01-01' else date '2025-01-02' end where code in ('FIXTURE','OFFLINE')",[sortingScope.category_id,sortingScope.operator_id,sortingScope.id]);
await db.query("with sale as (insert into content_flash_sales(name,start_date,end_date) values('Fixture sale',now()-interval '1 day',now()+interval '1 day') returning id) insert into content_flash_products(flash_sale_id,product_id,discount_type,discount_value,stock,sold_count) select sale.id,p.id,'fixed',10,8,2 from sale,products p where p.code='FIXTURE'");
const baseline = new Map();
async function request(origin,label,token,path,status){
  const gateway=origin===origins[0]?'Bun':'Axum';
  const r=await fetch(origin+'/api/v2/'+path,{headers:token?{authorization:'Bearer '+token}:{},signal:AbortSignal.timeout(5000)});
  const body=await r.json();
  if(['notifications allowed','notification summary allowed'].includes(label) && r.status===200){const time=body.generatedAt??body.generated_at;if(time!==undefined)a.match(String(time),/^\d+$/);delete body.generatedAt;delete body.generated_at;}
  if(label.startsWith('stuck ') && r.status===200){for(const item of body.items){a.ok(Number.isFinite(item.ageMinutes));delete item._id;delete item.ageMinutes;delete item.createdAt;delete item.updatedAt;}}
  if(label==='notification summary allowed' && r.status===200)delete body.user;
  a.equal(r.status,status,`${gateway} ${label}: ${body.message}`);
  if(gateway==='Bun')baseline.set(label,body);else a.deepEqual(body,baseline.get(label),`${label}: response parity`);
  console.log(`PASS ${gateway} ${label} (${status})`);
  return body;
}
async function compare(origin,label,token,query,status,ids,total,page,limit){
  const body=await request(origin,label,token,'guest-transactions'+query,status);
  if(ids){
    const {items,meta,summary,followUpCounts}=body;
    a.deepEqual(items.map(i=>i.invoiceNumber),ids.map(i=>'GUEST-'+i));
    a.deepEqual(meta,{total,page,limit,totalPages:Math.max(1,Math.ceil(total/limit))});
    a.equal(summary.total,3);
    a.equal(followUpCounts.refundMissing,1);
  }
}
for(const origin of origins){
  const operatorId=(await db.query("select id from operators where slug='first'")).rows[0].id;
  const detailPath='operators/admin/'+operatorId;
  await request(origin,'operator detail anonymous',null,detailPath,401);
  await request(origin,'operator detail denied',dashboard,detailPath,403);
  const detail=await request(origin,'operator detail valid',productViewer,detailPath,200);
  const activeMethodsPath='payment-methods/active';
  await request(origin,'active methods anonymous',null,activeMethodsPath,401);
  const activeForStaff=await request(origin,'active methods staff session',productViewer,activeMethodsPath,200);
  a.deepEqual(activeForStaff.map(m=>m.name),['BCA']);
  a.deepEqual([detail.name,detail.categoryId.name],['Operator First','First']);
  await request(origin,'operator detail missing',productViewer,'operators/admin/00000000-0000-0000-0000-000000000000',404);
  const sortingPath='products/admin/sorting';
  await request(origin,'sorting anonymous',null,sortingPath,401);
  await request(origin,'sorting denied',dashboard,sortingPath,403);
  await request(origin,'sorting missing scope',productViewer,sortingPath,400);
  for(const [key,id] of Object.entries({categoryId:sortingScope.category_id,operatorId:sortingScope.operator_id,productTypeId:sortingScope.id})){
    const rows=await request(origin,'sorting '+key,productViewer,sortingPath+'?'+key+'='+id,200);
    a.deepEqual(rows.map(r=>[r.code,r.sortOrder]),[['OFFLINE',7],['FIXTURE',7]]);
  }
  const typeDetailPath='product-types/admin/'+sortingScope.id;
  await request(origin,'product type detail anonymous',null,typeDetailPath,401);
  await request(origin,'product type detail denied',dashboard,typeDetailPath,403);
  const typeDetail=await request(origin,'product type detail valid',productViewer,typeDetailPath,200);
  a.deepEqual([typeDetail.name,typeDetail.status],['Type first',true]);
  await request(origin,'product type detail missing',productViewer,'product-types/admin/00000000-0000-0000-0000-000000000000',404);
  const methodsPath='payment-methods/admin/all';
  await request(origin,'payment methods anonymous',null,methodsPath,401);
  await request(origin,'payment methods denied',dashboard,methodsPath,403);
  const methods=await request(origin,'payment methods authorized',productViewer,methodsPath,200);
  a.deepEqual(methods.map(m=>m.name).sort(),['BCA','Closed fixture','Offline fixture']);
  const offline=methods.find(m=>m.name==='Offline fixture');
  a.deepEqual([offline.status,offline.category.slug,offline.accountNumber,offline.accountName],['inactive','offline-bank','000123','Fixture receiver']);
  const typePath='product-types/admin/all';
  await request(origin,'product types anonymous',null,typePath,401);
  await request(origin,'product types denied',dashboard,typePath,403);
  const types=await request(origin,'product types authorized',productViewer,typePath,200);
  a.deepEqual(types.map(t=>[t.name,t.status]),[['Type first',true],['Type second',false]]);
  const operatorPath='operators/admin/all';
  await request(origin,'operators anonymous',null,operatorPath,401);
  await request(origin,'operators denied',dashboard,operatorPath,403);
  const operators=await request(origin,'operators authorized',productViewer,operatorPath,200);
  a.deepEqual(operators.map(o=>[o.name,o.categoryId.name]),[['Operator First','First'],['Operator Second','Second']]);
  const catalogPath='categories/admin/all';
  await request(origin,'catalog categories anonymous',null,catalogPath,401);
  await request(origin,'catalog categories denied',dashboard,catalogPath,403);
  const catalog=await request(origin,'catalog categories authorized',productViewer,catalogPath,200);
  a.deepEqual(catalog.map(c=>c.name),['First','Second']);
  const salePath='flash-sales/admin/all';
  await request(origin,'flash sale anonymous',null,salePath,401);
  await request(origin,'flash sale viewProducts only without manageProducts',productViewer,salePath,403);
  const sales=await request(origin,'flash sale authorized',manual,salePath,200);
  a.deepEqual(sales.map(s=>[s.name,s.statusKey,s.productCount,s.summary.remainingStock]),[['Fixture sale','live',1,6]]);
  const categoryPath='payment-categories/admin/all';
  await request(origin,'categories anonymous',null,categoryPath,401);
  await request(origin,'categories denied',dashboard,categoryPath,403);
  const categories=await request(origin,'categories allowed',productViewer,categoryPath,200);
  a.deepEqual(categories.map(c=>[c.name,c.status]),[['Fixture Bank','active'],['Offline Bank','inactive']]);
  const productPath='products/admin/all';
  await request(origin,'products anonymous',null,productPath,401);
  await request(origin,'products denied',dashboard,productPath,403);
  for(const [qs,codes] of [['',['FIXTURE','OFFLINE']],['?status=active',['FIXTURE']],['?status=inactive',['OFFLINE']]]){
    const rows=await request(origin,'products '+(qs||'all'),productViewer,productPath+qs,200);
    a.deepEqual(rows.map(row=>row.code).sort(),codes);
  }
  const depositPath='deposits/admin/list';
  await request(origin,'deposit anonymous',null,depositPath,401);
  await request(origin,'deposit denied',dashboard,depositPath,403);
  await request(origin,'deposit invalid assignment',deposits,depositPath+'?assignment=invalid',400);
  for(const [qs,total,amount] of [['?limit=1&page=2',2,null],['?assignment=mine',1,1000],['?status=approved',1,2000],['?assignment=locked',0,null]]){
    const result=await request(origin,'deposit '+qs,deposits,depositPath+qs,200);
    a.equal(result.meta.total,total);a.equal(result.summary.total,total);a.equal(result.items.length,Math.min(total,1));
    if(amount!==null)a.equal(result.items[0].amount,amount);
  }
  await request(origin,'notifications anonymous',null,'notifications/admin',401);
  await request(origin,'notifications unauthorized',allowed,'notifications/admin',403);
  const notices=await request(origin,'notifications allowed',dashboard,'notifications/admin',200);
  await request(origin,'notification summary anonymous',null,'notifications/admin/summary',401);
  await request(origin,'notification summary unauthorized',allowed,'notifications/admin/summary',403);
  const summary=await request(origin,'notification summary allowed',dashboard,'notifications/admin/summary',200);
  a.deepEqual([summary.ok,summary.service,summary.apiPrefix??'/v2',summary.source], [true,'webtopup-api-v2','/v2','postgresql-snapshot']);
  delete summary.user;
  const bySeverity={critical:0,warning:0,info:0};for(const n of notices.notifications)bySeverity[n.severity]++;
  const unread=notices.notifications.filter(n=>n.unread).length;
  a.deepEqual([summary.total,summary.unread,summary.critical,summary.warning,summary.info,summary.top.length],[notices.total,unread,bySeverity.critical,bySeverity.warning,bySeverity.info,Math.min(5,notices.total)]);
  a.ok(summary.categories && Object.values(summary.categories).every(Number.isInteger));
  a.deepEqual(summary.top,notices.notifications.slice(0,5));
  for (const [label,token,status] of [['dashboard report anonymous',null,401],['dashboard report without viewDashboard',denied,403],['dashboard report allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/reports/dashboard',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.json();a.equal(r.status,status,`Axum ${label}: ${body.message??body.error?.message}`);
    if(status===200){a.ok(body.summary&&body.quickStats&&body.revenueBreakdown);delete body.lastUpdatedAt;}
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['dashboard report anonymous',null,401],['dashboard report without viewDashboard',denied,403],['dashboard report allowed',dashboard,200]]) {
    const body=await request(origins[0],label,token,'reports/dashboard',status);
    if(status===200){a.ok(body.summary&&body.quickStats&&body.revenueBreakdown);delete body.lastUpdatedAt;}
  }
  for (const [label,token,status] of [['sales report anonymous',null,401],['sales report without viewReports',denied,403],['sales report allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/reports/sales',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.json();a.equal(r.status,status,`Axum ${label}: ${body.message??body.error?.message}`);
    if(status===200)a.ok(body.summary && Array.isArray(body.dailyData));
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['sales report anonymous',null,401],['sales report without viewReports',denied,403],['sales report allowed',dashboard,200]]) {
    const body=await request(origins[0],label,token,'reports/sales',status);
    if(status===200)a.ok(body.summary && Array.isArray(body.dailyData));
  }
  for (const [label,token,status] of [['sales summary alias anonymous',null,401],['sales summary alias without viewReports',denied,403],['sales summary alias allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/reports/sales/summary',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.json();a.equal(r.status,status,`Axum ${label}: ${body.message??body.error?.message}`);
    if(status===200)a.ok(body.summary && Array.isArray(body.dailyData));
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['sales summary alias anonymous',null,401],['sales summary alias without viewReports',denied,403],['sales summary alias allowed',dashboard,200]]) {
    const body=await request(origins[0],label,token,'reports/sales/summary',status);
    if(status===200)a.ok(body.summary && Array.isArray(body.dailyData));
  }
  for (const [label,token,status] of [['promo export anonymous',null,401],['promo export without viewReports',denied,403],['promo export allowed',dashboard,200]]) {
    const r=await fetch(origins[0]+'/api/v2/reports/promo/export',{headers:token?{authorization:'Bearer '+token}:{},signal:AbortSignal.timeout(5000)});
    const text=await r.text();a.equal(r.status,status,`Bun ${label}`);
    if(status===200){a.match(r.headers.get('content-type')||'',/text\/csv/i);a.ok(text.length>0);}
    baseline.set(label,{status,text,contentType:r.headers.get('content-type')});console.log(`PASS Bun ${label} (${status})`);
  }
  for (const [label,token,status] of [['promo export anonymous',null,401],['promo export without viewReports',denied,403],['promo export allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/reports/promo/export',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const text=await r.text();a.equal(r.status,status,`Axum ${label}`);
    if(status===200){a.match(r.headers.get('content-type')||'',/text\/csv/i);a.equal(text,baseline.get(label).text,'promo export CSV parity');}
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['promo report anonymous',null,401],['promo report without viewReports',denied,403],['promo report allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/reports/promo',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.json();a.equal(r.status,status,`Axum ${label}: ${body.message??body.error?.message}`);
    if(status===200)a.ok(body.ok && body.range);
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['promo report anonymous',null,401],['promo report without viewReports',denied,403],['promo report allowed',dashboard,200]]) {
    const body=await request(origins[0],label,token,'reports/promo',status);
    if(status===200)a.ok(body.ok && body.range);
  }
  for (const [label,token,status] of [['voucher list anonymous',null,401],['voucher list denied',allowed,403],['voucher list allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/vouchers',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.json();a.equal(r.status,status,`Axum ${label}: ${body.message??body.error?.message}`);
    if(status===200){a.ok(Array.isArray(body.items));a.deepEqual(body.items.map(v=>v.code),['FIXTURE-VOUCHER-2','FIXTURE-VOUCHER-1']);a.deepEqual([body.meta.total,body.summary.total],[2,2]);}
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['voucher list anonymous',null,401],['voucher list denied',allowed,403],['voucher list allowed',dashboard,200]]) {
    const body=await request(origins[0],label,token,'vouchers',status);
    if(status===200){a.ok(Array.isArray(body.items));a.deepEqual(body.items.map(v=>v.code),['FIXTURE-VOUCHER-2','FIXTURE-VOUCHER-1']);a.deepEqual([body.meta.total,body.summary.total],[2,2]);}
  }
  for (const [label,token,status] of [['ops snapshot anonymous',null,401],['ops snapshot without viewDashboard',denied,403],['ops snapshot allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/dashboard/ops-snapshot',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.json();a.equal(r.status,status,`Axum ${label}: ${body.message??body.error?.message}`);
    if(status===200){a.equal(body.ok,true);a.equal(body.service,'webtopup-api-v2');a.ok(body.transactions_today&&body.deposits&&body.vendors&&body.stuck&&body.promo);}
    console.log(`PASS Axum ${label} (${status})`);
  }
  for (const [label,token,status] of [['ops snapshot anonymous',null,401],['ops snapshot without viewDashboard',denied,403],['ops snapshot allowed',dashboard,200]]) {
    const body=await request(origins[0],label,token,'dashboard/ops-snapshot',status);
    if(status===200){a.equal(body.ok,true);a.equal(body.service,'webtopup-api-v2');a.ok(body.transactions_today&&body.deposits&&body.vendors&&body.stuck&&body.promo);}
  }
  for (const [label,token,status] of [['voucher export anonymous',null,401],['voucher export denied',allowed,403],['voucher export allowed',dashboard,200]]) {
    const r=await fetch(origins[0]+'/api/v2/vouchers/export',{headers:token?{authorization:'Bearer '+token}:{},signal:AbortSignal.timeout(5000)});
    const body=await r.text();a.equal(r.status,status,`Bun ${label}`);
    if(status===200){a.match(r.headers.get('content-type')||'',/text\/csv/i);a.ok(body.includes('FIXTURE-VOUCHER-1')&&body.includes('FIXTURE-VOUCHER-2'));}
    baseline.set(label,{body,contentType:r.headers.get('content-type')});console.log(`PASS Bun ${label} (${status})`);
  }
  for (const [label,token,status] of [['voucher export anonymous',null,401],['voucher export denied',allowed,403],['voucher export allowed',dashboard,200]]) {
    const r=await fetch(axumApi+'/v2/vouchers/export',{headers:{'x-api-v2-proxy-secret':env.API_V2_PROXY_SECRET,...(token?{authorization:'Bearer '+token}:{})},signal:AbortSignal.timeout(5000)});
    const body=await r.text();a.equal(r.status,status,`Axum ${label}`);
    if(status===200){a.match(r.headers.get('content-type')||'',/text\/csv/i);a.deepEqual({body,contentType:r.headers.get('content-type')},baseline.get(label),'voucher export CSV parity');}
    console.log(`PASS Axum ${label} (${status})`);
  }
  a.equal(notices.total,notices.notifications.length);
  const path='transactions/manual';
  await request(origin,'manual anonymous',null,path,401);
  await request(origin,'manual viewTransactions only',allowed,path,403);
  await request(origin,'manual invalid date',manual,path+'?startDate=invalid',400);
  for(const [query,matching,page,limit] of [
    ['', [2,1],1,20],
    ['?scope=all',[3,2,1],1,20],
    ['?page=2&limit=1',[2,1],2,1],
    ['?status=success',[3],1,20],
    ['?search=MANUAL-target-2',[2],1,20],
    ['?search=manual-target-2&status=pending',[],1,20],
  ]){
    const {items,meta,summary}=await request(origin,'manual '+(query||'actionable'),manual,path+query,200);
    const statuses=['','pending','failed','success'];
    const ids=matching.slice((page-1)*limit,page*limit);
    a.deepEqual(items.map(i=>[i.referenceId,i.target,i.status,i.amount,i.product.code,i.user.email]),
      ids.map(id=>[`MANUAL-${id}`,`manual-target-${id}`,statuses[id],100*id,'FIXTURE','allowed@fixture.test']));
    a.deepEqual(meta,{page,limit,total:matching.length,totalPages:Math.max(1,Math.ceil(matching.length/limit))});
    const expected={total:matching.length,pending:0,processing:0,failed:0,success:0,amountTotal:0};
    for(const id of matching){expected[statuses[id]]++;expected.amountTotal+=100*id;}
    a.deepEqual(summary,expected);
  }
  await compare(origin,'anonymous',null,'',401);
  await compare(origin,'staff without viewTransactions',denied,'',403);
  for(const [query,ids,total,page,limit] of [
    ['', [3,2,1],3,1,20],
    ['?page=1&limit=2',[3,2],3,1,2],
    ['?page=2&limit=2',[1],3,2,2],
    ['?page=3&limit=2',[],3,3,2],
    ['?search=target-1',[1],1,1,20],
    ['?paymentStatus=paid',[3,2],2,1,20],
    ['?transactionStatus=success',[3],1,1,20],
    ['?followUp=refund_missing',[2],1,1,20],
    ['?search=target-1&paymentStatus=paid',[],0,1,20],
  ])await compare(origin,'allowed '+(query||'unfiltered'),allowed,query,200,ids,total,page,limit);
  await db.query("insert into financial_transactions(reference_id,user_id,product_id,kind,amount,status,snapshot,target,created_at,updated_at) select 'STUCK-NEW',u.id,p.id,'member',700,'processing',jsonb_build_object('vendorTrxId','VENDOR-NEW','customerRefId','CUSTOMER-NEW'),'stuck-new',now()-interval '3 hours',now()-interval '20 minutes' from users u,products p where u.email='allowed@fixture.test' and p.code='FIXTURE'; insert into financial_transactions(reference_id,user_id,product_id,kind,amount,status,snapshot,target,created_at,updated_at) select 'STUCK-OLD',u.id,p.id,'member',800,'pending',jsonb_build_object('vendorTrxId','VENDOR-OLD','customerRefId','CUSTOMER-OLD'),'stuck-old',now()-interval '5 hours',now()-interval '60 minutes' from users u,products p where u.email='allowed@fixture.test' and p.code='FIXTURE'")
  const stuckPath='transactions/stuck';
  await request(origin,'stuck anonymous',null,stuckPath,401);
  await request(origin,'stuck denied',denied,stuckPath,403);
  const stuck=await request(origin,'stuck default',allowed,stuckPath,200);
  a.equal(stuck.thresholdMinutes,15);a.equal(stuck.total,2);a.deepEqual(stuck.items.map(i=>i.referenceId),['STUCK-OLD','STUCK-NEW']);
  a.deepEqual([stuck.items[0].referenceId,stuck.items[0].vendorTrxId,stuck.items[0].customerRefId,stuck.items[0].user.email,stuck.items[0].product.code],['STUCK-OLD','VENDOR-OLD','CUSTOMER-OLD','allowed@fixture.test','FIXTURE']);
  a.deepEqual([stuck.items[1].referenceId,stuck.items[1].vendorTrxId,stuck.items[1].customerRefId,stuck.items[1].user.email,stuck.items[1].product.code],['STUCK-NEW','VENDOR-NEW','CUSTOMER-NEW','allowed@fixture.test','FIXTURE']);
  const recent=await request(origin,'stuck recent threshold',allowed,stuckPath+'?thresholdMinutes=30',200);
  a.equal(recent.thresholdMinutes,30);a.equal(recent.total,1);a.deepEqual(recent.items.map(i=>i.referenceId),['STUCK-OLD']);
  const strict=await request(origin,'stuck strict threshold empty',allowed,stuckPath+'?thresholdMinutes=180',200);
  a.equal(strict.thresholdMinutes,180);a.equal(strict.total,0);a.deepEqual(strict.items,[]);
  const limit=await request(origin,'stuck capped limit',allowed,stuckPath+'?limit=1000',200);
  a.equal(limit.thresholdMinutes,15);a.equal(limit.total,2);a.deepEqual(limit.items.map(i=>i.referenceId),['STUCK-OLD','STUCK-NEW']);
  await db.query("delete from financial_transactions where reference_id in ('STUCK-NEW','STUCK-OLD')");
}
}

main().catch(e=>{console.error(e);process.exitCode=1;}).finally(async()=>{await Promise.all(jobs.map(stopChild));await db.end();});
