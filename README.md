# STARQ Intelligence
**Digital Media · Evidence Engineering · Founder Control**

An initiative of Starq Technologies, Maldives. A proposed evidence-first system for original research, owned publishing, controlled social authorization and resilient organizational operations.

[Start here](START-HERE.md) · [Engineering command](engineering/SWARM-MASTER.md) · [Architecture](engineering/ENGINEERING-DESIGN.md) · [Work queue](engineering/WORK-PACKAGES.md) · [Audit](engineering/AUDIT-R2.md) · [Founder guide](management/founder-pocket-guide.md)

> **Development preview — synthetic data only.** VISION reported a passing locked Windows Rust build and five tests on PR #2. PR #2 and Adam R2 PR #3 are now merged; combined candidate verification remains pending. Hosted Actions is restricted. Production identity, PostgreSQL, provider authorization, recovery and Platform integration are not implemented or accepted.

## The system
```mermaid
flowchart LR
  Q[Research question] --> F[Approved Starq Feed]
  F --> S[Authorized collection]
  S --> E[Evidence and provenance]
  E --> A[Reviewed analytics]
  A --> K[Findings]
  K --> Q
  C[Founder control] -. authority .-> F
  C -. recovery .-> E
  I[Starq Account] -. identity .-> C
```
The architecture is a target, not a depiction of current deployed features. Public website remains starq.mv; the protected console reuses its verified identity and hosting boundary. No duplicate corporate website.

## Engineering status
| Capability | Evidence state |
|---|---|
| Local Rust/SQLite prototype, manual social shortcuts | Implemented; candidate tests reported |
| Research identity, batch lineage, analytics | Prototype / planned |
| PostgreSQL, verified auth, social OAuth/vault | Open release blockers |
| Founder offline stop/recovery | Designed; not operational |
| Disciplined swarm packet checker | Source + core test evidence; local CLI pending |
| Platform and production release | Not authorized |

## Quick start (development only)
Use an isolated checkout of the reviewed candidate. Install verified Rust and Node prerequisites via VISION, then from repository root:
```sh
cargo test --locked --manifest-path prototype/intelligence/Cargo.toml
node --test prototype/intelligence/tests/ui.test.cjs
node --test scripts/check-packet.test.cjs
cargo build --release --locked --manifest-path prototype/intelligence/Cargo.toml
cd prototype/intelligence
cargo run --locked
```
Open http://127.0.0.1:8787. Synthetic data only; never expose the prototype. The lockfile and tests are now on main. Verify the exact current commit before running.

## Engineering studio
VISION manages local work cells; Adam contributes external design and review when invoked. SP/Platform, JARVIS, Codex, Claude, AG, Copilot and other available Starq seats may contribute within assigned scope. One work packet, one branch, one writer per overlapping scope, independent review and verified evidence. See [packet validation](engineering/PACKET-VALIDATION.md) and [release gates](engineering/RELEASE-GATES.json).

## How this repository was built
Founder-directed product design, architecture, documentation and initial software created with Adam (ChatGPT), followed by VISION's local engineering, regression tests and audit, then Adam's second-round design and implementation. GitHub records the collaboration in PRs #2 and #3. This is an AI-assisted engineering project, not a claim of autonomous production delivery.

## Public boundary
No real credentials, account emails, private topology, raw responses or sensitive research in GitHub. Organic media only; no paid boosting, autonomous publication or physical operations without approval. No license grant implied by public visibility. [Security](SECURITY.md).
