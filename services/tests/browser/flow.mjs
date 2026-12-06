import {chromium} from 'playwright-core';
import assert from 'node:assert/strict';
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
  await page.goto(issuer);await page.locator('[value="'+mode+'"]').check();await page.getByRole('button',{name:'Create account'}).click();
  await page.locator('#kitpass').fill(kitPass);
  const download=page.waitForEvent('download');await page.locator('#download').click();
  const file=await (await download).path();assert.ok(file);
  await page.locator('#finish').click();await page.locator('#signed').waitFor();
  return {page,file,account:await page.locator('#account').innerText()};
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
try {
  for(const mode of ['self_custody','encrypted_backup','managed_recovery']){
    const ctx=await context(),{page,file,account}=await signUp(ctx,mode);
    if(mode==='self_custody'){
      await page.locator('#contacts summary').click();
      await page.locator('#email').fill('owner@Example.test');await page.getByRole('button',{name:'Send verification code'}).click();
      await page.locator('#otp').waitFor();const message=JSON.parse(await readFile(process.env.TEST_MAIL_CAPTURE,'utf8'));
      await page.locator('#otp').fill(message.code);await page.getByRole('button',{name:'Verify email'}).click();
      await page.getByText('owner@example.test · verified').waitFor();
      assert.equal(await relyingParty(page),account);
    }
    const fresh=await context();const recovery=await fresh.newPage();await recovery.goto(issuer);
    await recovery.locator('#restore summary').click();await recovery.locator('#file').setInputFiles(file);
    await recovery.locator('#pass').fill(kitPass);await recovery.getByRole('button',{name:'Recover and replace old devices'}).click();
    await recovery.locator('#signed').waitFor();assert.equal(await recovery.locator('#account').innerText(),account);
    await fresh.close();await ctx.close();
  }
  console.log('Browser signup, recovery, email verification and cross-origin PKCE passed.');
}finally{await browser.close();}
