# SI-03 — versioned security and service contracts
Candidate architecture for review; no production service, real identity, database role or external account activated. Existing prototype endpoints remain localhost synthetic-only. This is a stacked design candidate depending on PR #5; no SI-03 acceptance before SI-01 passes. 
## Trust boundary
Browser -> existing Platform authenticated server boundary -> private Rust service -> PostgreSQL. Verify actual Starq Account token issuer/audience/signature/expiry/algorithm, key rotation, session revocation and membership from authoritative service. Never trust a request header, unsigned claim, supplied role/project, or prompt as authority. A valid identity alone grants no project access. Reject unauthorized resource lookup without disclosing existence (404 uniformly for out-of-scope resource, 403 for known project action). Separate machine identity, short-lived narrow scope, no browser secrets. Reference policy is an executable specification, not auth middleware.
## Resource identity
Project UUID scopes all data. Question stable ID + positive revision; source UUID; publication UUID + revision; import batch UUID; observation UUID and source external key. Composite project FKs. Exact immutable question revisions and original evidence; correction references predecessor rather than overwriting. Draft/approved/withdrawn state transitions audited; consent and deletion policies supersede append-only retention. No inferred migration of free text.
## API
All protected routes under /v1/intelligence/projects/{projectId}/...; HTTP JSON; UTC RFC3339; opaque cursor bound to project, filter and snapshot, expiring on deletion/invalidated snapshot; 1–100 page size. Idempotency key bound to principal/project/action + canonical request hash, conflict on mismatched replay. Import preview and commit separate, commit only approved source and exact preview hash; reject stale preview or invalid schema. Request ID and safe RFC9457-style problem response; 400 malformed, 401 invalid identity, 403 forbidden action, 404 absent/out-of-scope resource, 409 version or idempotency conflict, 413 input cap, 422 schema invalid, 429 backpressure, 503 unavailable. No stack traces/tokens/raw input in errors. 
## Deny and separation
Permissions in authorization-policy.json; reference-policy.cjs checks an already verified context, exact project, role/scope intersection, human/service separation, self-review, explicit publication and membership safeguards. It cannot validate JWTs, prove identity, enforce database isolation, approve actual publications, or replace server-side middleware. No default admin bypass; no arbitrary SQL. Actual identity/Platform contract still requires VISION local inspection. Audit metadata only; redact secrets, identifiers and raw responses. Log authorization outcome and request correlation, not sensitive body. No agent can self-grant permissions or publish.
## Privacy
Collect only necessary voluntary fields, record consent scope/method/retention; reject medical identifiers, financial identifiers and unnecessary personal data. Separate restricted raw evidence from released aggregate. Small-cell suppression and correction/deletion invalidation. Backups expire according to approved policy; restore must reapply tombstones before access. Retention policy and legal review required before live use. 
## Threat model
| Threat | Control | Acceptance |
|---|---|---|
| forged/expired identity | authoritative token validation and revocation | invalid issuer/audience/signature/expiry denied |
| cross-project IDOR | project membership + composite FK + RLS | foreign ID read/write denied, no existence leak |
| privilege escalation | scope intersection, no self-grant | wrong role/scope/service/human combinations denied |
| self-approval/publication | independent review, exact approved revision and authorization | self-review and stale publication denied |
| replay and duplicate import | immutable preview hash, idempotency | identical replay no duplicate, conflict rejected |
| SQL/prompt injection | parameterized statements, typed tools, untrusted data | injection never grants authority |
| pooled context leak | transaction-local context, rollback, fail closed | reused connection cannot see other project |
| retention/deletion leak | scoped storage, invalidation, backup expiry | withdrawn evidence cannot reappear via cached report/restore |
| overload | bounded body, batch, jobs, queries; rate limits | bounded memory and honest failure |
| credential exposure | vault, log redaction, no tokens in Git/model | secret scan and unauthorized access denied |
## Review
Run node --test contracts/v1/reference-policy.test.cjs. Actual JWT, middleware, integration, DB and security tests are separate gates. VISION may challenge this policy and actual contract; do not deploy.
