'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const spec=require('./openapi.json');
const {validMissing,validMetricsQuery,cursorDisposition}=require('./request-rules.cjs');
const cases=[
 ['missing reason required',{answer:null},false],['blank reason denied',{answer:null,missingReason:' '},false],['valid missing',{answer:null,missingReason:'declined'},true],['zero valid',{answer:0},true],['non-null with reason',{answer:0,missingReason:'declined'},false],['no answer',{},false]
];
for(const [n,row,expected] of cases)test(n,()=>assert.equal(validMissing(row),expected));
test('OpenAPI has conditional missing semantics',()=>{
 const row=spec.components.schemas.ImportPreviewRequest.properties.rows.items;
 assert.equal(row.if.properties.answer.type,'null');assert.equal(row.then.required[0],'missingReason');assert.equal(row.else.not.required[0],'missingReason');
});
for(const [n,q,expected] of [
 ['unfiltered',{},true],['paired filter',{questionId:'AI-001',revision:1},true],['question only',{questionId:'AI-001'},false],['revision only',{revision:1},false],['invalid revision',{questionId:'AI-001',revision:0},false],['valid cursor',{cursor:'opaque',limit:50},true],['cursor with filter',{cursor:'opaque',questionId:'AI-001',revision:1},false],['blank cursor',{cursor:''},false],['oversize page',{limit:101},false]
])test(n,()=>assert.equal(validMetricsQuery(q),expected));
const record={subject:'s',project:'p',expiresAt:2000,snapshotValid:true,authorized:true,filter:{questionId:'AI-001',revision:1},snapshotId:'12345678-1234-1234-1234-123456789abc',position:'keyset-1'};
for(const [n,r,s,p,expected] of [
 ['valid cursor',record,'s','p',200],['wrong subject',record,'other','p',404],['wrong project',record,'s','other',404],['unknown cursor',null,'s','p',404],['expired cursor',{...record,expiresAt:1000},'s','p',409],['invalidated snapshot',{...record,snapshotValid:false},'s','p',409],['revoked access',{...record,authorized:false},'s','p',404],['unfiltered cursor',{...record,filter:null},'s','p',200],['missing filter binding',{...record,filter:undefined},'s','p',409],['partial filter binding',{...record,filter:{questionId:'AI-001'}},'s','p',409],['missing snapshot binding',{...record,snapshotId:undefined},'s','p',409],['missing position binding',{...record,position:''},'s','p',409],['revoked expired cursor hides state',{...record,authorized:false,expiresAt:1000},'s','p',404]
])test(n,()=>assert.equal(cursorDisposition(r,s,p,1000),expected));
