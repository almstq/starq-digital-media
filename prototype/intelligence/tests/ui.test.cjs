const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const vm = require('node:vm');

function harness() {
  const elements = new Map();
  function element() {
    return { children: [], textContent: '', value: '', disabled: false, handlers: {},
      replaceChildren() { this.children = []; },
      append(child) { this.children.push(child); },
      addEventListener(name,fn) { this.handlers[name]=fn; }, querySelector() { return element(); } };
  }
  for (const id of ['#form', '#status', '#rows', '#readstatus', '#refresh', '#question-filter', '#previous', '#next']) elements.set(id, element());
  const pending = [], urls = [];
  const context = vm.createContext({
    document: { querySelector: id => elements.get(id), createElement: element },
    fetch: url => { urls.push(url); return new Promise(resolve => pending.push(resolve)); },
  });
  const html = readFileSync(join(__dirname, '../ui/index.html'), 'utf8');
  vm.runInContext(html.match(/<script>([\s\S]*?)<\/script>/)[1], context);
  return { elements, pending, urls, refresh: () => vm.runInContext('refresh()', context) };
}
const response = (items,offset=0,total=items.length,snapshot=10,observations=total) => ({ok:true,json:async()=>({snapshot,offset,total_groups:total,total_observations:observations,next_offset:offset+items.length<total?offset+items.length:null,items})});
const success = question => response([{question,answer:null,count:1}]);
const settle = () => new Promise(resolve => setImmediate(resolve));

test('failed refresh removes previously displayed research counts', async () => {
  const h = harness();
  h.pending.shift()(success('previous'));
  await settle();
  assert.equal(h.elements.get('#rows').children[0].children[0].textContent, 'previous');
  const refresh = h.refresh();
  h.pending.shift()({ ok: false, text: async () => 'Counts exceed the prototype limit' });
  await refresh;
  assert.equal(h.elements.get('#rows').children.length, 0);
  assert.match(h.elements.get('#readstatus').textContent, /Unable to load counts/);
});

test('older refresh cannot overwrite newer successful counts', async () => {
  const h = harness();
  const older = h.pending.shift();
  const refresh = h.refresh();
  h.pending.shift()(success('newer'));
  await refresh;
  assert.equal(h.elements.get('#rows').children[0].children[0].textContent, 'newer');
  older(success('older'));
  await settle();
  assert.equal(h.elements.get('#rows').children[0].children[0].textContent, 'newer');
});

test('overflow displays explicit limitation without partial rows', async () => {
  const h = harness();
  h.pending.shift()(success('previous'));
  await settle();
  const refresh = h.refresh();
  assert.equal(h.elements.get('#rows').children.length, 0);
  assert.match(h.elements.get('#readstatus').textContent, /Loading counts/);
  h.pending.shift()({ok:false,status:422});
  await refresh;
  assert.equal(h.elements.get('#rows').children.length, 0);
  assert.match(h.elements.get('#readstatus').textContent, /No partial results shown/);
});
test('older failure cannot erase newer successful counts', async () => {
  const h = harness();
  const older = h.pending.shift();
  const refresh = h.refresh();
  h.pending.shift()(success('newer'));
  await refresh;
  older({ok:false,status:500});
  await settle();
  assert.equal(h.elements.get('#rows').children[0].children[0].textContent,'newer');
});
test('older success cannot replace newer failure', async () => {
  const h = harness();
  const older = h.pending.shift();
  const refresh = h.refresh();
  h.pending.shift()({ok:false,status:422});
  await refresh;
  older(success('older'));
  await settle();
  assert.equal(h.elements.get('#rows').children.length,0);
  assert.match(h.elements.get('#readstatus').textContent,/No partial results shown/);
});

test('page navigation preserves snapshot and filter; fresh filter invalidates it', async()=>{
 const h=harness();h.pending.shift()(success('initial'));await settle();
 const filter=h.elements.get('#question-filter');filter.value='Q & R';filter.handlers.input();
 assert.equal(h.elements.get('#rows').children.length,0);
 const request=h.refresh();assert.match(h.urls.at(-1),/question=Q%20%26%20R/);
 const items=Array.from({length:50},(_,i)=>({question:'Q & R',answer:String(i),count:1}));
 h.pending.shift()(response(items,0,51,120));await request;
 assert.equal(h.elements.get('#next').disabled,false);
 h.elements.get('#next').handlers.click();assert.match(h.urls.at(-1),/offset=50/);assert.match(h.urls.at(-1),/snapshot=120/);
 h.pending.shift()(response([{question:'Q & R',answer:'50',count:1}],50,51,120));await settle();
 assert.equal(h.elements.get('#next').disabled,true);assert.equal(h.elements.get('#previous').disabled,false);
 h.elements.get('#previous').handlers.click();assert.match(h.urls.at(-1),/offset=0/);assert.match(h.urls.at(-1),/snapshot=120/);
 h.pending.shift()(response(items,0,51,120));await settle();
 filter.value='Other';filter.handlers.input();assert.equal(h.elements.get('#next').disabled,true);
 const fresh=h.refresh();assert.doesNotMatch(h.urls.at(-1),/snapshot=/);h.pending.shift()(response([],0,0,121));await fresh;
 assert.match(h.elements.get('#readstatus').textContent,/No observations/);
});
test('malformed response clears the table instead of rendering partial data', async()=>{
 const h=harness();h.pending.shift()(success('initial'));await settle();
 const request=h.refresh();h.pending.shift()(response([{question:'Q',answer:null,count:1},{question:'Q',answer:'bad',count:0}]));await request;
 assert.equal(h.elements.get('#rows').children.length,0);assert.match(h.elements.get('#readstatus').textContent,/Invalid counts row/);
});
test('missing and empty answers are visually distinct',async()=>{
 const h=harness();h.pending.shift()(response([{question:'Q',answer:null,count:1},{question:'Q',answer:'',count:1}]));await settle();
 assert.equal(h.elements.get('#rows').children[0].children[1].textContent,'Missing');
 assert.equal(h.elements.get('#rows').children[1].children[1].textContent,'(empty answer)');
});
