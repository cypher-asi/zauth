'use strict';
const {request}=require('node:http');

// Mount as a POST route. The caller supplies zOS's existing session issuer.
// The local auth socket authenticates the resource server. Only the account
// mapping returned by ZERO Auth may enter the native zOS session.
function zeroAuthSession({socketPath, issueSession}){
  if(typeof socketPath!=='string'||!socketPath.startsWith('/')||typeof issueSession!=='function')throw Error('Invalid ZERO Auth integration configuration');
  return async function establish(req,res,next){
    const bearer=req.get('Authorization');
    if(typeof bearer!=='string'||!/^Bearer [A-Za-z0-9_-]{43}$/.test(bearer))return res.sendStatus(401);
    try{
      const binding=await new Promise((resolve,reject)=>{
        const call=request({method:'POST',socketPath,path:'/v1/integrations/zos/establish',headers:{Authorization:bearer}},up=>{
          let size=0;const chunks=[];
          up.on('data',chunk=>{size+=chunk.length;if(size>2048)up.destroy(Error('Oversize identity response'));else chunks.push(chunk);});
          up.on('error',reject);up.on('end',()=>{
            if(up.statusCode===401||up.statusCode===404){resolve(null);return;}
            if(up.statusCode!==200){reject(Error('ZERO Auth unavailable'));return;}
            try{const binding=JSON.parse(Buffer.concat(chunks));if(![binding.sub,binding.legacy_user_id].every(v=>typeof v==='string'&&/^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(v)))throw Error('Invalid ZERO Auth binding');resolve(binding);}catch(e){reject(e);}
          });
        });
        call.setTimeout(5000,()=>call.destroy(Error('ZERO Auth timed out')));call.on('error',reject);call.end();
      });
      if(!binding)return res.sendStatus(401);
      res.set('Cache-Control','no-store');
      return res.json(await issueSession(binding.legacy_user_id,binding.sub,req,res));
    }catch(e){return next(e);}
  };
}
module.exports={zeroAuthSession};
