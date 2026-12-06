import init,{Device,AccountPolicy,VaultEnrollment,backup_payload,open_backup} from './dist/zero_auth_browser.js';
import {random,hex,bytes,save,load,discard,lockKit,unlockKit} from './storage.js';

const el=id=>document.getElementById(id), show=(id,v)=>{el(id).hidden=!v;};
let local,session,config,mailChallenge,request,working=false;
const auth=location.origin, vault='/vault';
const emailRequestKey='zero-email-request:'+location.pathname+location.search;
const incomingLink=/^#email-login=([0-9a-f-]{36})\.([0-9a-f]{64})$/.exec(location.hash);
if(location.hash.startsWith('#email-login='))history.replaceState(null,'',location.pathname+location.search);
function pendingEmail(){
  const data=JSON.parse(sessionStorage.getItem(emailRequestKey)||'null');
  if(data && data.expires>Date.now() && data.owner===local?.account)return data;
  sessionStorage.removeItem(emailRequestKey);return null;
}
function status(text){el('status').textContent=text;}
async function api(path,body,token,method){
  const response=await fetch(path,{method:method||(body===undefined?'GET':'POST'),credentials:'omit',redirect:'error',cache:'no-store',headers:{...(body!==undefined&&{'Content-Type':'application/json'}),...(token&&{Authorization:'Bearer '+token})},body:body===undefined?undefined:typeof body==='string'?body:JSON.stringify(body)});
  if(!response.ok)throw Error('Request failed ('+response.status+'). Check the details and try again.');
  const text=await response.text(); return text?JSON.parse(text):null;
}
function run(fn){return async event=>{event?.preventDefault();if(working)return;working=true;
  try{await fn();}catch(e){status(e.message||'Unable to complete the request.');}finally{working=false;}};}
async function challenge(base,audience,action){const c=await api(base+'/v1/challenges/'+action,{});
  if(c.audience!==audience||c.purpose!==action)throw Error('Issuer mismatch');return c.challenge;}
const device=p=>new Device(bytes(p.deviceSeed),p.identity,p.device);
async function login(){const d=device(local);try{const n=await challenge('',auth,'login');session=(await api('/v1/login',d.login(auth,n,local.account))).access_token;}finally{d.free();}}
async function render(){
  const emailEnabled=!!local&&!local.pending&&!session&&config.email_login;
  show('email-login',emailEnabled);
  const pending=emailEnabled&&pendingEmail();
  show('email-code',pending?.method==='code');
  show('email-finish',!!pending);
  if(pending)el('email-login').open=true;
  show('signup',!local);show('resume',!!local?.pending&&!local.uploaded);show('kit',!!local?.pending&&!!local.account&&local.uploaded);
  show('signin',!!local&&!session&&!local.pending);show('signed',!!session&&!local.pending);
  show('restore',!local?.pending&&!session);show('consent',!!request);
  if(local&&!local.pending)el('account').textContent=local.account;
  if(session&&!local.pending){await listLinks();status(request?'Review the application before continuing.':'Signed in on this device.');}
  else if(local?.pending&&local.uploaded){status('Your account is ready. Save your recovery kit to finish.');}
  else if(local&&!local.pending){status('This device has a ZERO identity.');}
  else if(!local){status('Create your identity on this device or recover an existing account.');}
}
async function completeSignup(){
  const p=local,d=device(p);
  try{
    if(!p.account){
      const n=await challenge('',auth,'enroll');
      p.account=(await api('/v1/accounts',d.enroll(bytes(p.root),auth,n,p.mode))).account_id;await save(p);
    }
    await login();
    if(!p.uploaded&&p.mode!=='self_custody'){
      const grant=await api('/v1/custody-grant',{},session);
      if(grant.vault_audience!==config.vault_audience)throw Error('Unexpected vault');
      const n=await challenge(vault,config.vault_audience,'vault-enroll');
      const v=new VaultEnrollment(bytes(p.root),p.identity,bytes(p.guardian));
      try{const data=bytes(p.mode==='managed_recovery'?p.root:p.blob);
        await api(vault+'/v1/entries',v.request(config.vault_audience,n,p.account,p.mode,data,grant.grant));
      }finally{v.free();}
    }
    p.uploaded=true;await save(p);await render();
  }finally{d.free();}
}
el('signup').onsubmit=run(async()=>{
  const mode=new FormData(el('signup')).get('mode');
  const p={identity:crypto.randomUUID(),device:crypto.randomUUID(),deviceSeed:hex(random(32)),root:hex(random(32)),mode,pending:true};
  if(mode!=='self_custody')p.guardian=hex(random(32));
  if(mode==='encrypted_backup'){p.backupKey=hex(random(32));p.blob=hex(backup_payload(bytes(p.root),p.identity,bytes(p.backupKey)));}
  try{await save(p,true);}catch(e){if(e.name!=='ConstraintError')throw e;local=await load();await render();return;}
  local=p;await render();status('Creating your account…');await completeSignup();
});
el('resume').onclick=run(async()=>{local=await load();if(local?.pending)await completeSignup();else await render();});
el('download').onclick=run(async()=>{
  const p=local;const kit={issuer:auth,identity:p.identity,account:p.account,mode:p.mode,...(p.mode==='self_custody'?{root:p.root}:{guardian:p.guardian}),...(p.backupKey&&{backupKey:p.backupKey})};
  const blob=new Blob([await lockKit(el('kitpass').value,kit)],{type:'application/json'});
  const url=URL.createObjectURL(blob),a=document.createElement('a');a.download='zero-recovery-'+p.account+'.json';a.href=url;a.click();setTimeout(()=>URL.revokeObjectURL(url),30000);el('finish').disabled=false;
});
el('finish').onclick=run(async()=>{
  const {account,identity,device,deviceSeed,mode}=local;local={account,identity,device,deviceSeed,mode};
  await save(local);el('kitpass').value='';await render();
});
el('signin').onclick=run(async()=>{await login();await render();});
async function emailProof(purpose,binding){
  const n=await challenge('',auth,purpose), d=device(local);
  try{return JSON.parse(d.email_proof(auth,n,local.account,purpose,binding));}finally{d.free();}
}
el('email-start').onsubmit=run(async()=>{
  const email=el('login-email').value.trim(),method=el('email-method').value;
  const proof=await emailProof('email-start',method+':'+email);
  const {id,expires_in}=await api('/v1/email-login/start',{email,method,proof});
  sessionStorage.setItem(emailRequestKey,JSON.stringify({id,method,owner:local.account,expires:Date.now()+expires_in*1000}));
  el('login-code').value='';await render();
  status(method==='code'?'Enter the sign-in code sent to your verified email.':'Open the emailed link and approve it, then finish sign-in in this tab.');
});
async function finishEmail(){
  const pending=pendingEmail();if(!pending)throw Error('Request a new sign-in email.');
  const proof=await emailProof('email-finish',pending.id);
  session=(await api('/v1/email-login/finish',{id:pending.id,proof})).access_token;
  sessionStorage.removeItem(emailRequestKey);el('login-code').value='';await render();
}
el('email-code').onsubmit=run(async()=>{
  const pending=pendingEmail();if(!pending)throw Error('Request a new sign-in code.');
  await api('/v1/email-login/approve',{id:pending.id,method:'code',secret:el('login-code').value});
  await finishEmail();
});
el('email-finish').onclick=run(finishEmail);
el('confirm-link').onclick=run(async()=>{
  await api('/v1/email-login/approve',{id:incomingLink[1],method:'link',secret:incomingLink[2]});
  incomingLink.fill('');show('link-approval',false);status('Approved. Return to the device and tab where you requested sign-in.');
});
el('logout').onclick=run(async()=>{await api('/v1/logout',{},session);session=null;await render();});
function uuidFrom(bytes){const s=hex(bytes);return [s.slice(0,8),s.slice(8,12),s.slice(12,16),s.slice(16,20),s.slice(20)].join('-');}
async function recoverRoot(k,d){
    if(k.mode==='self_custody')return bytes(k.root);
    else{const n=await challenge(vault,config.vault_audience,'vault-recover');
      const response=await api(vault+'/v1/recover',d.recovery_request(bytes(k.guardian),config.vault_audience,n,k.account));
      let data=d.open_delivery(config.vault_audience,n,k.account,JSON.stringify(response));
      if(k.mode==='encrypted_backup')data=open_backup(data,bytes(k.backupKey));
      if(data.length!==48||uuidFrom(data.slice(0,16))!==k.identity)throw Error('Recovery identity mismatch');
      const root=data.slice(16);data.fill(0);return root;}
}
el('restoreform').onsubmit=run(async()=>{
  const file=el('file').files[0];if(!file||file.size>32768)throw Error('Select a valid recovery kit.');
  const k=await unlockKit(el('pass').value,await file.text());
  if(k.issuer!==auth||!['self_custody','managed_recovery','encrypted_backup'].includes(k.mode))throw Error('This kit belongs to a different issuer or format.');
  const previous=await load();if(previous&&previous.account!==k.account)throw Error('Use a separate browser profile for a different account.');
  const p={account:k.account,identity:k.identity,device:crypto.randomUUID(),deviceSeed:hex(random(32)),mode:k.mode};
  const d=device(p);let root;
  try{
    root=await recoverRoot(k,d);
    const n=await challenge('',auth,'replace-device');
    await api('/v1/devices/replace',d.replace(root,auth,n,p.account));await save(p);local=p;
    el('pass').value='';await login();await render();
  }finally{root?.fill(0);d.free();}
});
async function listLinks(){
  const links=await api('/v1/me/identifiers',undefined,session);
  el('links').replaceChildren(...links.map(x=>{const li=document.createElement('li');li.textContent=x.subject+' · '+(x.verified?'verified':'unverified');return li;}));
}
el('external').onsubmit=run(async()=>{await api('/v1/me/identifiers',{provider:el('provider').value,issuer:el('namespace').value,subject:el('subject').value},session);await listLinks();});
el('mail').onsubmit=run(async()=>{mailChallenge=(await api('/v1/me/email/start',{email:el('email').value},session)).id;show('verify',true);status('Enter the code sent to your email.');});
el('verify').onsubmit=run(async()=>{await api('/v1/me/email/complete',{id:mailChallenge,code:el('otp').value},session);show('verify',false);await listLinks();status('Email verified.');});
el('migration').onsubmit=run(async()=>{await api('/v1/me/migration-consent',{legacy_id:el('legacy').value},session);status('Consent recorded. Your existing zOS account must also be verified.');});
async function resumePolicy(){
  const t=local.transition;
  if(t.confirmation&&(await api('/v1/accounts/deletion-status',{token:t.confirmation})).deleted){await discard();local=null;session=null;await render();status('Account deletion confirmed.');return;}
  await login();
  const me=await api('/v1/me',undefined,session);
  if(me.generation===t.version){
    const policy=new AccountPolicy(bytes(t.root),local.identity,local.account,auth,config.vault_audience,BigInt(t.version));
    try {
      const n=await challenge('',auth,'account-policy');
      let receipt;
      if(me.custody!=='self_custody'){
        const {grant}=await api('/v1/custody-grant',{},session);
        const vn=await challenge(vault,config.vault_audience,'vault-forget');
        ({receipt}=await api(vault+'/v1/forget',policy.forget(me.custody,t.target,grant,n,vn)));
      }
      const signed=JSON.parse(policy.change(t.target,n,receipt));
      if(t.target==='delete'){t.confirmation=hex(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes(signed.signature))));await save(local);}
      await api('/v1/accounts/policy',signed);
    }finally{policy.free();}
  }else if(me.generation!==t.version+1 || me.custody!==t.target){throw Error('Account settings changed on another device.');}
  if(t.target==='delete'){await discard();local=null;session=null;await render();status('Your account and online vault entry were deleted.');return;}
  const p={account:local.account,identity:local.identity,device:local.device,deviceSeed:local.deviceSeed,root:t.root,mode:t.target,pending:true};
  if(p.mode!=='self_custody')p.guardian=hex(random(32));
  if(p.mode==='encrypted_backup'){p.backupKey=hex(random(32));p.blob=hex(backup_payload(bytes(p.root),p.identity,bytes(p.backupKey)));}
  local=p;await save(p);await completeSignup();
}
el('policy').onsubmit=run(async()=>{
  const file=el('policyfile').files[0],target=el('target').value;
  if(!file||file.size>32768||el('confirm').value!==local.account)throw Error('Confirm your account UUID and current kit.');
  const k=await unlockKit(el('policypass').value,await file.text());
  const me=await api('/v1/me',undefined,session);
  if(k.issuer!==auth||k.account!==local.account||k.identity!==local.identity||k.mode!==me.custody||target===me.custody)throw Error('Check the current kit and requested change.');
  const d=device(local);
  try{const root=await recoverRoot(k,d);local.transition={target,root:hex(root),version:me.generation};root.fill(0);await save(local);}
  finally{d.free();}
  el('policypass').value='';el('confirm').value='';el('finish').disabled=true;await resumePolicy();
});
el('register').onsubmit=run(async()=>{const c=await api('/v1/me/clients',{name:el('appname').value,redirect_uri:el('redirect').value},session);el('registered').textContent='Client ID '+c.client_id;});
async function decide(approve){const {redirect}=await api('/oauth/decision',{request,approve},session);location.assign(redirect);}
el('approve').onclick=run(()=>decide(true));el('deny').onclick=run(()=>decide(false));
await run(async()=>{
  if(incomingLink){
    show('restore',false);show('link-approval',true);status('Confirm your sign-in request.');return;
  }
  await init();
  config=await api('/v1/config');if(config.issuer!==auth)throw Error('Issuer does not match this origin.');
  if(location.pathname==='/oauth/authorize'){
    const q=new URLSearchParams(location.search);
    const preview=await api('/oauth/request?'+q.toString());request=Object.fromEntries(q);
    el('client').textContent=preview.name+' requests your account ID. Callback: '+preview.redirect_uri;
  }
  local=await load();
  if(local?.transition){await resumePolicy();return;}
  await render();if(local?.pending)await completeSignup();
})();
