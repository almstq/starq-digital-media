-- Explicit operator-applied follow-on migration. Never executed by application startup.
BEGIN;
DO $guard$
BEGIN
 IF current_database()<>'starq_intelligence_si04_test'
 OR current_setting('server_version_num')::integer/10000<>17
 OR inet_server_port() IS DISTINCT FROM 55439
 OR inet_server_addr() IS NULL OR NOT (inet_server_addr() <<= inet '127.0.0.0/8' OR inet_server_addr()=inet '::1') THEN
  RAISE EXCEPTION 'Invalid isolated SI-04 migration target';
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=current_user AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreaterole AND NOT rolcreatedb AND NOT rolreplication AND NOT rolinherit)
 OR EXISTS(SELECT 1 FROM pg_auth_members WHERE member=(SELECT oid FROM pg_roles WHERE rolname=current_user) OR roleid=(SELECT oid FROM pg_roles WHERE rolname=current_user))
 OR EXISTS(SELECT 1 FROM pg_namespace WHERE nspname IN ('si04','si04_private') AND nspowner<>(SELECT oid FROM pg_roles WHERE rolname=current_user))
 OR (SELECT proowner FROM pg_proc WHERE oid='si04.bound_project()'::regprocedure)<>(SELECT oid FROM pg_roles WHERE rolname=current_user) THEN
  RAISE EXCEPTION 'Dedicated isolated schema/function owner required';
 END IF;
END $guard$;
-- Support both the preserved hardened 0001 source and an already-applied older
-- 0001. Validate new constraints against existing data; any inconsistency aborts
-- the entire migration rather than silently accepting mixed batch/hash lineage.
DO $provenance$
BEGIN
 IF NOT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid='si04.import_batches'::regclass AND c.contype IN ('u','p')
  AND ARRAY(SELECT a.attname::text FROM unnest(c.conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','batch_id','source_id','question_id','question_revision']) THEN
  ALTER TABLE si04.import_batches ADD CONSTRAINT mission_batch_provenance UNIQUE(project_id,batch_id,source_id,question_id,question_revision);
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid='si04.observations'::regclass AND c.confrelid='si04.import_batches'::regclass AND c.contype='f' AND c.convalidated
  AND ARRAY(SELECT a.attname::text FROM unnest(c.conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','batch_id','source_id','question_id','question_revision']
  AND ARRAY(SELECT a.attname::text FROM unnest(c.confkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.confrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','batch_id','source_id','question_id','question_revision']) THEN
  ALTER TABLE si04.observations ADD CONSTRAINT mission_observation_provenance FOREIGN KEY(project_id,batch_id,source_id,question_id,question_revision) REFERENCES si04.import_batches(project_id,batch_id,source_id,question_id,question_revision);
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid='si04.publication_revisions'::regclass AND c.contype IN ('u','p')
  AND ARRAY(SELECT a.attname::text FROM unnest(c.conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','publication_id','revision','content_hash']) THEN
  ALTER TABLE si04.publication_revisions ADD CONSTRAINT mission_publication_hash UNIQUE(project_id,publication_id,revision,content_hash);
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid='si04_private.approvals'::regclass AND c.confrelid='si04.publication_revisions'::regclass AND c.contype='f' AND c.convalidated
  AND ARRAY(SELECT a.attname::text FROM unnest(c.conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','resource_id','revision','content_hash']
  AND ARRAY(SELECT a.attname::text FROM unnest(c.confkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.confrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','publication_id','revision','content_hash']) THEN
  ALTER TABLE si04_private.approvals ADD CONSTRAINT mission_approval_publication_hash FOREIGN KEY(project_id,resource_id,revision,content_hash) REFERENCES si04.publication_revisions(project_id,publication_id,revision,content_hash);
 END IF;
END $provenance$;
-- Explicit project edges supplement composite provenance edges in the initial candidate.
ALTER TABLE si04.import_batches ADD FOREIGN KEY(project_id) REFERENCES si04.projects(project_id);
ALTER TABLE si04.observations ADD FOREIGN KEY(project_id) REFERENCES si04.projects(project_id);
CREATE TABLE si04.instruments (
 project_id uuid NOT NULL REFERENCES si04.projects,
 question_id text NOT NULL, current_revision integer NOT NULL,
 approved boolean NOT NULL DEFAULT false,
 PRIMARY KEY(project_id,question_id),
 FOREIGN KEY(project_id,question_id,current_revision) REFERENCES si04.question_revisions(project_id,question_id,revision)
);
CREATE TABLE si04.consents (
 project_id uuid NOT NULL, source_id uuid NOT NULL, scope text NOT NULL CHECK(length(btrim(scope)) BETWEEN 1 AND 256),
 version integer NOT NULL CHECK(version>0), active boolean NOT NULL DEFAULT false,
 PRIMARY KEY(project_id,source_id,scope,version),
 FOREIGN KEY(project_id,source_id) REFERENCES si04.sources(project_id,source_id)
);
CREATE UNIQUE INDEX consent_current ON si04.consents(project_id,source_id,scope) WHERE active;
CREATE TABLE si04.project_control (
 project_id uuid PRIMARY KEY REFERENCES si04.projects,
 epoch bigint NOT NULL DEFAULT 0 CHECK(epoch>=0), paused boolean NOT NULL DEFAULT false
);
CREATE TABLE si04.previews (
 project_id uuid NOT NULL REFERENCES si04.projects, preview_id uuid NOT NULL,
 actor_id text NOT NULL CHECK(length(btrim(actor_id)) BETWEEN 1 AND 256),
 source_id uuid NOT NULL, question_id text NOT NULL, question_revision integer NOT NULL,
 consent_scope text NOT NULL, consent_version integer NOT NULL,
 preview_hash text NOT NULL CHECK(preview_hash ~ '^[a-f0-9]{64}$'),
 rows jsonb NOT NULL CHECK(jsonb_typeof(rows)='array' AND jsonb_array_length(rows) BETWEEN 1 AND 100),
 expires_at timestamptz NOT NULL, created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(project_id,preview_id),
 FOREIGN KEY(project_id,source_id) REFERENCES si04.sources(project_id,source_id),
 FOREIGN KEY(project_id,question_id,question_revision) REFERENCES si04.question_revisions(project_id,question_id,revision),
 FOREIGN KEY(project_id,source_id,consent_scope,consent_version) REFERENCES si04.consents(project_id,source_id,scope,version)
);
CREATE TABLE si04.jobs (
 project_id uuid NOT NULL REFERENCES si04.projects, job_id uuid NOT NULL,
 kind text NOT NULL CHECK(kind='aggregate'), payload jsonb NOT NULL CHECK(jsonb_typeof(payload)='object'),
 state text NOT NULL DEFAULT 'queued' CHECK(state IN ('queued','running','succeeded','quarantined')),
 generation bigint NOT NULL DEFAULT 0 CHECK(generation>=0), attempts integer NOT NULL DEFAULT 0 CHECK(attempts>=0),
 max_attempts integer NOT NULL DEFAULT 5 CHECK(max_attempts BETWEEN 1 AND 20),
 worker_id text, lease_until timestamptz, available_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(project_id,job_id),
 CHECK((state='running' AND worker_id IS NOT NULL AND lease_until IS NOT NULL) OR (state<>'running' AND worker_id IS NULL AND lease_until IS NULL))
);
CREATE INDEX job_claim ON si04.jobs(project_id,state,available_at,created_at);
CREATE TABLE si04.commit_replays (
 project_id uuid NOT NULL REFERENCES si04.projects, idempotency_key text NOT NULL CHECK(length(btrim(idempotency_key)) BETWEEN 1 AND 256),
 preview_id uuid NOT NULL, actor_id text NOT NULL, preview_hash text NOT NULL,
 batch_id uuid NOT NULL, job_id uuid NOT NULL, row_count integer NOT NULL CHECK(row_count BETWEEN 1 AND 100),
 PRIMARY KEY(project_id,idempotency_key), UNIQUE(project_id,preview_id),
 FOREIGN KEY(project_id,preview_id) REFERENCES si04.previews(project_id,preview_id),
 FOREIGN KEY(project_id,batch_id) REFERENCES si04.import_batches(project_id,batch_id),
 FOREIGN KEY(project_id,job_id) REFERENCES si04.jobs(project_id,job_id)
);
ALTER TABLE si04.observations DROP CONSTRAINT observations_project_id_source_id_external_key_key;
ALTER TABLE si04.observations ADD COLUMN superseded_by uuid, ADD COLUMN withdrawn_at timestamptz,
 ADD COLUMN recorded_by text,
 ADD FOREIGN KEY(project_id,superseded_by) REFERENCES si04.observations(project_id,observation_id),
 ADD CHECK(superseded_by IS NULL OR superseded_by<>observation_id);
CREATE INDEX observation_history_key ON si04.observations(project_id,source_id,external_key);
CREATE UNIQUE INDEX observation_active_key ON si04.observations(project_id,source_id,external_key) WHERE superseded_by IS NULL AND withdrawn_at IS NULL;
CREATE TABLE si04.observation_events (
 project_id uuid NOT NULL REFERENCES si04.projects, event_id uuid NOT NULL, observation_id uuid NOT NULL,
 replacement_id uuid, actor_id text NOT NULL CHECK(length(btrim(actor_id)) BETWEEN 1 AND 256),
 kind text NOT NULL CHECK(kind IN ('correction','withdrawal')), created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(project_id,event_id),
 FOREIGN KEY(project_id,observation_id) REFERENCES si04.observations(project_id,observation_id),
 FOREIGN KEY(project_id,replacement_id) REFERENCES si04.observations(project_id,observation_id),
 CHECK((kind='correction')=(replacement_id IS NOT NULL))
);
CREATE TABLE si04.job_effects (
 project_id uuid NOT NULL REFERENCES si04.projects, job_id uuid NOT NULL, effect_key text NOT NULL CHECK(length(btrim(effect_key)) BETWEEN 1 AND 256),
 generation bigint NOT NULL, created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(project_id,job_id,effect_key),
 FOREIGN KEY(project_id,job_id) REFERENCES si04.jobs(project_id,job_id)
);
CREATE TABLE si04.snapshots (
 project_id uuid NOT NULL REFERENCES si04.projects, snapshot_id uuid NOT NULL, job_id uuid NOT NULL,
 question_id text NOT NULL, question_revision integer NOT NULL, input_epoch bigint NOT NULL CHECK(input_epoch>=0),
 payload jsonb NOT NULL CHECK(jsonb_typeof(payload)='object'),
 input_manifest jsonb NOT NULL CHECK(jsonb_typeof(input_manifest)='array'),
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 PRIMARY KEY(project_id,snapshot_id), UNIQUE(project_id,job_id),
 FOREIGN KEY(project_id,job_id) REFERENCES si04.jobs(project_id,job_id),
 FOREIGN KEY(project_id,question_id,question_revision) REFERENCES si04.question_revisions(project_id,question_id,revision)
);
CREATE INDEX snapshot_latest ON si04.snapshots(project_id,question_id,question_revision,created_at DESC,snapshot_id DESC);
DO $policies$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['instruments','consents','project_control','previews','jobs','commit_replays','observation_events','job_effects','snapshots'] LOOP
  EXECUTE format('ALTER TABLE si04.%I ENABLE ROW LEVEL SECURITY',t);
  EXECUTE format('ALTER TABLE si04.%I FORCE ROW LEVEL SECURITY',t);
  EXECUTE format('CREATE POLICY project_boundary ON si04.%I USING(project_id=si04.bound_project()) WITH CHECK(project_id=si04.bound_project())',t);
 END LOOP;
END $policies$;
-- Definer is the same zero-membership non-superuser migration owner. The
-- runtime cannot UPDATE trusted approval tables merely to acquire row locks.
-- FORCE RLS still scopes the owner by authenticated session_user, never a GUC.
CREATE FUNCTION si04.validate_binding(p_source text, p_question text, p_revision integer, p_scope text, p_consent_version integer)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER
SET search_path=pg_catalog,pg_temp AS $binding$
DECLARE found_instrument boolean; found_consent boolean;
BEGIN
 PERFORM 1 FROM si04.instruments AS i
  JOIN si04.question_revisions AS q ON (q.project_id,q.question_id,q.revision)=(i.project_id,i.question_id,i.current_revision)
  WHERE i.project_id=si04.bound_project() AND i.question_id=p_question AND i.current_revision=p_revision AND i.approved
  FOR SHARE OF i,q;
 found_instrument:=FOUND;
 PERFORM 1 FROM si04.consents AS c WHERE c.project_id=si04.bound_project() AND c.source_id=p_source::uuid
  AND c.scope=p_scope AND c.version=p_consent_version AND c.active FOR SHARE OF c;
 found_consent:=FOUND;
 RETURN found_instrument AND found_consent;
END $binding$;
REVOKE ALL ON FUNCTION si04.validate_binding(text,text,integer,text,integer) FROM PUBLIC;
REVOKE ALL ON ALL TABLES IN SCHEMA si04 FROM PUBLIC;
COMMIT;