import init,{verify_jws} from './dist/zero_auth_browser.js';
const enc=new TextEncoder();
const b64=b=>btoa(String.fromCharCode(...b)).replaceAll('+','-').replaceAll('/','_').replace(/=+$/,'');
const raw=s=>{if(!/^[A-Za-z0-9_-]+$/.test(s))throw Error('Invalid base64url');return Uint8Array.from(atob(s.replaceAll('-','+').replaceAll('_','/')),c=>c.charCodeAt(0));};
const random=()=>b64(crypto.getRandomValues(new Uint8Array(32)));
async function json(url,options){const r=await fetch(url,{credentials:'omit',redirect:'error',cache:'no-store',...options});if(!r.ok)throw Error('ZERO Auth request failed: '+r.status);return r.json();}
export function zeroAuth({issuer,clientId,redirectUri}){
  const u=new URL(issuer);
  if(u.protocol!=='https:'||u.origin!==issuer||new URL(redirectUri).protocol!=='https:')throw Error('Use a pinned HTTPS issuer origin and callback.');
  const prefix='zero-oidc:'+issuer+':'+clientId+':';
  return {
    async start(){
      const state=random(),nonce=random(),verifier=random();
      const challenge=b64(new Uint8Array(await crypto.subtle.digest('SHA-256',enc.encode(verifier))));
      sessionStorage.setItem(prefix+state,JSON.stringify({state,nonce,verifier,created:Date.now()}));
      const q=new URLSearchParams({client_id:clientId,response_type:'code',scope:'openid',redirect_uri:redirectUri,state,nonce,code_challenge:challenge,code_challenge_method:'S256'});
      location.assign(issuer+'/oauth/authorize?'+q);
    },
    async finish(callback=location.href){
      const u=new URL(callback), q=u.searchParams, expected=new URL(redirectUri);
      if(u.origin!==expected.origin||u.pathname!==expected.pathname||q.get('iss')!==issuer||q.getAll('state').length!==1)throw Error('Unexpected callback.');
      for (const [k,v] of expected.searchParams) if(!q.getAll(k).includes(v))throw Error('Callback mismatch.');
      const key=prefix+q.get('state'), stored=sessionStorage.getItem(key);sessionStorage.removeItem(key);
      if(!stored)throw Error('Unknown authorization.');
      const tx=JSON.parse(stored);
      if(Date.now()-tx.created>600000||q.has('error')||q.getAll('code').length!==1)throw Error('Authorization expired or declined.');
      const tokens=await json(issuer+'/oauth/token',{method:'POST',body:new URLSearchParams({grant_type:'authorization_code',client_id:clientId,redirect_uri:redirectUri,code:q.get('code'),code_verifier:tx.verifier})});
      const jwks=await json(issuer+'/oauth/jwks');await init();
      const claims=verifyIdToken(tokens.id_token,jwks,issuer,clientId,tx.nonce);
      return {subject:claims.sub,accessToken:tokens.access_token,idToken:tokens.id_token,expiresIn:tokens.expires_in};
    }
  };
}
export function verifyIdToken(jwt,jwks,issuer,audience,nonce){
  if(typeof jwt!=='string'||jwt.length>16000)throw Error('Invalid ID token.');
  const parts=jwt.split('.');if(parts.length!==3)throw Error('Invalid JWS.');
  const parse=s=>JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(raw(s)));
  const h=parse(parts[0]);
  if(h.alg!=='ML-DSA-87'||h.typ!=='JWT'||typeof h.kid!=='string'||h.crit||h.b64!==undefined)throw Error('Invalid signing header.');
  const keys=jwks.keys.filter(k=>k.kid===h.kid&&k.kty==='AKP'&&k.alg===h.alg&&k.use==='sig');
  if(keys.length!==1||!verify_jws(raw(keys[0].pub),enc.encode(parts[0]+'.'+parts[1]),raw(parts[2])))throw Error('Signature rejected.');
  const c=parse(parts[1]), now=Math.floor(Date.now()/1000);
  if(c.iss!==issuer||c.aud!==audience||c.nonce!==nonce||typeof c.sub!=='string'||!c.sub||!Number.isSafeInteger(c.exp)||!Number.isSafeInteger(c.iat)||c.exp<=now||c.iat>now+30||c.exp<=c.iat||c.exp-c.iat>300)throw Error('ID token claims rejected.');
  return c;
}
