'use strict';
const policy=require('./authorization-policy.json');
const validString=x=>typeof x==='string'&&x.length>0;
const own=(obj,key)=>Object.prototype.hasOwnProperty.call(obj,key);
function authorize(ctx,req){
 const deny=reason=>({allowed:false,reason});
 if(!ctx||ctx.verified!==true||!validString(ctx.subject)||!['human','service'].includes(ctx.kind))return deny('identity');
 if(!req||!validString(req.project)||!validString(req.action))return deny('request');
 if(!Array.isArray(ctx.memberships)||!Array.isArray(ctx.scopes))return deny('context');
 const memberships=ctx.memberships.filter(m=>m&&m.project===req.project);
 if(memberships.length!==1||!Array.isArray(memberships[0].roles))return deny('membership');
 const roles=memberships[0].roles;
 if(!roles.length||roles.some(r=>!validString(r)||!own(policy.roles,r)))return deny('role');
 const machine=new Set(policy.machine_roles);
 if(roles.some(r=>ctx.kind==='service'?!machine.has(r):machine.has(r)))return deny('identity-kind');
 if(!ctx.scopes.includes(req.action)||!roles.some(r=>policy.roles[r].includes(req.action)))return deny('scope');
 if(policy.human_only.includes(req.action)&&ctx.kind!=='human')return deny('human-required');
 if(policy.approval_actions.includes(req.action)&&(!validString(req.author)||ctx.subject===req.author))return deny('independent-review');
 if(req.action==='publication.publish'&&(req.approvedRevision!==true||req.humanAuthorization!==true))return deny('publication-gate');
 if(req.action==='membership.manage'&&(!validString(req.targetSubject)||req.targetSubject===ctx.subject||req.adminAuthorization!==true))return deny('membership-gate');
 return {allowed:true,reason:'permitted'};
}
module.exports={authorize};
