//! Session discovery through the daemon (docs/18): opt-in, list/scan,
//! register (with repository registration), resume with a fake agent
//! executable, hide, preview and off settings, `sessions.changed`.
//! Synthetic agent stores only; process scanning is off (harness).

mod common;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::*;
use pod_test_support::git::git_ok;
use podd::client::SubscribeEvent;
use podd::protocol::*;

const LIVE: &str = "44444444-2222-4333-8444-555555555555";
const DEMO: &str = "11111111-2222-4333-8444-555555555555";

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// Fixture stores plus one fresh Claude session whose cwd is `cwd`.
fn stores(root: &Path, cwd: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("pod-discover")
        .join("tests")
        .join("fixtures");
    copy_dir(&fixtures, root);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let ts = rfc3339(now);
    let dir = root.join("claude").join("projects").join("live");
    std::fs::create_dir_all(&dir).unwrap();
    let line = format!(
        r#"{{"type":"user","sessionId":"{LIVE}","cwd":{},"gitBranch":"main","timestamp":"{ts}","message":{{"role":"user","content":"Synthetic prompt for the live session"}}}}"#,
        json_str(&cwd.display().to_string())
    );
    std::fs::write(dir.join(format!("{LIVE}.jsonl")), format!("{line}\n")).unwrap();
}

fn rfc3339(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    // civil_from_days (H. Hinnant).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[test]
fn discovery_end_to_end() {
    let scratch = std::env::temp_dir().join(unique("sessions"));
    // An unregistered repository; the live session ran in a sub-folder.
    let repo = scratch.join("live repo");
    let work = repo.join("sub dir");
    std::fs::create_dir_all(&work).unwrap();
    git_ok(&repo, &["init", "-q", "-b", "main"]);
    let store = scratch.join("stores");
    stores(&store, &work);
    // Fake agent: prints its arguments, never a real Claude/Codex.
    let fake = fixture_bin("examples/resume-agent.exe");
    let claude_dir = store.join("claude");
    let codex_dir = store.join("codex");
    let d = Daemon::start_env(
        "sessions",
        &[
            ("POD_DISCOVER_CLAUDE_DIR", claude_dir.to_str().unwrap()),
            ("POD_DISCOVER_CODEX_DIR", codex_dir.to_str().unwrap()),
            ("POD_SESSIONS_CLAUDE_EXE", fake.to_str().unwrap()),
        ],
    );
    let mut c = d.client();

    // Off by default: nothing listed, actions refused.
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert!(!l.enabled && l.sessions.is_empty());
    assert_eq!(
        rpc_code(c.call::<SessionsScan>(&SessionsScanParams::default())),
        sessions_codes::DISCOVERY_OFF
    );
    assert_eq!(
        rpc_code(c.call::<SessionsResume>(&SessionsResumeParams {
            session: LIVE.into(),
            name: None
        })),
        sessions_codes::DISCOVERY_OFF
    );
    assert!(
        !d.state_dir.join("sessions").join("cache.json").exists(),
        "nothing read while off"
    );

    // Events for lifecycle subscribers.
    let (_, mut stream) = d
        .client()
        .subscribe_status(&StatusSubscribeParams {
            lifecycle: true,
            ..Default::default()
        })
        .unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(Some(ev)) = stream.next_any() {
            if let SubscribeEvent::SessionsChanged(e) = ev
                && tx.send(*e).is_err()
            {
                break;
            }
        }
    });

    // Turn on and scan.
    let l = c
        .call::<SessionsScan>(&SessionsScanParams {
            enable: true,
            include_hidden: false,
        })
        .unwrap();
    assert!(l.enabled && l.preview);
    assert!(l.scanned_ms.is_some());
    let keys: Vec<&str> = l.sessions.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(l.sessions.len(), 6, "{keys:?}");
    assert_eq!(l.sessions[0].id, LIVE, "newest first");
    let live = &l.sessions[0];
    assert_eq!(live.state, SessionState::Resumable);
    assert!(live.matched.is_empty(), "repository not registered yet");
    assert_eq!(
        live.preview.as_deref(),
        Some("Synthetic prompt for the live session")
    );
    assert_eq!(
        live.resume_argv,
        [fake.display().to_string(), "--resume".into(), LIVE.into()]
    );
    let demo = l.sessions.iter().find(|s| s.id == DEMO).unwrap();
    assert_eq!(
        demo.state,
        SessionState::Stale,
        "C:\\src\\demo does not exist"
    );
    assert!(!demo.cwd_exists);
    let deadline = Instant::now() + Duration::from_secs(20);
    let ev = loop {
        let ev = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("sessions.changed");
        if ev.enabled && ev.count == 6 {
            break ev;
        }
    };
    assert_eq!(ev.running, 0);

    // Same count, different content must refresh subscribers. A scan with
    // genuinely identical content (including settings) must stay quiet.
    c.call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(250)).is_err());
    let live_path = claude_dir
        .join("projects/live")
        .join(format!("{LIVE}.jsonl"));
    let mut content = std::fs::read_to_string(&live_path).unwrap();
    content.push_str(&format!("{{\"type\":\"ai-title\",\"aiTitle\":\"Changed title\",\"sessionId\":\"{LIVE}\",\"timestamp\":\"2099-01-01T00:00:00.000Z\"}}\n"));
    std::fs::write(&live_path, content).unwrap();
    let updated = c
        .call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    let changed = updated.sessions.iter().find(|s| s.id == LIVE).unwrap();
    assert_eq!(changed.title.as_deref(), Some("Changed title"));
    assert_ne!(changed.last_ms, live.last_ms);
    let event = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("same-count metadata notification");
    assert_eq!((event.count, event.running), (ev.count, ev.running));
    c.call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    c.call::<SessionsSettings>(&SessionsSettingsParams {
        enabled: Some(true),
        preview: Some(true),
    })
    .unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(250)).is_err());

    // Register: unknown repository -> refused without add_repo, then registered.
    assert_eq!(
        rpc_code(c.call::<SessionsRegister>(&SessionsRegisterParams {
            session: LIVE.into(),
            ..Default::default()
        })),
        orch_codes::INVALID_STATE
    );
    let s = c
        .call::<SessionsRegister>(&SessionsRegisterParams {
            session: "4444".into(),
            task: None,
            add_repo: true,
        })
        .unwrap();
    let repos = c.call::<RepoList>(&Empty {}).unwrap().repos;
    assert_eq!(repos.len(), 1);
    assert!(
        PathBuf::from(&repos[0].path).ends_with("live repo"),
        "{}",
        repos[0].path
    );
    assert_eq!(s.matched.repo.as_deref(), Some(repos[0].name.as_str()));
    assert_eq!(
        s.link.as_ref().unwrap().repo.as_deref(),
        Some(repos[0].name.as_str())
    );

    // Resume: the agent's own command in the session's cwd (fake executable).
    let t = c
        .call::<SessionsResume>(&SessionsResumeParams {
            session: format!("claude:{LIVE}"),
            name: Some("resumed".into()),
        })
        .unwrap();
    assert_eq!(PathBuf::from(&t.cwd), work);
    wait_output(&mut c, &t.id, &format!("FAKE-RESUME --resume {LIVE}"));
    // A session whose folder is gone cannot be resumed.
    assert_eq!(
        rpc_code(c.call::<SessionsResume>(&SessionsResumeParams {
            session: DEMO.into(),
            name: None
        })),
        orch_codes::INVALID_STATE
    );
    // Ambiguous or unknown keys.
    assert_eq!(
        rpc_code(c.call::<SessionsHide>(&SessionsHideParams {
            session: "codex:nope".into(),
            hidden: None
        })),
        sessions_codes::SESSION_NOT_FOUND
    );

    // Hide / show.
    let h = c
        .call::<SessionsHide>(&SessionsHideParams {
            session: DEMO.into(),
            hidden: None,
        })
        .unwrap();
    assert!(h.hidden);
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert_eq!((l.sessions.len(), l.hidden), (5, 1));
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams {
            include_hidden: true,
        })
        .unwrap();
    assert_eq!(l.sessions.len(), 6);

    // Previews off: gone from the list and from the stored cache.
    let cache = d.state_dir.join("sessions").join("cache.json");
    assert!(
        std::fs::read_to_string(&cache)
            .unwrap()
            .contains("Synthetic prompt")
    );
    let l = c
        .call::<SessionsSettings>(&SessionsSettingsParams {
            enabled: None,
            preview: Some(false),
        })
        .unwrap();
    assert!(!l.preview && l.sessions.iter().all(|s| s.preview.is_none()));
    assert!(
        !std::fs::read_to_string(&cache)
            .unwrap()
            .contains("Synthetic prompt")
    );
    let l = c
        .call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    assert!(
        l.sessions.iter().all(|s| s.preview.is_none()),
        "a rescan keeps previews off"
    );

    // The agents' files were only read.
    let after = std::fs::read_to_string(
        claude_dir
            .join("projects")
            .join("live")
            .join(format!("{LIVE}.jsonl")),
    )
    .unwrap();
    assert!(
        after.contains("Synthetic prompt for the live session")
            && after.contains("Changed title")
            && after.lines().count() == 2
    );

    // Root cwd associates a separate historical session with the shell task,
    // preserving its primary terminal and old history.
    git_ok(
        &repo,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    );
    let repo_name = c.call::<RepoList>(&Empty {}).unwrap().repos[0].name.clone();
    let task = c
        .call::<TaskCreate>(&TaskCreateParams {
            repo: repo_name.clone(),
            name: "disc".into(),
            agent: Some(AgentSpec::Argv {
                argv: vec![fake.display().to_string()],
            }),
            ..Default::default()
        })
        .unwrap();
    for t in &task.terminals {
        let _ = c.call::<TerminalKill>(&TerminalRef::id(&t.id));
    }
    const IN_TASK: &str = "77777777-2222-4333-8444-555555555555";
    let line = format!(
        r#"{{"type":"user","sessionId":"{IN_TASK}","cwd":{},"timestamp":"{}","message":{{"role":"user","content":"In the task worktree"}}}}"#,
        json_str(&task.worktree),
        rfc3339(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
        )
    );
    std::fs::write(
        claude_dir
            .join("projects")
            .join("live")
            .join(format!("{IN_TASK}.jsonl")),
        format!("{line}\n"),
    )
    .unwrap();
    let l = c
        .call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    let s = l.sessions.iter().find(|s| s.id == IN_TASK).expect("found");
    assert_eq!(s.matched.task.as_deref(), Some(task.id.as_str()));
    let t = c
        .call::<SessionsResume>(&SessionsResumeParams {
            session: IN_TASK.into(),
            name: None,
        })
        .unwrap();
    assert_eq!(
        t.argv,
        [
            fake.display().to_string(),
            "--resume".into(),
            IN_TASK.into()
        ],
        "explicit fixture executable also at task root"
    );
    wait_output(&mut c, &t.id, &format!("FAKE-RESUME --resume {IN_TASK}"));
    let shown = c
        .call::<TaskShow>(&TaskRef {
            task: task.id.clone(),
        })
        .unwrap();
    assert_eq!(shown.agent_terminal, task.agent_terminal);
    assert!(shown.agent_session.is_none());
    assert!(
        shown
            .terminals
            .iter()
            .any(|old| old.id == task.terminals[0].id)
    );
    assert!(shown.terminals.iter().any(|extra| extra.id == t.id));

    // Off: forgets what was read, keeps the user's choices.
    let l = c
        .call::<SessionsSettings>(&SessionsSettingsParams {
            enabled: Some(false),
            preview: None,
        })
        .unwrap();
    assert!(!l.enabled && l.sessions.is_empty());
    assert!(!cache.exists());
    let stored =
        std::fs::read_to_string(d.state_dir.join("sessions").join("sessions.json")).unwrap();
    assert!(
        stored.contains(&format!("claude:{DEMO}")),
        "hidden flag kept"
    );

    drop(c);
    drop(d);
    let _ = std::fs::remove_dir_all(&scratch);
}

fn rpc_error(e: podd::client::ClientError) -> RpcError {
    match e {
        podd::client::ClientError::Rpc(e) => e,
        other => panic!("expected an RPC error, got {other:?}"),
    }
}

/// Opens `path` with no sharing (an injected disk failure: writes, renames
/// and deletes of it fail until the handle drops).
fn lock(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path)
        .unwrap()
}

/// security-04 / orch-05: when the disk cannot follow, "previews off" and
/// "off" are errors that name what is left, never a silent success; memory
/// is private at once, and the cleanup is retried on the next call and on
/// restart. Leftover temporary and corrupt cache files are deleted too.
#[test]
fn discovery_off_and_preview_off_report_disk_failures() {
    let scratch = std::env::temp_dir().join(unique("sessions-persist"));
    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let store = scratch.join("stores");
    stores(&store, &work);
    let (claude_dir, codex_dir) = (store.join("claude"), store.join("codex"));
    let env = [
        ("POD_DISCOVER_CLAUDE_DIR", claude_dir.to_str().unwrap()),
        ("POD_DISCOVER_CODEX_DIR", codex_dir.to_str().unwrap()),
    ];
    let d = Daemon::start_env("sessions-persist", &env);
    let mut c = d.client();
    let dir = d.state_dir.join("sessions");
    let cache = dir.join("cache.json");
    c.call::<SessionsScan>(&SessionsScanParams {
        enable: true,
        include_hidden: false,
    })
    .unwrap();
    assert!(
        std::fs::read_to_string(&cache)
            .unwrap()
            .contains("Synthetic prompt")
    );

    // Previews off while cache.json cannot be replaced.
    let held = lock(&cache);
    let e = rpc_error(
        c.call::<SessionsSettings>(&SessionsSettingsParams {
            enabled: None,
            preview: Some(false),
        })
        .unwrap_err(),
    );
    assert_eq!(e.code, sessions_codes::PERSIST_FAILED, "{e:?}");
    assert!(
        e.data.as_ref().unwrap()["paths"]
            .to_string()
            .contains("cache.json"),
        "{e:?}"
    );
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert!(
        !l.preview && !l.sessions.is_empty() && l.sessions.iter().all(|s| s.preview.is_none()),
        "memory is private at once"
    );
    assert!(
        !dir.join("cache.json.tmp").exists(),
        "a failed write leaves no temporary copy"
    );

    // Off while it is still locked; leftovers of older versions as well.
    std::fs::write(dir.join("cache.corrupt-1.json"), "Synthetic prompt").unwrap();
    let e = rpc_error(
        c.call::<SessionsSettings>(&SessionsSettingsParams {
            enabled: Some(false),
            preview: None,
        })
        .unwrap_err(),
    );
    assert_eq!(e.code, sessions_codes::PERSIST_FAILED, "{e:?}");
    assert!(e.message.contains("cache.json"), "{}", e.message);
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert!(!l.enabled && l.sessions.is_empty());
    assert!(cache.exists() && !dir.join("cache.corrupt-1.json").exists());

    // The disk is back: the next call finishes the cleanup.
    drop(held);
    c.call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert!(!cache.exists(), "deleted on retry");

    // A settings write that fails is an error too; the retry saves it and a
    // restart sees it.
    let settings = dir.join("sessions.json");
    let held = lock(&settings);
    let e = rpc_error(
        c.call::<SessionsSettings>(&SessionsSettingsParams {
            enabled: None,
            preview: Some(true),
        })
        .unwrap_err(),
    );
    assert_eq!(e.code, sessions_codes::PERSIST_FAILED);
    assert!(e.message.contains("sessions.json"), "{}", e.message);
    drop(held);
    c.call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    drop(c);
    let (pipe, state_dir) = d.stop(false);
    // A stray cache while off (an "off" whose cleanup never finished) goes at start.
    std::fs::write(&cache, "{}").unwrap();
    let d = Daemon::start_full(pipe, state_dir, &[], &env);
    let mut c = d.client();
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert!(!l.enabled && l.preview, "off and previews on, as saved");
    assert!(!cache.exists(), "no cache while off after a restart");
    drop(c);
    drop(d);
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Writes a fresh Claude session `id` whose cwd is `cwd`.
fn write_session(claude_dir: &Path, id: &str, cwd: &Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let line = format!(
        r#"{{"type":"user","sessionId":"{id}","cwd":{},"gitBranch":"feat","timestamp":"{}","message":{{"role":"user","content":"Synthetic linked worktree prompt"}}}}"#,
        json_str(&cwd.display().to_string()),
        rfc3339(now)
    );
    let dir = claude_dir.join("projects").join("live");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{id}.jsonl")), format!("{line}\n")).unwrap();
}

fn commit_empty(repo: &Path) {
    git_ok(
        repo,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    );
}

/// A session in a linked Git worktree of a registered repository, even one
/// outside the repository's folder (an Orca worktree), belongs to that
/// repository and names the worktree root. Prefix-only paths, Pod task
/// worktrees and repositories whose worktree list cannot be read keep their
/// results.
#[test]
fn discovery_links_sessions_in_linked_worktrees() {
    const FEAT: &str = "88888888-2222-4333-8444-555555555555";
    const FEAT_OLD: &str = "99999999-2222-4333-8444-555555555555";
    const IN_TASK: &str = "aaaaaaaa-2222-4333-8444-555555555555";
    let scratch = std::env::temp_dir().join(unique("sessions-linked"));
    let repo = scratch.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git_ok(&repo, &["init", "-q", "-b", "main"]);
    commit_empty(&repo);
    let outside = scratch.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let feat = outside.join("feat");
    git_ok(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "feat",
            feat.to_str().unwrap(),
        ],
    );
    std::fs::create_dir_all(feat.join("sub")).unwrap();
    let feat_old = outside.join("feat-old");
    std::fs::create_dir_all(&feat_old).unwrap();
    // A second repository whose worktree list cannot be read.
    let other = scratch.join("other");
    std::fs::create_dir_all(&other).unwrap();
    git_ok(&other, &["init", "-q", "-b", "main"]);
    commit_empty(&other);
    std::fs::write(other.join(".git").join("worktrees"), "not a folder").unwrap();

    let store = scratch.join("stores");
    stores(&store, &other.join("x"));
    let claude_dir = store.join("claude");
    let codex_dir = store.join("codex");
    write_session(&claude_dir, FEAT, &feat.join("sub"));
    write_session(&claude_dir, FEAT_OLD, &feat_old);
    let fake = fixture_bin("examples/resume-agent.exe");
    let d = Daemon::start_env(
        "sessions-linked",
        &[
            ("POD_DISCOVER_CLAUDE_DIR", claude_dir.to_str().unwrap()),
            ("POD_DISCOVER_CODEX_DIR", codex_dir.to_str().unwrap()),
            ("POD_SESSIONS_CLAUDE_EXE", fake.to_str().unwrap()),
        ],
    );
    let mut c = d.client();
    for (path, name) in [(&repo, "repo"), (&other, "other")] {
        c.call::<RepoAdd>(&RepoAddParams {
            path: path.display().to_string(),
            name: Some(name.into()),
        })
        .unwrap();
    }
    // Off: nothing listed.
    let l = c
        .call::<SessionsListMethod>(&SessionsListParams::default())
        .unwrap();
    assert!(!l.enabled && l.sessions.is_empty());

    let l = c
        .call::<SessionsScan>(&SessionsScanParams {
            enable: true,
            include_hidden: false,
        })
        .unwrap();
    let find = |l: &SessionsList, id: &str| {
        l.sessions
            .iter()
            .find(|s| s.id == id)
            .unwrap_or_else(|| panic!("{id} listed"))
            .clone()
    };
    let s = find(&l, FEAT);
    assert_eq!(s.matched.repo.as_deref(), Some("repo"), "{:?}", s.matched);
    assert!(s.matched.task.is_none());
    let wt = s.matched.worktree.as_deref().expect("worktree root");
    assert!(PathBuf::from(wt).ends_with("feat"), "{wt}");
    assert!(s.cwd_exists);
    let old = find(&l, FEAT_OLD);
    assert!(old.matched.is_empty(), "prefix only: {:?}", old.matched);
    assert!(old.matched.worktree.is_none());
    // The other repository still matches its own checkout.
    let live = find(&l, LIVE);
    assert_eq!(live.matched.repo.as_deref(), Some("other"));
    assert!(live.matched.worktree.is_none());

    // A Pod task worktree (also a linked worktree) still matches the task.
    let task = c
        .call::<TaskCreate>(&TaskCreateParams {
            repo: "repo".into(),
            name: "linked".into(),
            agent: Some(AgentSpec::Argv {
                argv: vec![fake.display().to_string()],
            }),
            ..Default::default()
        })
        .unwrap();
    for t in &task.terminals {
        let _ = c.call::<TerminalKill>(&TerminalRef::id(&t.id));
    }
    write_session(&claude_dir, IN_TASK, Path::new(&task.worktree));
    let l = c
        .call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    let in_task = find(&l, IN_TASK);
    assert_eq!(in_task.matched.task.as_deref(), Some(task.id.as_str()));
    assert_eq!(in_task.matched.repo.as_deref(), Some("repo"));
    assert!(in_task.matched.worktree.is_none(), "{:?}", in_task.matched);

    // The worktree folder is deleted but not pruned: still attributed, and
    // the session reports that its folder is gone.
    std::fs::remove_dir_all(&feat).unwrap();
    let l = c
        .call::<SessionsScan>(&SessionsScanParams::default())
        .unwrap();
    let s = find(&l, FEAT);
    assert_eq!(s.matched.repo.as_deref(), Some("repo"));
    assert!(s.matched.worktree.is_some());
    assert!(!s.cwd_exists);

    // Off again: nothing listed.
    let l = c
        .call::<SessionsSettings>(&SessionsSettingsParams {
            enabled: Some(false),
            preview: None,
        })
        .unwrap();
    assert!(!l.enabled && l.sessions.is_empty());

    drop(c);
    drop(d);
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Every file under `dir` (recursively).
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(files_under(&p));
        } else {
            out.push(p);
        }
    }
    out
}

fn claude_line(kind: &str, id: &str, cwd: &Path, text: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!(
        r#"{{"type":"{kind}","sessionId":"{id}","cwd":{},"timestamp":"{}","message":{{"role":"{}","content":{}}}}}"#,
        json_str(&cwd.display().to_string()),
        rfc3339(now),
        if kind == "user" { "user" } else { "assistant" },
        json_str(text)
    ) + "\n"
}

/// docs/18 §8: `sessions.transcript` reads a listed session's conversation
/// only on request and only while discovery is on, returns only lines added
/// after the cursor, resets when the file is replaced, and never writes the
/// text into the daemon's state.
#[test]
fn transcript_rpc_reads_on_demand_and_never_persists() {
    const TX: &str = "99999999-2222-4333-8444-555555555555";
    const MARKER: &str = "TRANSCRIPT-MARKER-7f3c1a";
    let scratch = std::env::temp_dir().join(unique("sessions-transcript"));
    let work = scratch.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let store = scratch.join("stores");
    stores(&store, &work);
    let (claude_dir, codex_dir) = (store.join("claude"), store.join("codex"));
    let file = claude_dir
        .join("projects")
        .join("live")
        .join(format!("{TX}.jsonl"));
    // The first prompt is the list preview (stored by design); the marker is
    // only in conversation text that just this RPC reads.
    let first = claude_line("user", TX, &work, "first prompt")
        + &claude_line("assistant", TX, &work, &format!("first answer {MARKER}"));
    std::fs::write(&file, &first).unwrap();
    let d = Daemon::start_env(
        "sessions-transcript",
        &[
            ("POD_DISCOVER_CLAUDE_DIR", claude_dir.to_str().unwrap()),
            ("POD_DISCOVER_CODEX_DIR", codex_dir.to_str().unwrap()),
        ],
    );
    let mut c = d.client();
    let req = |after: Option<u64>| SessionsTranscriptParams {
        agent: Some(DiscoveredAgent::Claude),
        id: TX.into(),
        after,
    };

    // Off: refused before anything is read.
    assert_eq!(
        rpc_code(c.call::<SessionsTranscriptMethod>(&req(None))),
        sessions_codes::DISCOVERY_OFF
    );

    c.call::<SessionsScan>(&SessionsScanParams {
        enable: true,
        include_hidden: false,
    })
    .unwrap();
    let t = c.call::<SessionsTranscriptMethod>(&req(None)).unwrap();
    assert_eq!(t.key, format!("claude:{TX}"));
    assert_eq!(t.items.len(), 2, "{:?}", t.items);
    assert_eq!(t.items[0].role, TranscriptRole::User);
    assert_eq!(t.items[1].role, TranscriptRole::Agent);
    assert!(t.items[1].text.contains(MARKER));
    assert!(!t.truncated && !t.reset);
    assert_eq!(t.next, first.len() as u64);
    assert!(t.cwd_exists);
    assert!(t.running.is_none());

    // Appended lines: only those come back after the cursor.
    let more = claude_line("user", TX, &work, "second prompt")
        + &claude_line("assistant", TX, &work, "second answer");
    {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&file)
            .unwrap();
        f.write_all(more.as_bytes()).unwrap();
    }
    let t2 = c
        .call::<SessionsTranscriptMethod>(&req(Some(t.next)))
        .unwrap();
    let texts: Vec<&str> = t2.items.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(texts, ["second prompt", "second answer"]);
    assert_eq!(t2.next, (first.len() + more.len()) as u64);

    // A key or id prefix works without `agent`, like the other methods.
    let by_key = c
        .call::<SessionsTranscriptMethod>(&SessionsTranscriptParams {
            agent: None,
            id: format!("claude:{TX}"),
            after: Some(t2.next),
        })
        .unwrap();
    assert!(by_key.items.is_empty() && !by_key.reset);

    // Replaced by shorter content: reset.
    std::fs::write(&file, claude_line("user", TX, &work, "new")).unwrap();
    let t3 = c
        .call::<SessionsTranscriptMethod>(&req(Some(t2.next)))
        .unwrap();
    assert!(t3.reset && t3.items.is_empty());

    // Unknown session: not found.
    assert_eq!(
        rpc_code(
            c.call::<SessionsTranscriptMethod>(&SessionsTranscriptParams {
                agent: Some(DiscoveredAgent::Claude),
                id: "00000000-2222-4333-8444-555555555555".into(),
                after: None,
            })
        ),
        sessions_codes::SESSION_NOT_FOUND
    );

    // Nothing of the conversation is in the daemon's state.
    let leaked: Vec<PathBuf> = files_under(&d.state_dir)
        .into_iter()
        .filter(|p| {
            std::fs::read(p)
                .map(|b| String::from_utf8_lossy(&b).contains(MARKER))
                .unwrap_or(false)
        })
        .collect();
    assert!(leaked.is_empty(), "transcript text on disk: {leaked:?}");
    assert!(
        d.state_dir.join("sessions").join("cache.json").exists(),
        "the scan cache was written (the check above looked at it)"
    );

    // Off again: refused.
    c.call::<SessionsSettings>(&SessionsSettingsParams {
        enabled: Some(false),
        preview: None,
    })
    .unwrap();
    assert_eq!(
        rpc_code(c.call::<SessionsTranscriptMethod>(&req(Some(0)))),
        sessions_codes::DISCOVERY_OFF
    );
    drop(c);
    drop(d);
    let _ = std::fs::remove_dir_all(&scratch);
}
