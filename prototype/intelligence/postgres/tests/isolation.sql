-- Run only after 0001 on a separately authorized, empty disposable PostgreSQL 17 DB.
-- Requires a synthetic-only superuser for impersonation; NOLOGIN roles and rows roll back.
-- Never run this file against an existing project database or shared production cluster.
BEGIN;
DO $guard$
BEGIN
 IF inet_server_port() IS DISTINCT FROM 55439
 OR inet_server_addr() IS NULL
 OR NOT (inet_server_addr()=inet '127.0.0.1' OR inet_server_addr()=inet '::1')
 OR current_database() <> 'starq_intelligence_si04_test'
 OR current_setting('server_version_num')::integer / 10000 <> 17
 OR NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname=current_user AND rolsuper)
 OR to_regclass('si04.projects') IS NULL THEN
   RAISE EXCEPTION 'Invalid disposable test target';
 END IF;
 IF EXISTS (SELECT 1 FROM si04.projects) OR EXISTS (SELECT 1 FROM si04_private.project_logins)
 OR EXISTS (SELECT 1 FROM pg_roles WHERE rolname IN ('si04_fixture_a','si04_fixture_b','si04_fixture_unmapped')) THEN
   RAISE EXCEPTION 'Fixture target not empty or fixture role already exists';
 END IF;
END;
$guard$;
CREATE ROLE si04_fixture_a NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOBYPASSRLS;
CREATE ROLE si04_fixture_b NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOBYPASSRLS;
CREATE ROLE si04_fixture_unmapped NOLOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOBYPASSRLS;
GRANT USAGE ON SCHEMA si04 TO si04_fixture_a,si04_fixture_b,si04_fixture_unmapped;
GRANT EXECUTE ON FUNCTION si04.bound_project() TO si04_fixture_a,si04_fixture_b,si04_fixture_unmapped;
GRANT SELECT ON si04.projects,si04.question_revisions,si04.sources,si04.import_batches,si04.observations TO si04_fixture_a,si04_fixture_b,si04_fixture_unmapped;
GRANT INSERT ON si04.observations TO si04_fixture_a,si04_fixture_b,si04_fixture_unmapped;
INSERT INTO si04.projects(project_id,name) VALUES
 ('00000000-0000-0000-0000-000000000001','Synthetic A'),
 ('00000000-0000-0000-0000-000000000002','Synthetic B');
INSERT INTO si04_private.project_logins(role_oid,role_name,project_id)
 SELECT oid,rolname,CASE rolname WHEN 'si04_fixture_a' THEN '00000000-0000-0000-0000-000000000001'::uuid ELSE '00000000-0000-0000-0000-000000000002'::uuid END
 FROM pg_roles WHERE rolname IN ('si04_fixture_a','si04_fixture_b');
INSERT INTO si04.question_revisions(project_id,question_id,revision,wording,locale,content_hash,response_schema)
 SELECT project_id,'AI-001',1,'Synthetic question','en',repeat('a',64),'{}'::jsonb FROM si04.projects;
INSERT INTO si04.sources(project_id,source_id,label) VALUES
 ('00000000-0000-0000-0000-000000000001','10000000-0000-0000-0000-000000000001','A'),
 ('00000000-0000-0000-0000-000000000002','10000000-0000-0000-0000-000000000002','B');
INSERT INTO si04.import_batches(project_id,batch_id,source_id,question_id,question_revision,preview_hash) VALUES
 ('00000000-0000-0000-0000-000000000001','20000000-0000-0000-0000-000000000001','10000000-0000-0000-0000-000000000001','AI-001',1,repeat('b',64)),
 ('00000000-0000-0000-0000-000000000002','20000000-0000-0000-0000-000000000002','10000000-0000-0000-0000-000000000002','AI-001',1,repeat('b',64));
SET LOCAL SESSION AUTHORIZATION si04_fixture_a;
DO $test$
DECLARE a uuid:='00000000-0000-0000-0000-000000000001'; b uuid:='00000000-0000-0000-0000-000000000002';
 sa uuid:='10000000-0000-0000-0000-000000000001'; sb uuid:='10000000-0000-0000-0000-000000000002';
 ba uuid:='20000000-0000-0000-0000-000000000001'; bb uuid:='20000000-0000-0000-0000-000000000002';
 oa uuid:='30000000-0000-0000-0000-000000000001'; ob uuid:='30000000-0000-0000-0000-000000000002';
BEGIN
 IF si04.bound_project() IS DISTINCT FROM a OR (SELECT count(*) FROM si04.projects)<>1 OR EXISTS(SELECT 1 FROM si04.projects WHERE project_id=b) THEN RAISE EXCEPTION 'project A read isolation failed'; END IF;
 IF (SELECT count(*) FROM si04.question_revisions)<>1 OR (SELECT count(*) FROM si04.sources)<>1 OR (SELECT count(*) FROM si04.import_batches)<>1 THEN RAISE EXCEPTION 'child read isolation failed'; END IF;
 PERFORM set_config('starq.project_id',b::text,true);
 IF si04.bound_project() IS DISTINCT FROM a THEN RAISE EXCEPTION 'forged GUC changed project'; END IF;
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(a,oa,ba,sa,'AI-001',1,'key','0'::jsonb,now());
 IF (SELECT count(*) FROM si04.observations)<>1 THEN RAISE EXCEPTION 'own observation not visible'; END IF;
 BEGIN
  INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(b,ob,bb,sb,'AI-001',1,'foreign','true'::jsonb,now());
  RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='foreign project write accepted';
 EXCEPTION WHEN insufficient_privilege THEN NULL; END;
 IF EXISTS (SELECT 1 FROM si04.observations WHERE observation_id=ob) THEN RAISE EXCEPTION 'foreign project write persisted'; END IF;
 BEGIN
  INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(a,ob,bb,sb,'AI-001',1,'foreign-batch','true'::jsonb,now());
  RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='foreign batch reference accepted';
 EXCEPTION WHEN foreign_key_violation THEN NULL; END;
 BEGIN
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(a,ob,ba,sb,'AI-001',1,'foreign-source','true'::jsonb,now());
 RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='foreign source reference accepted';
 EXCEPTION WHEN foreign_key_violation THEN NULL; END;
 BEGIN
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(a,ob,ba,sa,'AI-001',2,'wrong-revision','true'::jsonb,now());
 RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='invalid revision accepted';
 EXCEPTION WHEN foreign_key_violation THEN NULL; END;
 BEGIN
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(a,ob,ba,sa,'AI-001',1,'key','true'::jsonb,now());
 RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='duplicate source key accepted';
 EXCEPTION WHEN unique_violation THEN NULL; END;
 BEGIN
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,observed_at) VALUES(a,ob,ba,sa,'AI-001',1,'missing','null'::jsonb,now());
 RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='missing reason not enforced';
 EXCEPTION WHEN check_violation THEN NULL; END;
 BEGIN
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,missing_reason,observed_at) VALUES(a,ob,ba,sa,'AI-001',1,'non-null-reason','0'::jsonb,'invalid',now());
 RAISE EXCEPTION USING ERRCODE='P0001', MESSAGE='unexpected reason accepted';
 EXCEPTION WHEN check_violation THEN NULL; END;
 INSERT INTO si04.observations(project_id,observation_id,batch_id,source_id,question_id,question_revision,external_key,answer,missing_reason,observed_at) VALUES(a,ob,ba,sa,'AI-001',1,'missing','null'::jsonb,'declined',now());
 BEGIN
  UPDATE si04.question_revisions SET wording='changed' WHERE project_id=a;
  RAISE EXCEPTION 'runtime revised immutable wording';
 EXCEPTION WHEN insufficient_privilege THEN NULL; END;
 BEGIN
  DELETE FROM si04.observations WHERE project_id=a;
  RAISE EXCEPTION 'runtime deleted raw evidence';
 EXCEPTION WHEN insufficient_privilege THEN NULL; END;
 BEGIN
  PERFORM 1 FROM si04_private.project_logins;
  RAISE EXCEPTION 'private mapping exposed';
 EXCEPTION WHEN insufficient_privilege THEN NULL; END;
 BEGIN
  PERFORM 1 FROM si04_private.approvals;
  RAISE EXCEPTION 'private approvals exposed';
 EXCEPTION WHEN insufficient_privilege THEN NULL; END;
 RAISE NOTICE 'PASS project A isolation, constraints, append-only grants and private tables';
END;
$test$;
RESET SESSION AUTHORIZATION;
SET LOCAL SESSION AUTHORIZATION si04_fixture_b;
DO $test$
BEGIN
 IF si04.bound_project() IS DISTINCT FROM '00000000-0000-0000-0000-000000000002'::uuid OR (SELECT count(*) FROM si04.projects)<>1 OR (SELECT count(*) FROM si04.observations)<>0 THEN RAISE EXCEPTION 'project B observed A data'; END IF;
 RAISE NOTICE 'PASS project B isolation';
END;
$test$;
RESET SESSION AUTHORIZATION;
SET LOCAL SESSION AUTHORIZATION si04_fixture_unmapped;
DO $test$
BEGIN
 IF si04.bound_project() IS NOT NULL OR EXISTS(SELECT 1 FROM si04.projects) OR EXISTS(SELECT 1 FROM si04.observations) THEN RAISE EXCEPTION 'unmapped role can read data'; END IF;
 RAISE NOTICE 'PASS unmapped role denied';
END;
$test$;
RESET SESSION AUTHORIZATION;
UPDATE si04_private.project_logins SET active=false WHERE role_name='si04_fixture_a';
SET LOCAL SESSION AUTHORIZATION si04_fixture_a;
DO $test$
BEGIN
 IF si04.bound_project() IS NOT NULL OR EXISTS(SELECT 1 FROM si04.observations) THEN RAISE EXCEPTION 'revoked mapping remains active'; END IF;
 RAISE NOTICE 'PASS disabled mapping denied';
END;
$test$;
RESET SESSION AUTHORIZATION;
-- Approval consumption proof of transactional primitive only. This does NOT establish
-- identity, issuer authority, publication delivery or concurrent runtime correctness.
INSERT INTO si04_private.approvals(project_id,approval_id,kind,action_name,grantee_subject,issuer_subject,target_subject,target_role,target_operation,expires_at)
 VALUES('00000000-0000-0000-0000-000000000001','40000000-0000-0000-0000-000000000001','membership-authorization','membership.manage','actor','issuer','target','researcher','grant',now()+interval '1 hour');
DO $test$
DECLARE n integer;
 p uuid:='00000000-0000-0000-0000-000000000001';
 k uuid:='40000000-0000-0000-0000-000000000001';
BEGIN
 BEGIN
   UPDATE si04_private.approvals SET consumed_at=now() WHERE project_id=p AND approval_id=k AND consumed_at IS NULL AND revoked_at IS NULL AND expires_at>now();
   GET DIAGNOSTICS n=ROW_COUNT;
   IF n<>1 THEN RAISE EXCEPTION 'first claim failed'; END IF;
   INSERT INTO si04.memberships VALUES(p,'target','researcher');
   RAISE EXCEPTION USING ERRCODE='P0002',MESSAGE='synthetic effect rollback';
 EXCEPTION WHEN no_data_found THEN NULL; END;
 IF EXISTS(SELECT 1 FROM si04_private.approvals WHERE project_id=p AND approval_id=k AND consumed_at IS NOT NULL) OR EXISTS(SELECT 1 FROM si04.memberships WHERE project_id=p AND subject_id='target') THEN RAISE EXCEPTION 'atomic rollback failed'; END IF;
 UPDATE si04_private.approvals SET consumed_at=now() WHERE project_id=p AND approval_id=k AND consumed_at IS NULL AND revoked_at IS NULL AND expires_at>now();
 GET DIAGNOSTICS n=ROW_COUNT;
 IF n<>1 THEN RAISE EXCEPTION 'claim after rollback failed'; END IF;
 INSERT INTO si04.memberships VALUES(p,'target','researcher');
 UPDATE si04_private.approvals SET consumed_at=now() WHERE project_id=p AND approval_id=k AND consumed_at IS NULL AND revoked_at IS NULL AND expires_at>now();
 GET DIAGNOSTICS n=ROW_COUNT;
 IF n<>0 THEN RAISE EXCEPTION 'approval reuse accepted'; END IF;
 RAISE NOTICE 'PASS sequential approval reuse rejection and rollback';
END;
$test$;
ROLLBACK;