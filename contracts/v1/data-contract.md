# Data contract — SI-03 candidate
All scoped keys include project_id. Database primary/foreign keys and row policy reinforce application checks.
| Entity | Key / invariant |
|---|---|
| Project | UUID, lifecycle |
| Membership | project + verified subject + role; no client-supplied grants |
| Question revision | project + stable ID + positive revision; immutable semantic fields, explicit lifecycle |
| Source | project + UUID; source purpose, approved scopes, retention policy |
| Publication revision | project + UUID + revision; author, review and canonical URL |
| Import batch | project + UUID; source, preview hash, idempotency and schema version |
| Observation | project + UUID; source + external key unique, composite question revision FK, typed answer or missing reason, observed/ingested UTC, consent/retention reference |
| Job | project + UUID; lease generation, attempts, lifecycle |
| Analysis snapshot/run | project + UUID; method/code version, input lineage, invalidation |
| Finding revision | project + UUID + revision; reviewer distinct from author, limitations |
| Evidence edge | project + finding/run/observation or approved evidence reference; no cross-project links |
| Audit event | safe action/status/actor reference, timestamp, request ID; restricted retention, no raw content |
## Null semantics
Missing answer is JSON null plus a nonblank explicit reason (maximum 128 characters); non-null answers must omit the missingReason property. The OpenAPI conditional schema and reference examples reflect this rule. empty string only if instrument permits it. 0 is a valid numeric answer, not missing. Distinct revisions are not pooled by default. Consent withdrawal and deletion must invalidate derived snapshots and apply policy to corrections, exports and backups.
## Approval and cursor records
Protected approval records bind project, action, grantee, human issuer, exact resource ID/revision/content hash or membership target/role/operation, expiration, revocation and consumption. The server must verify issuer authority, current revision and scope, and atomically consume approval with mutation; caller booleans never suffice. Current project membership and grant authority of membership-approval issuers must be revalidated against allowed target roles/operations; historical approval alone is insufficient. Reference decisions carry atomic consumption obligations; no protected mutation is accepted before transactional single-use enforcement and concurrency/rollback tests. Opaque random cursor records bind authenticated subject, project, normalized filters, immutable analysis snapshot, position and expiration. Recheck current permissions before cursor state; invalidate snapshots on governed deletion/correction as appropriate. Production pagination is not the synthetic rowid/offset implementation.
## Migration
No implicit mapping of prototype question text to production identifiers. Export only approved synthetic fixtures for migration tests; quarantine unresolved mappings. Do not use production data or existing shared identity credentials. SI-04 must verify actual PostgreSQL version, role separation, migration transaction, rollback/restore, cross-project FKs and pooled context before activation.
