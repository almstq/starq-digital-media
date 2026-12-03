# VISION local preparation report

Status: PREPARATION ONLY — no implementation, tests, builds, worker launches, services, providers, spending, account changes or deployment performed. This report uses Adam’s blueprint and workflow records rather than recreating them. No lease is active. Readiness to begin is not product or release readiness.

## 1. Verified baseline

- Repository: `almstq/starq-digital-media`; local branch `main`; local HEAD equals fetched `origin/main` at `8853fae2dda12fb2f730fba38bbf63b66cc4df51`. `git status --porcelain=v1 --branch` reported `## main...origin/main` with no modifications. Remote main independently read by `git ls-remote` returned the same SHA.
- The clone was 46 commits behind and was fast-forwarded from `30193df` with `git pull --ff-only`; no reset, rebase, stash or force push.
- `gh auth status` reports GitHub CLI authenticated as `almstq`. This is only observed CLI availability, not authorization to alter account settings.
- PR #2 and #3 show MERGED, with their individual merge times in issue #1. Current upstream has 104 tracked files. The committed archive inventory `archive/repository-inventory.json` is explicitly a historical tree snapshot: SHA `175c4728c87e705f1f1e11b1ec95afc55137bba8`, 103 files / 235,062 bytes. It is not the present inventory; latest commit adds the inventory itself. No replacement inventory or local-artifact sweep was performed.
- Read the preparation handover, README/product mission, blueprint, completion matrix, scale/control-tower plan, technology register, execution state, preparation order/report template, audit R2/traceability, engineering design, swarm, work packages, release gates/playbook, experiments, Adam continuation, packet guidance/validator, archive instructions/inventory, installed prototype contract/launchers, Platform integration assessment/specifications and founder card template.

## 2. Local readiness: observed versus unknown

| Area | Status | Evidence / limit |
|---|---|---|
| Git / GitHub CLI | OBSERVED | Git 2.56.1.windows.1; gh 2.96.0; authenticated session; remote repository reached via fetch and GitHub read APIs. |
| Node | OBSERVED | `node --version` -> v24.15.0. Not used to execute tests. |
| Rust | OBSERVED | `cargo --version` -> 1.100.0; `rustc --version` -> 1.100.0. Not used for build/test. |
| Existing project tools | PARTIAL | Tracked Node packet validator, Rust manifest/lockfile, PowerShell/POSIX launchers exist. Installed Hermes/Codex/Claude/AG/Copilot commands, launch capabilities, versions and seats were NOT probed. No workers were started. |
| Resource headroom / competing studio work | UNKNOWN | CPU/GPU/RAM/disk free headroom, provider usage quotas, running unrelated tasks and budget were not queried. Do not infer from tool versions. |
| Corporate site / Account / Feed | UNKNOWN for current integration contract | Existing repository assessment reports unresolved exact route, CSP, hosting, auth, cache and DB contracts; no private external repository/worktree was inspected in this preparation run. |
| Rust host / PostgreSQL role/schema | UNKNOWN | No host, DB, identity integration, service role, capacity, restore or entitlement verification performed. Static Pages alone is not a persistent Rust host. |
| Local supervisor / backup / restore | NOT VERIFIED / NOT READY | Existing launch scripts run `cargo run`; no validated process ownership, offline manifest, acknowledgement, backup/restore or no-agent drill is evidenced in current work. |
| Social provider authorization | UNKNOWN | Account links and proposals do not verify app eligibility, OAuth, scopes, vault or authorization. No provider access attempted. |
| GitHub Actions | RESTRICTED / BLOCKED | Prior handovers and issue record report jobs rejected before execution due to the GitHub-account billing restriction. This run did not start a workflow or modify billing. Local tools do not establish hosted/Linux CI. |

No private credentials, machine account details, absolute workstation paths, other product source, live data, provider consoles or sensitive local configurations were read, staged or published. This is not a host resource or exhaustive secret audit.

## 3. Blueprint and execution planning

Adam’s baseline covers 25 completion items C01–C25, 16 audit findings A01–A16, 14 release gates G01–G14, 15 dependency-ordered packets SI-00–SI-14, planning-volume scenarios through a proposed 3,000,000 detailed records/day one-day event and synthetic engineering benchmarks from 10k through 10m records (100m conditional offline). These are design scope and proposed thresholds, not achieved capacity, forecast, participation commitments or measured SLAs. Do not equate user-scale scenarios with engineering-load tests. C24/release remains blocked; Gates G03–G14 are unresolved/open or blocked in the ledger. No baseline acceptance or readiness is claimed.

Proposed workforce plan; all assignments are candidates, not leases, invitations or availability claims:

| Order | Packet | Candidate accountable seat | Independent review | Dependencies / gate |
|---|---|---|---|---|
| 1 | SI-00 baseline and merged-candidate verification | VISION local coordinator | Adam external review on invocation; distinct local reviewer TBD | Founder engineering-start authorization; verify exact merged SHA, combined test commands and docs; this preparation did not execute SI-00. |
| 2 | SI-01 immutable question IDs/revisions | VISION research/migration lead TBD | Research reviewer TBD | SI-00 acceptance; preserve calendar/master wording, mapping fixtures and research review. |
| 3 | SI-02 bounded counts UX/paging | Frontend implementer TBD | distinct UI reviewer TBD | SI-00; clarify error, snapshot pagination and concurrency; real browser evidence. |
| 4 | SI-03 API/schema/roles threat model | Adam external contract design; VISION local boundary owner | security reviewer TBD | SI-01; signed-off route, identity and denial contract before storage integration. |
| 5 | SI-04 PostgreSQL migrations/isolation | Backend implementer TBD | separate DB/security reviewer TBD | SI-03 and verified isolated DB resource/approval. |
| 6–7 | SI-05 consent/lineage, SI-06 jobs | Backend/research owners TBD, disjoint paths | reviewers TBD | SI-04; synthetic-only until consent, deletion, fencing and replay gates. |
| 8 | SI-07 findings/stable analytics/Control Tower data | analytics implementer TBD | independent data/research reviewer TBD | SI-05, SI-06; complete denominator/paging and provenance. |
| 9–10 | SI-08 Platform/auth UI; SI-09 social authorization | Platform owner TBD; VISION coordinates | security and provider reviewers TBD | SI-03/04; actual Platform contract, eligible provider and explicit Founder decision before provider/security changes. |
| 11 | SI-10 Feed/media | Platform/Digital Media implementer TBD | editorial/accessibility reviewer TBD | SI-07/08; exact public canonical URL tests; Founder publication authority unchanged. |
| 12 | SI-11 offline founder recovery | local runtime implementer TBD | separate no-agent reviewer TBD | SI-04/06; private manifest and isolated synthetic restore drill before replacing founder guide. |
| 13 | SI-12 scoped agent interface | agent-tooling implementer TBD | security reviewer TBD | SI-05/06/08; deterministic permissions, not prompt-only rules. |
| 14 | SI-13 release hardening | VISION integrates serially | exact-candidate independent verifier TBD | SI-07–12; real Linux/hosted, security, accessibility, capacity, backup and rollback evidence. |
| 15 | SI-14 acceptance/install card | VISION prepares private copy only | Founder | SI-13; Founder alone authorizes any production release. |

Availability of Adam, VISION or any named Platform/Herdr/XPS/third-party seats is not presumed beyond this session’s local VISION and connected GitHub tooling. Do not turn this table into assignments before authorization and capacity discovery. Begin sequentially with SI-00 only after a separate explicit Founder start; no recursive agent spawning.

### Resource and operating envelope

Known tools require no additional package installation for existing tests. Rust crate dependencies are in `prototype/intelligence/Cargo.lock`; Rust/C linker prerequisites and compatible target availability depend on host. Cargo may use local cache or network, so a future offline run must explicitly verify dependency cache before claiming it. No new CI runner, database, cloud host, model tier, storage or paid capacity is approved. Shared model/provider quota remains UNKNOWN; do not spend or start inference. First authorized engineering cell: one implementer plus one independently assigned reviewer, with bounded packet, exact base SHA, allowed paths, explicit stop condition and recorded usage; scale only after actual resource/quota measurement. Existing proposed 40%/25% quota thresholds are planning guidance only; shared remaining quota has not been inspected.

## 4. Integration and unresolved decisions

1. Resolve the canonical Platform branch/source and protected-route decision; current specs mention route alternatives and the corporate CSP disallows inline scripts/styles. No integration candidate or staging base independently verified here.
2. Verify actual Starq Account issuer/audience/signature and product-local authorization; authentication must not substitute for application permission. PostgreSQL project role/schema, connection isolation and restore remain unverified.
3. Reconcile questionnaire revisions and cadence conflicts before any research import or publication; never overwrite historical meanings.
4. Decide stable snapshot pagination/filters and complete aggregation API; explicit 422 is not a finished user experience.
5. Confirm host model: persistent Rust API requires a verified authorized runtime, not static Pages alone. Verify actual capacity and private cache/backup lifecycle before data work.
6. Confirm provider terms/eligibility and human authorization for any official OAuth. Never capture passwords/MFA/cookies or commit tokens. Manual links remain manual.
7. Complete founder controls only after private installation inventory and a separately reviewed no-agent drill; public pocket guide remains a template/NOT READY where controls are not installed.
8. Run combined Windows Rust/UI/packet tests, Linux/container tests, dependency/security/license review, browser/RTL/accessibility, migration/role denial, crash/replay, synthetic load, isolated backup/restore and independent exact-SHA review only after explicit start. Hosted Actions restriction needs account-owner resolution; do not repeatedly retry or alter billing.

## 5. Archive and eligible artifacts

Read-only comparison: current `git ls-files` count is 104, compared with historical snapshot count 103. The snapshot is hash-pinned to an earlier tree, not a local filesystem inventory. The current repository includes public-safe designs/specifications, source, tests, synthetic schemas/templates, release criteria, a verified-remote inventory snapshot and handover. No candidate new artifact outside current tracked repository was identified or inspected. Therefore no documents, diagrams, scripts, local project exports, reports or fixtures have been copied. Do not sweep other studios or private trees.

Two explicitly referenced artifacts are absent from current tracking: `engineering/ARTIFACT-REGISTER.md` (only `archive/ARTIFACT-REGISTER.template.md` exists) and a completed `management/VISION-PREPARATION-REPORT.md` (this report is the proposed replacement). The private register should be maintained outside this public repository with custodian/checksum/protected-recovery location; Git gets only an approved sanitized summary. Large synthetic datasets should be regenerated from reviewed scripts/manifests, not committed wholesale. No paid storage or account changes.

Local-only exclusions for this preparation: temporary tool/read output is session scratch; no engineering result depends on an undocumented private artifact. Existing external private Platform worktrees and unrelated product repositories were intentionally not inspected or copied. Credentials, private account IDs/emails, raw responses, live databases, provider/session state, local absolute paths and private installation data are prohibited in the public archive. `prototype/intelligence/target/` and other build caches are generated/ignored; rebuild from locked source later rather than archiving binaries or treating them as backups. No new local-only product artifact was created.

## 6. Founder installation card

Private installation card remains NOT READY. Before filling the existing template, locally verify actual website/admin URLs, account labels (never password/MFA), desktop start/stop/recovery shortcut scope, workspace/report paths, database and provider console links, backup location/date/checksum, supervisor acknowledgement and last isolated restore. Keep personal account identifiers and paths in the authorized private copy only. Until tested, show every control as NOT READY and direct the Founder to preserve files/contact VISION; do not represent the development demo as an operational emergency/recovery control.

## 7. Preparation disposition

**BLOCKED FOR AUTHORIZATION** to commence engineering, not a claim that local source control is unavailable. No active work packet, agent worker, service or task lease exists. The preparation artifacts, endpoint/database/provider/headroom readiness and assigned reviewer capacity are unverified/unknown. The only safely established readiness is a synchronized, clean local source checkout with Git/gh/Node/Rust executables present.

First action after explicit Founder engineering-start authorization: begin SI-00 only on exact main candidate `8853fae2dda12fb2f730fba38bbf63b66cc4df51`; inspect merged PR #2/#3 diffs and current issue #1; then run the packet-prescribed locked Rust test, Node UI tests and packet-validator tests, saving exact outputs/exit codes. Resolve any unexpected drift/failure before SI-01/SI-02. This preparation report itself was written locally after that order; commit/push it as a separate public-safe preparation branch and link exact SHA in issue #1. Do not merge or launch engineering from this report.