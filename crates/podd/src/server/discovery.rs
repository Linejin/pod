//! Session discovery in the daemon (docs/18): `sessions.*` RPCs, the scan
//! worker and the `sessions.changed` event.
//!
//! State lives in `<state_dir>\sessions\`: `sessions.json` (settings, hidden
//! keys, links) and `cache.json` (the scan cache with the session metadata).
//! Discovery is **off** until the user turns it on; while off nothing is
//! read from the agents' stores or the process list. Everything read from the
//! agents is read-only (`pod-discover`).
//!
//! Persistence failures are reported, never swallowed (security-04):
//! turning discovery or previews off takes effect in memory at once, and an
//! error (`PERSIST_FAILED`) says what is still on disk; the cleanup and the
//! settings write are retried on every later `sessions.*` call and at start.
//! Files that may hold session summaries are only `cache.json`, its
//! `cache.json.tmp` and a moved-aside `cache.corrupt-*.json` of older
//! versions: a temporary file is removed when its write fails, an unreadable
//! cache is deleted (it is rebuilt by the next scan), and all three are
//! deleted when discovery is turned off. `sessions.json` holds only
//! settings, hidden keys and links; an unreadable one is moved aside.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use pod_discover::matching::{RepoPath, TaskPath, match_cwd};
use pod_discover::{Agent, Cache, Found, Limits, RunningAgent, session_key};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::status::{lifecycle_subscribers, publish_sessions};
use super::{Daemon, log, params, to_value};
use crate::protocol::*;

mod worktrees;

/// `(name, path, linked)` of repository roots and `(id, repo, worktree)` of
/// tasks, paths [`crate::git::normalize`]d. `linked` roots are a registered
/// repository's linked Git worktrees ([`add_linked_roots`]).
type MatchInputs = (Vec<(String, String, bool)>, TaskInputs);

/// `(id, repo, worktree)` of tasks.
type TaskInputs = Vec<(String, String, String)>;

/// Adds each registered repository's linked worktree roots as extra roots of
/// that repository (docs/18 §4). While discovery is off nothing is read.
fn add_linked_roots(enabled: bool, repos: &mut Vec<(String, String, bool)>) {
    if !enabled {
        return;
    }
    let linked: Vec<(String, String, bool)> = repos
        .iter()
        .filter(|(_, _, linked)| !linked)
        .flat_map(|(n, p, _)| {
            worktrees::linked_worktree_roots(Path::new(p))
                .into_iter()
                .map(move |r| (n.clone(), r, true))
        })
        .collect();
    repos.extend(linked);
}

/// Session cwds normalized once per view: a cwd recorded in another
/// spelling (8.3 short name, letter case) still matches the registered paths.
type CwdCache = BTreeMap<String, String>;

fn normalized(p: &str) -> String {
    crate::git::normalize(Path::new(p.trim()))
        .display()
        .to_string()
}

/// The repository / task worktree a session's `cwd` belongs to, compared in
/// normalized spelling (`repos`/`tasks` from [`Daemon::match_inputs`]).
fn match_session_cwd(
    cwd: &str,
    repos: &[(String, String, bool)],
    tasks: &[(String, String, String)],
    cwds: &mut CwdCache,
) -> CwdMatch {
    if cwd.trim().is_empty() {
        return CwdMatch::default();
    }
    let rp: Vec<RepoPath> = repos
        .iter()
        .map(|(n, p, linked)| RepoPath {
            name: n,
            path: p,
            linked: *linked,
        })
        .collect();
    let tp: Vec<TaskPath> = tasks
        .iter()
        .map(|(i, r, w)| TaskPath {
            id: i,
            repo: r,
            worktree: w,
        })
        .collect();
    let cwd = cwds
        .entry(cwd.to_string())
        .or_insert_with(|| normalized(cwd));
    match_cwd(cwd, &rp, &tp)
}

/// Sessions idle longer than this are "오래됨".
pub const STALE_AFTER_MS: u64 = 30 * 24 * 3600 * 1000;
/// Background rescan period (only while on and a lifecycle subscriber is connected).
const RESCAN: Duration = Duration::from_secs(120);

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    enabled: bool,
    #[serde(default = "default_true")]
    preview: bool,
    #[serde(default)]
    hidden: BTreeSet<String>,
    #[serde(default)]
    links: BTreeMap<String, CwdMatch>,
}

impl Default for Stored {
    fn default() -> Self {
        Stored {
            version: 1,
            enabled: false,
            preview: true,
            hidden: BTreeSet::new(),
            links: BTreeMap::new(),
        }
    }
}

#[derive(Default)]
struct State {
    dir: PathBuf,
    stored: Stored,
    cache: Cache,
    found: Vec<Found>,
    running: Vec<RunningAgent>,
    scanned_ms: Option<u64>,
    truncated: bool,
    /// Last announced content; scan time alone is not a content change.
    announced: Option<Value>,
    /// `sessions.json` differs from `stored` (a write failed).
    settings_dirty: bool,
    /// The cache files differ from memory: to be written (on) or deleted
    /// (off) by [`State::persist`].
    cache_dirty: bool,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// One scan at a time.
fn scan_lock() -> &'static tokio::sync::Mutex<()> {
    static L: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// Both resume entry points serialize check, launch and identity publication.
/// Lock order: resume, then task_ops. Scans need neither lock.
pub(super) fn resume_lock() -> &'static tokio::sync::Mutex<()> {
    static L: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    L.get_or_init(Default::default)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ResumeIdentity {
    agent: String,
    session: String,
    created_ms: u64,
    pid: Option<u32>,
    argv: Vec<String>,
}

impl ResumeIdentity {
    fn matches(&self, info: &TerminalInfo) -> bool {
        info.state == TerminalState::Running
            && self.created_ms == info.created_ms
            && self.pid == info.pid
            && self.argv == info.argv
    }
}

/// `private`: the file may hold session summaries; an unreadable one is
/// deleted instead of moved aside (the next scan rebuilds it).
fn read_json<T: for<'de> Deserialize<'de> + Default>(path: &Path, private: bool) -> T {
    let Ok(bytes) = std::fs::read(path) else {
        return T::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) if private => {
            let gone = std::fs::remove_file(path);
            log(&format!(
                "sessions: {} unreadable ({e}); deleted: {gone:?}",
                path.display()
            ));
            T::default()
        }
        Err(e) => {
            // Keep the broken file for inspection; start empty.
            let aside = path.with_extension(format!("corrupt-{}.json", crate::now_ms()));
            log(&format!(
                "sessions: {} unreadable ({e}); moved to {}",
                path.display(),
                aside.display()
            ));
            let _ = std::fs::rename(path, aside);
            T::default()
        }
    }
}

/// Through `<name>.json.tmp` + rename; a failed write removes the temporary
/// file (it may hold summaries).
fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let res = pod_storage::json::to_pretty_bytes(v)
        .map_err(|e| e.to_string())
        .and_then(|b| {
            pod_storage::replace::write_then_rename(path, &tmp, &b).map_err(|e| e.to_string())
        });
    // Also after a failed serialization: a stale temporary file goes too.
    if let Err(e) = res {
        let _ = std::fs::remove_file(&tmp);
        log(&format!("sessions: cannot write {}: {e}", path.display()));
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(())
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The files in `dir` that may hold session summaries (see the module
/// doc), `cache.json` itself only with `main`; the paths that could not be
/// deleted come back.
fn remove_cache_files(dir: &Path, main: bool) -> Vec<(PathBuf, String)> {
    let mut files = vec![dir.join("cache.json.tmp")];
    if main {
        files.push(dir.join("cache.json"));
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        files.extend(entries.flatten().map(|e| e.path()).filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("cache.corrupt-") && n.ends_with(".json"))
        }));
    }
    files
        .into_iter()
        .filter_map(|f| remove_if_present(&f).err().map(|e| (f, e)))
        .collect()
}

impl State {
    fn save_settings(&self) -> Result<(), String> {
        write_json(&self.dir.join("sessions.json"), &self.stored)
    }
    fn save_cache(&self) -> Result<(), String> {
        write_json(&self.dir.join("cache.json"), &self.cache)
    }

    /// Bring the disk in line with memory: settings saved, and nothing that
    /// memory has forgotten left in the cache files. Errors name each path.
    fn persist(&mut self) -> Result<(), RpcError> {
        let mut failed: Vec<(PathBuf, String)> = Vec::new();
        if self.settings_dirty {
            match self.save_settings() {
                Ok(()) => self.settings_dirty = false,
                Err(e) => failed.push((self.dir.join("sessions.json"), e)),
            }
        }
        if self.cache_dirty {
            let mut left = Vec::new();
            if self.stored.enabled {
                if let Err(e) = self.save_cache() {
                    left.push((self.dir.join("cache.json"), e));
                }
                if !self.stored.preview {
                    left.extend(remove_cache_files(&self.dir, false));
                }
            } else {
                left = remove_cache_files(&self.dir, true);
            }
            let res = if left.is_empty() { Ok(()) } else { Err(left) };
            match res {
                Ok(()) => self.cache_dirty = false,
                Err(mut v) => failed.append(&mut v),
            }
        }
        if failed.is_empty() {
            return Ok(());
        }
        let what = failed
            .iter()
            .map(|(_, e)| e.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        let mut e = RpcError::new(
            sessions_codes::PERSIST_FAILED,
            format!(
                "the change is in effect, but the disk could not be updated (session summaries may remain until this succeeds; Pod retries on the next sessions call): {what}"
            ),
        );
        e.data = Some(serde_json::json!({
            "paths": failed.iter().map(|(p, _)| p.display().to_string()).collect::<Vec<_>>(),
            "error": what,
        }));
        Err(e)
    }
}

/// Load the state and start the rescan worker.
pub(super) fn start(daemon: &Arc<Daemon>) {
    {
        let mut st = state().lock().unwrap();
        st.dir = daemon.config.state_dir.join("sessions");
        st.stored = read_json(&st.dir.join("sessions.json"), false);
        if !st.stored.enabled {
            // An earlier "off" whose cleanup failed, or leftovers of older
            // versions: nothing read from the agents stays while off.
            st.cache_dirty = true;
            if let Err(e) = st.persist() {
                log(&format!("sessions: {}", e.message));
            }
        } else {
            st.cache = read_json(&st.dir.join("cache.json"), true);
            let _ = remove_if_present(&st.dir.join("cache.json.tmp"));
            if !st.stored.preview {
                st.cache.strip_previews();
                st.cache_dirty = true;
                if let Err(e) = st.persist() {
                    log(&format!("sessions: {}", e.message));
                }
            }
            // Show what the last scan knew until the first new scan ends.
            st.found = st
                .cache
                .files
                .iter()
                .filter_map(|(path, c)| {
                    Some(Found {
                        agent: c.agent,
                        meta: c.meta.clone()?,
                        path: PathBuf::from(path),
                        mtime_ms: c.mtime_ms,
                    })
                })
                .collect();
            st.found
                .sort_by_key(|f| std::cmp::Reverse(pod_discover::last_activity(f)));
        }
    }
    let d = Arc::downgrade(daemon);
    tokio::spawn(async move {
        // First scan shortly after start, then periodically while someone listens.
        let mut first = true;
        loop {
            tokio::time::sleep(if first {
                Duration::from_secs(5)
            } else {
                RESCAN
            })
            .await;
            let Some(daemon) = d.upgrade() else { return };
            let on = state().lock().unwrap().stored.enabled;
            if on && (first || lifecycle_subscribers() > 0) {
                daemon.sessions_rescan().await;
            }
            first = false;
        }
    });
}

pub(super) fn handles(method: &str) -> bool {
    method.starts_with("sessions.")
}

fn not_found(s: &str) -> RpcError {
    RpcError::new(
        sessions_codes::SESSION_NOT_FOUND,
        format!("no discovered session {s:?} (run `pod sessions scan`)"),
    )
}

fn off() -> RpcError {
    RpcError::new(
        sessions_codes::DISCOVERY_OFF,
        "session discovery is off (turn it on with `pod sessions scan --enable`)",
    )
}

/// Unix ms of "now" for staleness.
fn now() -> u64 {
    crate::now_ms()
}

/// Resolve `"<agent>:<id>"` or a unique id prefix to a key.
fn resolve(found: &[Found], s: &str) -> Result<(Agent, String), RpcError> {
    let s = s.trim().to_ascii_lowercase();
    if let Some((a, id)) = s.split_once(':')
        && let Some(agent) = Agent::parse(a)
    {
        return found
            .iter()
            .find(|f| f.agent == agent && f.meta.id == id)
            .map(|f| (f.agent, f.meta.id.clone()))
            .ok_or_else(|| not_found(&s));
    }
    let hits: Vec<&Found> = found
        .iter()
        .filter(|f| !s.is_empty() && f.meta.id.starts_with(&s))
        .collect();
    match hits[..] {
        [one] => Ok((one.agent, one.meta.id.clone())),
        [] => Err(not_found(&s)),
        _ => Err(RpcError::new(
            sessions_codes::SESSION_NOT_FOUND,
            format!("{s:?} matches {} sessions; use <agent>:<id>", hits.len()),
        )),
    }
}

/// Transcript reads (tests prove nothing is read while discovery is off).
#[cfg(test)]
static TRANSCRIPT_READS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The session file to read for `sessions.transcript`: discovery must be on
/// and the session in the scanned list. The path comes from the scan, never
/// from the client.
fn transcript_source(
    st: &State,
    p: &SessionsTranscriptParams,
) -> Result<(Agent, String, PathBuf), RpcError> {
    if !st.stored.enabled {
        return Err(off());
    }
    let (agent, id) = match p.agent {
        Some(a) => (a, p.id.trim().to_ascii_lowercase()),
        None => resolve(&st.found, &p.id)?,
    };
    st.found
        .iter()
        .find(|f| f.agent == agent && f.meta.id == id)
        .map(|f| (agent, id.clone(), f.path.clone()))
        .ok_or_else(|| not_found(&session_key(agent, &id)))
}

/// Read a session's conversation (docs/18 §8). The text is returned to the
/// caller only: never cached, written or logged (the log gets counts).
fn read_session_transcript(
    path: &Path,
    agent: Agent,
    after: Option<u64>,
) -> Result<pod_discover::transcript::TranscriptChunk, RpcError> {
    #[cfg(test)]
    TRANSCRIPT_READS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    pod_discover::transcript::read_transcript(
        agent,
        path,
        after,
        &pod_discover::transcript::TranscriptLimits::default(),
    )
    .map_err(|e| {
        let code = if e.kind() == std::io::ErrorKind::NotFound {
            sessions_codes::SESSION_NOT_FOUND
        } else {
            codes::INTERNAL_ERROR
        };
        RpcError::new(code, format!("cannot read the session record: {e}"))
    })
}

/// The resume program for an agent (`POD_SESSIONS_<AGENT>_EXE` for tests).
pub(super) fn resume_exe(agent: Agent) -> Option<String> {
    let var = match agent {
        Agent::Claude => "POD_SESSIONS_CLAUDE_EXE",
        Agent::Codex => "POD_SESSIONS_CODEX_EXE",
    };
    std::env::var(var).ok().filter(|v| !v.trim().is_empty())
}

impl Daemon {
    /// Persist only identities of commands this daemon actually launched.
    pub(super) fn remember_resume(
        &self,
        info: &TerminalInfo,
        agent: &str,
        session: &str,
    ) -> Result<(), RpcError> {
        let mut reg = self.registry.lock().unwrap();
        let before = reg.resumed_sessions.clone();
        reg.resumed_sessions.insert(
            info.id.clone(),
            ResumeIdentity {
                agent: agent.into(),
                session: session.into(),
                created_ms: info.created_ms,
                pid: info.pid,
                argv: info.argv.clone(),
            },
        );
        if let Err(e) = self.save_registry(&mut reg) {
            reg.resumed_sessions = before;
            return Err(e);
        }
        Ok(())
    }

    fn owned_running(&self) -> Vec<(String, String, SessionRunning)> {
        let terms = self.list();
        let reg = self.registry.lock().unwrap();
        let mut running = Vec::new();
        for t in terms.iter().filter(|t| t.state == TerminalState::Running) {
            let identity = reg
                .tasks
                .iter()
                .find_map(|task| {
                    let s = task.agent_session.as_ref()?;
                    (task.agent_terminal_id() == Some(t.id.as_str())
                        && s.source == "hook"
                        && s.captured_ms >= t.created_ms)
                        .then(|| (s.agent.clone(), s.id.clone()))
                })
                .or_else(|| {
                    reg.resumed_sessions
                        .get(&t.id)
                        .filter(|s| s.matches(t))
                        .map(|s| (s.agent.clone(), s.session.clone()))
                });
            if let (Some((agent, session)), Some(pid)) = (identity, t.pid) {
                running.push((
                    agent,
                    session,
                    SessionRunning {
                        pid,
                        pod_terminal: Some(t.id.clone()),
                        guessed: false,
                    },
                ));
            }
        }
        running
    }

    pub(super) fn check_resume_running(&self, agent: &str, id: &str) -> Result<(), RpcError> {
        let owned = self.owned_running();
        let running = owned
            .iter()
            .find(|(a, s, _)| a == agent && s == id)
            .map(|(_, _, r)| r.clone())
            .or_else(|| {
                state()
                    .lock()
                    .unwrap()
                    .running
                    .iter()
                    .find(|r| {
                        r.agent.is_some_and(|a| a.as_str() == agent)
                            && r.session_id.as_deref() == Some(id)
                    })
                    .map(|r| SessionRunning {
                        pid: r.pid,
                        pod_terminal: r.pod_terminal.clone(),
                        guessed: r.guessed,
                    })
            });
        if let Some(r) = running {
            let mut e = RpcError::new(
                sessions_codes::SESSION_RUNNING,
                match &r.pod_terminal {
                    Some(t) => format!("{agent}:{id} is running in Pod terminal {t}"),
                    None => format!(
                        "{agent}:{id} is running in another app's terminal (pid {}); resume it after it ends",
                        r.pid
                    ),
                },
            );
            e.data = Some(serde_json::json!({"pid": r.pid, "pod_terminal": r.pod_terminal}));
            return Err(e);
        }
        Ok(())
    }

    /// Repositories and task worktrees for cwd matching.
    fn match_inputs(&self) -> MatchInputs {
        let (repos, tasks): (Vec<(String, String)>, TaskInputs) = {
            let reg = self.registry.lock().unwrap();
            (
                reg.repos
                    .iter()
                    .map(|r| (r.name.clone(), r.path.clone()))
                    .collect(),
                reg.tasks
                    .iter()
                    .map(|t| (t.id.clone(), t.repo.clone(), t.worktree.clone()))
                    .collect(),
            )
        };
        (
            repos
                .into_iter()
                .map(|(n, p)| (n, normalized(&p), false))
                .collect(),
            tasks
                .into_iter()
                .map(|(i, r, w)| (i, r, normalized(&w)))
                .collect(),
        )
    }

    /// Build the wire view of one session.
    fn session_view(
        st: &State,
        f: &Found,
        repos: &[(String, String, bool)],
        tasks: &[(String, String, String)],
        cwds: &mut CwdCache,
        owned: &[(String, String, SessionRunning)],
    ) -> DiscoveredSession {
        let key = session_key(f.agent, &f.meta.id);
        let matched = match_session_cwd(&f.meta.cwd, repos, tasks, cwds);
        let running = owned
            .iter()
            .find(|(a, id, _)| a == f.agent.as_str() && id == &f.meta.id)
            .map(|(_, _, r)| r.clone())
            .or_else(|| {
                st.running
                    .iter()
                    .find(|r| {
                        r.agent == Some(f.agent)
                            && r.session_id.as_deref() == Some(f.meta.id.as_str())
                    })
                    .map(|r| SessionRunning {
                        pid: r.pid,
                        pod_terminal: r.pod_terminal.clone(),
                        guessed: r.guessed,
                    })
            });
        let cwd_exists = Path::new(&f.meta.cwd).is_dir();
        let last = pod_discover::last_activity(f);
        let state = match &running {
            Some(r) if r.pod_terminal.is_some() => SessionState::RunningPod,
            Some(_) => SessionState::RunningOther,
            None if !cwd_exists || now().saturating_sub(last) > STALE_AFTER_MS => {
                SessionState::Stale
            }
            None => SessionState::Resumable,
        };
        DiscoveredSession {
            agent: f.agent,
            id: f.meta.id.clone(),
            cwd: f.meta.cwd.clone(),
            title: f.meta.title.clone(),
            preview: if st.stored.preview {
                f.meta.preview.clone()
            } else {
                None
            },
            model: f.meta.model.clone(),
            branch: f.meta.branch.clone(),
            version: f.meta.version.clone(),
            origin: f.meta.origin.clone(),
            started_ms: f.meta.started_ms,
            last_ms: Some(last),
            messages: f.meta.messages,
            state,
            running,
            matched,
            link: st.stored.links.get(&key).cloned(),
            hidden: st.stored.hidden.contains(&key),
            cwd_exists,
            resume_argv: pod_discover::resume::resume_argv(
                f.agent,
                &f.meta.id,
                resume_exe(f.agent).as_deref(),
            )
            .unwrap_or_default(),
            key,
        }
    }

    fn sessions_view(&self, include_hidden: bool) -> SessionsList {
        let (mut repos, tasks) = self.match_inputs();
        add_linked_roots(state().lock().unwrap().stored.enabled, &mut repos);
        let owned = self.owned_running();
        let st = state().lock().unwrap();
        if !st.stored.enabled {
            return SessionsList {
                enabled: false,
                preview: st.stored.preview,
                ..Default::default()
            };
        }
        let mut cwds = CwdCache::new();
        let all: Vec<DiscoveredSession> = st
            .found
            .iter()
            .map(|f| Self::session_view(&st, f, &repos, &tasks, &mut cwds, &owned))
            .collect();
        let hidden = all.iter().filter(|s| s.hidden).count();
        let sessions = all
            .into_iter()
            .filter(|s| include_hidden || !s.hidden)
            .collect();
        let unknown_running = st
            .running
            .iter()
            .filter(|r| {
                r.session_id.is_none()
                    || !st.found.iter().any(|f| {
                        Some(f.agent) == r.agent && Some(&f.meta.id) == r.session_id.as_ref()
                    })
            })
            .map(|r| UnknownRunning {
                agent: r.agent,
                pid: r.pid,
                cwd: r.cwd.clone(),
                pod_terminal: r.pod_terminal.clone(),
            })
            .collect();
        SessionsList {
            enabled: true,
            preview: st.stored.preview,
            scanned_ms: st.scanned_ms,
            truncated: st.truncated,
            sessions,
            hidden,
            unknown_running,
        }
    }

    fn one_view(&self, agent: Agent, id: &str) -> Result<DiscoveredSession, RpcError> {
        let (mut repos, tasks) = self.match_inputs();
        add_linked_roots(state().lock().unwrap().stored.enabled, &mut repos);
        let owned = self.owned_running();
        let st = state().lock().unwrap();
        let f = st
            .found
            .iter()
            .find(|f| f.agent == agent && f.meta.id == id)
            .ok_or_else(|| not_found(id))?;
        Ok(Self::session_view(
            &st,
            f,
            &repos,
            &tasks,
            &mut CwdCache::new(),
            &owned,
        ))
    }

    /// Publish `sessions.changed` when the list or settings changed.
    pub(super) fn sessions_announce(&self) {
        let mut view = self.sessions_view(true);
        view.scanned_ms = None;
        view.sessions.sort_by(|a, b| a.key.cmp(&b.key));
        view.unknown_running.sort_by_key(|r| r.pid);
        let enabled = view.enabled;
        let count = view.sessions.len();
        let owned = self.owned_running();
        let running = if enabled {
            let st = state().lock().unwrap();
            // Keep counting identified processes even when their history is not
            // in the bounded scan; add owned resumes only once during scan lag.
            st.running.iter().filter(|r| r.session_id.is_some()).count()
                + owned
                    .iter()
                    .filter(|(agent, id, _)| {
                        !st.running.iter().any(|r| {
                            r.agent.is_some_and(|a| a.as_str() == agent)
                                && r.session_id.as_deref() == Some(id.as_str())
                        })
                    })
                    .count()
        } else {
            0
        };
        let now = serde_json::json!({"view": view, "running": running});
        let mut st = state().lock().unwrap();
        if st.announced.as_ref() != Some(&now) {
            st.announced = Some(now);
            drop(st);
            publish_sessions(SessionsChangedEvent {
                seq: 0,
                enabled,
                count,
                running,
            });
        }
    }

    /// Scan the stores and processes (low priority, bounded). No-op when off.
    pub(super) async fn sessions_rescan(&self) {
        let _one = scan_lock().lock().await;
        let (preview, mut cache) = {
            let mut st = state().lock().unwrap();
            if !st.stored.enabled {
                return;
            }
            (st.stored.preview, std::mem::take(&mut st.cache))
        };
        // Pod's own terminals: holder and child pids, for de-duplication.
        let pod: Vec<(String, Vec<u32>)> = self
            .list()
            .into_iter()
            .filter(|t| t.state == TerminalState::Running)
            .map(|t| (t.id, t.pid.into_iter().chain(t.holder_pid).collect()))
            .collect();
        let processes = !matches!(
            std::env::var("POD_DISCOVER_PROCESSES").as_deref(),
            Ok("off" | "0")
        );
        let started = std::time::Instant::now();
        let res = tokio::task::spawn_blocking(move || {
            let _bg = Background::begin();
            let mut sources = pod_discover::default_sources();
            let limits = Limits {
                preview,
                ..Limits::default()
            };
            let out = pod_discover::scan(&mut sources, &mut cache, &limits);
            let mut agents = if processes {
                let procs = pod_discover::procs::snapshot();
                let mut a = pod_discover::procs::find_agents(&procs);
                pod_discover::procs::mark_pod_terminals(&mut a, &procs, &pod);
                a
            } else {
                Vec::new()
            };
            pod_discover::procs::attach_sessions(&mut agents, &out.running_ids, &out.sessions);
            (out, agents, cache)
        })
        .await;
        let Ok((out, agents, cache)) = res else {
            log("sessions: scan worker failed");
            return;
        };
        log(&format!(
            "sessions: scan {} ms, {} sessions ({} parsed, {} cached, {} KiB read{}), {} running",
            started.elapsed().as_millis(),
            out.sessions.len(),
            out.parsed,
            out.cached,
            out.bytes_read / 1024,
            if out.truncated { ", truncated" } else { "" },
            agents.len()
        ));
        {
            let mut st = state().lock().unwrap();
            if !st.stored.enabled {
                // Turned off while scanning: forget the result.
                return;
            }
            st.cache = cache;
            if !st.stored.preview {
                st.cache.strip_previews();
            }
            st.found = out.sessions;
            if !st.stored.preview {
                for f in st.found.iter_mut() {
                    f.meta.preview = None;
                }
            }
            st.running = agents;
            st.scanned_ms = Some(crate::now_ms());
            st.truncated = out.truncated;
            st.cache_dirty = true;
            if let Err(e) = st.persist() {
                log(&format!("sessions: after the scan: {}", e.message));
            }
        }
        self.sessions_announce();
    }

    /// Applies at once in memory (off forgets everything read); the disk
    /// follows, and a failure there is the error (security-04).
    fn sessions_settings(&self, p: SessionsSettingsParams) -> Result<(), RpcError> {
        let mut st = state().lock().unwrap();
        if let Some(on) = p.enabled {
            st.stored.enabled = on;
            if !on {
                // Forget everything read from the agents; keep the user's choices.
                st.cache = Cache::default();
                st.found.clear();
                st.running.clear();
                st.scanned_ms = None;
                st.truncated = false;
                st.cache_dirty = true;
            }
        }
        if let Some(pv) = p.preview {
            st.stored.preview = pv;
            if !pv {
                st.cache.strip_previews();
                for f in st.found.iter_mut() {
                    f.meta.preview = None;
                }
                st.cache_dirty = true;
            }
        }
        st.settings_dirty = true;
        st.persist()
    }

    async fn sessions_register(
        &self,
        p: SessionsRegisterParams,
    ) -> Result<DiscoveredSession, RpcError> {
        let (agent, id) = resolve(&state().lock().unwrap().found, &p.session)?;
        let view = self.one_view(agent, &id)?;
        let link = if let Some(task) = p.task.as_deref() {
            let rec = self.task_record(task)?;
            CwdMatch {
                repo: Some(rec.repo),
                task: Some(rec.id),
                worktree: None,
            }
        } else if !view.matched.is_empty() {
            view.matched.clone()
        } else if p.add_repo {
            let cwd = PathBuf::from(&view.cwd);
            let root = tokio::task::spawn_blocking(move || main_checkout(&cwd))
                .await
                .map_err(|e| RpcError::new(codes::INTERNAL_ERROR, e.to_string()))?
                .map_err(|m| RpcError::new(codes::NOT_A_REPO, m))?;
            let taken: Vec<String> = self
                .registry
                .lock()
                .unwrap()
                .repos
                .iter()
                .map(|r| r.name.clone())
                .collect();
            let name = repo_name_for(&root, &taken);
            let info = self
                .repo_add(RepoAddParams {
                    path: root.display().to_string(),
                    name: Some(name),
                })
                .await?;
            // A linked worktree of that repository may be a Pod task: match again.
            let again = self.one_view(agent, &id)?.matched;
            if again.is_empty() {
                CwdMatch {
                    repo: Some(info.name),
                    task: None,
                    worktree: None,
                }
            } else {
                again
            }
        } else {
            return Err(RpcError::new(
                orch_codes::INVALID_STATE,
                format!(
                    "no registered repository holds {}; register it (add_repo)",
                    view.cwd
                ),
            ));
        };
        {
            let mut st = state().lock().unwrap();
            st.stored.links.insert(view.key.clone(), link);
            st.settings_dirty = true;
            st.persist()?;
        }
        log(&format!("sessions: registered {}", view.key));
        self.sessions_announce();
        self.one_view(agent, &id)
    }

    async fn sessions_resume(
        self: Arc<Self>,
        p: SessionsResumeParams,
    ) -> Result<TerminalInfo, RpcError> {
        let _resume = resume_lock().lock().await;
        let (agent, id) = resolve(&state().lock().unwrap().found, &p.session)?;
        let view = self.one_view(agent, &id)?;
        self.check_resume_running(agent.as_str(), &id)?;
        if !view.cwd_exists {
            return Err(RpcError::new(
                orch_codes::INVALID_STATE,
                format!("the session folder {} no longer exists", view.cwd),
            ));
        }
        // The linked (else matching) task, when it still exists.
        let task = view
            .link
            .as_ref()
            .and_then(|l| l.task.clone())
            .or_else(|| view.matched.task.clone())
            .and_then(|t| self.task_record(&t).ok());
        let info = match task {
            // Root alone does not establish primary-agent identity. Keep the
            // managed case, but add other historical sessions as extra terminals.
            Some(rec)
                if crate::git::same_path(Path::new(&rec.worktree), Path::new(&view.cwd))
                    && rec.agent_session.as_ref().map_or_else(
                        || rec.agent.to_string() == agent.as_str(),
                        |s| s.agent == agent.as_str() && s.id == id,
                    )
                    && !self.list().iter().any(|t| {
                        rec.agent_terminal_id() == Some(t.id.as_str())
                            && t.state == TerminalState::Running
                    }) =>
            {
                let r = self
                    .task_resume_locked(
                        TaskResumeParams {
                            task: rec.id.clone(),
                            session: Some(id.clone()),
                            agent: Some(agent.as_str().into()),
                            ..Default::default()
                        },
                        "discovery",
                    )
                    .await?;
                r.terminal.ok_or_else(|| {
                    RpcError::new(codes::INTERNAL_ERROR, "task.resume started no terminal")
                })?
            }
            // Elsewhere (a repository checkout, a sub-folder, an unknown
            // folder): the same resume command in the session's cwd, joined to
            // the task if any. No Codex folder trust is granted here: only
            // Pod-created worktrees are trusted automatically.
            task => {
                let argv =
                    pod_discover::resume::resume_argv(agent, &id, resume_exe(agent).as_deref())
                        .map_err(|m| RpcError::new(codes::INVALID_PARAMS, m))?;
                let info = self
                    .run_in_task(RunParams {
                        argv,
                        cwd: Some(view.cwd.clone()),
                        name: p.name,
                        task: task.map(|t| t.id),
                        ..Default::default()
                    })
                    .await?;
                if let Err(e) = self.remember_resume(&info, agent.as_str(), &id) {
                    let _ = self
                        .rm(RmParams {
                            target: TerminalRef::id(&info.id),
                            force: true,
                        })
                        .await;
                    return Err(e);
                }
                info
            }
        };
        log(&format!("sessions: resumed {} in {}", view.key, info.id));
        self.sessions_announce();
        // Pick the new process up soon (it now runs inside Pod).
        let d = Arc::downgrade(&self);
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            if let Some(d) = d.upgrade() {
                d.sessions_rescan().await;
            }
        });
        Ok(info)
    }

    fn sessions_hide(&self, p: SessionsHideParams) -> Result<DiscoveredSession, RpcError> {
        let (agent, id) = resolve(&state().lock().unwrap().found, &p.session)?;
        {
            let mut st = state().lock().unwrap();
            let key = session_key(agent, &id);
            if p.hidden.unwrap_or(true) {
                st.stored.hidden.insert(key);
            } else {
                st.stored.hidden.remove(&key);
            }
            st.settings_dirty = true;
            st.persist()?;
        }
        self.sessions_announce();
        self.one_view(agent, &id)
    }
}

/// A valid (`[A-Za-z0-9._-]`), unused repository name from a folder name:
/// other characters become `-`, a taken name gets `-2`, `-3`, ...
fn repo_name_for(root: &Path, taken: &[String]) -> String {
    let raw = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut base: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect();
    base = base.trim_matches(|c| c == '-' || c == '.').to_string();
    if base.is_empty() {
        base = "repo".into();
    }
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}

/// The main checkout holding `dir` (for a linked worktree: the repository
/// owning it), for `repo.add`.
fn main_checkout(dir: &Path) -> Result<PathBuf, String> {
    let s = crate::git::run(
        dir,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
            "--show-toplevel",
        ],
    )?;
    let lines: Vec<&str> = s.lines().collect();
    let [common, top] = lines[..] else {
        return Err(format!("{} is not inside a git work tree", dir.display()));
    };
    let common = crate::git::native_path(common);
    if common
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(".git"))
        && let Some(parent) = common.parent()
    {
        return Ok(parent.to_path_buf());
    }
    Ok(crate::git::native_path(top))
}

pub(super) async fn dispatch(
    daemon: Arc<Daemon>,
    method: &str,
    p: Value,
) -> Result<Value, RpcError> {
    // Retry a cleanup or settings write that failed earlier (security-04).
    // A write method reports its own result below; a read only logs.
    {
        let mut st = state().lock().unwrap();
        if (st.settings_dirty || st.cache_dirty)
            && let Err(e) = st.persist()
        {
            log(&format!("sessions: {}", e.message));
        }
    }
    match method {
        SessionsListMethod::NAME => {
            let p: SessionsListParams = params(p)?;
            to_value(daemon.sessions_view(p.include_hidden))
        }
        SessionsScan::NAME => {
            let p: SessionsScanParams = params(p)?;
            if p.enable {
                daemon.sessions_settings(SessionsSettingsParams {
                    enabled: Some(true),
                    preview: None,
                })?;
            }
            if !state().lock().unwrap().stored.enabled {
                return Err(off());
            }
            daemon.sessions_rescan().await;
            to_value(daemon.sessions_view(p.include_hidden))
        }
        SessionsSettings::NAME => {
            let p: SessionsSettingsParams = params(p)?;
            let was = state().lock().unwrap().stored.enabled;
            let turning_on = p.enabled == Some(true) && !was;
            let saved = daemon.sessions_settings(p);
            daemon.sessions_announce();
            saved?;
            if turning_on {
                let d = daemon.clone();
                tokio::spawn(async move { d.sessions_rescan().await });
            }
            to_value(daemon.sessions_view(false))
        }
        SessionsRegister::NAME => {
            if !state().lock().unwrap().stored.enabled {
                return Err(off());
            }
            to_value(daemon.sessions_register(params(p)?).await?)
        }
        SessionsResume::NAME => {
            if !state().lock().unwrap().stored.enabled {
                return Err(off());
            }
            to_value(daemon.sessions_resume(params(p)?).await?)
        }
        SessionsHide::NAME => {
            if !state().lock().unwrap().stored.enabled {
                return Err(off());
            }
            to_value(daemon.sessions_hide(params(p)?)?)
        }
        SessionsTranscriptMethod::NAME => {
            if !state().lock().unwrap().stored.enabled {
                return Err(off());
            }
            let p: SessionsTranscriptParams = params(p)?;
            // Checked and resolved under the lock; read outside it.
            let (agent, id, path) = transcript_source(&state().lock().unwrap(), &p)?;
            let view = daemon.one_view(agent, &id)?;
            let after = p.after;
            let chunk =
                tokio::task::spawn_blocking(move || read_session_transcript(&path, agent, after))
                    .await
                    .map_err(|e| RpcError::new(codes::INTERNAL_ERROR, e.to_string()))??;
            log(&format!(
                "sessions.transcript {}: after={after:?} items={} next={} truncated={} skipped={} reset={}",
                view.key,
                chunk.items.len(),
                chunk.next,
                chunk.truncated,
                chunk.skipped,
                chunk.reset
            ));
            to_value(SessionsTranscript {
                key: view.key,
                agent,
                id,
                items: chunk.items,
                next: chunk.next,
                truncated: chunk.truncated,
                skipped: chunk.skipped,
                reset: chunk.reset,
                state: view.state,
                running: view.running,
                cwd_exists: view.cwd_exists,
            })
        }
        other => Err(RpcError::new(
            codes::METHOD_NOT_FOUND,
            format!("unknown method {other:?}"),
        )),
    }
}

/// Windows background mode (low CPU and I/O priority) for the scanning
/// thread, undone on drop (blocking-pool threads are reused).
struct Background(bool);

impl Background {
    fn begin() -> Background {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Threading::{
                GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
            };
            // SAFETY: pseudo-handle of the calling thread.
            Background(
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) } != 0,
            )
        }
        #[cfg(not(windows))]
        Background(false)
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.0 {
            use windows_sys::Win32::System::Threading::{
                GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END,
            };
            // SAFETY: as above.
            unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linked worktree roots are read only after the `enabled` check: off
    /// reads nothing, on reads each registered (non-linked) repository once.
    #[test]
    fn linked_roots_are_read_only_while_on() {
        let reads = || worktrees::READS.with(|r| r.get());
        let mut repos = vec![
            ("a".to_string(), r"C:\no\such\a".to_string(), false),
            ("b".to_string(), r"C:\no\such\b".to_string(), false),
        ];
        let before = reads();
        add_linked_roots(false, &mut repos);
        assert_eq!(reads(), before, "nothing read while off");
        assert_eq!(repos.len(), 2);
        add_linked_roots(true, &mut repos);
        assert_eq!(reads(), before + 2);
        assert_eq!(repos.len(), 2, "no worktrees: no extra roots");
    }

    /// `sessions.transcript` checks `enabled` and the scanned list before any
    /// read: off reads nothing (even for a listed session), unknown ids read
    /// nothing, and the path is the scanned one.
    #[test]
    fn transcript_is_not_read_while_off_or_unlisted() {
        use std::sync::atomic::Ordering;
        let id = "99999999-2222-4333-8444-555555555555";
        let dir = temp_dir("transcript-gate");
        let path = dir.join(format!("{id}.jsonl"));
        std::fs::write(
            &path,
            "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}
",
        )
        .unwrap();
        let mut st = State::default();
        st.found.push(Found {
            agent: Agent::Claude,
            meta: pod_discover::SessionMeta {
                id: id.into(),
                cwd: dir.display().to_string(),
                ..Default::default()
            },
            path: path.clone(),
            mtime_ms: 0,
        });
        let p = |id: &str| SessionsTranscriptParams {
            agent: Some(Agent::Claude),
            id: id.into(),
            after: None,
        };
        let gated = |st: &State, p: &SessionsTranscriptParams| {
            transcript_source(st, p)
                .and_then(|(a, _, path)| read_session_transcript(&path, a, p.after))
        };
        let before = TRANSCRIPT_READS.load(Ordering::SeqCst);
        st.stored.enabled = false;
        let e = gated(&st, &p(id)).unwrap_err();
        assert_eq!(e.code, sessions_codes::DISCOVERY_OFF);
        assert_eq!(
            TRANSCRIPT_READS.load(Ordering::SeqCst),
            before,
            "off: no read"
        );

        st.stored.enabled = true;
        let e = gated(&st, &p("00000000-2222-4333-8444-555555555555")).unwrap_err();
        assert_eq!(e.code, sessions_codes::SESSION_NOT_FOUND);
        assert_eq!(
            TRANSCRIPT_READS.load(Ordering::SeqCst),
            before,
            "unknown: no read"
        );

        let chunk = gated(&st, &p(id)).unwrap();
        assert_eq!(chunk.items.len(), 1);
        assert_eq!(TRANSCRIPT_READS.load(Ordering::SeqCst), before + 1);
        let by_key = SessionsTranscriptParams {
            agent: None,
            id: format!("claude:{id}"),
            after: None,
        };
        let (_, _, from) = transcript_source(&st, &by_key).unwrap();
        assert_eq!(from, path, "the scanned path");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repo_names_are_valid_and_unique() {
        assert_eq!(
            repo_name_for(Path::new(r"C:\src\live repo"), &[]),
            "live-repo"
        );
        assert_eq!(
            repo_name_for(Path::new(r"C:\src\pod"), &["pod".into(), "pod-2".into()]),
            "pod-3"
        );
        assert_eq!(repo_name_for(Path::new(r"C:\src\한글"), &[]), "repo");
        assert_eq!(repo_name_for(Path::new(r"C:\src\.x."), &[]), "x");
    }

    /// A session cwd recorded through an 8.3 short name (GitHub runners'
    /// `RUNNER~1`) matches the repository and task registered in the long
    /// spelling, and a registry written in the short spelling (older state)
    /// still matches a long cwd.
    #[test]
    fn session_cwds_match_in_any_spelling() {
        let t = std::env::temp_dir().join(format!("podd-disc-short-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("LongRepoFolder").join("sub")).unwrap();
        std::fs::create_dir_all(t.join("LongTaskFolder")).unwrap();
        let repo = crate::git::normalize(&t.join("LongRepoFolder"));
        let wt = crate::git::normalize(&t.join("LongTaskFolder"));
        let (Some(short_repo), Some(short_wt)) = (
            crate::git::short_spelling(&repo),
            crate::git::short_spelling(&wt),
        ) else {
            eprintln!("skipped: no 8.3 short names on this volume");
            let _ = std::fs::remove_dir_all(&t);
            return;
        };
        let s = |p: &Path| p.display().to_string();
        let mut cwds = CwdCache::new();
        // Registered long (as Pod records them now), cwd short.
        let repos = vec![("demo".to_string(), normalized(&s(&repo)), false)];
        let tasks = vec![(
            "demo/t".to_string(),
            "demo".to_string(),
            normalized(&s(&wt)),
        )];
        let m = match_session_cwd(&s(&short_repo.join("sub")), &repos, &tasks, &mut cwds);
        assert_eq!((m.repo.as_deref(), m.task), (Some("demo"), None));
        let m = match_session_cwd(&s(&short_wt), &repos, &tasks, &mut cwds);
        assert_eq!(m.task.as_deref(), Some("demo/t"));
        // Registered short (older state), cwd long.
        let repos = vec![("demo".to_string(), normalized(&s(&short_repo)), false)];
        let m = match_session_cwd(&s(&repo.join("sub")), &repos, &[], &mut cwds);
        assert_eq!(m.repo.as_deref(), Some("demo"));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn resolves_keys_and_prefixes() {
        let f = |agent, id: &str| Found {
            agent,
            meta: pod_discover::SessionMeta {
                id: id.into(),
                ..Default::default()
            },
            path: PathBuf::new(),
            mtime_ms: 0,
        };
        let found = [
            f(Agent::Claude, "aaaa-1"),
            f(Agent::Codex, "aaaa-2"),
            f(Agent::Codex, "bbbb"),
        ];
        assert_eq!(
            resolve(&found, "codex:aaaa-2").unwrap(),
            (Agent::Codex, "aaaa-2".to_string())
        );
        assert_eq!(
            resolve(&found, " BBB ").unwrap(),
            (Agent::Codex, "bbbb".to_string())
        );
        assert!(resolve(&found, "aaaa").is_err(), "ambiguous");
        assert!(resolve(&found, "").is_err());
        assert!(resolve(&found, "claude:bbbb").is_err());
    }

    fn temp_dir(tag: &str) -> PathBuf {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!(
            "podd-disc-{tag}-{}-{}-{seq}",
            std::process::id(),
            crate::now_ms()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    fn pinned_stored() -> Stored {
        let mut s = Stored {
            enabled: true,
            preview: false,
            ..Stored::default()
        };
        s.hidden.insert("codex:bbbb".into());
        s.hidden.insert("claude:aaaa".into());
        s.links.insert(
            "claude:aaaa".into(),
            CwdMatch {
                repo: Some("demo".into()),
                task: Some("demo/t".into()),
                worktree: None,
            },
        );
        s.links.insert("codex:bbbb".into(), CwdMatch::default());
        s
    }

    /// `sessions.json`'s bytes (pretty, two-space indent, no trailing
    /// newline) and the temporary names `sessions.json.tmp` /
    /// `cache.json.tmp`, pinned before the storage primitive took over the
    /// write (docs/20-refactor/libs.md L2).
    #[test]
    fn write_json_bytes_and_temporary_names_are_pinned() {
        let d = temp_dir("pin");
        let st = State {
            dir: d.join("sessions"),
            stored: pinned_stored(),
            ..State::default()
        };
        // A missing parent is created.
        st.save_settings().unwrap();
        let golden = r#"{
  "version": 1,
  "enabled": true,
  "preview": false,
  "hidden": [
    "claude:aaaa",
    "codex:bbbb"
  ],
  "links": {
    "claude:aaaa": {
      "repo": "demo",
      "task": "demo/t"
    },
    "codex:bbbb": {}
  }
}"#;
        let settings = st.dir.join("sessions.json");
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), golden);
        assert_eq!(names(&st.dir), ["sessions.json"]);
        // Stale temporary files from a crash are the ones written and renamed.
        std::fs::write(st.dir.join("sessions.json.tmp"), b"stale").unwrap();
        std::fs::write(st.dir.join("cache.json.tmp"), b"stale summary").unwrap();
        st.save_settings().unwrap();
        st.save_cache().unwrap();
        assert_eq!(names(&st.dir), ["cache.json", "sessions.json"]);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), golden);
        assert_eq!(
            std::fs::read(st.dir.join("cache.json")).unwrap(),
            serde_json::to_vec_pretty(&Cache::default()).unwrap()
        );
        let back: Stored = read_json(&settings, false);
        assert_eq!(serde_json::to_string_pretty(&back).unwrap(), golden);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A failed write removes its temporary file (it may hold session
    /// summaries), also a stale one when serializing fails; the error names
    /// the destination (the directory when it cannot be created) and the
    /// cause, as before the storage primitive.
    #[test]
    fn failed_writes_remove_the_summary_temporary_file() {
        let d = temp_dir("fail");
        // The rename fails (the destination is a non-empty directory).
        let p = d.join("cache.json");
        std::fs::create_dir_all(p.join("inner")).unwrap();
        let e = write_json(&p, &pinned_stored()).unwrap_err();
        let probe = d.join("probe.tmp");
        std::fs::write(&probe, b"x").unwrap();
        let os = std::fs::rename(&probe, &p).unwrap_err();
        std::fs::remove_file(&probe).unwrap();
        assert_eq!(e, format!("{}: {os}", p.display()));
        assert!(p.join("inner").is_dir());
        assert_eq!(names(&d), ["cache.json"]);

        // Serializing fails: nothing is written and a stale temporary file
        // is removed all the same.
        let p = d.join("map.json");
        std::fs::write(d.join("map.json.tmp"), b"stale summary").unwrap();
        let mut bad = BTreeMap::new();
        bad.insert((1u8, 2u8), 3u8);
        assert_eq!(
            write_json(&p, &bad).unwrap_err(),
            format!("{}: key must be a string", p.display())
        );
        assert_eq!(names(&d), ["cache.json"]);

        // The temporary file cannot be written (a directory holds its name):
        // the destination keeps its old bytes.
        let p = d.join("sessions.json");
        std::fs::write(&p, b"old").unwrap();
        std::fs::create_dir(d.join("sessions.json.tmp")).unwrap();
        let e = write_json(&p, &pinned_stored()).unwrap_err();
        let os = std::fs::write(d.join("sessions.json.tmp"), b"x").unwrap_err();
        assert_eq!(e, format!("{}: {os}", p.display()));
        assert_eq!(std::fs::read(&p).unwrap(), b"old");
        assert!(d.join("sessions.json.tmp").is_dir());

        // The parent cannot be created (a file holds its name).
        let file = d.join("file");
        std::fs::write(&file, b"f").unwrap();
        let os = std::fs::create_dir_all(&file).unwrap_err();
        assert_eq!(
            write_json(&file.join("sessions.json"), &pinned_stored()).unwrap_err(),
            format!("{}: {os}", file.display())
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"f");
        let _ = std::fs::remove_dir_all(&d);
    }
}
