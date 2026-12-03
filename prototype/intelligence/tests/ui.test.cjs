const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const vm = require('node:vm');

function harness() {
  const elements = new Map();
  function element() {
    return { children: [], textContent: '', disabled: false,
      replaceChildren() { this.children = []; },
      append(child) { this.children.push(child); },
      addEventListener() {}, querySelector() { return element(); } };
  }
  for (const id of ['#form', '#status', '#rows', '#readstatus', '#refresh']) elements.set(id, element());
  const pending = [];
  const context = vm.createContext({
    document: { querySelector: id => elements.get(id), createElement: element },
    fetch: () => new Promise(resolve => pending.push(resolve)),
  });
  const html = readFileSync(join(__dirname, '../ui/index.html'), 'utf8');
  vm.runInContext(html.match(/<script>([\s\S]*?)<\/script>/)[1], context);
  return { elements, pending, refresh: () => vm.runInContext('refresh()', context) };
}
const success = question => ({ ok: true, json: async () => [{ question, answer: null, count: 1 }] });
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
