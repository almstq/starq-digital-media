'use strict';
// Advisory packet/path checker. Not a sandbox, authorization service, or release gate by itself.
function validate(packet,changed=[]){
 const errors=[];
 const id=/^SI-\d{2,4}(?:-[A-Z0-9]+)?$/;
 const safePath=p=>typeof p==="string"&&p.length>0&&p.length<=240&&!/[\x00-\x1f\\:*?"<>|]/.test(p)&&!p.startsWith("/")&&p.split("/").filter((_,i,a)=>i!==a.length-1||a[i]!=="").every(s=>s!==""&&s!=="."&&s!==".."&&!/[. ]$/.test(s));
 const nonempty=s=>typeof s==="string"&&s.trim().length>0;
 if(!packet||typeof packet!=="object"||Array.isArray(packet))return ["packet must be an object"];
 if(!id.test(packet.id||""))errors.push("invalid packet id");
 if(!/^[a-f0-9]{40}$/.test(packet.base_sha||""))errors.push("exact base SHA required");
 if(!nonempty(packet.owner)||!nonempty(packet.reviewer)||packet.owner.trim().toLowerCase()===packet.reviewer.trim().toLowerCase())errors.push("distinct owner and reviewer required");
 if(!Array.isArray(packet.dependencies)||packet.dependencies.some(d=>!id.test(d)||d===packet.id)||new Set(packet.dependencies).size!==packet.dependencies.length)errors.push("invalid dependencies");
 if(!Number.isInteger(packet.budget_minutes)||packet.budget_minutes<1||packet.budget_minutes>120)errors.push("budget must be 1–120 minutes");
 for(const key of ["objective","stop_condition","rollback"])if(!nonempty(packet[key]))errors.push("missing "+key);
 for(const key of ["acceptance","test_commands"])if(!Array.isArray(packet[key])||!packet[key].length||packet[key].some(x=>!nonempty(x)))errors.push("missing "+key);
 const allowed=packet.allowed_paths;
 if(!Array.isArray(allowed)||!allowed.length||allowed.some(p=>!safePath(p)||p.toLowerCase()===".git"||p.toLowerCase().startsWith(".git/")))errors.push("invalid allowed_paths");
 if(!Array.isArray(changed))errors.push("changed paths must be an array");
 else for(const p of changed){if(!safePath(p)||p.endsWith("/")||!Array.isArray(allowed)||!allowed.some(a=>safePath(a)&&(a.endsWith("/")?p.startsWith(a):p===a)))errors.push("out of scope path: "+JSON.stringify(p))}
 return errors;
}
module.exports={validate};
if(require.main===module){try{const fs=require('node:fs');const args=process.argv.slice(2);if(args.length!==2)throw Error('Usage: node scripts/check-packet.cjs PACKET.json CHANGED-PATHS.json');const packet=JSON.parse(fs.readFileSync(args[0],'utf8'));const changed=JSON.parse(fs.readFileSync(args[1],'utf8'));const errors=validate(packet,changed);console.log(JSON.stringify({ok:errors.length===0,errors},null,2));process.exitCode=errors.length?1:0;}catch(e){console.error(e.message);process.exitCode=2;}}
