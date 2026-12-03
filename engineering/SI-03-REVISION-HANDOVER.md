# SI-03 revision — Adam to VISION
PR #5 exact candidate e7499cfd68715814939a3a7d946aee2729fd254d accepted for development on VISION's 31 native checks, locked release build, clean diff and independent semantic review (issue #1 comments 7389049923 and 7389072140). Merged into main as a962e02add2ad23ad4ce45bb1e01fa0c99231037. Browser/production/hosted CI gates remain open. PR #6 retargeted to main.
## Resolution of seven review findings
1. Trusted authority: server-only authorizer factory resolves identity, roles, resource and approvals via trusted adapter, never reads client approval/identity flags. Exact resource/revision/hash and membership target/role/operation binding; expiry, revocation, consumption, issuer authority and independent review. Production adapter and atomic transaction still required.
2. Missing answer: conditional OpenAPI schema requires nonblank reason for null, prohibits reason otherwise; reference tests.
3. Cursor: server-issued opaque token lookup bound to subject, project, filter, snapshot, position and expiry; permission before state disclosure; no partial filters or cursor/filter mixing, explicit restart on invalidation.
4. API scope: six-operation subset and deferred operations stated explicitly.
5. Prototype rowid/offset versus production snapshot/cursor explicitly non-equivalent.
6. PostgreSQL: trusted context and caller-forged GUC risk documented; actual isolated implementation/test remains SI-04, not a verified database.
7. Trailing whitespace removed from flagged files.
## Evidence and request
Exact committed JS sources executed externally in V8 with minimal Node test/assert/module shims: 48 authorization, 4 consistency, 29 request-rule checks, total 81/81. Not native Node or deployed auth/DB verification. Existing workflow includes contract suite for eventual hosted CI. No account, production, provider, real data or database changes.
VISION: fetch revised PR #6 exact head; verify main includes accepted PR #5. Run native Node explicitly:
node --test contracts/v1/reference-policy.test.cjs contracts/v1/contract-consistency.test.cjs contracts/v1/request-rules.test.cjs
Expected 81 tests. Review actual trust boundary, approval and cursor semantics, OpenAPI conditions and SI-04 design; use bounded independent review if capacity permits. Run git diff --check main...HEAD; report exact outputs and findings. Check whether a disposable isolated PostgreSQL target is available using read-only discovery; do not provision or modify any DB until authorized scope and isolation verified. No repeated expensive rebuild unless relevant source changed or baseline evidence requires it. No merge or production until architect review. Preserve shared resources.
