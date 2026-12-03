# Founder Control Centre — mandatory release requirement
## 1. Operator experience
### 1.1 Entry
#### 1.1.1 Home
Show Open application, Renew access, Stop operations, Recover, Find my files, Help. No terminal or technical vocabulary in normal flows.
#### 1.1.2 Help
Bundle offline printable guide and contextual help. Display verified installation-specific paths, last successful backup, current release and local manager contact route. Never invent paths.
### 1.2 Access
#### 1.2.1 Social and protected accounts
Open official provider authorization; show account identity, consent, expiry and result. No password, MFA or cookie capture. Manual-only accounts remain manual. Never display secrets.
#### 1.2.2 Other protected services
Use approved service-specific authorization or local OS credential manager. No generic credential harvesting.
## 2. Emergency controls
### 2.1 Stop
#### 2.1.1 Pause new work
Persist pause flag, reject new jobs, stop scheduling and show acknowledgement from each managed worker.
#### 2.1.2 Emergency stop
Require explicit confirmation and authorized local supervisor; cancel or drain managed jobs safely, preserve database and logs, disable publishing. Show partial failure and unmanaged services explicitly. Never claim all agents stopped without evidence. Scope only this project; other studios excluded.
#### 2.1.3 Resume
Require founder authorization, check health and interrupted jobs, prevent duplicate external effects, show actual status.
## 3. Recovery
### 3.1 Discovery
#### 3.1.1 Installation manifest
Local installer generates private manifest with repo checkout, data directory, configuration location (not secrets), backup directory, service names, launch URL, exact release and supervisor type. Validate paths on each use. Do not commit machine-specific manifest.
#### 3.1.2 Offline access
Provide local launcher and offline guide independent of web server. If UI is down, launcher opens recovery options. No dependence on an AI agent.
### 3.2 Restart
#### 3.2.1 Development server
Verified local launcher checks prerequisites, port conflicts, storage and starts only configured project services. Report failures plainly; never kill unrelated processes.
#### 3.2.2 Restore
Preview backup timestamp and integrity; preserve current data before restore; require confirmation; validate schema and health; offer rollback. Never overwrite uncommitted files silently.
### 3.3 Files
#### 3.3.1 Open locations
Open verified local project, reports, backups and logs folders. Redact secrets from diagnostic exports. GitHub is source history, not a backup of databases or uncommitted files.
## 4. Engineering acceptance
### 4.1 No-agent drill
#### 4.1.1 Test
Founder or independent tester can launch, renew access, pause, stop, locate files, restart and restore synthetic data without terminal or agent. Test network outage, expired auth, corrupt backup, partial stop, missing paths and failed restart.
#### 4.1.2 Release evidence
VISION records exact verified paths, OS, launcher, release, backup/restore evidence and screenshots in private deployment records. Public guide contains no secrets or private paths. Do not label unimplemented controls operational.
## 5. Status
Requirement only; current prototype has manual social shortcuts, not supervisor, vault, backup, restore or offline launcher. Adam implements source and tests; VISION verifies machine-specific installation and drills. Founder guide is generated from verified installation manifest at release.
