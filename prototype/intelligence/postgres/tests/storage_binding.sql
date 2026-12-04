-- Operator-run after storage_fixture.sql; all state changes roll back.
-- Requires same psql project_a_role variable (existing restricted real login).
BEGIN;
DO $guard$
BEGIN
 IF current_database()<>'starq_intelligence_si04_test' OR inet_server_port() IS DISTINCT FROM 55439
 OR NOT EXISTS(SELECT 1 FROM pg_roles WHERE rolname=current_user AND rolsuper) THEN RAISE EXCEPTION 'wrong test target/admin'; END IF;
END $guard$;
SET LOCAL SESSION AUTHORIZATION :"project_a_role";
DO $positive$
BEGIN
 IF NOT si04.validate_binding('10000000-0000-0000-0000-000000000001','AI-001',1,'research',1) THEN RAISE EXCEPTION 'valid consent rejected'; END IF;
 IF si04.validate_binding('10000000-0000-0000-0000-000000000002','AI-001',1,'research',1)
 OR si04.validate_binding('10000000-0000-0000-0000-000000000001','AI-001',1,'other',1)
 OR si04.validate_binding('10000000-0000-0000-0000-000000000001','AI-001',1,'research',2) THEN RAISE EXCEPTION 'foreign source/scope/stale consent accepted'; END IF;
END $positive$;
RESET SESSION AUTHORIZATION;
UPDATE si04.consents SET active=false WHERE project_id='00000000-0000-0000-0000-000000000001' AND version=1;
SET LOCAL SESSION AUTHORIZATION :"project_a_role";
DO $revoked$
BEGIN
 IF si04.validate_binding('10000000-0000-0000-0000-000000000001','AI-001',1,'research',1) THEN RAISE EXCEPTION 'revoked consent accepted'; END IF;
END $revoked$;
RESET SESSION AUTHORIZATION;
UPDATE si04.consents SET active=true WHERE project_id='00000000-0000-0000-0000-000000000001' AND version=1;
INSERT INTO si04.question_revisions(project_id,question_id,revision,wording,locale,content_hash,response_schema)
 VALUES('00000000-0000-0000-0000-000000000001','AI-001',2,'Revised synthetic score','en',repeat('b',64),'{"type":"integer"}');
UPDATE si04.instruments SET current_revision=2 WHERE project_id='00000000-0000-0000-0000-000000000001' AND question_id='AI-001';
SET LOCAL SESSION AUTHORIZATION :"project_a_role";
DO $revision$
BEGIN
 IF si04.validate_binding('10000000-0000-0000-0000-000000000001','AI-001',1,'research',1) THEN RAISE EXCEPTION 'stale instrument revision accepted'; END IF;
 IF NOT si04.validate_binding('10000000-0000-0000-0000-000000000001','AI-001',2,'research',1) THEN RAISE EXCEPTION 'current approved instrument rejected'; END IF;
END $revision$;
RESET SESSION AUTHORIZATION;
ROLLBACK;