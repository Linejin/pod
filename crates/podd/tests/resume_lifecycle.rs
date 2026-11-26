//! Resume production RPCs with isolated stores and explicit native fake programs.
mod common;

use common::*;
use podd::client::{Client, ClientError};
use podd::protocol::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};

const ID: &str = "aaaaaaaa-2222-4333-8444-555555555555";
const OTHER: &str = "bbbbbbbb-2222-4333-8444-555555555555";

fn root(tag: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/qa")
        .join(unique(tag));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn homes(root: &Path) -> BTreeMap<String, String> {
    [
        "LOCALAPPDATA",
        "APPDATA",
        "POD_APP_CONFIG_DIR",
        "CLAUDE_CONFIG_DIR",
        "CODEX_HOME",
        "ORCA_CLAUDE_CONFIG_DIR",
        "ORCA_CODEX_HOME",
        "POD_MODS_DIR",
    ]
    .into_iter()
    .map(|k| {
        let p = root.join(k);
        std::fs::create_dir_all(&p).unwrap();
        (k.into(), p.display().to_string())
    })
    .collect()
}

fn start(root: &Path, exe: &Path) -> Daemon {
    let mut env = homes(root);
    env.insert("POD_SESSIONS_CLAUDE_EXE".into(), exe.display().to_string());
    env.insert("POD_SESSIONS_CODEX_EXE".into(), exe.display().to_string());
    env.insert(
        "POD_TEST_CODEX_ARGV".into(),
        serde_json::to_string(&[exe]).unwrap(),
    );
    env.insert(
        "POD_DISCOVER_CLAUDE_DIR".into(),
        root.join("claude").display().to_string(),
    );
    env.insert(
        "POD_DISCOVER_CODEX_DIR".into(),
        root.join("codex").display().to_string(),
    );
    let env: Vec<_> = env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    Daemon::start_full(
        format!(r"\\.\pipe\{}", unique("resume")),
        root.join("state"),
        &[],
        &env,
    )
}

fn task(c: &mut Client, root: &Path, name: &str, agent: AgentSpec) -> TaskInfo {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    c.call::<TaskCreateLocal>(&LocalTaskCreateParams {
        path: dir.display().to_string(),
        name: name.into(),
        agent: Some(agent),
        ..Default::default()
    })
    .unwrap()
}

fn show(c: &mut Client, task: &str) -> TaskInfo {
    c.call::<TaskShow>(&TaskRef { task: task.into() }).unwrap()
}

fn kill(c: &mut Client, tid: &str) {
    c.call::<TerminalKill>(&TerminalRef::id(tid)).unwrap();
    assert_eq!(
        c.call::<TerminalWait>(&WaitParams {
            target: TerminalRef::id(tid),
            until: WaitUntil::Exit,
            timeout_ms: Some(30_000),
        })
        .unwrap()
        .outcome,
        WaitOutcome::Matched
    );
}

fn history(c: &mut Client, tid: &str) -> Vec<String> {
    read(c, tid, ReadMode::History)
}

fn record(root: &Path, cwd: &Path, id: &str, codex: bool) {
    let (path, line) = if codex {
        (
            root.join("codex/sessions/2026/11/26")
                .join(format!("rollout-{id}.jsonl")),
            serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd,
                "timestamp":"2026-11-26T00:00:00Z","source":"cli"}}),
        )
    } else {
        (
            root.join("claude/projects/fixture")
                .join(format!("{id}.jsonl")),
            serde_json::json!({"type":"user","sessionId":id,"cwd":cwd,
                "timestamp":"2026-11-26T00:00:00Z","message":{"role":"user","content":"Synthetic session"}}),
        )
    };
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("{line}\n")).unwrap();
}

fn scan(c: &mut Client) -> SessionsList {
    c.call::<SessionsScan>(&SessionsScanParams {
        enable: true,
        include_hidden: false,
    })
    .unwrap()
}

fn resume(c: &mut Client, id: &str) -> Result<TerminalInfo, ClientError> {
    c.call::<SessionsResume>(&SessionsResumeParams {
        session: id.into(),
        name: None,
    })
}

fn duplicate(result: Result<TerminalInfo, ClientError>, tid: &str) {
    match result {
        Err(ClientError::Rpc(e)) => {
            assert_eq!(e.code, sessions_codes::SESSION_RUNNING);
            assert_eq!(e.data.unwrap()["pod_terminal"], tid);
        }
        other => panic!("expected SESSION_RUNNING with terminal hint: {other:?}"),
    }
}

#[test]
fn failed_task_resume_preserves_history_identity_and_persistence() {
    let root = root("resume-atomic");
    let provider = root.join("resume-fixture.exe"); // missing until spawn-error assertion
    let d = start(&root, &provider);
    let mut c = d.client();
    let t = task(
        &mut c,
        &root,
        "atomic",
        AgentSpec::Argv {
            argv: vec![
                fake_agent_exe().display().to_string(),
                "print:OLD-HISTORY".into(),
                "hold".into(),
            ],
        },
    );
    let old = t.agent_terminal.as_ref().unwrap();
    wait_output(&mut c, old, "OLD-HISTORY");
    kill(&mut c, old);
    let before = show(&mut c, &t.id);
    let scrollback = history(&mut c, old);
    let registry = d.state_dir.join("tasks/registry.json");
    let durable = std::fs::read(&registry).unwrap();
    let p = TaskResumeParams {
        task: t.id.clone(),
        agent: Some("claude".into()),
        session: Some(ID.into()),
        ..Default::default()
    };
    let mut bad = p.clone();
    bad.session = Some("bad id".into());
    assert_eq!(rpc_code(c.call::<TaskResume>(&bad)), codes::INVALID_PARAMS);
    assert_eq!(rpc_code(c.call::<TaskResume>(&p)), codes::SPAWN_FAILED);
    std::fs::copy(fixture_bin("examples/resume-agent.exe"), &provider).unwrap();
    // Deny atomic registry replacement, for both explicit identity and fresh launch.
    use std::os::windows::fs::OpenOptionsExt;
    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&registry)
        .unwrap();
    assert_eq!(rpc_code(c.call::<TaskResume>(&p)), codes::INTERNAL_ERROR);
    assert_eq!(
        rpc_code(c.call::<TaskResume>(&TaskResumeParams {
            task: t.id.clone(),
            ..Default::default()
        })),
        codes::INTERNAL_ERROR
    );
    let after = show(&mut c, &t.id);
    assert_eq!(after.agent_terminal, before.agent_terminal);
    assert_eq!(
        serde_json::to_value(&after.agent_session).unwrap(),
        serde_json::to_value(&before.agent_session).unwrap()
    );
    assert_eq!(after.lifecycle, before.lifecycle);
    assert_eq!(
        after.terminals.iter().map(|t| &t.id).collect::<Vec<_>>(),
        vec![old]
    );
    assert_eq!(history(&mut c, old), scrollback);
    assert_eq!(
        c.call::<TerminalList>(&Empty {}).unwrap().terminals.len(),
        1
    );
    drop(locked);
    assert_eq!(std::fs::read(&registry).unwrap(), durable);
    let ok = c.call::<TaskResume>(&p).unwrap();
    let new = ok.terminal.unwrap();
    assert_eq!(new.argv[0], provider.display().to_string());
    wait_output(&mut c, &new.id, &format!("FAKE-RESUME --resume {ID}"));
    assert_eq!(
        show(&mut c, &t.id).agent_terminal.as_deref(),
        Some(new.id.as_str())
    );
    assert!(
        !c.call::<TerminalList>(&Empty {})
            .unwrap()
            .terminals
            .iter()
            .any(|t| &t.id == old)
    );
    // Repeat a persistence failure with a nonempty, previously resumed identity.
    kill(&mut c, &new.id);
    let known = show(&mut c, &t.id);
    let known_history = history(&mut c, &new.id);
    let durable = std::fs::read(&registry).unwrap();
    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&registry)
        .unwrap();
    let mut different = p.clone();
    different.session = Some(OTHER.into());
    assert_eq!(
        rpc_code(c.call::<TaskResume>(&different)),
        codes::INTERNAL_ERROR
    );
    let after = show(&mut c, &t.id);
    assert_eq!(after.agent_terminal, known.agent_terminal);
    assert_eq!(
        serde_json::to_value(after.agent_session).unwrap(),
        serde_json::to_value(known.agent_session).unwrap()
    );
    assert_eq!(history(&mut c, &new.id), known_history);
    drop(locked);
    assert_eq!(std::fs::read(&registry).unwrap(), durable);
    // A failed unarchive must not activate an archived task before launch succeeds.
    c.call::<TaskArchive>(&TaskArchiveParams {
        task: t.id.clone(),
        force: true,
        ..Default::default()
    })
    .unwrap();
    std::fs::rename(&provider, root.join("provider-disabled.exe")).unwrap();
    assert!(
        c.call::<TaskUnarchive>(&TaskUnarchiveParams {
            task: t.id.clone(),
            ..Default::default()
        })
        .is_err()
    );
    assert_eq!(show(&mut c, &t.id).lifecycle, Lifecycle::Archived);
    d.stop(true); // retain this run's isolated artifacts
}

#[test]
fn discovery_coordinates_root_descendant_concurrent_and_restart_resumes() {
    for descendant in [false, true] {
        let root = root(if descendant {
            "resume-child"
        } else {
            "resume-root"
        });
        let exe = fixture_bin("examples/resume-agent.exe");
        let d = start(&root, &exe);
        let mut c = d.client();
        let t = task(
            &mut c,
            &root,
            "running",
            AgentSpec::Argv {
                argv: vec![exe.display().to_string()],
            },
        );
        let primary = t.agent_terminal.as_ref().unwrap();
        let cwd = if descendant {
            Path::new(&t.worktree).join("child")
        } else {
            PathBuf::from(&t.worktree)
        };
        std::fs::create_dir_all(&cwd).unwrap();
        record(&root, &cwd, ID, false);
        record(&root, &cwd, OTHER, false);
        let list = scan(&mut c);
        assert_eq!(
            list.sessions[0].matched.task.as_deref(),
            Some(t.id.as_str())
        );
        // Identical cwd and a live other program do not establish provider identity.
        let barrier = Arc::new(Barrier::new(3));
        let mut workers = Vec::new();
        for _ in 0..2 {
            let mut client = d.client();
            let barrier = barrier.clone();
            workers.push(std::thread::spawn(move || {
                barrier.wait();
                resume(&mut client, ID)
            }));
        }
        barrier.wait();
        let mut results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        let success = results
            .iter()
            .position(Result::is_ok)
            .expect("one resume succeeds");
        let resumed = results.swap_remove(success).unwrap();
        duplicate(results.pop().unwrap(), &resumed.id);
        duplicate(resume(&mut c, ID), &resumed.id);
        assert_eq!(Path::new(&resumed.cwd), cwd);
        assert_eq!(resumed.argv[0], exe.display().to_string());
        assert_eq!(
            show(&mut c, &t.id).agent_terminal.as_deref(),
            Some(primary.as_str())
        );
        assert!(show(&mut c, &t.id).agent_session.is_none());
        // A failed additional-terminal association must not affect the live pair.
        use std::os::windows::fs::OpenOptionsExt;
        let registry = d.state_dir.join("tasks/registry.json");
        let locked = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&registry)
            .unwrap();
        assert_eq!(rpc_code(resume(&mut c, OTHER)), codes::INTERNAL_ERROR);
        assert_eq!(show(&mut c, &t.id).terminals.len(), 2);
        duplicate(resume(&mut c, ID), &resumed.id);
        drop(locked);
        let other = resume(&mut c, OTHER).unwrap();
        assert_ne!(other.id, resumed.id);
        assert_eq!(show(&mut c, &t.id).terminals.len(), 3);
        let list = scan(&mut c); // process scanning is disabled
        let s = list.sessions.iter().find(|s| s.id == ID).unwrap();
        assert_eq!(s.state, SessionState::RunningPod);
        assert_eq!(
            s.running.as_ref().unwrap().pod_terminal.as_deref(),
            Some(resumed.id.as_str())
        );
        // Durable identities are checked against rediscovered live holder metadata.
        drop(c);
        let (_, state) = d.stop(false);
        assert_eq!(state, root.join("state"));
        let d = start(&root, &exe);
        let mut c = d.client();
        scan(&mut c);
        duplicate(resume(&mut c, ID), &resumed.id);
        kill(&mut c, &resumed.id);
        scan(&mut c);
        let replacement = resume(&mut c, ID).unwrap();
        assert_ne!(replacement.id, resumed.id);
        let after = show(&mut c, &t.id);
        assert_eq!(after.agent_terminal.as_deref(), Some(primary.as_str()));
        assert!(
            after.terminals.iter().any(|t| t.id == resumed.id),
            "unrelated exited history stays"
        );
        assert!(
            after
                .terminals
                .iter()
                .any(|t| t.id == other.id
                    && t.info.as_ref().unwrap().state == TerminalState::Running)
        );
        d.stop(true);
    }
}

#[test]
fn managed_codex_root_uses_fixture_and_preserves_trust_boundary() {
    let root = root("resume-managed");
    let exe = fixture_bin("examples/resume-agent.exe");
    let d = start(&root, &exe);
    let mut c = d.client();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    pod_test_support::git::git_ok(&repo, &["init", "-q", "-b", "fixture"]);
    pod_test_support::git::git_ok(
        &repo,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "core.hooksPath=missing-fixture-hooks",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    );
    c.call::<RepoAdd>(&RepoAddParams {
        path: repo.display().to_string(),
        name: Some("fixture".into()),
    })
    .unwrap();
    let t = c
        .call::<TaskCreate>(&TaskCreateParams {
            repo: "fixture".into(),
            name: "managed".into(),
            agent: Some(AgentSpec::Kind(AgentKind::Codex)),
            env: homes(&root),
            ..Default::default()
        })
        .unwrap();
    let old = t.agent_terminal.as_ref().unwrap();
    kill(&mut c, old);
    record(&root, Path::new(&t.worktree), ID, true);
    scan(&mut c);
    let first = resume(&mut c, ID).unwrap();
    assert_eq!(first.argv[0], exe.display().to_string());
    assert!(
        first
            .argv
            .iter()
            .any(|a| a.contains("trust_level='trusted'"))
    );
    let after = show(&mut c, &t.id);
    assert_eq!(after.agent_terminal.as_deref(), Some(first.id.as_str()));
    assert_eq!(after.agent_session.unwrap().source, "discovery");
    duplicate(resume(&mut c, ID), &first.id);
    kill(&mut c, &first.id);
    let config = Path::new(&t.worktree).join(".codex/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "# synthetic foreign config, never executed\n").unwrap();
    let second = resume(&mut c, ID).unwrap();
    assert!(
        second
            .argv
            .iter()
            .any(|a| a.contains("trust_level='untrusted'"))
    );
    assert!(
        !second
            .argv
            .iter()
            .any(|a| a.contains("trust_level='trusted'"))
    );
    let child = Path::new(&t.worktree).join("descendant");
    std::fs::create_dir(&child).unwrap();
    record(&root, &child, OTHER, true);
    scan(&mut c);
    let extra = resume(&mut c, OTHER).unwrap();
    assert_eq!(Path::new(&extra.cwd), child);
    assert!(!extra.argv.iter().any(|a| a.contains("trust_level=")));
    assert_eq!(
        show(&mut c, &t.id).agent_terminal.as_deref(),
        Some(second.id.as_str())
    );
    d.stop(true);
}
