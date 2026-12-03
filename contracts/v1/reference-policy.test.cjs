'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {authorize}=require('./reference-policy.cjs');
const ctx=(role,scopes,kind='human')=>({verified:true,subject:'actor',kind,memberships:[{project:'p1',roles:[role]}],scopes});
const request=(action,extra={})=>({project:'p1',action,...extra});
const cases=[
 ['verified researcher reads',ctx('researcher',['question.read']),request('question.read'),true],
 ['identity not verified',{...ctx('researcher',['question.read']),verified:false},request('question.read'),false],
 ['cross-project denied',ctx('researcher',['question.read']),request('question.read',{project:'p2'}),false],
 ['role not enough without scope',ctx('researcher',[]),request('question.read'),false],
 ['scope not enough without role',ctx('researcher',['membership.manage']),request('membership.manage'),false],
 ['unknown action',ctx('administrator',['root']),request('root'),false],
 ['unknown role',ctx('__proto__',['project.read']),request('project.read'),false],
 ['service role valid',ctx('collector',['import.preview'],'service'),request('import.preview'),true],
 ['service cannot use human role',ctx('publisher',['publication.publish'],'service'),request('publication.publish',{approvedRevision:true,humanAuthorization:true}),false],
 ['human cannot use machine role',ctx('processor',['job.claim']),request('job.claim'),false],
 ['self-review denied',ctx('reviewer',['finding.review']),request('finding.review',{author:'actor'}),false],
 ['missing author denied',ctx('reviewer',['finding.review']),request('finding.review'),false],
 ['distinct reviewer allowed',ctx('reviewer',['finding.review']),request('finding.review',{author:'other'}),true],
 ['publication needs exact approval',ctx('publisher',['publication.publish']),request('publication.publish',{humanAuthorization:true}),false],
 ['publication needs human authorization',ctx('publisher',['publication.publish']),request('publication.publish',{approvedRevision:true}),false],
 ['authorized publication allowed',ctx('publisher',['publication.publish']),request('publication.publish',{approvedRevision:true,humanAuthorization:true}),true],
 ['no self grant',ctx('administrator',['membership.manage']),request('membership.manage',{targetSubject:'actor',adminAuthorization:true}),false],
 ['admin authorization required',ctx('administrator',['membership.manage']),request('membership.manage',{targetSubject:'other'}),false],
 ['admin grant authorized',ctx('administrator',['membership.manage']),request('membership.manage',{targetSubject:'other',adminAuthorization:true}),true],
 ['duplicate membership ambiguous',{...ctx('researcher',['project.read']),memberships:[{project:'p1',roles:['researcher']},{project:'p1',roles:['researcher']}]},request('project.read'),false],
 ['mixed roles fail closed',{...ctx('researcher',['project.read']),memberships:[{project:'p1',roles:['researcher','processor']}]},request('project.read'),false],
 ['missing context',null,request('project.read'),false]
];
for(const [name,c,r,expected] of cases)test(name,()=>assert.equal(authorize(c,r).allowed,expected));
