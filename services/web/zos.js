import {zeroAuth} from './sdk.js';
export const startZosLogin = config => zeroAuth(config).start();
export async function finishZosLogin(config,apiOrigin){
  const api=new URL(apiOrigin);if(api.protocol!=='https:'||api.origin!==apiOrigin)throw Error('Expected configured HTTPS zOS API origin.');
  const {accessToken}=await zeroAuth(config).finish();
  const result=await fetch(apiOrigin+'/api/oauth/zero-auth/establish',{method:'POST',credentials:'include',redirect:'error',cache:'no-store',headers:{Authorization:'Bearer '+accessToken}});
  if(!result.ok)throw Error('No approved zOS account binding or session unavailable.');
  return result.json();
}
