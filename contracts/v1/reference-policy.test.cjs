'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {createAuthorizer}=require('./reference-policy.cjs');
const now=1000,h='a'.repeat(64);
const ctx=(role,scopes,kind='human')=>({subject:'actor',kind,expiresAt:2000,revoked:false,memberships:[{project:'p1',roles:[role]}],scopes});
const req=(action,extra={})=>({project:'p1',action,...extra});
const resource=(type='publication')=>({project:'p1',type,id:'doc',revision:2,hash:h,author:'author',current:true});
const approval=(kind,action,extra={})=>({id:kind,kind,project:'p1',action,grantee:'actor',issuer:'approver',issuerKind:'human',issuerAuthorized:true,revoked:false,consumed:false,expiresAt:2000,...extra});
const pub=()=>({...ctx('publisher',['publication.publish']),resource:resource(),reviewApproval:approval('independent-review','publication.publish',{resourceId:'doc',revision:2,hash:h}),releaseApproval:approval('publication-authorization','publication.publish',{resourceId:'doc',revision:2,hash:h})});
const pubReq=req('publication.publish',{resourceId:'doc',revision:2});
const review=()=>({...ctx('reviewer',['finding.review']),resource:resource('finding')});
const reviewReq=req('finding.review',{resourceId:'doc',revision:2});
const admin=()=>({...ctx('administrator',['membership.manage']),membershipIssuerAuthority:{subject:'approver',project:'p1',current:true,canManageMembership:true,allowedRoles:['researcher'],allowedOperations:['grant']},membershipApproval:approval('membership-authorization','membership.manage',{targetSubject:'other',targetRole:'researcher',operation:'grant'})});
const adminReq=req('membership.manage',{targetSubject:'other',targetRole:'researcher',operation:'grant'});
const change=(a,k,p)=>({...a,[k]:{...a[k],...p}});
const cases=[
 ['researcher reads',ctx('researcher',['question.read']),req('question.read'),true],
 ['unknown session',null,req('question.read',{verified:true}),false],
 ['expired identity',{...ctx('researcher',['question.read']),expiresAt:now},req('question.read'),false],
 ['revoked identity',{...ctx('researcher',['question.read']),revoked:true},req('question.read'),false],
 ['cross-project',ctx('researcher',['question.read']),req('question.read',{project:'p2'}),false],
 ['missing scope',ctx('researcher',[]),req('question.read'),false],
 ['missing role permission',ctx('researcher',['membership.manage']),adminReq,false],
 ['unknown action',ctx('administrator',['root']),req('root'),false],
 ['unknown role',ctx('__proto__',['project.read']),req('project.read'),false],
 ['service role valid',ctx('collector',['import.preview'],'service'),req('import.preview'),true],
 ['service with human role',ctx('publisher',['publication.publish'],'service'),pubReq,false],
 ['human with machine role',ctx('processor',['job.claim']),req('job.claim'),false],
 ['duplicate memberships',{...ctx('researcher',['project.read']),memberships:[{project:'p1',roles:['researcher']},{project:'p1',roles:['researcher']}]},req('project.read'),false],
 ['mixed roles',{...ctx('researcher',['project.read']),memberships:[{project:'p1',roles:['researcher','processor']}]},req('project.read'),false],
 ['independent review',review(),reviewReq,true],
 ['self review despite forged author',change(review(),'resource',{author:'actor'}),{...reviewReq,author:'other'},false],
 ['missing authoritative author',change(review(),'resource',{author:undefined}),reviewReq,false],
 ['wrong resource type',change(review(),'resource',{type:'publication'}),reviewReq,false],
 ['review wrong resource',review(),{...reviewReq,resourceId:'other'},false],
 ['review wrong revision',review(),{...reviewReq,revision:3},false],
 ['review obsolete revision',change(review(),'resource',{current:false}),reviewReq,false],
 ['publication with both records',pub(),pubReq,true],
 ['forged request booleans',ctx('publisher',['publication.publish']),{...pubReq,approvedRevision:true,humanAuthorization:true,verified:true,reviewApproval:pub().reviewApproval,releaseApproval:pub().releaseApproval},false],
 ['missing review record',{...pub(),reviewApproval:null},pubReq,false],
 ['missing release record',{...pub(),releaseApproval:null},pubReq,false],
 ['wrong review hash',change(pub(),'reviewApproval',{hash:'b'.repeat(64)}),pubReq,false],
 ['wrong approval project',change(pub(),'releaseApproval',{project:'p2'}),pubReq,false],
 ['wrong approval revision',change(pub(),'releaseApproval',{revision:1}),pubReq,false],
 ['wrong approval resource',change(pub(),'releaseApproval',{resourceId:'other'}),pubReq,false],
 ['wrong approval grantee',change(pub(),'releaseApproval',{grantee:'other'}),pubReq,false],
 ['expired approval',change(pub(),'releaseApproval',{expiresAt:now}),pubReq,false],
 ['revoked approval',change(pub(),'reviewApproval',{revoked:true}),pubReq,false],
 ['consumed approval',change(pub(),'releaseApproval',{consumed:true}),pubReq,false],
 ['unauthorized issuer',change(pub(),'releaseApproval',{issuerAuthorized:false}),pubReq,false],
 ['review by author',change(pub(),'reviewApproval',{issuer:'author'}),pubReq,false],
 ['duplicate approval record',change(pub(),'releaseApproval',{id:'independent-review'}),pubReq,false],
 ['machine approval',change(pub(),'releaseApproval',{issuerKind:'service'}),pubReq,false],
 ['admin with bound approval',admin(),adminReq,true],
 ['self grant',change(admin(),'membershipApproval',{targetSubject:'actor'}),{...adminReq,targetSubject:'actor'},false],
 ['forged admin boolean',ctx('administrator',['membership.manage']),{...adminReq,adminAuthorization:true},false],
 ['grant wrong role',admin(),{...adminReq,targetRole:'administrator'},false],
 ['grant wrong target',admin(),{...adminReq,targetSubject:'third'},false],
 ['wrong operation',admin(),{...adminReq,operation:'revoke'},false],
 ['self-issued admin approval',change(admin(),'membershipApproval',{issuer:'actor'}),adminReq,false],
 ['approval expired',change(admin(),'membershipApproval',{expiresAt:now}),adminReq,false]
];
for(const [name,a,r,expected] of cases)test(name,()=>assert.equal(createAuthorizer(()=>a,()=>now)('opaque-session',r).allowed,expected));
test('request cannot provide adapter authority',()=>{
 const authorize=createAuthorizer(handle=>handle==='valid'?pub():null,()=>now);
 assert.equal(authorize(pub(),{...pubReq,verified:true}).allowed,false);
});
test('adapter sees selectors only',()=>{
 const authorize=createAuthorizer((_,intent)=>{assert.equal(intent.verified,undefined);assert.equal(intent.approvedRevision,undefined);return pub();},()=>now);
 assert.equal(authorize('session',{...pubReq,verified:true,approvedRevision:true}).allowed,true);
});
test('authority resolver failure denies',()=>assert.equal(createAuthorizer(()=>{throw Error('unavailable')},()=>now)('session',pubReq).allowed,false));
test('membership issuer removed from project',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipIssuerAuthority',{current:false}),()=>now)('session',adminReq).allowed,false));
test('membership issuer cross-project',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipIssuerAuthority',{project:'p2'}),()=>now)('session',adminReq).allowed,false));
test('approval itself cross-project',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipApproval',{project:'p2'}),()=>now)('session',adminReq).allowed,false));
test('issuer lacks current authority',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipIssuerAuthority',{canManageMembership:false}),()=>now)('session',adminReq).allowed,false));
test('issuer cannot grant requested role',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipIssuerAuthority',{allowedRoles:['auditor']}),()=>now)('session',adminReq).allowed,false));
test('issuer cannot grant requested operation',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipIssuerAuthority',{allowedOperations:['revoke']}),()=>now)('session',adminReq).allowed,false));
test('issuer evidence belongs to someone else',()=>assert.equal(createAuthorizer(()=>change(admin(),'membershipIssuerAuthority',{subject:'other'}),()=>now)('session',adminReq).allowed,false));
test('missing issuer evidence fails closed',()=>assert.equal(createAuthorizer(()=>({...admin(),membershipIssuerAuthority:null}),()=>now)('session',adminReq).allowed,false));
test('publication decision declares atomic consumption obligation',()=>{
 const result=createAuthorizer(()=>pub(),()=>now)('session',pubReq);
 assert.equal(result.allowed,true);assert.equal(result.obligations.atomicConsumeAndEffect,true);
 assert.equal(result.obligations.approvalIds.join(','),'independent-review,publication-authorization');
});
test('membership decision declares atomic consumption obligation',()=>{
 const result=createAuthorizer(()=>admin(),()=>now)('session',adminReq);
 assert.equal(result.allowed,true);assert.equal(result.obligations.atomicConsumeAndEffect,true);
 assert.equal(result.obligations.approvalIds.join(','),'membership-authorization');
});
test('pure decision does not falsely claim consumption',()=>{
 const authorize=createAuthorizer(()=>pub(),()=>now);
 assert.equal(authorize('session',pubReq).obligations.atomicConsumeAndEffect,true);
 assert.equal(authorize('session',pubReq).obligations.atomicConsumeAndEffect,true);
});
