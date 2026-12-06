# STARQ-S2-SDM-20261205 — Source lineage disposition and feed contract v1

Status: PM-authored Stage II contract and read-only lineage disposition, 2026-12-05. No source candidate or destination product code changed in this report. This contract defines scope and gates; it is not implementation acceptance, a review verdict, or release authorization.

## Decision summary

- Destination is only `https://github.com/Starq-Technologies-Pvt-Ltd/starq-platform.git`.
- Live remote `main` verified at `a3cd210b3d24960f584ee481e7973b8972373206`; isolated branch target is `stage2/native-media-feed-20261205` at `D:/StarqTech/StageII-worktrees/media`.
- Source SDM remote remains evidence-only at `https://github.com/almstq/starq-digital-media.git`; no source ref was pushed, changed, deleted or retired.
- Remote Platform absorption branch `platform/sdm-absorption-20261204` exists at `6f9c523dd754cdd8776fd1e13c405a42ea3cbf95`, three commits ahead of `main`. Its tree's 28 payload paths match the 28-path SHA-256 manifest exactly; GitHub PR lookup found no associated PR. Therefore it is a candidate import, not accepted or reviewed evidence.
- The source-side manifest's `head=e19a20c...` is not a faithful content pin: 26/28 listed file blobs are absent at that commit. The SDM preservation checkpoint `6ee2f48...` contains 28 listed paths, of which 26 match manifest bytes/hash and two (`Cargo.toml`, `main.rs`) differ. The Platform absorption candidate matches all 28 manifest entries; those exact payload bytes are not all recoverable from the cited manifest-head commit. Keep these provenance gaps explicit and preserve all source refs/worktrees.
- **Exclusive first write boundary:** SDM owns `services/digital-media/**`; Platform owns `apps/corporate-website/**` and, only if justified and explicitly allocated, `packages/corporate-runtime/**`; Account owns `apps/starq-account-portal/**` and `services/account/**`. This split is carried from the Stage II execution authority and verified Room #21624/authority document. The corporate app's exact route-consumer filenames remain Platform-owned and must be named by Platform before edits.
- Builder `wF:p2` Claude pane is present but its last observed terminal shows provider quota exhausted (five-hour limit; reset reported 4:20 Asia/Karachi). No new prompt was sent after observing the capacity refusal. PM proceeds with reconciliation/contract; feature implementation is blocked until the assigned builder is available or the Founder authorizes a specific substitution.

## 1. Verification baseline and custody

### Corporate destination (live refs read-only)

`git ls-remote` and a scratch bare clone were used; the bare clone is under the Vision scratch cache, not a product worktree. Exact refs observed:

- `refs/heads/main` and `HEAD`: `a3cd210b3d24960f584ee481e7973b8972373206`.
- `refs/heads/platform/sdm-absorption-20261204`: `6f9c523dd754cdd8776fd1e13c405a42ea3cbf95`.
- Parent chain: `6019a4ca133364a382f144a905819824de7e68ab` (manifest-checked 28-file import) → `c0661dfc56a4e3c8cb937eeb00e9ada5cd577ad6` (Cargo/main alignment) → `6f9c523...` (workspace closure/preservation checkpoint).
- Absorption branch merge-base is `a3cd210...`; `git rev-list --left-right --count main...platform/sdm-absorption-20261204` returned `0 3`.
- The current corporate `main` tree has `apps/corporate-website/.gitkeep`, existing Account application/service paths, and `services/identity/.gitkeep`; it has no `services/digital-media/**` implementation yet. `docs/ARCHITECTURE.md` defines independent `apps/`, `packages/`, and `services/` boundaries; it says no application code/migrations existed at foundation. Stage II is now the authorizing scope for new non-production implementation.
- `gh pr list --repo Starq-Technologies-Pvt-Ltd/starq-platform --state all --head platform/sdm-absorption-20261204` returned `[]`; full PR listing showed only PRs 1–6, no absorption PR. Thus remote branch custody is verified; pending independent review is not yet represented by a PR according to current `gh` output.
- The Stage II branch `stage2/native-media-feed-20261205` was absent from the live remote at last query. No worktree was created before this contract publication.

Full corporate `main` head list at live read (26 refs):

```
cursor/account-ui-20261201                  8693aa445405b2098f7d3c4d428426412bb0dd6d
cursor/corporate-discoverable-20261201      2bdb2e2d1e9d42ea2680a6ed2fdecb87a3027f7d
cursor/hoadhaa-website-20261201             19da8a03ad9833cb63f5bee7255933c4e622864c
main                                        a3cd210b3d24960f584ee481e7973b8972373206
platform/sdm-absorption-20261204            6f9c523dd754cdd8776fd1e13c405a42ea3cbf95
wp-a/foundation                             8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-ag/account-frontend-c6-integration-20261201 4db0bd49b1800edda7bf04bdb5ea01364869a98c
wp-ag/corporate-local-runtime-20261202       bd2bab62efc6903c5cb6163e7494ee891786b0e2
wp-ag/platform-identity-verification-20261127 8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-ag/portal-integration-20261127            8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-claude/account-supabase-20261129           8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-copilot/account-cloud-frontend-20261202     d2e7751d552e997591bec7bab298801a40340313
wp-cursor/r38-failed-attempts-ui-20261129      8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-cursor/sa-f1-foundation-20261129            8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-devin/account-functional-20261130             5577a5b699f23f29b55ebd60864a1af488371167
wp-devin/i1-build-20261128                       8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-devin/identity-tests-20261127                 8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-devin/legal-source-tracking-20261203           7bc8575533b51027b236e04f8b4e049de2fdd4e8
wp-devin/security-sp12-20261128-20261128           8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-i/real-auth-20261127                            8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-omp/identity-research-20261127                  8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-opencode/corporate-site-a11y-20261127           8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-opencode/corporate-site-a11y-micro-20261127     8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-opencode/identity-contract-v02-20261127          8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-opencode/identity-docs-20261127                  8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-phase-a/account-foundation-20261128              8ef6c5412636366e626b5adc2fb9335d20970ed1
wp-phase-a/clean-account-shell-20261128             8ef6c5412636366e626b5adc2fb9335d20970ed1
```

### SDM source (live refs read-only)

Live `git ls-remote --heads` returned eight branches; `refs/pull/5/head`, `/6/head`, `/7/head` remain published PR refs. Relevant branch evidence:

```
refs/heads/adam/si01-si02                       e7499cfd68715814939a3a7d946aee2729fd254d
refs/heads/adam/si03-contracts                  b35327dc3aabb6f9003b57936f33b52d948be8ee
refs/heads/adam/si04-postgres                   8550d42066967f5ab578a7306bc80044b60fb814
refs/heads/adam/swarm-audit-r2                  094aa67cd070c193a198fb7874689e617df7cda2
refs/heads/main                                  0bf63997d894a3fd8656dde3ec775fd7f347e7c2
refs/heads/vision/dm-audit-handover-20261203     6085ec099922a2b4f2ac7ec61cd1a7b89ecabd6d
refs/heads/vision/preparation-report-20261203    438e83d81fa471dcfe3adc1f4de99ec27b057e4a
refs/heads/vision/sdm-closeout-checkpoint-20261204 6ee2f485a0bddbd4f481a96a589ae8d27ef74b84
refs/pull/5/head                                  e7499cfd68715814939a3a7d946aee2729fd254d
refs/pull/6/head                                  b35327dc3aabb6f9003b57936f33b52d948be8ee
refs/pull/7/head                                  8550d42066967f5ab578a7306bc80044b60fb814
```

Remote SDM branches do **not** include `vision/mission-integration`, `vision/si04-guard`, `vision/si05-preview`, `vision/si06-lifecycle`, or `vision/mission-si07`. These are local preserved branches/worktrees only as observed; do not claim their remote custody. The source local repo is clean `main` at `b5d4b2b15a7f2c5973852cfb7c3457bb08f7073f`; `origin/main=0bf6399...`; `git rev-list --left-right --count origin/main...main` returned `3 0`. PM branch `pm/sdm-20261204` is `6ee2f48...`; relative to origin/main counts `3 7`. The source manifest file is on the closeout checkpoint branch at `6ee2f48...`.

The eleven extant SDM worktrees and exact local HEADs remain preserved, not reset or pruned: mission/checkpoint `6ee2f48`; PR5 detached `e7499cf`, PR5-review detached `13b65f4`; PR6 detached `db0b5d9`, PR6-final `b35327d`, PR6-revision `227fbad`; PR7 detached `8550d42`; QA `05dc9da`; SI04 guard `057e834`; SI05 `6a9a96a`; SI06 `0a44a47`; SI07 `422a9c5`. Full SHAs, branch names and worktree paths are listed in `engineering/SDM-CLOSEOUT-HANDOVER.md` and the prior domain assessment. Current worktree listing confirms these paths remain present; no source writes have been made by Stage II.

### Manifest/blob reconciliation

The source manifest in `engineering/mission-absorption-manifest.json` declares `head=e19a20cb784fb6b5a0504fad1f3b1bc95f9db1f9`, branch `vision/mission-integration`, 28 paths and 284,932 bytes. Independent byte-count/SHA-256 comparison produced:

| Tree | Exact blob matches | Absent | Mismatched |
|---|---:|---:|---:|
| source `e19a20c` named by manifest | 0 | 26 | 2 |
| source closeout checkpoint `6ee2f48` | 26 | 0 | 2 |
| source `cac6e5d` preservation checkpoint | 26 | 0 | 2 |
| Platform import commit/branch tree at `6f9c523` | 28 | 0 | 0 |

At SDM checkpoint the mismatches are `prototype/intelligence/Cargo.toml` (473 bytes, SHA-256 `4fa355a118f8ca169ed67efe98faf143295263b9e724339041c2f2527de865a0`, expected 489 bytes and `17b31cf9ba565405506b3ce84636608abf44c09138f139642e48d3a15ba45caa`) and `prototype/intelligence/src/main.rs` (12,244 bytes, SHA-256 `859b1c3ecabd50ed9cb6c441861ceb658e1ac340a4486d83c848014cab10cdca`, expected 12,433 bytes and `87b2a39d764721958c5d30857874f1c8f2737af5f364fc62962904c966655147`). Platform branch `manifest-check.json` preserves the original manifest and its 28 blobs match those expected values. This proves imported payload equals the manifest; it does **not** establish the cited `e19a20c` commit as the source of all 28 exact blobs. Need provenance for the two payload versions and 26 paths assembled across side branches/WIP before labeling import fully source-commit-reproducible.

### Current disposition

- **Verified remotely present:** SDM frozen `main`, closeout checkpoint, historical handover/preparation branch refs, PR 5–7 heads; Platform `main` and SDM absorption branch. No remote main moved during the read-only comparisons.
- **Verified locally preserved:** source `main`, checkpoint/mission candidates and eleven named side worktrees; local source `main` is three commits ahead of its frozen remote. Do not clean, reset, merge, push, or delete them.
- **Verified destination candidate:** Platform absorption branch has imported 28 manifest payloads and a three-commit lineage from current Platform main. It is not on `main`; there is no PR in the PR-list lookup; no independent acceptance is present in this evidence.
- **Blockers/gaps:** cited source manifest head does not identify exact file payloads; mission/SI local-only refs are not on SDM remote; no absorption PR found; independent reviewer verdict and source-to-destination commit mapping absent. Preserve all original refs, no rebase/squash/delete, and require a provenance addendum/independent review before treating transfer as complete.

## 2. Feed API / data / storage contract v1 (proposed)

### Ownership and repository paths

- **SDM-exclusive write area:** `services/digital-media/**` (domain API, database schema/migrations, media adapter, tests, service-owned documentation). No edits to legacy `prototype/intelligence/**` in this native feed slice; retain it as source evidence and the separate absorption candidate.
- **Platform-exclusive area:** `apps/corporate-website/**` owns homepage/shell and guest-facing route composition (`/feed`, `/feed/{slug}`); `packages/corporate-runtime/**` only if the Platform PM records the cross-app need and exact files. No SDM edits in these paths.
- **Account-exclusive area:** `apps/starq-account-portal/**`, `services/account/**`, and its release mirror. SDM consumes the approved Account identity/session interface; no Account code changes, new identity issuer, public registration, or trust of client-supplied roles.
- **Shared boundary:** SDM publishes this service contract in `services/digital-media/contracts/v1/`; Platform's consumer adapter/reverse-proxy call sites require exact filenames approved by wD:p1 before any cross-boundary change. If teams need a shared generated SDK, Platform must allocate exact `packages/**` paths before it exists. One writer per path; no shared API/server glue edits by the SDM builder.

### API surface (versioned; Platform adapter maps corporate routes)

All service endpoints are under `/api/v1/media`; the service itself is private to the Platform runtime. The guest app exposes canonical `/feed` and `/feed/{slug}` routes via Platform-owned application routing. Platform must confirm the actual public host/path and proxy contract; this spec does not authorize a public endpoint or deployment.

1. `GET /api/v1/media/posts?cursor=&limit=` — published posts only, stable cursor over immutable `(published_at, post_id)`, bounded limit, deterministic ordering, no drafts/deleted/moderated content.
2. `GET /api/v1/media/posts/{slug}` — one published post and its public, approved media metadata; exact canonical URL supplied by Platform. Permanent slug is reserved once published; edits create a new content revision but preserve the permalink.
3. `POST /api/v1/media/admin/posts` — authenticated `media.editor` creates a draft with title/body/locale/alt-text and idempotency key. Draft is never visible on guest routes.
4. `PUT /api/v1/media/admin/posts/{post_id}` — editor updates an unpublished draft using revision/ETag precondition; conflict returns `409` and no partial write.
5. `POST /api/v1/media/admin/posts/{post_id}/assets` — authenticated upload with allowlisted MIME, size/time bounds, content SHA-256, generated asset ID, required alt text for images, and atomic metadata/object binding. Reject path traversal, executable formats, mismatched sniffed content and over-limit payloads. Bytes use a `MediaObjectStore` adapter; metadata is durable in the service database. Local acceptance uses an isolated disposable filesystem adapter, never a shared/live bucket.
6. `GET /api/v1/media/assets/{asset_id}/{variant}` — serve only published, approved assets; no guessable storage keys. Range/streaming behavior and content headers tested for video/audio; unapproved/draft assets are not guest-readable.
7. `POST /api/v1/media/admin/posts/{post_id}/publish` — explicit publish transition. Requires verified Account subject plus product-local `media.publisher` role and approval bound to the exact content revision + ordered asset hashes; idempotent transaction/outbox; returns canonical URL and immutable published revision. A human's separate permission to make live production/publication remains required; Stage II local synthetic tests do not publish externally.
8. `POST /api/v1/media/posts/{slug}/reactions` and `/comments` — follow-on authenticated interactions only after Account consumer contract is published. Require verified subject, product-local role/eligibility, rate limits, idempotency and audit. No anonymous likes/comments or public registration.
9. `POST /api/v1/media/admin/comments/{comment_id}/moderation` — follow-on `media.moderator` only; state transition (visible/hidden/removed) with reason, actor, timestamp and immutable audit. No destructive erase that breaks audit; deletion/privacy requirements must be reconciled with privacy rules.

Errors use stable JSON codes; `401` unauthenticated, `403` authenticated but locally unauthorized, `404` unpublished/nonexistent public resource, `409` revision/idempotency conflict, `413` oversize, `415` disallowed media, `422` invalid content. Never leak draft existence via guest route.

### Durable data model

- `posts`: immutable UUID, unique stable slug, current revision pointer, publication status (`draft`, `published`, `withdrawn`), created/updated times, publisher subject on publish, publication timestamp, no user-controlled host/path.
- `post_revisions`: post ID, monotonic revision, title/body/locale/metadata hash, actor, created time; approval binds exact revision hash and media-hash list.
- `media_assets`: immutable asset ID, post/revision binding, object-store key (private), content type/byte length/SHA-256, duration/dimensions, alt text, scan/review state, creator/time. Object keys never appear as a public URL.
- `interactions`: immutable interaction ID, post/revision, Account subject ID, kind/content, moderation state/timestamp; protect personal data and support retention/deletion rules before live collection.
- `audit_events` / outbox: actor subject, operation, target/revision/hash, result and timestamp; no tokens, provider secrets or raw credentials. Outbox makes publication/cache invalidation repeatable without duplicate effects.
- SQL migrations live only under `services/digital-media/migrations/**`; DB schema/service role is separate from Account identity storage. No cross-product direct table access. Database-engine choice, TLS/service binding, production role creation and hosted connection strings must be supplied by Platform architecture; local tests may use an isolated disposable DB only.

### Authorization / trust boundaries

- Account is the identity/session authority. Platform verifies signed issuer/audience/expiry/session per the accepted consumer contract; Digital Media enforces product-local role and post state. Authentication never equals publishing/moderation authorization.
- No client-supplied project/actor/role headers as authority; no direct public listener; fail closed on missing/invalid identity. Tests use a test-only injected principal compiled only for test builds, not a production bypass or environment toggle.
- Publish approval is bound to exact content/media hash, role check and one transaction. Corrected content invalidates approval. Public routes expose only published and approved records/assets.
- CSRF/Origin protection for cookie-bound sessions, strict content validation/output escaping, upload size/rate limits, host canonicalization, cache control, CSP and private no-store for admin.

### Persistence, sharing, acceptance and operational requirements

- Local acceptance must create a real draft, upload a real synthetic media file, publish locally under a test-only authenticated publisher, restart the service, read it back from persistence, fetch/play the media, and confirm the permanent canonical URL resolves to the exact item; verify hash/byte length and no draft leakage. This is actual persistence, not a DOM fixture/mock/static page.
- Sharing tests must open the exact canonical post URL and validate metadata/preview content; no self-generated or fabricated engagement counters.
- Interaction/moderation tests are a separate acceptance group: authenticated Account-derived subject, unauthorized/anonymous deny, cross-post/scope deny, duplicate idempotency, hide/restore behavior, audit record and privacy/deletion behavior.
- Browser tests exercise guest list/detail, upload/preview, publish denial/success, media playback, share, keyboard/mobile, loading/empty/error/denied states and existing homepage regression. Unit harness is not an actual browser pass.
- No hosted database writes, DNS/Access changes, deployment or public publication under Stage II. Any later service/object-store production binding requires a separate authorized commissioning/release decision and private-secret handling.

## 3. Dependencies / work order

1. Source preservation and provenance addendum: map all remote/local refs and the 28 manifest payloads to destination commit `6019a4c...`; resolve the two source-file discrepancies and capture local-only branches without changing them. Keep `6f9c523...` as candidate, no merge.
2. Platform boundary confirmation: wD:p1 records exact Platform route/proxy/runtime consumer filenames within `apps/corporate-website/**` (and any allocated runtime package paths); SDM does not touch them.
3. Account contract confirmation: wE:p1 supplies verified principal/session claims and consumer validation semantics; no interactive endpoints until contract/test harness path is agreed.
4. Builder availability: wF:p2 quota refusal blocks feature coding now. Once available, create the fresh worktree from exact `a3cd210...`, branch `stage2/native-media-feed-20261205`; builder touches only `services/digital-media/**` and reports own Room evidence. If still unavailable, seek Founder-directed substitution; do not borrow another department's builder.
5. Implement persistent posts/media/public read and protected local publish first; independently test/review exact SHA; then interactions/moderation in separate sub-slices; keep PR open for Antigravity QA.

## 4. Open decisions / explicit unknowns

- Provenance explanation for the manifest source head and two differing Cargo/main blobs.
- Independent review and source-to-destination lineage verdict for the 28-file import; no absorption PR found at current GitHub state.
- Platform's exact public route mapping, local shared runtime runner and DB engine/driver; current Platform main architecture is foundation-only and documents no runtime/migrations.
- Account's exact issuer/audience/signature/session/revocation contract and local test identity seam.
- Approved media codecs/size/duration limits, scanning policy, retention, object store, backup/restore and privacy/copyright/moderation policy.
- Whether interactions are MVP or post-publish follow-up; implementation remains downstream of identity contract.
- Builder capacity: wF:p2 pane showed an explicit provider usage-limit message. No prompt retry or substitute builder has been used.

After publishing this contract, the authorized isolated worktree was created from the then-live verified `main` SHA `a3cd210b3d24960f584ee481e7973b8972373206` at `D:/StarqTech/StageII-worktrees/media`, branch `stage2/native-media-feed-20261205`. The branch HEAD remains that exact base. The worktree now contains one uncommitted, SDM-owned contract document at `services/digital-media/contracts/v1/FEED-API-AND-STORAGE.md`; no implementation, tests, DB/service startup, or candidate commit has occurred. Implementation remains blocked on the wF:p2 provider quota and confirmation of Platform's exact route consumer files/runtime contract; no alternate builder has been used.