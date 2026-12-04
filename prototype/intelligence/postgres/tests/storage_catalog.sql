-- RED execution deferred: manager has not allocated isolated PostgreSQL execution.
-- Run after both migrations as isolated synthetic admin; read-only catalog regressions.
BEGIN;
DO $test$
DECLARE owner_oid oid; t text; uncovered integer;
BEGIN
 IF current_database()<>'starq_intelligence_si04_test' OR inet_server_port()<>55439 THEN
  RAISE EXCEPTION 'wrong test database';
 END IF;
 SELECT proowner INTO STRICT owner_oid FROM pg_proc WHERE oid='si04.bound_project()'::regprocedure;
 IF EXISTS(SELECT 1 FROM pg_roles WHERE oid=owner_oid AND (rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb OR rolreplication OR rolinherit))
 OR EXISTS(SELECT 1 FROM pg_auth_members WHERE member=owner_oid OR roleid=owner_oid) THEN
  RAISE EXCEPTION 'definer owner can be assumed or has elevated attributes';
 END IF;
 FOREACH t IN ARRAY ARRAY['import_batches','observations','previews','jobs','commit_replays','observation_events','job_effects','snapshots'] LOOP
  SELECT count(*) INTO uncovered FROM pg_constraint c
   WHERE c.conrelid=format('si04.%I',t)::regclass AND c.contype='f'
    AND c.confrelid='si04.projects'::regclass
    AND c.conkey=ARRAY[(SELECT attnum FROM pg_attribute WHERE attrelid=c.conrelid AND attname='project_id')]::smallint[];
  IF uncovered<>1 THEN RAISE EXCEPTION 'missing explicit project FK on %',t; END IF;
 END LOOP;
 FOREACH t IN ARRAY ARRAY['instruments','consents','project_control','previews','jobs','commit_replays','observation_events','job_effects','snapshots'] LOOP
  IF NOT EXISTS(SELECT 1 FROM pg_class WHERE oid=format('si04.%I',t)::regclass AND relrowsecurity AND relforcerowsecurity) THEN
   RAISE EXCEPTION 'missing forced RLS on %',t;
  END IF;
 END LOOP;
 IF NOT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid='si04.observations'::regclass AND c.confrelid='si04.import_batches'::regclass AND c.contype='f'
  AND ARRAY(SELECT a.attname::text FROM unnest(c.conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','batch_id','source_id','question_id','question_revision']) THEN
  RAISE EXCEPTION 'batch provenance tuple not constrained';
 END IF;
 IF NOT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid='si04_private.approvals'::regclass AND c.confrelid='si04.publication_revisions'::regclass AND c.contype='f'
  AND ARRAY(SELECT a.attname::text FROM unnest(c.conkey) WITH ORDINALITY k(attnum,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.attnum ORDER BY k.n)=ARRAY['project_id','resource_id','revision','content_hash']) THEN
  RAISE EXCEPTION 'approval publication hash not constrained';
 END IF;
 RAISE NOTICE 'PASS explicit project/provenance FKs, forced RLS and zero-edge owner boundary';
END $test$;
ROLLBACK;