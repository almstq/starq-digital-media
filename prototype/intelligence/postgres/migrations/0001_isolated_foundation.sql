-- SI-04 initial storage candidate. Dedicated disposable database ONLY.
-- psql -X -v ON_ERROR_STOP=1 -f this_file.sql, using a separately approved schema owner.
-- No CREATE DATABASE, CREATE ROLE, service configuration or destructive commands.
BEGIN;
DO $guard$
BEGIN
 IF inet_server_port() IS DISTINCT FROM 55439
 OR inet_server_addr() IS NULL
 OR NOT (inet_server_addr()=inet '127.0.0.1' OR inet_server_addr()=inet '::1')
 OR current_database() <> 'starq_intelligence_si04_test' THEN
   RAISE EXCEPTION 'Refusing migration outside disposable SI-04 database';
 END IF;
 IF current_setting('server_version_num')::integer / 10000 <> 17 THEN
   RAISE EXCEPTION 'PostgreSQL 17 required for this candidate';
 END IF;
 IF NOT EXISTS (
   SELECT 1 FROM pg_roles
   WHERE rolname=current_user
     AND NOT rolsuper
     AND NOT rolbypassrls
     AND NOT rolcreaterole
     AND NOT rolcreatedb
     AND NOT rolreplication
     AND NOT rolinherit
 ) THEN
   RAISE EXCEPTION 'Migration requires a dedicated NOINHERIT non-superuser without BYPASSRLS, CREATEROLE, CREATEDB, or REPLICATION';
 END IF;
 -- Require no direct membership edges either way: owner cannot assume another role,
 -- and no other role may assume this owner. Admin must preserve this boundary.
 IF EXISTS (
   SELECT 1 FROM pg_catalog.pg_auth_members AS m
   WHERE m.member = (SELECT oid FROM pg_catalog.pg_roles WHERE rolname=current_user)
      OR m.roleid = (SELECT oid FROM pg_catalog.pg_roles WHERE rolname=current_user)
 ) THEN
   RAISE EXCEPTION 'Migration owner must have no role membership edges to or from it';
 END IF;
 IF EXISTS (SELECT 1 FROM pg_namespace WHERE nspname IN ('si04','si04_private')) THEN
   RAISE EXCEPTION 'Existing SI-04 schema; inspect migration history, do not overwrite';
 END IF;
END;
$guard$;
CREATE SCHEMA si04;
CREATE SCHEMA si04_private;
REVOKE ALL ON SCHEMA si04, si04_private FROM PUBLIC;
CREATE TABLE si04.projects (
 project_id uuid PRIMARY KEY,
 name text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 256),
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE si04.memberships (
 project_id uuid NOT NULL REFERENCES si04.projects(project_id),
 subject_id text NOT NULL CHECK (length(btrim(subject_id)) BETWEEN 1 AND 256),
 role_name text NOT NULL CHECK (role_name IN ('researcher','analyst','reviewer','publisher','administrator','auditor','collector','processor')),
 PRIMARY KEY(project_id,subject_id,role_name)
);
CREATE TABLE si04.question_revisions (
 project_id uuid NOT NULL REFERENCES si04.projects(project_id),
 question_id text NOT NULL CHECK (question_id ~ '^[A-Z]{2}-[0-9]{3}$'),
 revision integer NOT NULL CHECK (revision > 0),
 wording text NOT NULL CHECK (length(btrim(wording)) BETWEEN 1 AND 4096),
 locale text NOT NULL CHECK (length(btrim(locale)) BETWEEN 1 AND 32),
 content_hash text NOT NULL CHECK (content_hash ~ '^[a-f0-9]{64}$'),
 response_schema jsonb NOT NULL CHECK (jsonb_typeof(response_schema)='object'),
 PRIMARY KEY(project_id,question_id,revision)
);
CREATE TABLE si04.sources (
 project_id uuid NOT NULL REFERENCES si04.projects(project_id),
 source_id uuid NOT NULL,
 label text NOT NULL CHECK (length(btrim(label)) BETWEEN 1 AND 256),
 PRIMARY KEY(project_id,source_id)
);
CREATE TABLE si04.publication_revisions (
 project_id uuid NOT NULL REFERENCES si04.projects(project_id),
 publication_id uuid NOT NULL,
 revision integer NOT NULL CHECK (revision>0),
 author_subject text NOT NULL CHECK (length(btrim(author_subject)) BETWEEN 1 AND 256),
 content_hash text NOT NULL CHECK (content_hash ~ '^[a-f0-9]{64}$'),
 PRIMARY KEY(project_id,publication_id,revision),
 UNIQUE(project_id,publication_id,revision,content_hash)
);
CREATE TABLE si04.import_batches (
 project_id uuid NOT NULL,
 batch_id uuid NOT NULL,
 source_id uuid NOT NULL,
 question_id text NOT NULL,
 question_revision integer NOT NULL,
 preview_hash text NOT NULL CHECK (preview_hash ~ '^[a-f0-9]{64}$'),
 ingested_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(project_id,batch_id),
 UNIQUE(project_id,batch_id,source_id,question_id,question_revision),
 FOREIGN KEY(project_id,source_id) REFERENCES si04.sources(project_id,source_id),
 FOREIGN KEY(project_id,question_id,question_revision) REFERENCES si04.question_revisions(project_id,question_id,revision)
);
CREATE TABLE si04.observations (
 project_id uuid NOT NULL,
 observation_id uuid NOT NULL,
 batch_id uuid NOT NULL,
 source_id uuid NOT NULL,
 question_id text NOT NULL,
 question_revision integer NOT NULL,
 external_key text NOT NULL CHECK (length(btrim(external_key)) BETWEEN 1 AND 256),
 answer jsonb NOT NULL CHECK (jsonb_typeof(answer) IN ('string','number','boolean','null')),
 missing_reason text,
 observed_at timestamptz NOT NULL,
 ingested_at timestamptz NOT NULL DEFAULT now(),
 PRIMARY KEY(project_id,observation_id),
 UNIQUE(project_id,source_id,external_key),
 FOREIGN KEY(project_id,batch_id,source_id,question_id,question_revision)
  REFERENCES si04.import_batches(project_id,batch_id,source_id,question_id,question_revision),
 CHECK ((answer='null'::jsonb AND missing_reason IS NOT NULL AND length(missing_reason)<=128 AND missing_reason ~ '[^[:space:]]')
 OR (answer<>'null'::jsonb AND missing_reason IS NULL))
);
CREATE INDEX observations_question_idx ON si04.observations(project_id,question_id,question_revision,observed_at);
-- A login maps to one project; never use a caller-settable GUC as authority.
-- OID + role name guards ordinary rename/recreate drift. Trusted admin owns mapping.
CREATE TABLE si04_private.project_logins (
 role_oid oid PRIMARY KEY,
 role_name name NOT NULL UNIQUE,
 project_id uuid NOT NULL REFERENCES si04.projects(project_id),
 active boolean NOT NULL DEFAULT true
);
REVOKE ALL ON TABLE si04_private.project_logins FROM PUBLIC;
CREATE FUNCTION si04.bound_project() RETURNS uuid
 LANGUAGE sql STABLE SECURITY DEFINER
 SET search_path = pg_catalog, pg_temp
 AS $fn$
 SELECT m.project_id
 FROM si04_private.project_logins AS m
 JOIN pg_catalog.pg_roles AS r ON r.oid=m.role_oid AND r.rolname=m.role_name
 WHERE r.rolname=session_user AND m.active
 $fn$;
REVOKE ALL ON FUNCTION si04.bound_project() FROM PUBLIC;
-- No tenant role grants in migration. Only explicit, separately reviewed grants later.
DO $policies$
DECLARE t text;
BEGIN
 FOREACH t IN ARRAY ARRAY['projects','memberships','question_revisions','sources','publication_revisions','import_batches','observations']
 LOOP
   EXECUTE format('ALTER TABLE si04.%I ENABLE ROW LEVEL SECURITY',t);
   EXECUTE format('ALTER TABLE si04.%I FORCE ROW LEVEL SECURITY',t);
   EXECUTE format('CREATE POLICY project_boundary ON si04.%I USING (project_id = si04.bound_project()) WITH CHECK (project_id = si04.bound_project())',t);
 END LOOP;
END;
$policies$;
REVOKE ALL ON ALL TABLES IN SCHEMA si04 FROM PUBLIC;
-- Reference approval ledger: private, no runtime grants, no mutation API yet.
CREATE TABLE si04_private.approvals (
 project_id uuid NOT NULL REFERENCES si04.projects(project_id),
 approval_id uuid NOT NULL,
 kind text NOT NULL CHECK(kind IN ('independent-review','publication-authorization','membership-authorization')),
 action_name text NOT NULL CHECK(action_name IN ('publication.publish','membership.manage')),
 grantee_subject text NOT NULL,
 issuer_subject text NOT NULL,
 resource_id uuid,
 revision integer,
 content_hash text,
 target_subject text,
 target_role text,
 target_operation text,
 expires_at timestamptz NOT NULL,
 revoked_at timestamptz,
 consumed_at timestamptz,
 PRIMARY KEY(project_id,approval_id),
 FOREIGN KEY(project_id,resource_id,revision,content_hash) REFERENCES si04.publication_revisions(project_id,publication_id,revision,content_hash),
 CHECK (length(btrim(grantee_subject))>0 AND length(btrim(issuer_subject))>0),
 CHECK (
 (kind IN ('independent-review','publication-authorization') AND action_name='publication.publish' AND resource_id IS NOT NULL AND revision IS NOT NULL AND revision>0 AND content_hash IS NOT NULL AND content_hash ~ '^[a-f0-9]{64}$' AND target_subject IS NULL AND target_role IS NULL AND target_operation IS NULL)
 OR
 (kind='membership-authorization' AND action_name='membership.manage' AND resource_id IS NULL AND revision IS NULL AND content_hash IS NULL AND target_subject IS NOT NULL AND length(btrim(target_subject))>0 AND target_subject<>grantee_subject AND issuer_subject<>grantee_subject AND target_role IS NOT NULL AND target_role IN ('researcher','analyst','reviewer','publisher','administrator','auditor','collector','processor') AND target_operation IS NOT NULL AND target_operation IN ('grant','revoke'))
 )
);
REVOKE ALL ON ALL TABLES IN SCHEMA si04_private FROM PUBLIC;
COMMIT;