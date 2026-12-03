'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const spec=require('./openapi.json');
const policy=require('./authorization-policy.json');
const allActions=new Set(Object.values(policy.roles).flat());
test('all protected operations map to known permissions and declared path parameters',()=>{
 assert.equal(spec.security.length,1);
 const ids=new Set();
 for(const [route,methods] of Object.entries(spec.paths)){
   assert.ok(route.startsWith('/v1/intelligence/projects/{projectId}/'));
   const placeholders=[...route.matchAll(/\{([^}]+)\}/g)].map(m=>m[1]).sort();
   for(const op of Object.values(methods)){
     assert.ok(allActions.has(op['x-starq-permission']));assert.ok(!ids.has(op.operationId));ids.add(op.operationId);
     assert.equal(op.parameters.filter(p=>p.in==='path').map(p=>p.name).sort().join(','),placeholders.join(','));
     assert.ok(op.parameters.filter(p=>p.in==='path').every(p=>p.required===true));
     for(const code of ['401','403','404','409','422','429','503'])assert.ok(op.responses[code]);
   }
 }
});
test('all local schema references resolve',()=>{
 function visit(v){if(!v||typeof v!=='object')return;if(v.$ref){const prefix='#/components/schemas/';assert.ok(v.$ref.startsWith(prefix));assert.ok(Object.hasOwn(spec.components.schemas,v.$ref.slice(prefix.length)));}for(const x of Object.values(v))visit(x);}
 visit(spec);
});
test('commit requires idempotency key and exact preview hash',()=>{
 const op=spec.paths['/v1/intelligence/projects/{projectId}/imports/commit'].post;
 assert.ok(op.parameters.some(p=>p.in==='header'&&p.name==='Idempotency-Key'&&p.required));
 assert.ok(spec.components.schemas.CommitRequest.required.includes('hash'));
 assert.ok(spec.components.schemas.CommitRequest.required.includes('previewId'));
});
test('service roles do not contain human-only permissions',()=>{
 for(const role of policy.machine_roles)for(const action of policy.human_only)assert.ok(!policy.roles[role].includes(action));
});
