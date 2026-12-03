'use strict';
// Executable contract examples, not a general JSON Schema validator or runtime middleware.
const own=(x,k)=>Object.prototype.hasOwnProperty.call(x,k);
function validMissing(row){
 if(!row||!own(row,'answer'))return false;
 if(row.answer===null)return typeof row.missingReason==='string'&&row.missingReason.length<=128&&/\S/.test(row.missingReason);
 return !own(row,'missingReason');
}
function validMetricsQuery(q){
 if(!q||typeof q!=='object')return false;
 if(own(q,'limit')&&(!Number.isSafeInteger(q.limit)||q.limit<1||q.limit>100))return false;
 const hasQ=own(q,'questionId'),hasR=own(q,'revision');
 if(own(q,'cursor'))return typeof q.cursor==='string'&&q.cursor.length>=1&&q.cursor.length<=1024&&!hasQ&&!hasR;
 return hasQ===hasR&&(!hasQ||(typeof q.questionId==='string'&&/^[A-Z]{2}-[0-9]{3}$/.test(q.questionId)&&Number.isSafeInteger(q.revision)&&q.revision>0));
}
// Cursor records come ONLY from an authoritative server lookup of an opaque random token.
// Not a token generator, cryptographic verifier, database or production permission check.
function cursorDisposition(record,subject,project,now){
 if(!record||record.subject!==subject||record.project!==project||record.authorized!==true)return 404;
 const filter=record.filter;
 const boundFilter=filter===null||(filter&&own(filter,'questionId')&&own(filter,'revision')&&validMetricsQuery(filter)&&!own(filter,'cursor')&&!own(filter,'limit'));
 const snapshotId=record.snapshotId;
 if(!Number.isFinite(now)||!Number.isFinite(record.expiresAt)||record.expiresAt<=now||record.snapshotValid!==true||!boundFilter||typeof snapshotId!=='string'||!/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(snapshotId)||typeof record.position!=='string'||record.position.length===0||record.position.length>1024)return 409;
 return 200;
}
module.exports={validMissing,validMetricsQuery,cursorDisposition};
