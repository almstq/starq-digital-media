<div align="center">

# STARQ INTELLIGENCE
### Research · Evidence · Publication · Control Tower

**An organizational intelligence initiative by Starq Technologies, Maldives.**

[Master blueprint](docs/MASTER-BLUEPRINT.md) · [Scale & Control Tower](docs/SCALE-AND-CONTROL-TOWER.md) · [Completion criteria](docs/COMPLETION-MATRIX.md) · [Engineering command](engineering/SWARM-MASTER.md)

</div>

> **TEMPORARY DEVELOPMENT REPOSITORY — PLATFORM ABSORPTION IN PROGRESS.** Founder has directed complete consolidation into the existing private Starq Platform repository. Standalone development is frozen; only closeout, preservation and verified transfer are authorized. See [closeout directive](engineering/PLATFORM-ABSORPTION-CLOSEOUT.md) and [execution state](engineering/EXECUTION-STATE.json). The remainder of this README is historical architecture and planning context, not an active development order or live service. No production release.

## What is Starq Intelligence?
An integrated system that transforms questions about society, technology and commerce into durable organizational knowledge. Starq asks useful questions, publishes through its own corporate Feed, distributes approved material across social channels, collects authorized evidence, calculates reproducible findings and uses them to design the next research initiative.

The initial focus is Maldivian society: technology adoption, commerce, medicine availability, payment difficulties, business operations, education and mobility. Future domains are introduced through reviewed research methods. No paid boosting planned; no unauthorized collection, covert surveillance or unreviewed population claims.

## The complete system

```mermaid
flowchart TD
  Q[Research question and method] --> F[Approved Starq Feed]
  F --> D[Digital Media distribution]
  D --> S[Authorized metrics and voluntary responses]
  S --> E[Validated evidence and provenance]
  E --> A[Rust processing and analytics]
  A --> K[Reviewed findings]
  K --> T[Intelligence Control Tower]
  K --> Q
  I[Starq Account] -. authenticated access .-> T
  C[Social Account Control] -. human authorization .-> D
  R[Founder Control] -. operations and recovery .-> T
```

| Component | Intended capability |
|---|---|
| Starq Feed | Owned modern timeline, canonical posts, sharing and media |
| Digital Media | Research design, editorial approval, organic distribution |
| Intelligence | Durable evidence, processing, reproducible analysis and findings |
| Control Tower | Trends, source freshness, coverage, throughput, quality and research visualization |
| Social Control | Six separate platform records, official sign-in and renewal, secure token lifecycle where eligible |
| Founder Control | Open, stop, restart, recover, find files and renew access without relying on an agent |
| Engineering studio | Bounded multi-agent execution, evidence-based review and persistent GitHub coordination |

Reuse starq.mv and Starq Account; do not create a competing website or identity issuer. Other Starq products remain separate until approved integration.

## Designed for scale, engineered in stages

| Scenario | Valid sessions/day | Answer observations/day | Interaction events/day | Total records/day |
|---|---:|---:|---:|---:|
| Pilot | 100 | 500 | 1,000 | 1,500 |
| Growth | 1,000 | 10,000 | 20,000 | 30,000 |
| National stretch | 10,000 | 100,000 | 300,000 | 400,000 |
| Exceptional one-day event | 50,000 | 1,000,000 | 2,000,000 | 3,000,000 |

Illustrative scenarios, not forecasts or observed participation. Sessions are not necessarily unique people. DataReportal estimates 410,000 active social media user identities in Maldives in October 2026 (not unique individuals). See the [scale model](docs/SCALE-AND-CONTROL-TOWER.md) for assumptions, storage, metric definitions, safeguards and benchmark targets.

Engineering ambition: staged synthetic 10k, 100k, 1m and 10m-record benchmarks; 100m conditional offline stretch. One-day million-record reproducible demonstration is proposed, not achieved or a Guinness record. Real participation events need separate approval.

Research planning goals: 100 validated reusable questions across 20 categories, 12 reviewed briefs and four deeper thematic reports over a first year, subject to capacity, quality and participation. No quota-driven spam or fabricated evidence.

## Technology

| Layer | Actual source / planned production |
|---|---|
| Backend | Rust, Axum, Tokio, SQLx, Serde |
| Data | SQLite synthetic prototype; PostgreSQL planned |
| Frontend | HTML, CSS, JavaScript prototype; existing Platform design and CSP integration planned |
| Tooling | Node tests, PowerShell, POSIX shell, GitHub Actions, JSON, YAML, TOML |
| Conditional expansion | DuckDB, Arrow/Parquet, pgvector, PostGIS, telemetry and AI adapters after measured need |

See [technology register](docs/TECHNOLOGY-REGISTER.md). GitHub language statistics reflect tracked source, not planned technology.

## Control Tower
A protected workspace to visualize valid sessions, authorized reach by channel, answers, interaction events, category coverage, reviewed trends, ingestion lag, data quality, source authorization, job health, resource usage and engineering evidence. Every metric has a definition, timestamp, source, denominator and method. Actual, target and synthetic values remain visibly distinct. Private evidence remains protected; small aggregate cells suppressed where required.

## Engineering roadmap
| Stage | Outcome |
|---|---|
| Preparation (report received) | Verified local inventory, proposed assignments, readiness report; no execution |
| Foundation | Baseline tests, question identity, API contracts and permissions |
| Evidence engine | PostgreSQL isolation, ingestion, lineage, durable jobs and reproducible analytics |
| Platform integration | Existing website, Feed, authenticated console, social controls |
| Resilience | Offline launcher, backup/restore, no-agent drill and private founder guide |
| Scale and quality | Control Tower, synthetic benchmarks, accessibility/security and independent review |
| Release | Staging, rollback, exact candidate evidence and explicit founder authorization |

Full [work queue](engineering/WORK-PACKAGES.md), [audit traceability](engineering/AUDIT-TRACEABILITY.md), [release gates](engineering/RELEASE-GATES.json), [research experiments](engineering/RESEARCH-EXPERIMENTS.md) and [completion matrix](docs/COMPLETION-MATRIX.md). No silent scope shrink.

## Current evidence
VISION reported three Rust tests, two UI tests and a successful locked Windows build on its earlier candidate. Adam's advisory packet validator passed 13 core checks externally. PRs #2 and #3 merged; combined baseline/new tests remain unverified; hosted CI is restricted. Production identity, PostgreSQL, Feed integration, OAuth/vault, Control Tower and offline recovery remain open. No production approval.

## Engineering organization
Founder-directed design and initial implementation by Adam (ChatGPT); local engineering, review and execution managed by VISION. SP/Platform, JARVIS, Codex, Claude, AG, Copilot and other authorized seats may contribute after allocation. One packet, exact base SHA, isolated work, scope, budget, independent review and traceable evidence. No continuous external operation implied. Collaboration history in [issue #1](https://github.com/almstq/starq-digital-media/issues/1), PR #2 and PR #3.

## Getting started
For historical context only, read [START-HERE](START-HERE.md), [start order](engineering/START-ORDER.md), [execution state](engineering/EXECUTION-STATE.json) and [release playbook](engineering/RELEASE-PLAYBOOK.md). The closeout directive supersedes these historical start instructions. VISION manages preservation, transfer and evidence; founder retains sensitive business/release authority.

## Public boundary
No credentials, private topology, identifiable responses or private account details in Git. Public visibility is not a license grant. Established engineering methods are reused; no worldwide novelty or record claim. [Security](SECURITY.md).
