const {test}=require('node:test');
const assert=require('node:assert/strict');
const {readFileSync}=require('node:fs');
const {join}=require('node:path');
const vm=require('node:vm');
function harness(){
 const elements=new Map();
 const el=()=>({children:[],textContent:'',value:'',disabled:false,handlers:{},replaceChildren(){this.children=[];},append(c){this.children.push(c);},addEventListener(n,f){this.handlers[n]=f;}});
 for(const id of ['token','project','question','revision','refresh','previous','next','rows','readstatus','metadata'])elements.set('#'+id,el());
 elements.get('#project').value='synthetic-a';elements.get('#question').value='Q-AI';elements.get('#revision').value='1';
 const pending=[],urls=[];
 const context=vm.createContext({document:{querySelector:id=>elements.get(id),createElement:el},fetch:(url,options)=>{urls.push({url,options});return new Promise(r=>pending.push(r));}});
 const html=readFileSync(join(__dirname,'../ui/pipeline.html'),'utf8');
 vm.runInContext(html.match(/<script>([\s\S]*?)<\/script>/)[1],context);
 return {elements,pending,urls,load:()=>vm.runInContext('refresh()',context)};
}
function payload(overrides={}){return {snapshot:'snapshot-1',data_revision:'revision-1',project_id:'synthetic-a',question_id:'Q-AI',question_revision:1,computed_at:1796360400,source_updated_at:null,job:{id:null,status:'unavailable'},sources:['fixture'],denominator:3,answered:2,missing:1,total_groups:3,offset:0,next_offset:null,items:[{answer:null,missing_reason:'not_answered',count:1},{answer:'',missing_reason:null,count:1},{answer:0,missing_reason:null,count:1}],...overrides};}
const ok=data=>({ok:true,json:async()=>data});
const settle=()=>new Promise(r=>setImmediate(r));
test('only real API response populates missing, empty, zero and provenance',async()=>{
 const h=harness();assert.equal(h.urls.length,0);assert.equal(h.elements.get('#rows').children.length,0);
 const p=h.load();assert.match(h.urls[0].url,/^\/pipeline\/analytics\?/);assert.match(h.urls[0].url,/project_id=synthetic-a/);assert.equal(h.urls[0].options.cache,'no-store');
 h.pending.shift()(ok(payload()));await p;
 assert.deepEqual(h.elements.get('#rows').children.map(r=>r.children[0].textContent),['Missing','(empty answer)','0']);
 assert.match(h.elements.get('#metadata').textContent,/Denominator: 3/);assert.match(h.elements.get('#metadata').textContent,/unavailable/);assert.match(h.elements.get('#metadata').textContent,/fixture/);
});
test('nonempty evidence without source provenance is refused',async()=>{
 const h=harness(),p=h.load();h.pending.shift()(ok(payload({sources:[]})));await p;
 assert.equal(h.elements.get('#rows').children.length,0);
 assert.match(h.elements.get('#readstatus').textContent,/Invalid analytics/);
});
test('stale, denied and unavailable responses erase earlier rows and metadata',async()=>{
 for(const status of [409,410,401,403,503]){
  const h=harness();let p=h.load();h.pending.shift()(ok(payload()));await p;
  assert.equal(h.elements.get('#rows').children.length,3);assert.notEqual(h.elements.get('#metadata').textContent,'');
  p=h.load();assert.equal(h.elements.get('#rows').children.length,0);assert.equal(h.elements.get('#metadata').textContent,'');assert.match(h.elements.get('#readstatus').textContent,/Loading/);
  h.pending.shift()({ok:false,status});await p;
  assert.equal(h.elements.get('#rows').children.length,0);assert.equal(h.elements.get('#metadata').textContent,'');assert.equal(h.elements.get('#next').disabled,true);
  assert.match(h.elements.get('#readstatus').textContent,status<411&&status>408?/stale/:status<404?/denied/:/unavailable/);
 }
});
test('late responses cannot overwrite a newer success or failure',async()=>{
 const h=harness();const older=h.load(),resolveOlder=h.pending.shift();
 let newer=h.load();h.pending.shift()(ok(payload({snapshot:'newer'})));await newer;
 assert.match(h.elements.get('#metadata').textContent,/newer/);
 resolveOlder(ok(payload({snapshot:'older'})));await older;
 assert.match(h.elements.get('#metadata').textContent,/newer/);assert.doesNotMatch(h.elements.get('#metadata').textContent,/older/);
 const p1=h.load(),oldFailure=h.pending.shift();newer=h.load();h.pending.shift()(ok(payload({snapshot:'newest'})));await newer;oldFailure({ok:false,status:503});await p1;
 assert.match(h.elements.get('#metadata').textContent,/newest/);
 const p2=h.load(),oldSuccess=h.pending.shift();newer=h.load();h.pending.shift()({ok:false,status:409});await newer;oldSuccess(ok(payload()));await p2;
 assert.equal(h.elements.get('#rows').children.length,0);assert.match(h.elements.get('#readstatus').textContent,/stale/);
});
function many(offset=0){
 const all=Array.from({length:51},(_,i)=>({answer:'category-'+String(i).padStart(2,'0'),missing_reason:null,count:1}));
 return payload({denominator:51,answered:51,missing:0,total_groups:51,offset,next_offset:offset===0?50:null,items:all.slice(offset,offset+50)});
}
test('stable paging binds exact scope and snapshot then scope edits invalidate it',async()=>{
 const h=harness();h.elements.get('#question').value='Q & R';
 let p=h.load();h.pending.shift()(ok(many()));await p;
 // Foreign question response is refused, not displayed.
 assert.equal(h.elements.get('#rows').children.length,0);
 h.elements.get('#question').value='Q-AI';p=h.load();h.pending.shift()(ok(many()));await p;
 assert.equal(h.elements.get('#next').disabled,false);
 h.elements.get('#next').handlers.click();assert.match(h.urls.at(-1).url,/offset=50/);assert.match(h.urls.at(-1).url,/snapshot=snapshot-1/);
 h.pending.shift()(ok(many(50)));await settle();
 assert.equal(h.elements.get('#rows').children[0].children[0].textContent,'category-50');assert.equal(h.elements.get('#next').disabled,true);
 h.elements.get('#previous').handlers.click();assert.match(h.urls.at(-1).url,/offset=0/);h.pending.shift()(ok(many()));await settle();
 h.elements.get('#project').value='synthetic-b';h.elements.get('#project').handlers.input();
 assert.equal(h.elements.get('#rows').children.length,0);assert.equal(h.elements.get('#metadata').textContent,'');assert.equal(h.elements.get('#next').disabled,true);
 p=h.load();assert.doesNotMatch(h.urls.at(-1).url,/snapshot=/);h.pending.shift()(ok(payload({project_id:'synthetic-b',denominator:0,answered:0,missing:0,total_groups:0,items:[],sources:[]})));await p;
 assert.match(h.elements.get('#readstatus').textContent,/No active observations/);
});
test('snapshot identity mismatch on later page does not mix results',async()=>{
 const h=harness();let p=h.load();h.pending.shift()(ok(many()));await p;
 h.elements.get('#next').handlers.click();h.pending.shift()(ok({...many(50),data_revision:'revision-2'}));await settle();
 assert.equal(h.elements.get('#rows').children.length,0);assert.match(h.elements.get('#readstatus').textContent,/Snapshot changed/);
});
test('malformed scalar, missing reason, totals and job never render partial results',async()=>{
 for(const change of [{question_revision:2},{job:{id:null,status:'succeeded'}},{items:[{answer:[],missing_reason:null,count:3}],total_groups:1},{items:[{answer:null,missing_reason:null,count:3}],total_groups:1},{items:[{answer:'valid',missing_reason:null,count:1},{answer:'bad',missing_reason:null,count:-1}],total_groups:2},{answered:3},{next_offset:1},{source_updated_at:'unknown'}]){
  const h=harness(),p=h.load();h.pending.shift()(ok(payload(change)));await p;
  assert.equal(h.elements.get('#rows').children.length,0);assert.match(h.elements.get('#readstatus').textContent,/Invalid/);
 }
});
test('zero-count categories, boolean, numeric zero and string zero retain types',async()=>{
 const h=harness(),p=h.load();h.pending.shift()(ok(payload({denominator:3,answered:3,missing:0,total_groups:4,items:[{answer:false,missing_reason:null,count:1},{answer:0,missing_reason:null,count:1},{answer:'0',missing_reason:null,count:1},{answer:'unused',missing_reason:null,count:0}]})));await p;
 assert.deepEqual(h.elements.get('#rows').children.map(r=>r.children[1].textContent),['boolean','number','string','string']);
 assert.equal(h.elements.get('#rows').children[3].children[2].textContent,0);
});
test('unsafe numeric answers and future source watermarks are refused',async()=>{
 for(const change of [{source_updated_at:1796360401},{items:[{answer:9007199254740992,missing_reason:null,count:3}],total_groups:1}]){
  const h=harness(),p=h.load();h.pending.shift()(ok(payload(change)));await p;
  assert.equal(h.elements.get('#rows').children.length,0);assert.match(h.elements.get('#readstatus').textContent,/Invalid/);
 }
});
test('memory-only bearer token is not in URL and changing identity invalidates pending data',async()=>{
 const h=harness();h.elements.get('#token').value='synthetic-test-only-access-token-0001';
 let p=h.load();assert.equal(h.urls[0].options.headers.Authorization,'Bearer synthetic-test-only-access-token-0001');
 assert.doesNotMatch(h.urls[0].url,/token|synthetic-test-only-access/);
 h.pending.shift()(ok(payload()));await p;assert.equal(h.elements.get('#rows').children.length,3);
 p=h.load();h.elements.get('#token').value='synthetic-test-only-access-token-0002';h.elements.get('#token').handlers.input();
 assert.equal(h.elements.get('#rows').children.length,0);assert.equal(h.elements.get('#metadata').textContent,'');
 h.pending.shift()(ok(payload()));await p;assert.equal(h.elements.get('#rows').children.length,0);
 assert.match(h.elements.get('#readstatus').textContent,/Scope changed/);
});
test('blank revision and input edit during request prevent loading old scope',async()=>{
 const h=harness();h.elements.get('#revision').value='';await h.load();assert.equal(h.urls.length,0);
 h.elements.get('#revision').value='1';const p=h.load();h.elements.get('#question').handlers.input();h.pending.shift()(ok(payload()));await p;
 assert.equal(h.elements.get('#rows').children.length,0);assert.match(h.elements.get('#readstatus').textContent,/Scope changed/);
});