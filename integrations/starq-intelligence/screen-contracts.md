# UI/UX screen and sheet inventory
All routes proposed under protected Platform /intelligence. Reuse corporate navigation and auth. Each list supports search/filter/reset, URL-persisted non-sensitive filters, cursor paging, loading/empty/error/permission states. Every detail page shows ID, status, timestamps, source and permitted actions. No raw evidence in URL, analytics logs or public routes.
| Screen | Layout and controls | Acceptance |
|---|---|---|
| Overview | Date range, freshness, projects, imports, jobs, reviewed findings, recent activity | Counts traceable; stale labels; no vanity totals |
| Projects | Table title/owner/method/status/updated; create/edit sheet | Required purpose/population/method; archive not silent delete |
| Project detail | Overview/questions/publications/imports/findings tabs | Scoped records only |
| Questions | Version list, editor wording/language/type/options/codebook | Published version immutable; revise creates version |
| Publications | Feed canonical URL, external platform/link/status/window | Validate URL; link opens exact post |
| Sources | Platform/type/permission/retention/freshness | No secrets displayed; revoke blocks imports |
| Import wizard | Select source/file; map columns; preview; validation summary; confirm; receipt | Preview nonmutating; row errors downloadable only if authorized; duplicate import safe |
| Observations | Filterable evidence table; masked preview; detail drawer | Raw access scoped; provenance and consent visible |
| Metrics | Platform/post/window/definition/value; trend and table | No summing incompatible metrics; null distinct from zero |
| Jobs | Queue state/attempt/age/error; retry sheet | Authorized retry idempotent; no raw secrets |
| Findings | Draft/reviewed/approved/withdrawn list; editor | Evidence links, denominator, method, limitations mandatory |
| Review | Side-by-side finding and evidence; approve/reject with reason | Version check; reviewer identity audited |
| Reports | Select project/window/approved findings; preview/export | Reproducible snapshot and methodology |
| Audit | Actor/action/object/time/outcome; read-only filters | Restricted access; no payload secrets |
| Settings | Access, retention, integrations, language/theme | Confirm changes; policy version and audit |
## Overlay inventory
Create/edit project, question revision, source registration, publication link, import mapping, validation details, evidence drawer, finding review, export options, retry confirmation, retention/deletion request, permission change. Mobile full-screen sheet; desktop 480–640px drawer, complex import/review full page. Unsaved changes warning, escape closes safe overlays, focus restoration. Destructive confirmation names object and consequences; no irreversible action from a toast.
## Copy
Use plain labels: Import data, Review finding, Source unavailable, No responses collected, Data last updated, Retry processing. Distinguish No data / zero / unavailable / not authorized. Errors state what happened and next action. Public Feed remains separate: guest read, permanent link, share/copy, accessible media, no intelligence admin controls.
