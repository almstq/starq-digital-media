"""Explicit, synthetic-only PostgreSQL 17.11 harness (stdlib, Windows).

No operation runs on import. init never starts; start never bootstraps or migrates.
Live use requires manager review/authorization; initial assignment is offline only.
Private state is retained on all failures. This is NOT an SQL/application sandbox.
Only manager-reviewed checkout migrations and child commands may be executed.
Run lifecycle/apply/seed commands serially; this is not a process-tree sandbox.

After separate live authorization: init -> start -> seed --roles-only -> explicit
apply --file prototype/intelligence/postgres/migrations/<reviewed>.sql -> seed.
Each command requires the top-level --live-authorized flag. Set TMPDIR to the
managed vision cache/scratch directory first; other temp locations are refused.
If initialization failed before writing anything, init --resume-init-empty may
retry only that exact existing empty root, without replacing or deleting it.
Private config: TMPDIR/mission-pg/config.json (never emit its contents).
seed adds only two synthetic projects/login mappings; the 100-observation QA
fixture belongs to independent QA. Partial bootstrap is preserved and requires
manager inspection, not automatic repair or deletion. The CLI suppresses all
child stdout/stderr; test_environment() returns a scoped env to approved callers.
"""
import argparse
import base64
import json
import os
from pathlib import Path
import re
import secrets
import socket
import subprocess
import sys

from mission_runtime import (BIN, DATABASE, HOST, PORT, ROLES, child_environment,
                             control_plan, runtime_environment, validate_acl, validate_identity, validate_target)

CHECKOUT = Path('D:/StarqTech/Projects/.worktrees/starq-dm-mission')
SCRATCH = Path('D:/AgentRuntimes/Hermes/profiles/vision/cache/scratch')
BASE = 'b5d4b2b15a7f2c5973852cfb7c3457bb08f7073f'


def run(args, *, env=None, input=None, cwd=None, timeout=60, capture=True):
    """Never surface child output, argv or environment in failures."""
    output = {'capture_output': True} if capture else {'stdout': subprocess.DEVNULL, 'stderr': subprocess.DEVNULL}
    try:
        result = subprocess.run([str(a) for a in args], env=runtime_environment(os.environ) if env is None else env,
                                input=input, cwd=cwd, timeout=timeout, text=True,
                                check=False, **output)
    except (OSError, subprocess.SubprocessError):
        raise RuntimeError('Child execution failed; private state retained') from None
    if result.returncode:
        raise RuntimeError(f'Child exited {result.returncode}; output suppressed; private state retained')
    return result


def powershell(script):
    encoded = base64.b64encode(script.encode('utf-16le')).decode('ascii')
    return run(['powershell.exe', '-NoProfile', '-NonInteractive', '-EncodedCommand', encoded]).stdout.strip()


def current_sid():
    sid = powershell('[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value')
    if not re.fullmatch(r'S-1-[0-9-]+', sid):
        raise ValueError('Cannot establish current Windows SID')
    return sid


def require_exact_private_root(root):
    root = Path(root).absolute()
    if root != (SCRATCH / 'mission-pg').absolute():
        raise ValueError('Only the exact managed private root is permitted')
    if (SCRATCH.is_symlink() or SCRATCH.is_junction()
            or root.is_symlink() or root.is_junction()
            or root.resolve() != (SCRATCH / 'mission-pg').absolute()):
        raise ValueError('Private root cannot be redirected')


def restrict_acl(root):
    if os.name != 'nt':
        raise ValueError('This harness requires Windows ACL enforcement')
    require_exact_private_root(root)
    literal = str(root).replace("'", "''")
    sid = current_sid()
    # A fresh descriptor replaces every existing explicit/inherited ACE. Do not
    # merge with Get-Acl or grant:r: those can retain unrelated explicit grants.
    powershell(
        "$ErrorActionPreference='Stop'; "
        "$acl=[System.Security.AccessControl.DirectorySecurity]::new(); "
        "$acl.SetAccessRuleProtection($true,$false); "
        f"$sid=[System.Security.Principal.SecurityIdentifier]::new('{sid}'); "
        "$rule=[System.Security.AccessControl.FileSystemAccessRule]::new("
        "$sid,[System.Security.AccessControl.FileSystemRights]::FullControl,"
        "[System.Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit',"
        "[System.Security.AccessControl.PropagationFlags]::None,"
        "[System.Security.AccessControl.AccessControlType]::Allow); "
        "$acl.AddAccessRule($rule); "
        f"Set-Acl -LiteralPath '{literal}' -AclObject $acl")


def verify_private(path):
    """Read ACL metadata only; never read contents before this succeeds."""
    if path.is_symlink() or path.is_junction():
        raise ValueError('Private path cannot be a link or junction')
    literal = str(path).replace("'", "''")
    payload = powershell(
        f"$ErrorActionPreference='Stop'; $a=Get-Acl -LiteralPath '{literal}'; "
        "$r=@($a.GetAccessRules($true,$true,[System.Security.Principal.SecurityIdentifier]) | "
        "ForEach-Object { @{sid=$_.IdentityReference.Value; type=$_.AccessControlType.ToString(); "
        "rights=[int64]$_.FileSystemRights} }); "
        "@{protected=$a.AreAccessRulesProtected; rules=$r} | ConvertTo-Json -Depth 4 -Compress")
    # Children inherit only from our protected private directory.
    validate_acl(json.loads(payload), current_sid(), require_protected=path.name == 'mission-pg')


def write_private(path, text, *, replace=False):
    verify_private(path.parent)
    if path.exists():
        verify_private(path)
    with path.open('w' if replace else 'x', encoding='utf8', newline='\n') as stream:
        stream.write(text)
    verify_private(path)


def new_config(root):
    return {'schema': 1, 'host': HOST, 'port': PORT, 'database': DATABASE, 'version': '17.11',
            'data': str((root / 'data').resolve()),
            'passwords': {role: secrets.token_hex(32) for role in ROLES}, 'bootstrapped': False}


def validate_config(config, root):
    validate_target(config.get('host'), config.get('port'), config.get('database'))
    if config.get('schema') != 1 or config.get('version') != '17.11':
        raise ValueError('Private config schema/version mismatch')
    if Path(config.get('data', '')).resolve() != (root / 'data').resolve():
        raise ValueError('Private config data directory mismatch')
    passwords = config.get('passwords', {})
    if set(passwords) != set(ROLES) or any(not isinstance(p, str) or not re.fullmatch(r'[0-9a-f]{64}', p)
                                          for p in passwords.values()):
        raise ValueError('Invalid synthetic credentials')
    if len(set(passwords.values())) != len(ROLES) or type(config.get('bootstrapped')) is not bool:
        raise ValueError('Invalid private config state')


def require_idle_port():
    # No connect, stop or kill: refuse either IPv4 or IPv6 collision on this port.
    for host, family in [(HOST, socket.AF_INET), ('::1', socket.AF_INET6)]:
        try:
            with socket.socket(family, socket.SOCK_STREAM) as sock:
                if hasattr(socket, 'SO_EXCLUSIVEADDRUSE'):
                    sock.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
                sock.bind((host, PORT))
        except OSError:
            raise ValueError('Isolated port unavailable; no service touched') from None


def check_binaries():
    for name in ('initdb', 'pg_ctl', 'postgres', 'psql'):
        binary = BIN / (name + '.exe')
        if not binary.is_file():
            raise ValueError('Required existing PostgreSQL binary missing')
        version = run([binary, '--version']).stdout.strip()
        if version != f'{name} (PostgreSQL) 17.11':
            raise ValueError('Exact PostgreSQL 17.11 binaries required')


def migration_text(path, checkout=CHECKOUT):
    allowed = (checkout / 'prototype/intelligence/postgres/migrations').resolve()
    if not allowed.is_relative_to(checkout.resolve()):
        raise ValueError('Migration directory cannot resolve outside integration checkout')
    resolved = path.resolve()
    if not resolved.is_relative_to(allowed) or resolved.suffix != '.sql':
        raise ValueError('Migration must be SQL in this integration checkout migration directory')
    text = resolved.read_text(encoding='utf8')
    # Reject ALL psql escape/meta commands (including inline \gexec and \connect).
    # Conservative: even backslashes in literals/comments are refused for review.
    if '\\' in text:
        raise ValueError('psql meta commands/escapes are not permitted')
    return text


class Cluster:
    def __init__(self, root):
        # Keep the lexical path so link/junction guards can inspect it before resolution.
        self.root = Path(root).absolute()
        self.data = self.root / 'data'
        self.config_path = self.root / 'config.json'
        self.log = self.root / 'server.log'

    def require_empty_resume_root(self):
        require_exact_private_root(self.root)
        if not self.root.is_dir() or any(self.root.iterdir()):
            raise ValueError('Resume requires an existing completely empty private root')

    def init(self, *, resume_empty=False):
        if self.root.is_symlink() or self.root.is_junction():
            raise ValueError('Private root cannot be redirected')
        if resume_empty:
            self.require_empty_resume_root()
        elif self.root.exists():
            raise ValueError('Private directory already exists; preserve and inspect, never overwrite')
        check_binaries()
        require_idle_port()
        if resume_empty:
            # Recheck after discovery; never repair a directory that acquired data.
            self.require_empty_resume_root()
        else:
            self.root.mkdir()
        restrict_acl(self.root)
        verify_private(self.root)
        config = new_config(self.root)
        write_private(self.config_path, json.dumps(config, indent=2) + '\n')
        password_file = self.root / 'initdb.pass'
        write_private(password_file, config['passwords']['si04_admin'] + '\n')
        run([BIN / 'initdb.exe', '-D', self.data, '-U', 'si04_admin', '--pwfile', password_file,
             '--auth-local=scram-sha-256', '--auth-host=scram-sha-256', '--encoding=UTF8',
             '--no-locale', '--data-checksums'], env=runtime_environment(os.environ))
        write_private(self.data / 'postgresql.auto.conf',
                      "listen_addresses = '127.0.0.1'\nport = 55439\nssl = off\n"
                      "max_connections = 12\nshared_buffers = '32MB'\nwork_mem = '2MB'\n"
                      "maintenance_work_mem = '16MB'\nmax_parallel_workers = 0\n"
                      "log_statement = 'none'\nlog_min_error_statement = 'panic'\n"
                      "log_parameter_max_length = 0\nlog_parameter_max_length_on_error = 0\n"
                      "log_min_messages = 'panic'\n", replace=True)
        write_private(self.data / 'pg_hba.conf',
                      'host all all 127.0.0.1/32 scram-sha-256\n', replace=True)
        # Intentionally no start, SQL, migration, teardown or data deletion.


    def load(self):
        verify_private(self.root)
        verify_private(self.config_path)
        config = json.loads(self.config_path.read_text(encoding='utf8'))
        validate_config(config, self.root)
        verify_private(self.data)
        return config

    def sql(self, text, *, role='si04_admin', database=DATABASE):
        if database not in (DATABASE, 'postgres') or role not in ROLES:
            raise ValueError('Unsupported synthetic SQL target')
        if database == 'postgres' and role != 'si04_admin':
            raise ValueError('Only harness admin may use maintenance database')
        config = self.load()
        env = child_environment(os.environ, role, config['passwords'][role])
        env['PGDATABASE'] = database
        return run([BIN / 'psql.exe', '-X', '-w', '-qAt', '-h', HOST, '-p', str(PORT),
                    '-U', role, '-d', database, '-v', 'ON_ERROR_STOP=1'], env=env, input=text).stdout.strip()

    def identity(self):
        # Maintenance connection works before explicit roles/database provisioning.
        raw = self.sql("SELECT json_build_object('data_directory',current_setting('data_directory'),"
                       "'port',current_setting('port'),'listen_addresses',current_setting('listen_addresses'),"
                       "'server_version',current_setting('server_version'),'server_addr',inet_server_addr()::text,"
                       "'database',current_database(),'user',current_user);", database='postgres')
        identity = json.loads(raw)
        validate_identity(identity, self.data)
        return identity

    def start(self):
        config = self.load()
        check_binaries()  # Never trust the version observed by a previous invocation.
        require_idle_port()  # Collision refuses; there is intentionally no cleanup/kill.
        if (self.data / 'postmaster.pid').exists():
            raise ValueError('Existing postmaster PID state; inspect, never remove automatically')
        run(control_plan('start', self.data, self.log),
            env=runtime_environment(os.environ))
        self.identity()  # Failure preserves even the started service for manager inspection.

    def status(self):
        self.load()
        return self.identity()

    def stop(self):
        self.identity()  # Foreign or unavailable server means NO pg_ctl stop.
        config = self.load()
        run(control_plan('stop', self.data, self.log),
            env=runtime_environment(os.environ))
        # Read-only pg_ctl state readback: 3 means not running. No second stop.
        result = subprocess.run([str(BIN / 'pg_ctl.exe'), 'status', '-D', str(self.data)],
                                capture_output=True, text=True, timeout=10, env=runtime_environment(os.environ))
        if result.returncode != 3:
            raise RuntimeError('Stop readback did not confirm stopped state; private state retained')

    def apply(self, path):
        self.identity()
        text = migration_text(path)
        self.sql(text, role='si04_migrator')

    def seed(self, *, roles_only=False):
        self.identity()
        config = self.load()
        if not config['bootstrapped']:
            roles = '\n'.join(
                f"CREATE ROLE {role} LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOINHERIT "
                f"NOREPLICATION NOBYPASSRLS PASSWORD '{config['passwords'][role]}';"
                for role in ROLES[1:])
            self.sql('BEGIN;\n' + roles + '\nCOMMIT;', database='postgres')
            self.sql(f'CREATE DATABASE {DATABASE} OWNER si04_migrator;', database='postgres')
            self.sql(f'REVOKE CONNECT, TEMPORARY ON DATABASE {DATABASE} FROM PUBLIC; '
                     f'GRANT CONNECT ON DATABASE {DATABASE} TO si04_login_a, si04_login_b;', database='postgres')
            config['bootstrapped'] = True
            write_private(self.config_path, json.dumps(config, indent=2) + '\n', replace=True)
        if roles_only:
            return
        # Exact fixed synthetic fixture, NOT caller-supplied SQL and NOT a migration.
        # Requires the accepted SI-04 foundation migration. Atomic; repeatable, never clears data.
        self.sql("""BEGIN;
GRANT USAGE ON SCHEMA si04 TO si04_login_a, si04_login_b;
GRANT EXECUTE ON FUNCTION si04.bound_project() TO si04_login_a, si04_login_b;
GRANT SELECT, INSERT ON si04.projects TO si04_login_a, si04_login_b;
GRANT SELECT ON si04.observations TO si04_login_a, si04_login_b;
INSERT INTO si04.projects(project_id,name) VALUES
 ('00000000-0000-0000-0000-000000000011','Synthetic mission A'),
 ('00000000-0000-0000-0000-000000000012','Synthetic mission B')
 ON CONFLICT DO NOTHING;
INSERT INTO si04_private.project_logins(role_oid,role_name,project_id)
 SELECT oid,rolname,CASE rolname WHEN 'si04_login_a'
 THEN '00000000-0000-0000-0000-000000000011'::uuid
 ELSE '00000000-0000-0000-0000-000000000012'::uuid END
 FROM pg_roles WHERE rolname IN ('si04_login_a','si04_login_b')
 ON CONFLICT DO NOTHING;
DO $$ BEGIN
 IF (SELECT count(*) FROM si04_private.project_logins
     WHERE (role_name='si04_login_a' AND project_id='00000000-0000-0000-0000-000000000011')
        OR (role_name='si04_login_b' AND project_id='00000000-0000-0000-0000-000000000012')) <> 2
 THEN RAISE EXCEPTION 'Synthetic login mappings conflict'; END IF;
END $$;
COMMIT;
""")

    def test_environment(self, role='si04_login_a'):
        """Return secrets only to a scoped caller; never print this dict or child output."""
        if role not in ROLES[1:]:
            raise ValueError('Child environment requires a restricted synthetic role')
        self.identity()
        config = self.load()
        password = config['passwords'][role]
        env = child_environment(os.environ, role, password)
        url = f'postgresql://{role}:{password}@{HOST}:{PORT}/{DATABASE}?sslmode=disable'
        env.update(DATABASE_URL=url, SI04_DATABASE_URL=url, STARQ_SYNTHETIC_DATABASE_URL=url,
                   STARQ_SYNTHETIC_ONLY='1')
        return env


def authorized_cluster():
    if Path(__file__).resolve().parent.parent != CHECKOUT.resolve():
        raise ValueError('Harness must execute from the assigned integration checkout')
    if Path(os.environ.get('TMPDIR', '')).resolve() != SCRATCH.resolve():
        raise ValueError('TMPDIR must be the managed vision profile scratch directory')
    if SCRATCH.is_symlink() or SCRATCH.is_junction():
        raise ValueError('Scratch directory cannot be redirected')
    root = SCRATCH / 'mission-pg'
    if root.is_symlink() or root.is_junction():
        raise ValueError('Private root cannot be redirected')
    branch = run(['git', 'branch', '--show-current'], cwd=CHECKOUT).stdout.strip()
    if branch != 'vision/mission-integration':
        raise ValueError('Unexpected integration branch')
    run(['git', 'merge-base', '--is-ancestor', BASE, 'HEAD'], cwd=CHECKOUT)
    return Cluster(root)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--live-authorized', action='store_true',
                        help='Manager has reviewed this code and authorized isolated live operations')
    sub = parser.add_subparsers(dest='action', required=True)
    init_parser = sub.add_parser('init')
    init_parser.add_argument('--resume-init-empty', action='store_true',
                             help='Resume only the exact existing empty private root; never overwrite files')
    for action in ('start', 'status', 'stop'):
        sub.add_parser(action)
    apply_parser = sub.add_parser('apply', help='Explicit reviewed checkout migration only')
    apply_parser.add_argument('--file', type=Path, required=True)
    seed_parser = sub.add_parser('seed', help='Provision roles/database, optionally fixed synthetic projects')
    seed_parser.add_argument('--roles-only', action='store_true', help='No schema/fixture changes')
    child_parser = sub.add_parser('test-env', help='Run approved child in scoped env; ALL output suppressed')
    child_parser.add_argument('--role', choices=ROLES[1:], default='si04_login_a')
    child_parser.add_argument('--timeout', type=int, default=60)
    child_parser.add_argument('command', nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    try:
        if not args.live_authorized:
            raise ValueError('Live operations require explicit manager review and --live-authorized')
        cluster = authorized_cluster()
        if args.action == 'init':
            cluster.init(resume_empty=args.resume_init_empty)
        elif args.action == 'apply':
            path = args.file if args.file.is_absolute() else CHECKOUT / args.file
            cluster.apply(path)
        elif args.action == 'seed':
            cluster.seed(roles_only=args.roles_only)
        elif args.action == 'test-env':
            command = args.command[1:] if args.command[:1] == ['--'] else args.command
            if not command or not 1 <= args.timeout <= 3600:
                raise ValueError('Explicit child command and timeout 1..3600 required')
            run(command, env=cluster.test_environment(args.role), cwd=CHECKOUT, timeout=args.timeout, capture=False)
        else:
            getattr(cluster, args.action)()
        print(f'{args.action}: OK (isolated synthetic target; private state preserved)')
        return 0
    except Exception:
        # Even arbitrary SQL/application exceptions can contain credentials. No traceback/output.
        print('REFUSED/FAILED: no fallback or cleanup; private state preserved; child output suppressed.',
              file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
