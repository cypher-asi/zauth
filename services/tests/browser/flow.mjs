import {chromium} from 'playwright-core';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
import zos from '../../integrations/zos/session.cjs';
import {readFile} from 'node:fs/promises';
import {request} from 'node:http';
import {fileURLToPath} from 'node:url';
import {join,extname} from 'node:path';
const issuer=process.env.ZERO_AUTH_AUDIENCE, rp='https://rp.example.test', cb=rp+'/callback';
const web=fileURLToPath(new URL('../../web/',import.meta.url));
const browser=await chromium.launch({executablePath:process.env.CHROME_BIN||undefined});
const kitPass='test only passphrase for ZERO recovery';
function unix(socket,method,path,headers,body){
  return new Promise((resolve,reject)=>{
    const req=request({socketPath:socket,method,path,headers},res=>{const chunks=[];res.on('data',d=>chunks.push(d));res.on('end',()=>resolve({status:res.statusCode,headers:res.headers,body:Buffer.concat(chunks)}));});
    req.on('error',reject);req.end(body);
  });
}
async function context(){
  const ctx=await browser.newContext();
  await ctx.route('**/*',async route=>{
    const req=route.request(),url=new URL(req.url());
    if (![issuer,rp].includes(url.origin))return route.abort();
    const path=url.pathname;
    if(path.startsWith('/ui/')||path==='/'||path==='/oauth/authorize'||url.origin===rp){
      if(url.origin===rp&&!path.startsWith('/ui/'))return route.fulfill({contentType:'text/html',body:'<title>Test RP</title>'});
      const file=path.startsWith('/ui/')?path.slice(4):'index.html';
      const types={'.html':'text/html','.js':'application/javascript','.wasm':'application/wasm','.css':'text/css'};
      return route.fulfill({contentType:types[extname(file)],body:await readFile(join(web,file))});
    }
    const isVault=path.startsWith('/vault/'), socket=process.env[isVault?'ZERO_VAULT_SOCKET':'ZERO_AUTH_SOCKET'];
    const response=await unix(socket,req.method(),(isVault?path.slice(6):path)+url.search,req.headers(),req.postDataBuffer());
    delete response.headers['transfer-encoding'];delete response.headers['connection'];
    await route.fulfill(response);
  });
  return ctx;
}
async function signUp(ctx,mode){
  const page=await ctx.newPage();page.setDefaultTimeout(20000);
  if(mode==='self_custody')await page.route('**/v1/accounts',r=>r.fulfill({status:503,body:''}),{times:1});
  await page.goto(issuer);await page.locator('#signup input[value="'+mode+'"]').check();await page.getByRole('button',{name:'Create account'}).click();
  if(mode==='self_custody'){
    await page.getByText('Request failed (503). Check the details and try again.').waitFor();
    await page.getByRole('button',{name:'Resume creating this account'}).click();
  }
  await page.locator('#kitpass').fill(kitPass);
  const download=page.waitForEvent('download');await page.locator('#download').click();
  const file=await (await download).path();assert.ok(file);
  await page.locator('#finish').click();await page.locator('#signed').waitFor();
  return {page,file,account:await page.locator('#account').innerText()};
}
async function emailSignIn(page,method,account){
  await page.locator('#logout').click();
  const panel=page.locator('#email-login');
  if(!await panel.evaluate(node=>node.open))await panel.locator('summary').click();
  await page.locator('#login-email').fill('owner@example.test');
  await page.locator('#email-method').selectOption(method);
  await page.getByRole('button',{name:'Send sign-in email'}).click();
  await page.locator('#email-finish').waitFor();
  const msg=JSON.parse(await readFile(process.env.TEST_MAIL_CAPTURE,'utf8'));
  assert.equal(msg.purpose,'signin_'+method);
  const pending=await page.evaluate(()=>JSON.parse(sessionStorage.getItem('zero-email-request:/')));
  const approval={id:pending.id,method};
  if(method==='code'){
    const wrong=msg.code==='00000000'?'00000001':'00000000';
    await page.locator('#login-code').fill(wrong);await page.locator('#email-code button').click();
    await page.getByText(/Request failed .401/).waitFor();
    await page.locator('#login-code').fill(msg.code);await page.locator('#email-code button').click();
    approval.secret=msg.code;
  }else{
    const other=await context(),opener=await other.newPage();
    await opener.goto(msg.link);
    await opener.locator('#confirm-link').waitFor();
    assert.equal(new URL(opener.url()).hash,'');
    await page.locator('#email-finish').click();
    await page.getByText(/Request failed .401/).waitFor();
    await opener.locator('#confirm-link').click();
    await opener.getByText(/Approved. Return/).waitFor();
    assert.equal(await opener.locator('#signed').isVisible(),false);
    await other.close();
    await page.reload();await page.locator('#email-finish').click();
    approval.secret=new URL(msg.link).hash.split('.')[1];
  }
  await page.locator('#signed').waitFor();
  assert.equal(await page.locator('#account').innerText(),account);
  const replay=await page.evaluate(async proof=>(await fetch('/v1/email-login/approve',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(proof)})).status,approval);
  assert.equal(replay,401);
}
async function relyingParty(page){
  await page.locator('#register').locator('..').locator('summary').click();
  await page.locator('#appname').fill('zOS test');await page.locator('#redirect').fill(cb);
  await page.getByRole('button',{name:'Register application'}).click();
  await page.waitForFunction(()=>document.getElementById('registered').textContent.includes('Client ID'));
  const clientId=(await page.locator('#registered').innerText()).split(' ').pop();
  await page.goto(rp);
  const cfg={issuer,clientId,redirectUri:cb};
  await page.evaluate(async cfg=>{const {zeroAuth}=await import('/ui/sdk.js');await zeroAuth(cfg).start();},cfg);
  await page.waitForURL(issuer+'/oauth/authorize?**');
  await page.getByRole('button',{name:'Sign in with this device'}).click();
  await page.getByRole('button',{name:'Share my account ID'}).click();
  await page.waitForURL(cb+'?**');
  const result=await page.evaluate(async cfg=>{
    const {zeroAuth,verifyIdToken}=await import('/ui/sdk.js');const sdk=zeroAuth(cfg);
    const t=await sdk.finish();const jwks=await (await fetch(cfg.issuer+'/oauth/jwks')).json();
    const me=await (await fetch(cfg.issuer+'/oauth/userinfo',{headers:{Authorization:'Bearer '+t.accessToken}})).json();
    let rejected=false;try{verifyIdToken(t.idToken,jwks,cfg.issuer,cfg.clientId,'invalid-nonce');}catch{rejected=true;}
    let replay=false;try{await sdk.finish();}catch{replay=true;}
    await fetch(cfg.issuer+'/oauth/revoke',{method:'POST',body:new URLSearchParams({token:t.accessToken,client_id:cfg.clientId})});
    const revoked=await fetch(cfg.issuer+'/oauth/userinfo',{headers:{Authorization:'Bearer '+t.accessToken}});
    return {sub:t.subject,resource:me.sub,rejected,replay,status:revoked.status};
  },cfg);
  assert.equal(result.sub,result.resource);assert.ok(result.rejected&&result.replay);assert.equal(result.status,401);
  return result.sub;
}
async function migratedZos(page,account){
  const clientId=process.env.ZERO_AUTH_ZOS_CLIENT_ID;
  const legacy='b0959f29-49ea-47b0-91e2-4fbdbf50ea1b';
  assert.match(account,/^[0-9a-f-]{36}$/);
  // Disposable fixtures represent a reconciled, opt-in zOS cohort.
  execFileSync('psql',['-Xq','-v','ON_ERROR_STOP=1','-d','auth','-c',
    "INSERT INTO developer_clients(id,owner_id,name,redirect_uri) VALUES('"+clientId+"','"+account+"','zOS','"+cb+"'); INSERT INTO legacy_bindings(source,legacy_id,account_id) VALUES('zos','"+legacy+"','"+account+"')"]);
  const cfg={issuer,clientId,redirectUri:cb};
  await page.goto(rp);
  await page.evaluate(async cfg=>{const {zeroAuth}=await import('/ui/sdk.js');await zeroAuth(cfg).start();},cfg);
  await page.waitForURL(issuer+'/oauth/authorize?**');await page.locator('#signin').click();await page.locator('#approve').click();await page.waitForURL(cb+'?**');
  const token=await page.evaluate(async cfg=>{const {zeroAuth}=await import('/ui/sdk.js');return (await zeroAuth(cfg).finish()).accessToken;},cfg);
  const establish=zos.zeroAuthSession({socketPath:process.env.ZERO_AUTH_SOCKET,issueSession:async(id,sub)=>({id,sub})});
  const req={get:()=> 'Bearer '+token};
  const res={set(){},json:x=>x,sendStatus:x=>x};
  const fail=e=>{throw e;};
  assert.deepEqual(await establish(req,res,fail),{id:legacy,sub:account});
  assert.equal(await establish(req,res,fail),401);
}
try {
  for(const mode of ['self_custody','encrypted_backup','managed_recovery']){
    const ctx=await context(),{page,file,account}=await signUp(ctx,mode);
    if(mode==='self_custody'){
      await page.locator('#contacts summary').click();
      await page.locator('#email').fill('owner@Example.test');await page.getByRole('button',{name:'Send verification code'}).click();
      await page.locator('#otp').waitFor();const message=JSON.parse(await readFile(process.env.TEST_MAIL_CAPTURE,'utf8'));
      await page.locator('#otp').fill(message.code);await page.getByRole('button',{name:'Verify email'}).click();
      await page.getByText('owner@example.test · verified').waitFor();
      await emailSignIn(page,'code',account);
      await emailSignIn(page,'link',account);
      assert.equal(await relyingParty(page),account);
      await migratedZos(page,account);
    }
    const fresh=await context();const recovery=await fresh.newPage();await recovery.goto(issuer);
    await recovery.locator('#restore summary').click();await recovery.locator('#file').setInputFiles(file);
    await recovery.locator('#pass').fill(kitPass);await recovery.getByRole('button',{name:'Recover and replace old devices'}).click();
    await recovery.locator('#signed').waitFor();assert.equal(await recovery.locator('#account').innerText(),account);
    if(mode==='managed_recovery'){
      const panel=recovery.locator('#policy');await panel.locator('..').locator('summary').click();
      await recovery.locator('#policyfile').setInputFiles(file);await recovery.locator('#policypass').fill(kitPass);
      await recovery.locator('#target').selectOption('delete');await recovery.locator('#confirm').fill(account);
      await panel.getByRole('button',{name:'Apply account change',exact:true}).click();await recovery.getByText('Your account and online vault entry were deleted.').waitFor();
      await recovery.reload();await recovery.locator('#signup').waitFor();
    }
    await fresh.close();await ctx.close();
  }
  console.log('Browser signup, recovery, email verification and cross-origin PKCE passed.');
}finally{await browser.close();}
