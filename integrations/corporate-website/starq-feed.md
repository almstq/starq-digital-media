# Starq Feed — Digital Media integration directive
Starq Feed is the owned corporate publishing surface on starq.mv, complementing external social channels. Replace the earlier audio-only publishing concept with a modern social feed; audio may be an attachment, not the primary interface. VISION coordinates Starq Platform engineering and Digital Media. No duplicate website or independent identity system.

## Product requirements
Public guest-readable chronological feed, responsive timeline, individual permanent post URLs, direct one-click sharing to external platforms and copy link, rich link previews with Open Graph metadata, text/images and optional multimedia, accessible controls, loading/empty/error states, pagination or cursor-based infinite scroll, stable post IDs and timestamps. Shared links must open the exact post without login. Use verified official social buttons in the corporate site. Authenticated likes, comments and other participation depend on approved Starq Account readiness; keep disabled until authorized. No public registration changes.

## Editorial workflow
Questionnaire -> dated content packet -> approved copy and image -> canonical Starq Feed post -> platform-specific external posts linking back to canonical URL -> native analytics and first-party aggregate metrics -> research coding -> approved findings and follow-up. Founder generates visuals and approves publication. Do not require external users to sign in merely to read or share. No paid boosting. Existing December calendar is the initial content source; do not publish automatically.

## Data contract (proposed)
Post: id, slug, type (question/finding/corporate/puzzle), title, body, media references, alt text, question ID/version, status, published_at, updated_at, canonical URL. External distribution: post ID, platform, verified account, external post URL, published_at, measurement window. Metrics: aggregate views, outbound shares/clicks where available, external reach and valid research responses; distinguish click intent from completed shares. Keep private responses and credentials out of public GitHub. No cross-platform identity matching without separate approval.

## Engineering gates
Verify existing corporate repo, production branch, hosting, current feed implementation and free-tier limits before changing code. Reuse existing storage and deployment architecture where suitable; no new paid infrastructure. Implement public read routes and restricted editorial write path, sanitize content, validate media, rate-limit write operations, enforce authorization server-side, test canonical links and preview metadata, mobile/desktop accessibility and existing auth boundaries. Review PR and deploy via existing authorized pipeline. Record production commit and smoke tests. No deployment claimed by this document.

## Acceptance
A visitor can open the feed, read a question, share its direct URL, and a recipient can open that exact post. Editorial staff can prepare and publish approved content through a controlled path. Analytics distinguish owned and external channels. Existing protected products remain protected. VISION reports dependencies, evidence and blockers.
