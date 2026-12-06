"""Offline guard tests; never opens a socket or database."""
import importlib.util
from pathlib import Path
import unittest
from unittest import mock
import os
import sys
import tempfile
TEST_SCRATCH = Path('D:/AgentRuntimes/Hermes/profiles/vision/cache/scratch')
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))


def cluster_module():
    import mission_cluster
    return mission_cluster


class ClusterSafety(unittest.TestCase):
    def test_sql_file_is_checkout_migration_and_has_no_psql_commands(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp)
            migrations = root / 'prototype/intelligence/postgres/migrations'
            migrations.mkdir(parents=True)
            sql = migrations / '0001.sql'
            sql.write_text('SELECT 1;', encoding='utf8')
            self.assertEqual(c.migration_text(sql, root), 'SELECT 1;')
            for body in ['\\\\connect other', 'SELECT 1;\n\\\\! whoami']:
                sql.write_text(body, encoding='utf8')
                with self.assertRaises(ValueError):
                    c.migration_text(sql, root)
            with self.assertRaises(ValueError):
                c.migration_text(root / 'outside.sql', root)

    def test_migration_directory_cannot_resolve_outside_checkout(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp) / 'checkout'
            foreign = Path(tmp) / 'foreign'
            foreign.mkdir()
            sql = foreign / '0001.sql'
            sql.write_text('SELECT 1;', encoding='utf8')
            allowed = root / 'prototype/intelligence/postgres/migrations'
            original_resolve = Path.resolve
            def resolve(path, *args, **kwargs):
                return foreign if path == allowed else original_resolve(path, *args, **kwargs)
            with mock.patch.object(Path, 'resolve', autospec=True, side_effect=resolve):
                with self.assertRaises(ValueError):
                    c.migration_text(sql, root)

    def test_config_rejects_foreign_paths_and_target(self):
        c = cluster_module()
        root = Path('private').resolve()
        config = c.new_config(root)
        c.validate_config(config, root)
        self.assertEqual(set(config['passwords']), set(module.ROLES))
        self.assertEqual(len(set(config['passwords'].values())), 4)
        for key, value in [('port', 5432), ('host', 'localhost'), ('data', 'foreign'),
                           ('database', 'postgres'), ('version', '17.10')]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                c.validate_config(dict(config, **{key: value}), root)

    def test_port_probe_refuses_collision_and_closes_socket(self):
        c = cluster_module()
        sock = mock.MagicMock()
        sock.__enter__.return_value = sock
        sock.bind.side_effect = OSError('occupied')
        with mock.patch.object(c.socket, 'socket', return_value=sock):
            with self.assertRaises(ValueError):
                c.require_idle_port()
        sock.__exit__.assert_called_once()

    def test_acl_is_restricted_before_any_private_write(self):
        c = cluster_module()
        events = []
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp) / 'mission-pg'
            with mock.patch.object(c, 'restrict_acl', side_effect=lambda p: events.append('acl')), \
                 mock.patch.object(c, 'verify_private', side_effect=lambda p: events.append('verify')), \
                 mock.patch.object(c, 'write_private', side_effect=lambda *a, **kw: events.append('write')), \
                 mock.patch.object(c, 'check_binaries'), mock.patch.object(c, 'require_idle_port'), \
                 mock.patch.object(c, 'run'):
                c.Cluster(root).init()
            self.assertLess(events.index('acl'), events.index('write'))
            self.assertLess(events.index('verify'), events.index('write'))

    def test_acl_replacement_uses_fresh_protected_current_user_descriptor(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp) / 'mission-pg'
            root.mkdir()
            with mock.patch.object(c, 'SCRATCH', Path(tmp)), \
                 mock.patch.object(c, 'current_sid', return_value='S-1-5-21-123'), \
                 mock.patch.object(c, 'powershell') as ps, mock.patch.object(c, 'run') as launch:
                c.restrict_acl(root)
            launch.assert_not_called()
            ps.assert_called_once()
            script = ps.call_args.args[0]
            self.assertIn('[System.Security.AccessControl.DirectorySecurity]::new()', script)
            self.assertIn('SetAccessRuleProtection($true,$false)', script)
            self.assertIn('ContainerInherit, ObjectInherit', script)
            self.assertIn('FullControl', script)
            self.assertIn('S-1-5-21-123', script)
            self.assertIn('Set-Acl -LiteralPath', script)
            self.assertEqual(script.count('AddAccessRule('), 1)
            self.assertNotIn('Get-Acl', script)
            self.assertNotIn('icacls', script)
            self.assertNotIn('-Recurse', script)

    def test_resume_init_empty_preserves_directory_and_checks_acl_before_writes(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp) / 'mission-pg'
            root.mkdir()
            events = []
            with mock.patch.object(c, 'SCRATCH', Path(tmp)), \
                 mock.patch.object(c, 'restrict_acl', side_effect=lambda p: events.append('acl')), \
                 mock.patch.object(c, 'verify_private', side_effect=lambda p: events.append('verify')), \
                 mock.patch.object(c, 'write_private', side_effect=lambda *a, **kw: events.append('write')), \
                 mock.patch.object(c, 'check_binaries'), mock.patch.object(c, 'require_idle_port'), \
                 mock.patch.object(c, 'run') as launch:
                c.Cluster(root).init(resume_empty=True)
            self.assertTrue(root.is_dir())
            self.assertEqual(list(root.iterdir()), [])
            self.assertLess(events.index('acl'), events.index('write'))
            self.assertLess(events.index('verify'), events.index('write'))
            launch.assert_called_once()
            self.assertEqual(Path(launch.call_args.args[0][0]).name, 'initdb.exe')

    def test_resume_init_refuses_any_existing_entry_without_side_effects(self):
        c = cluster_module()
        for entry in ('config.json', 'initdb.pass', 'data', '.unexpected'):
            with self.subTest(entry=entry), tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
                root = Path(tmp) / 'mission-pg'
                root.mkdir()
                marker = root / entry
                marker.write_text('preserve synthetic marker', encoding='utf8')
                with mock.patch.object(c, 'SCRATCH', Path(tmp)), \
                     mock.patch.object(c, 'restrict_acl') as acl, mock.patch.object(c, 'run') as launch:
                    with self.assertRaises(ValueError):
                        c.Cluster(root).init(resume_empty=True)
                    acl.assert_not_called()
                    launch.assert_not_called()
                self.assertEqual(marker.read_text(encoding='utf8'), 'preserve synthetic marker')

    def test_resume_init_refuses_wrong_root_missing_root_and_links(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            exact = Path(tmp) / 'mission-pg'
            wrong = Path(tmp) / 'other'
            wrong.mkdir()
            with mock.patch.object(c, 'SCRATCH', Path(tmp)), \
                 mock.patch.object(c, 'restrict_acl') as acl, mock.patch.object(c, 'run') as launch:
                for root in (wrong, exact):
                    with self.subTest(root=root), self.assertRaises(ValueError):
                        c.Cluster(root).init(resume_empty=True)
                exact.mkdir()
                for method in ('is_symlink', 'is_junction'):
                    with mock.patch.object(Path, method, return_value=True):
                        with self.subTest(method=method), self.assertRaises(ValueError):
                            c.Cluster(exact).init(resume_empty=True)
                acl.assert_not_called()
                launch.assert_not_called()

    def test_resume_init_acl_readback_failure_writes_no_credentials(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp) / 'mission-pg'
            root.mkdir()
            with mock.patch.object(c, 'SCRATCH', Path(tmp)), \
                 mock.patch.object(c, 'check_binaries'), mock.patch.object(c, 'require_idle_port'), \
                 mock.patch.object(c, 'restrict_acl'), \
                 mock.patch.object(c, 'verify_private', side_effect=ValueError('unsafe ACL')), \
                 mock.patch.object(c, 'new_config') as credentials, \
                 mock.patch.object(c, 'write_private') as write, mock.patch.object(c, 'run') as launch:
                with self.assertRaises(ValueError):
                    c.Cluster(root).init(resume_empty=True)
                credentials.assert_not_called()
                write.assert_not_called()
                launch.assert_not_called()
            self.assertEqual(list(root.iterdir()), [])

    def test_resume_init_rechecks_emptiness_after_binary_and_port_discovery(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            root = Path(tmp) / 'mission-pg'
            root.mkdir()
            marker = root / '.appeared'
            with mock.patch.object(c, 'SCRATCH', Path(tmp)), mock.patch.object(c, 'check_binaries'), \
                 mock.patch.object(c, 'require_idle_port', side_effect=lambda: marker.write_text('preserve', encoding='utf8')), \
                 mock.patch.object(c, 'restrict_acl') as acl, mock.patch.object(c, 'run') as launch:
                with self.assertRaises(ValueError):
                    c.Cluster(root).init(resume_empty=True)
                acl.assert_not_called()
                launch.assert_not_called()
            self.assertEqual(marker.read_text(encoding='utf8'), 'preserve')

    def test_resume_init_cli_dispatches_explicit_flag(self):
        c = cluster_module()
        cluster = mock.Mock()
        with mock.patch.object(c, 'authorized_cluster', return_value=cluster), mock.patch('builtins.print'):
            self.assertEqual(c.main(['--live-authorized', 'init', '--resume-init-empty']), 0)
        cluster.init.assert_called_once_with(resume_empty=True)

    def test_init_existing_directory_refuses_without_deleting(self):
        c = cluster_module()
        with tempfile.TemporaryDirectory(dir=TEST_SCRATCH) as tmp:
            with mock.patch.object(c, 'check_binaries'), mock.patch.object(c, 'require_idle_port'), \
                 mock.patch.object(c, 'run') as launch:
                with self.assertRaises(ValueError):
                    c.Cluster(Path(tmp)).init()
                launch.assert_not_called()

    def test_lifecycle_guards_before_live_commands(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        config = c.new_config(cluster.root)
        with mock.patch.object(cluster, 'load', return_value=config), \
             mock.patch.object(c, 'check_binaries'), mock.patch.object(c, 'require_idle_port') as idle, \
             mock.patch.object(c, 'run') as launch, \
             mock.patch.object(cluster, 'identity', side_effect=ValueError('foreign')):
            with self.assertRaises(ValueError):
                cluster.stop()
            launch.assert_not_called()
            with self.assertRaises(ValueError):
                cluster.apply(Path('0001.sql'))
            launch.assert_not_called()
            with self.assertRaises(ValueError):
                cluster.seed(roles_only=True)
            launch.assert_not_called()
            idle.assert_not_called()

    def test_start_rechecks_binaries_and_collision_before_launch(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        events = []
        with mock.patch.object(cluster, 'load', return_value=c.new_config(cluster.root)), \
             mock.patch.object(c, 'check_binaries', side_effect=lambda: events.append('version')), \
             mock.patch.object(c, 'require_idle_port', side_effect=ValueError('busy')), \
             mock.patch.object(c, 'run') as launch:
            with self.assertRaises(ValueError):
                cluster.start()
            self.assertEqual(events, ['version'])
            launch.assert_not_called()

    def test_apply_uses_migrator_and_stdin_only_after_identity(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        events = []
        with mock.patch.object(cluster, 'identity', side_effect=lambda: events.append('identity')), \
             mock.patch.object(cluster, 'load', return_value=c.new_config(cluster.root)), \
             mock.patch.object(c, 'migration_text', return_value='SELECT 123;'), \
             mock.patch.object(cluster, 'sql', side_effect=lambda sql, **kw: events.append((sql, kw))):
            cluster.apply(Path('0001.sql'))
        self.assertEqual(events, ['identity', ('SELECT 123;', {'role': 'si04_migrator'})])

    def test_test_env_has_explicit_urls_but_prints_nothing(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        config = c.new_config(cluster.root)
        with mock.patch.object(cluster, 'identity'), mock.patch.object(cluster, 'load', return_value=config), \
             mock.patch('builtins.print') as output:
            env = cluster.test_environment('si04_login_a')
        output.assert_not_called()
        self.assertTrue('127.0.0.1:55439/starq_intelligence_si04_test' in env['DATABASE_URL'])
        self.assertTrue(env['SI04_DATABASE_URL'] == env['DATABASE_URL'])
        self.assertTrue('si04_login_a:' in env['DATABASE_URL'])
        with self.assertRaises(ValueError):
            cluster.test_environment('si04_admin')

    def test_seed_roles_are_restricted_and_not_a_migration(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        config = c.new_config(cluster.root)
        calls = []
        with mock.patch.object(cluster, 'identity'), mock.patch.object(cluster, 'load', return_value=config), \
             mock.patch.object(cluster, 'sql', side_effect=lambda s, **kw: calls.append((s, kw))), \
             mock.patch.object(c, 'write_private'):
            cluster.seed(roles_only=True)
        sql = '\n'.join(s for s, kw in calls)
        for role in module.ROLES[1:]:
            self.assertTrue('CREATE ROLE ' + role + ' LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS' in sql)
        self.assertTrue('CREATE DATABASE starq_intelligence_si04_test OWNER si04_migrator' in sql)
        self.assertFalse('CREATE SCHEMA' in sql)
        self.assertTrue(all(kw.get('database') == 'postgres' for s, kw in calls))

    def test_sql_is_pinned_and_noninteractive(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        with mock.patch.object(cluster, 'load', return_value=c.new_config(cluster.root)), \
             mock.patch.object(c, 'run', return_value=mock.Mock(stdout='ok')) as launch:
            cluster.sql('SELECT 1;', role='si04_migrator')
        args, kw = launch.call_args
        argv = args[0]
        self.assertIn('-X', argv)
        self.assertIn('-w', argv)
        self.assertIn('ON_ERROR_STOP=1', argv)
        self.assertNotIn('SELECT 1;', argv)
        self.assertEqual(kw['input'], 'SELECT 1;')
        self.assertEqual(kw['env']['PGUSER'], 'si04_migrator')
        self.assertEqual(kw['env']['PGDATABASE'], module.DATABASE)

    def test_start_never_passes_password_to_server_or_runs_sql(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        with mock.patch.object(cluster, 'load', return_value=c.new_config(cluster.root)), \
             mock.patch.object(c, 'check_binaries'), mock.patch.object(c, 'require_idle_port'), \
             mock.patch.object(Path, 'exists', return_value=False), \
             mock.patch.object(c, 'run') as launch, mock.patch.object(cluster, 'identity') as identity:
            cluster.start()
        launch.assert_called_once()
        args, kw = launch.call_args
        self.assertEqual(args[0][1], 'start')
        self.assertFalse('PGPASSWORD' in kw['env'])
        identity.assert_called_once()

    def test_runner_can_discard_unbounded_child_output(self):
        c = cluster_module()
        with mock.patch.object(c.subprocess, 'run', return_value=mock.Mock(returncode=0)) as launch:
            c.run(['tool'], capture=False)
        self.assertEqual(launch.call_args.kwargs['stdout'], c.subprocess.DEVNULL)
        self.assertEqual(launch.call_args.kwargs['stderr'], c.subprocess.DEVNULL)
        self.assertNotIn('PGPASSWORD', launch.call_args.kwargs['env'])

    def test_private_load_checks_acl_before_reading_credentials(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        with mock.patch.object(c, 'verify_private', side_effect=ValueError('unsafe ACL')), \
             mock.patch.object(Path, 'read_text') as read:
            with self.assertRaises(ValueError):
                cluster.load()
            read.assert_not_called()

    def test_cli_without_authorization_has_no_external_effects(self):
        c = cluster_module()
        with mock.patch.object(c, 'authorized_cluster') as authorize, mock.patch('builtins.print'):
            self.assertEqual(c.main(['start']), 1)
        authorize.assert_not_called()

    def test_stop_checks_identity_then_reads_back_stopped_state(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        events = []
        with mock.patch.object(cluster, 'identity', side_effect=lambda: events.append('identity')), \
             mock.patch.object(cluster, 'load', return_value=c.new_config(cluster.root)), \
             mock.patch.object(c, 'run', side_effect=lambda *a, **kw: events.append('stop')), \
             mock.patch.object(c.subprocess, 'run', return_value=mock.Mock(returncode=3)) as readback:
            cluster.stop()
        self.assertEqual(events, ['identity', 'stop'])
        self.assertEqual(readback.call_args.args[0][1], 'status')
        self.assertNotIn('PGPASSWORD', readback.call_args.kwargs['env'])

    def test_seed_fixture_is_fixed_atomic_and_has_no_delete(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        config = dict(c.new_config(cluster.root), bootstrapped=True)
        with mock.patch.object(cluster, 'identity'), mock.patch.object(cluster, 'load', return_value=config), \
             mock.patch.object(cluster, 'sql') as sql:
            cluster.seed()
        text = sql.call_args.args[0]
        self.assertTrue(text.startswith('BEGIN;'))
        self.assertTrue(text.rstrip().endswith('COMMIT;'))
        self.assertIn('Synthetic mission A', text)
        self.assertIn('Synthetic mission B', text)
        self.assertNotIn('DELETE', text)
        self.assertNotIn('DROP ', text)
        self.assertNotIn('CREATE ROLE', text)

    def test_seed_failure_never_marks_bootstrapped_or_deletes_state(self):
        c = cluster_module()
        cluster = c.Cluster(Path('private'))
        config = c.new_config(cluster.root)
        with mock.patch.object(cluster, 'identity'), mock.patch.object(cluster, 'load', return_value=config), \
             mock.patch.object(cluster, 'sql', side_effect=RuntimeError('synthetic failure')), \
             mock.patch.object(c, 'write_private') as write:
            with self.assertRaises(RuntimeError):
                cluster.seed(roles_only=True)
            self.assertFalse(config['bootstrapped'])
            write.assert_not_called()

    def test_binary_check_refuses_any_version_other_than_exact_1711(self):
        c = cluster_module()
        with mock.patch.object(Path, 'is_file', return_value=True), \
             mock.patch.object(c, 'run', side_effect=lambda args: mock.Mock(stdout=Path(args[0]).stem + ' (PostgreSQL) 17.11\n')):
            c.check_binaries()
        with mock.patch.object(Path, 'is_file', return_value=True), \
             mock.patch.object(c, 'run', return_value=mock.Mock(stdout='initdb (PostgreSQL) 17.10\n')):
            with self.assertRaises(ValueError):
                c.check_binaries()

    def test_runner_suppresses_secret_subprocess_errors(self):
        c = cluster_module()
        with mock.patch.object(c.subprocess, 'run', return_value=mock.Mock(returncode=7, stdout='secret', stderr='secret')):
            with self.assertRaises(RuntimeError) as error:
                c.run(['tool'])
            self.assertNotIn('secret', str(error.exception))

spec = importlib.util.spec_from_file_location('mission_runtime', Path(__file__).with_name('mission_runtime.py'))
module = importlib.util.module_from_spec(spec)
if spec.loader:
    spec.loader.exec_module(module)

class TargetGuards(unittest.TestCase):
    def test_exact_loopback_target(self):
        module.validate_target('127.0.0.1', 55439, 'starq_intelligence_si04_test')

    def test_shared_or_nonlocal_target_refused(self):
        for host, port, database in [('127.0.0.1', 5432, 'starq_intelligence_si04_test'), ('0.0.0.0', 55439, 'starq_intelligence_si04_test'), ('127.0.0.1', 55432, 'starq_intelligence_si04_test'), ('127.0.0.1', 55439, 'postgres')]:
            with self.subTest(host=host, port=port, database=database), self.assertRaises(ValueError):
                module.validate_target(host, port, database)

    def test_redaction(self):
        self.assertEqual(module.redact('failed secret-one and secret-two', ['secret-one', 'secret-two']), 'failed [REDACTED] and [REDACTED]')

class ClusterPlanning(unittest.TestCase):
    def test_start_plan_is_explicit_and_never_migrates(self):
        plan = module.control_plan('start', Path('private/data'), Path('private/server.log'))
        self.assertEqual(plan[1], 'start')
        self.assertIn('55439', ' '.join(map(str, plan)))
        self.assertIn('127.0.0.1', ' '.join(map(str, plan)))
        self.assertNotIn('psql', ' '.join(map(str, plan)))

    def test_identity_requires_exact_directory_host_port_version(self):
        data = Path('private/data').resolve()
        good = {'data_directory': str(data), 'port': '55439', 'listen_addresses': '127.0.0.1',
                'server_version': '17.11', 'server_addr': '127.0.0.1', 'database': 'postgres', 'user': 'si04_admin'}
        module.validate_identity(good, data)
        for key in good:
            bad = dict(good, **{key: 'foreign'})
            with self.subTest(key=key), self.assertRaises(ValueError):
                module.validate_identity(bad, data)

    def test_child_environment_does_not_forward_unrelated_secrets(self):
        env = module.child_environment({'PATH': 'bin', 'OPENAI_API_KEY': 'unrelated',
                                        'AWS_SECRET_ACCESS_KEY': 'unrelated', 'SYSTEMROOT': 'C:/Windows'},
                                       'si04_login_a', 'synthetic')
        self.assertNotIn('OPENAI_API_KEY', env)
        self.assertNotIn('AWS_SECRET_ACCESS_KEY', env)
        self.assertEqual(env['SYSTEMROOT'], 'C:/Windows')

    def test_acl_validation_denies_extra_users_and_unprotected_root(self):
        sid = 'S-1-5-21-123'
        rule = {'sid': sid, 'type': 'Allow', 'rights': 2032127}
        module.validate_acl({'protected': True, 'rules': [rule]}, sid, require_protected=True)
        for acl in [ {'protected': False, 'rules': [rule]}, {'protected': True, 'rules': []},
                     {'protected': True, 'rules': [rule, dict(rule, sid='S-1-1-0')]},
                     {'protected': True, 'rules': [dict(rule, type='Deny')]},
                     {'protected': True, 'rules': [dict(rule, rights=1)]} ]:
            with self.subTest(acl=acl), self.assertRaises(ValueError):
                module.validate_acl(acl, sid, require_protected=True)

    def test_child_environment_drops_ambient_pg_and_urls(self):
        env = module.child_environment({'PATH': 'bin', 'PGSERVICE': 'prod', 'PGHOST': 'foreign',
                                        'DATABASE_URL': 'secret', 'SI04_DATABASE_URL': 'secret'}, 'si04_login_a', 'random')
        self.assertNotIn('PGSERVICE', env)
        self.assertNotIn('DATABASE_URL', env)
        self.assertNotIn('SI04_DATABASE_URL', env)
        self.assertEqual(env['PGHOST'], '127.0.0.1')
        self.assertEqual(env['PGDATABASE'], 'starq_intelligence_si04_test')
        self.assertEqual(env['PGPASSWORD'], 'random')
        self.assertEqual(env['PGUSER'], 'si04_login_a')
        with self.assertRaises(ValueError):
            module.child_environment({}, 'postgres', 'random')

if __name__ == '__main__':
    unittest.main()
