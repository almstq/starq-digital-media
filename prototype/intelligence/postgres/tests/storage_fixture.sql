-- Explicit operator-only test provisioning. No role/password creation. No services.
-- psql -X -v ON_ERROR_STOP=1 -v project_a_role=... -v project_b_role=... -f ...
-- Values are existing, independently authorized restricted LOGIN role names.
BEGIN;
SELECT set_config('si04.fixture_a', :'project_a_role', true);
SELECT set_config('si04.fixture_b', :'project_b_role', true);
DO $guard$
DECLARE r text; owner_oid oid;
BEGIN
 IF current_database()<>'starq_intelligence_si04_test' OR inet_server_port() IS DISTINCT FROM 55439
 OR NOT (inet_server_addr()=inet '127.0.0.1' OR inet_server_addr()=inet '::1')
 OR current_setting('server_version_num')::integer/10000<>17
 OR NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=current_user AND rolsuper) THEN
  RAISE EXCEPTION 'Wrong isolated fixture target/admin';
 END IF;
 IF current_setting('si04.fixture_a')=current_setting('si04.fixture_b') THEN RAISE EXCEPTION 'two distinct logins required'; END IF;
 SELECT proowner INTO STRICT owner_oid FROM pg_proc WHERE oid='si04.bound_project()'::regprocedure;
 IF EXISTS(SELECT 1 FROM pg_roles WHERE oid=owner_oid AND (rolsuper OR rolbypassrls OR rolcreatedb OR rolcreaterole OR rolreplication OR rolinherit))
 OR EXISTS(SELECT 1 FROM pg_auth_members WHERE member=owner_oid OR roleid=owner_oid) THEN RAISE EXCEPTION 'owner boundary changed'; END IF;
 FOREACH r IN ARRAY ARRAY[current_setting('si04.fixture_a'),current_setting('si04.fixture_b')] LOOP
  IF NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=r AND rolcanlogin AND NOT rolsuper AND NOT rolbypassrls AND NOT rolcreatedb AND NOT rolcreaterole AND NOT rolreplication AND NOT rolinherit)
  OR EXISTS(SELECT 1 FROM pg_auth_members WHERE member=(SELECT oid FROM pg_roles WHERE rolname=r) OR roleid=(SELECT oid FROM pg_roles WHERE rolname=r))
  OR EXISTS(SELECT 1 FROM pg_namespace WHERE nspname IN ('si04','si04_private') AND (nspowner=(SELECT oid FROM pg_roles WHERE rolname=r) OR has_schema_privilege(r,oid,'CREATE'))) THEN
   RAISE EXCEPTION 'fixture role is not restricted';
  END IF;
 END LOOP;
 IF EXISTS(SELECT 1 FROM si04.projects WHERE project_id IN ('00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000002')) THEN RAISE EXCEPTION 'fixtures already exist; use fresh disposable restore'; END IF;
END $guard$;
INSERT INTO si04.projects(project_id,name) VALUES
 ('00000000-0000-0000-0000-000000000001','Synthetic storage A'),
 ('00000000-0000-0000-0000-000000000002','Synthetic storage B');
INSERT INTO si04_private.project_logins(role_oid,role_name,project_id)
 SELECT oid,rolname,CASE WHEN rolname=current_setting('si04.fixture_a') THEN '00000000-0000-0000-0000-000000000001'::uuid ELSE '00000000-0000-0000-0000-000000000002'::uuid END
 FROM pg_roles WHERE rolname IN (current_setting('si04.fixture_a'),current_setting('si04.fixture_b'));
INSERT INTO si04.question_revisions(project_id,question_id,revision,wording,locale,content_hash,response_schema)
 SELECT project_id,'AI-001',1,'Synthetic integer score','en',repeat('a',64),'{"type":"integer","minimum":0,"maximum":5}'::jsonb FROM si04.projects WHERE project_id IN ('00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000002');
INSERT INTO si04.instruments SELECT project_id,question_id,revision,true FROM si04.question_revisions WHERE question_id='AI-001' AND project_id IN ('00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000002');
INSERT INTO si04.sources(project_id,source_id,label) VALUES
 ('00000000-0000-0000-0000-000000000001','10000000-0000-0000-0000-000000000001','Synthetic source A'),
 ('00000000-0000-0000-0000-000000000002','10000000-0000-0000-0000-000000000002','Synthetic source B');
INSERT INTO si04.consents SELECT project_id,source_id,'research',1,true FROM si04.sources WHERE project_id IN ('00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000002');
INSERT INTO si04.consents SELECT project_id,source_id,'research',2,false FROM si04.sources WHERE project_id IN ('00000000-0000-0000-0000-000000000001','00000000-0000-0000-0000-000000000002');
DO $grants$
DECLARE r text;
BEGIN
 FOREACH r IN ARRAY ARRAY[current_setting('si04.fixture_a'),current_setting('si04.fixture_b')] LOOP
  EXECUTE format('GRANT USAGE ON SCHEMA si04 TO %I',r);
  EXECUTE format('GRANT EXECUTE ON FUNCTION si04.bound_project(), si04.validate_binding(text,text,integer,text,integer) TO %I',r);
  EXECUTE format('GRANT SELECT ON ALL TABLES IN SCHEMA si04 TO %I',r);
  EXECUTE format('GRANT INSERT ON si04.project_control,si04.previews,si04.import_batches,si04.observations,si04.jobs,si04.commit_replays,si04.observation_events,si04.job_effects,si04.snapshots TO %I',r);
  EXECUTE format('GRANT UPDATE(epoch,paused) ON si04.project_control TO %I',r);
  EXECUTE format('GRANT UPDATE(state,generation,attempts,worker_id,lease_until,available_at) ON si04.jobs TO %I',r);
  EXECUTE format('GRANT UPDATE(superseded_by,withdrawn_at) ON si04.observations TO %I',r);
 END LOOP;
END $grants$;
COMMIT;