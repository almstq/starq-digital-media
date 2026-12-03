# Dependency-ordered queue
ENGINEERING AUTHORIZED: VISION may activate SI-00 and dependency-ready packets subject to verified capacity and technical gate acceptance. Full scope: docs/MASTER-BLUEPRINT.md, COMPLETION-MATRIX.md and SCALE-AND-CONTROL-TOWER.md. SI-07 includes stable snapshot analytics and Control Tower data contracts; SI-08 includes protected Control Tower UI; SI-13 includes staged synthetic scale benchmarks and one-day demonstration plan, not a guaranteed record. VISION must map every completion row to specific packet acceptance before start.
Each row becomes a scoped packet only when VISION assigns owner/reviewer, paths, budget, base and acceptance. No parallel shared-file writing.
| ID | Deliverable | Depends | Proof |
|---|---|---|---|
| SI-00 | Review VISION PR and R2 | none | exact head, local tests, docs reconciliation |
| SI-01 | Question ID/revision reconciliation | 00 | mapping preserves original meanings, fixture tests, research review |
| SI-02 | Counts UX + regression tests | 00 | explicit 422, loading/stale matrix, browser smoke |
| SI-03 | API/schema/roles threat model | 01 | versioned contract, deny matrix, privacy policy |
| SI-04 | PostgreSQL migrations/storage | 03 | synthetic role isolation, RLS and restore |
| SI-05 | Batch/evidence/consent | 04 | idempotency, correction, withdrawal/deletion |
| SI-06 | Job worker + lifecycle | 04 | crash/replay/fencing/pause tests |
| SI-07 | Findings and analytics | 05,06 | reproducible snapshot, denominators, paging/export |
| SI-08 | Platform auth and console | 03,04 | server-side denial, CSP, exact route integration |
| SI-09 | Social authorization/vault | 08 | mock callback/refresh/revocation, eligible provider checks |
| SI-10 | Feed and digital media | 07,08 | canonical post, approved publishing, attribution |
| SI-11 | Offline founder recovery | 04,06 | launcher/manifest, backup/restore, no-agent drill |
| SI-12 | Agent interface | 05,06,08 | scoped schemas, injection and permission tests |
| SI-13 | Release hardening | 07–12 | perf/security/accessibility/Linux/staging/rollback |
| SI-14 | Founder acceptance | 13 | verified private installation card and release authorization |
No automatic production publication. SI-09 provider activation and SI-14 production require founder decisions. No live data until security/privacy gates. For every packet record baseline, scope, owner, reviewer, test commands, exact SHA, results, blockers and next action. 
