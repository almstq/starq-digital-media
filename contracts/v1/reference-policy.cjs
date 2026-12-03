'use strict';
const policy=require('./authorization-policy.json');
const str=x=>typeof x==='string'&&x.length>0;
const own=(obj,key)=>Object.prototype.hasOwnProperty.call(obj,key);
const hash=x=>typeof x==='string'&&/^[a-f0-9]{64}$/.test(x);
const rev=x=>Number.isSafeInteger(x)&&x>0;
// SERVER-ONLY factory. The adapter authenticates the opaque session handle and
// loads authoritative project membership, resource and approvals from storage.
// Never construct adapter output by spreading HTTP request fields.
function createAuthorizer(resolveAuthority,clock=Date.now){
 if(typeof resolveAuthority!=='function'||typeof clock!=='function')throw new TypeError('Trusted adapter required');
 return function authorize(sessionHandle,intent){
  const deny=reason=>({allowed:false,reason});
  if(!intent||!str(intent.project)||!str(intent.action))return deny('request');
  // Only selectors may be supplied by caller; authority is never a request field.
  const {project,action,resourceId,revision,targetSubject,targetRole,operation}=intent;
  let a,now;
  try{a=resolveAuthority(sessionHandle,{project,action,resourceId,revision,targetSubject,targetRole,operation});now=clock();}
  catch{return deny('authority-unavailable')}
  if(!a||!Number.isFinite(now)||!str(a.subject)||!['human','service'].includes(a.kind)||!Number.isFinite(a.expiresAt)||a.expiresAt<=now||a.revoked!==false)return deny('identity');
  if(!Array.isArray(a.memberships)||!Array.isArray(a.scopes))return deny('context');
  const memberships=a.memberships.filter(m=>m&&m.project===project);
  if(memberships.length!==1||!Array.isArray(memberships[0].roles))return deny('membership');
  const roles=memberships[0].roles;
  if(!roles.length||roles.some(r=>!str(r)||!own(policy.roles,r)))return deny('role');
  const machine=new Set(policy.machine_roles);
  if(roles.some(r=>a.kind==='service'?!machine.has(r):machine.has(r)))return deny('identity-kind');
  if(!a.scopes.includes(action)||!roles.some(r=>policy.roles[r].includes(action)))return deny('scope');
  if(policy.human_only.includes(action)&&a.kind!=='human')return deny('human-required');
  const resource=a.resource;
  const revisionMatches=resource&&resource.project===project&&str(resourceId)&&resource.id===resourceId&&rev(revision)&&resource.revision===revision&&hash(resource.hash)&&str(resource.author)&&resource.current===true;
  const resourceTypes={'question.review':'question','finding.review':'finding','publication.review':'publication','publication.publish':'publication'};
  if(own(resourceTypes,action)&&(!revisionMatches||resource.type!==resourceTypes[action]))return deny('resource-revision');
  if(policy.approval_actions.includes(action)&&a.subject===resource.author)return deny('independent-review');
  const active=(record,kind)=>record&&str(record.id)&&record.kind===kind&&record.project===project&&record.action===action&&record.grantee===a.subject&&record.issuerKind==='human'&&str(record.issuer)&&record.issuerAuthorized===true&&record.revoked===false&&record.consumed===false&&Number.isFinite(record.expiresAt)&&record.expiresAt>now;
  const bound=(record,kind)=>active(record,kind)&&record.resourceId===resource.id&&record.revision===resource.revision&&record.hash===resource.hash;
  if(action==='publication.publish'){
   const review=a.reviewApproval, release=a.releaseApproval;
   if(!bound(review,'independent-review')||review.issuer===resource.author||!bound(release,'publication-authorization')||release.id===review.id)return deny('publication-gate');
  }
  if(action==='membership.manage'){
   const approval=a.membershipApproval;
   // The resolver must derive this grant authority from CURRENT project membership,
   // not from the approval record's historical issuer or caller input.
   const grant=a.membershipIssuerAuthority;
   if(!grant||grant.subject!==approval?.issuer||grant.project!==project||grant.current!==true||grant.canManageMembership!==true||!Array.isArray(grant.allowedRoles)||!grant.allowedRoles.includes(targetRole)||!Array.isArray(grant.allowedOperations)||!grant.allowedOperations.includes(operation))return deny('issuer-authority');
   if(!str(targetSubject)||targetSubject===a.subject||!str(targetRole)||!own(policy.roles,targetRole)||!['grant','revoke'].includes(operation)||!active(approval,'membership-authorization')||approval.issuer===a.subject||approval.targetSubject!==targetSubject||approval.targetRole!==targetRole||approval.operation!==operation)return deny('membership-gate');
  }
  // A positive reference decision is NOT permission to execute a protected mutation
  // outside an atomic server transaction. IDs are server-resolved, never client flags.
  const consume=action==='publication.publish'?[a.reviewApproval.id,a.releaseApproval.id]:action==='membership.manage'?[a.membershipApproval.id]:[];
  return {allowed:true,reason:'permitted',obligations:{atomicConsumeAndEffect:consume.length>0,approvalIds:consume}};
 };
}
module.exports={createAuthorizer};
