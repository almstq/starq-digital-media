"""Fail-closed target and diagnostic guards for isolated mission tooling.

These pure guards never connect, start services, migrate, or read credentials.
"""
from pathlib import Path

BIN = Path('C:/Program Files/PostgreSQL/17/bin')
HOST = '127.0.0.1'
PORT = 55439
DATABASE = 'starq_intelligence_si04_test'
ROLES = ('si04_admin', 'si04_migrator', 'si04_login_a', 'si04_login_b')


def control_plan(action, data, log):
    if action == 'start':
        return [str(BIN / 'pg_ctl.exe'), 'start', '-D', str(data), '-l', str(log),
                '-o', '-h 127.0.0.1 -p 55439 -c listen_addresses=127.0.0.1 -c ssl=off', '-w', '-t', '30']
    if action == 'stop':
        return [str(BIN / 'pg_ctl.exe'), 'stop', '-D', str(data), '-m', 'fast', '-w', '-t', '30']
    raise ValueError('Unsupported control action')


def validate_identity(identity, data):
    expected = {'port': '55439', 'listen_addresses': HOST, 'server_version': '17.11',
                'server_addr': HOST, 'database': 'postgres', 'user': 'si04_admin'}
    if any(identity.get(key) != value for key, value in expected.items()):
        raise ValueError('Server identity mismatch; no operation permitted')
    if Path(identity.get('data_directory', '')).resolve() != Path(data).resolve():
        raise ValueError('Server data directory mismatch; no operation permitted')


def runtime_environment(parent):
    allowed = {'PATH', 'PATHEXT', 'SYSTEMROOT', 'WINDIR', 'COMSPEC', 'SYSTEMDRIVE',
               'TEMP', 'TMP', 'TMPDIR', 'USERPROFILE', 'HOME', 'HOMEDRIVE', 'HOMEPATH',
               'APPDATA', 'LOCALAPPDATA', 'PROGRAMDATA', 'NUMBER_OF_PROCESSORS',
               'PROCESSOR_ARCHITECTURE'}
    # Access values only for known process-runtime keys, never ambient credentials.
    return {key: parent[key] for key in parent if key.upper() in allowed}


def child_environment(parent, role, password):
    if role not in ROLES:
        raise ValueError('Unsupported synthetic role')
    env = runtime_environment(parent)
    env.update(PGHOST=HOST, PGPORT=str(PORT), PGDATABASE=DATABASE, PGUSER=role,
               PGPASSWORD=password, PGSSLMODE='disable', PGCONNECT_TIMEOUT='5',
               PGSERVICEFILE='NUL', PGPASSFILE='NUL', PGSYSCONFDIR='NUL',
               PGOPTIONS='-c search_path=pg_catalog,public')
    return env


def validate_acl(acl, sid, *, require_protected=False):
    rules = acl.get('rules', [])
    if require_protected and not acl.get('protected'):
        raise ValueError('Private directory ACL must disable inheritance')
    if not rules or any(rule.get('sid') != sid or rule.get('type') != 'Allow'
                        or rule.get('rights') != 2032127 for rule in rules):
        raise ValueError('Private ACL is not exclusive current-user FullControl')


def validate_target(host, port, database):
    if (host, port, database) != ('127.0.0.1', 55439, 'starq_intelligence_si04_test'):
        raise ValueError('Refusing target outside the isolated synthetic mission database')

def redact(text, secrets):
    for value in secrets:
        if value:
            text = text.replace(value, '[REDACTED]')
    return text
