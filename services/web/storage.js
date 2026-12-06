const enc = new TextEncoder(), dec = new TextDecoder();
const req = r => new Promise((ok, fail) => { r.onsuccess = () => ok(r.result); r.onerror = () => fail(r.error); });
const db = await new Promise((ok, fail) => {
  const opening = indexedDB.open('zero-auth-device-v1', 1);
  opening.onupgradeneeded = () => opening.result.createObjectStore('device');
  opening.onsuccess = () => ok(opening.result); opening.onerror = () => fail(opening.error);
});
async function write(name, value, add = false) {
  const tx = db.transaction('device', 'readwrite');
  const done = new Promise((ok,fail) => {tx.oncomplete=ok;tx.onabort=()=>fail(tx.error);});
  tx.objectStore('device')[add ? 'add' : 'put'](value,name); await done;
}
function read(name){return req(db.transaction('device').objectStore('device').get(name));}
async function deviceKey(){
  let key=await read('key');
  if(!key){const candidate=await crypto.subtle.generateKey({name:'AES-GCM',length:256},false,['encrypt','decrypt']);
    try{await write('key',candidate,true);}catch(e){if(e.name!=='ConstraintError')throw e;}
    key=await read('key');}
  return key;
}
export const random = n => crypto.getRandomValues(new Uint8Array(n));
export const hex = a => Array.from(a,x=>x.toString(16).padStart(2,'0')).join('');
export function bytes(s){if(typeof s!=='string'||!/^([0-9a-f]{2})+$/i.test(s))throw Error('Invalid recovery data');return Uint8Array.from(s.match(/../g),x=>parseInt(x,16));}
async function crypt(key,iv,value){return new Uint8Array(await crypto.subtle.encrypt({name:'AES-GCM',iv},key,enc.encode(JSON.stringify(value))));}
async function open(key,iv,data){return JSON.parse(dec.decode(await crypto.subtle.decrypt({name:'AES-GCM',iv},key,data)));}
export async function save(account, create=false){const iv=random(12);await write('account',{iv,data:await crypt(await deviceKey(),iv,account)},create);}
export async function load(){const row=await read('account');return row?open(await deviceKey(),row.iv,row.data):null;}
async function kitKey(pass,salt){
  const source=await crypto.subtle.importKey('raw',enc.encode(pass),'PBKDF2',false,['deriveKey']);
  return crypto.subtle.deriveKey({name:'PBKDF2',hash:'SHA-512',salt,iterations:600000},source,{name:'AES-GCM',length:256},false,['encrypt','decrypt']);
}
export async function lockKit(pass,content){
  if(pass.length<16)throw Error('Use at least 16 characters for your recovery passphrase.');
  const salt=random(16),iv=random(12);return JSON.stringify({version:1,salt:hex(salt),iv:hex(iv),data:hex(await crypt(await kitKey(pass,salt),iv,content))});
}
export async function unlockKit(pass,raw){const k=JSON.parse(raw);
  if(k.version!==1||bytes(k.salt).length!==16||bytes(k.iv).length!==12)throw Error('Unsupported kit');
  return open(await kitKey(pass,bytes(k.salt)),bytes(k.iv),bytes(k.data));}

export async function discard(){const tx=db.transaction('device','readwrite');const done=new Promise((ok,fail)=>{tx.oncomplete=ok;tx.onabort=()=>fail(tx.error);});tx.objectStore('device').clear();await done;}
