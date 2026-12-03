'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const root=path.join(__dirname,'../..');
const registry=JSON.parse(fs.readFileSync(path.join(root,'research/question-registry.json'),'utf8'));
const normalizeEol=s=>s.replace(/\r\n/g,'\n');
const calendar=fs.readFileSync(path.join(root,'content/content-calendar/2026-12-pilot.md'),'utf8');
const master=fs.readFileSync(path.join(root,'research/master-questionnaire.md'),'utf8');
const key=q=>q.id+'@'+q.revision;
test('immutable identities unique; drafts only',()=>{
 const keys=registry.questions.map(key);
 assert.equal(keys.length,20);assert.equal(new Set(keys).size,keys.length);
 assert.equal(registry.publication_authorized,false);
 for(const q of registry.questions){assert.match(q.id,/^[A-Z]{2}-\d{3}$/);assert.ok(Number.isInteger(q.revision)&&q.revision>0);assert.equal(q.status,'draft');assert.equal(q.method_status,'requires-review');}
});
test('original twelve constructs remain verbatim',()=>{
 const rows=normalizeEol(master).split('\n').filter(l=>/^\| [A-Z]{2}-\d{3} \|/.test(l));
 assert.equal(rows.length,12);
 for(const line of rows){const [,id,domain,wording]=line.split('|').map(x=>x.trim());const q=registry.questions.find(q=>q.id===id&&q.revision===1);assert.ok(q);assert.equal(q.domain,domain);assert.equal(q.wording,wording);assert.equal(q.origin,'master-questionnaire');}
});
function checkCalendar(input){
 const sections=normalizeEol(input).split(/^### /m).slice(1);
 assert.equal(sections.length,8);assert.equal(registry.calendar_mapping.length,8);
 for(let i=0;i<sections.length;i++){const m=registry.calendar_mapping[i],s=sections[i];assert.ok(s.split('\n')[0].endsWith(key(m)));const q=registry.questions.find(q=>key(q)===key(m));assert.ok(q);assert.equal(q.wording,s.match(/^\*\*Copy:\*\* (.+)$/m)[1]);assert.equal(q.research_note,s.match(/^\*\*Research:\*\* (.+)$/m)[1]);assert.ok(m.rationale);}
}
test('calendar references and copy resolve exactly',()=>checkCalendar(calendar));
test('calendar validation survives both LF and CRLF without altering wording',()=>{
 const lf=normalizeEol(calendar);checkCalendar(lf);checkCalendar(lf.replace(/\n/g,'\r\n'));
});
test('semantic collisions explicitly separated',()=>{
 const m=registry.calendar_mapping;
 assert.equal(key(m[0]),'AI-005@1');assert.equal(key(m[1]),'AI-006@1');assert.equal(key(m[3]),'CD-003@1');assert.equal(key(m[6]),'BK-002@1');assert.equal(key(m[7]),'BO-002@1');
 assert.match(registry.questions.find(q=>key(q)==='AI-001@1').wording,/30 days/);
 assert.match(registry.questions.find(q=>key(q)==='AI-003@1').wording,/How often/);
});
