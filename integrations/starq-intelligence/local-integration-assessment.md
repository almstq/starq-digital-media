# Initial integration assessment

Status: read-only discovery, not integration acceptance or deployment authorization.

The intended product remains one corporate publication surface plus a protected research console. The prototype must not become a second public site or identity issuer.

## Observed integration constraints

- A local corporate-site candidate is static HTML/CSS/JavaScript with Pages middleware, not a Rust application host. Inspection found no tracked Feed-named files in the examined candidate; this does not prove no implementation exists elsewhere or in production.
- Its CSP disallows inline scripts/styles and permits same-origin connections. The prototype embeds inline assets, so it cannot simply be copied into that surface.
- The inspected corporate route allowlist does not include the proposed Feed routes. Exact permalinks and 404 behavior require deliberate integration tests.
- The inspected Account contract explicitly distinguishes structural identity validation from authenticated transport and product-local authorization. Do not treat a browser assertion or UI guard as backend authorization.
- Existing Platform worktrees contain other engineers' uncommitted changes. No files, services, access protections or branches were changed by this discovery.
- A local source candidate is not proof of the production branch, deployed release, live authorization, database capacity or existing provider entitlements. Those remain unverified.

## Decisions for the next integration slice

1. Keep the current loopback/synthetic boundary. Do not register apps, provision databases or change account access as part of discovery.
2. Reconcile `/intelligence`, `/settings/social-accounts` and `/admin/intelligence` proposals with the actual Platform owner before adopting a route contract.
3. Use shared static assets and server-side authorization at the verified Platform boundary. Identity authenticates a subject; Intelligence must check its own permissions.
4. Keep public approved Feed output separate from private observations and administrative responses; private responses must not inherit public cache policy.
5. Require a separate verified application schema/role and synthetic migration/restore evidence before any PostgreSQL integration. Do not reuse identity credentials.
6. Preserve existing website behavior. Implement and review a bounded integration candidate only after the exact source baseline and authority are reconciled.

Private source locations and internal runtime details intentionally remain outside this public document. Questions and progress: GitHub issue #1.
