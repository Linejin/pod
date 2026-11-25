//! Local tasks use user-owned folders, with no Git executable available.
mod common;
use common::*;
use podd::protocol::*;
use std::path::Path;

struct TempFolder(std::path::PathBuf);
impl TempFolder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(unique("local-folder"));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn params(path: &Path, name: &str) -> LocalTaskCreateParams {
    LocalTaskCreateParams {
        path: path.display().to_string(),
        name: name.into(),
        ..Default::default()
    }
}
fn show(c: &mut podd::client::Client, id: &str) -> TaskInfo {
    c.call::<TaskShow>(&TaskRef { task: id.into() }).unwrap()
}
fn preserved(path: &Path) {
    assert_eq!(
        std::fs::read(path.join("original.txt")).unwrap(),
        b"user owned\n"
    );
    assert!(!path.join(".git").exists());
    assert!(!path.join("ran-setup").exists());
}

#[test]
fn local_folder_lifecycle_without_git() {
    let root = TempFolder::new();
    let folder = root.path().join("local folder 한글");
    std::fs::create_dir_all(folder.join(".pod")).unwrap();
    std::fs::write(folder.join("original.txt"), b"user owned\n").unwrap();
    // Local folders do not execute repository setup or archive scripts.
    std::fs::write(folder.join(".pod/config.toml"), "[setup]\ncommand = 'New-Item ran-setup'\n[archive]\ncommand = 'Remove-Item original.txt'\n").unwrap();
    let env = [("POD_GIT", "pod-test-no-such-git.exe")];
    let daemon = Daemon::start_env("local", &env);
    let mut c = daemon.client();
    let t = c
        .call::<TaskCreateLocal>(&params(&folder, "notes"))
        .unwrap();
    assert_eq!(t.kind, TaskKind::Local);
    assert_eq!(t.id, "@local/notes");
    assert!(t.branch.is_empty() && t.base.is_empty() && t.base_commit.is_empty());
    assert!(t.git.is_none() && t.git_error.is_none() && t.worktree_exists);
    assert!(c.call::<RepoList>(&Empty {}).unwrap().repos.is_empty());
    assert!(!daemon.worktrees_root().exists());
    let tid = t.terminals[0].id.clone();
    let info = t.terminals[0].info.as_ref().unwrap();
    assert_eq!(
        std::fs::canonicalize(&info.cwd).unwrap(),
        std::fs::canonicalize(&folder).unwrap()
    );
    send(
        &mut c,
        &tid,
        "Write-Output ('cwd-check:' + (Get-Location).Path)",
    );
    wait_output(&mut c, &tid, &format!("cwd-check:{}", t.worktree));
    let read = c
        .call::<FsRead>(&FsPathParams {
            task: t.id.clone(),
            path: "original.txt".into(),
        })
        .unwrap();
    assert_eq!(b64_decode(&read.data).unwrap(), b"user owned\n");
    assert_eq!(
        rpc_code(c.call::<TaskCreateLocal>(&params(&folder, "notes"))),
        codes::TASK_EXISTS
    );
    for (method, args) in [
        (TaskDiff::NAME, serde_json::json!({"task": t.id})),
        (
            "review.comments.add",
            serde_json::json!({"task": t.id, "comments": [{"file":"original.txt", "line":1, "side":"old", "body":"review"}]}),
        ),
        (ReviewDiff::NAME, serde_json::json!({"task": t.id})),
        (TaskPrStatusMethod::NAME, serde_json::json!({"task": t.id})),
        (
            TaskCreateLocal::NAME,
            serde_json::json!({"path": t.worktree, "name": "bad", "branch": "main"}),
        ),
    ] {
        assert_eq!(
            rpc_code(c.call_raw(method, args)),
            codes::INVALID_PARAMS,
            "{method}"
        );
    }
    let touched = c
        .call::<TaskTouch>(&TaskTouchParams {
            task: t.id.clone(),
            paths: vec!["original.txt".into()],
        })
        .unwrap();
    assert!(touched.git.is_none() && touched.git_error.is_none());
    let extra = c
        .call::<TerminalRun>(&RunParams {
            task: Some(t.id.clone()),
            argv: vec!["cmd".into(), "/c".into(), "echo %POD_TASK_ID% & cd".into()],
            ..Default::default()
        })
        .unwrap();
    wait_output(&mut c, &extra.id, "@local/notes");
    assert_eq!(extra.cwd, info.cwd);
    drop(c);
    let (pipe, state) = daemon.stop(false);
    let daemon = Daemon::start_full(pipe, state, &[], &env);
    let mut c = daemon.client();
    let restored = show(&mut c, &t.id);
    assert_eq!(restored.kind, TaskKind::Local);
    let restored_term = restored
        .terminals
        .iter()
        .find(|x| x.id == tid)
        .unwrap()
        .info
        .as_ref()
        .unwrap();
    assert_eq!(restored_term.pid, info.pid);
    assert_eq!(restored_term.state, TerminalState::Running);
    send(&mut c, &tid, "Write-Output local-restored");
    wait_output(&mut c, &tid, "local-restored");
    c.call::<TaskArchive>(&TaskArchiveParams {
        task: t.id.clone(),
        force: true,
        ..Default::default()
    })
    .unwrap();
    let resumed = c
        .call::<TaskResume>(&TaskResumeParams {
            task: t.id.clone(),
            ..Default::default()
        })
        .unwrap();
    assert!(resumed.terminal.is_some());
    for force in [false, true] {
        let id = if force {
            c.call::<TaskCreateLocal>(&params(&folder, "second"))
                .unwrap()
                .id
        } else {
            t.id.clone()
        };
        let removed = c
            .call::<TaskRemove>(&TaskRemoveParams {
                task: id,
                force,
                delete_branch: true,
            })
            .unwrap();
        assert!(!removed.worktree_removed && !removed.branch_deleted);
        preserved(&folder);
    }
    assert!(
        c.call::<TaskList>(&TaskListParams::default())
            .unwrap()
            .tasks
            .is_empty()
    );
}

#[test]
fn local_failures_preserve_files_and_registration() {
    let root = TempFolder::new();
    let folder = root.path().join("folder");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("original.txt"), b"user owned\n").unwrap();
    let daemon = Daemon::start_env("local-fail", &[("POD_GIT", "pod-test-no-such-git.exe")]);
    let mut c = daemon.client();
    for path in [folder.join("missing"), folder.join("original.txt")] {
        assert_eq!(
            rpc_code(c.call::<TaskCreateLocal>(&params(&path, "bad"))),
            codes::INVALID_PARAMS
        );
    }
    let mut bad = params(&folder, "bad-agent");
    bad.agent = Some(AgentSpec::Argv {
        argv: vec!["pod-test-no-such-agent.exe".into()],
    });
    assert!(c.call::<TaskCreateLocal>(&bad).is_err());
    preserved(&folder);
    assert!(
        c.call::<TaskList>(&TaskListParams::default())
            .unwrap()
            .tasks
            .is_empty()
    );
    // Make atomic registry replacement fail after terminal launch.
    let registry = daemon.state_dir.join("tasks/registry.json");
    std::fs::create_dir_all(&registry).unwrap();
    assert!(
        c.call::<TaskCreateLocal>(&params(&folder, "cannot-save"))
            .is_err()
    );
    assert!(
        c.call::<TaskList>(&TaskListParams::default())
            .unwrap()
            .tasks
            .is_empty()
    );
    assert!(
        c.call::<TerminalList>(&Empty {})
            .unwrap()
            .terminals
            .is_empty()
    );
    std::fs::remove_dir(&registry).unwrap();
    preserved(&folder);
    let t = c.call::<TaskCreateLocal>(&params(&folder, "gone")).unwrap();
    c.call::<TaskArchive>(&TaskArchiveParams {
        task: t.id.clone(),
        force: true,
        ..Default::default()
    })
    .unwrap();
    let backup = registry.with_extension("backup");
    std::fs::rename(&registry, &backup).unwrap();
    std::fs::create_dir(&registry).unwrap();
    assert!(
        c.call::<TerminalRun>(&RunParams {
            task: Some(t.id.clone()),
            argv: vec!["powershell".into(), "-NoLogo".into()],
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        c.call::<TaskResume>(&TaskResumeParams {
            task: t.id.clone(),
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        c.call::<TerminalList>(&Empty {})
            .unwrap()
            .terminals
            .is_empty()
    );
    assert!(
        c.call::<TaskRemove>(&TaskRemoveParams {
            task: t.id.clone(),
            force: true,
            delete_branch: true
        })
        .is_err()
    );
    assert_eq!(show(&mut c, &t.id).kind, TaskKind::Local);
    preserved(&folder);
    std::fs::remove_dir(&registry).unwrap();
    std::fs::rename(&backup, &registry).unwrap();
    let moved = root.path().join("moved");
    std::fs::rename(&folder, &moved).unwrap();
    let missing = show(&mut c, &t.id);
    assert!(!missing.worktree_exists && missing.git_error.is_some());
    assert_eq!(
        rpc_code(c.call::<TaskResume>(&TaskResumeParams {
            task: t.id.clone(),
            ..Default::default()
        })),
        codes::INVALID_PARAMS
    );
    assert_eq!(
        rpc_code(c.call::<TerminalRun>(&RunParams {
            task: Some(t.id.clone()),
            argv: vec!["cmd".into()],
            ..Default::default()
        })),
        codes::INVALID_PARAMS
    );
    c.call::<TaskRemove>(&TaskRemoveParams {
        task: t.id,
        force: true,
        delete_branch: true,
    })
    .unwrap();
    preserved(&moved);
}

#[test]
fn concurrent_local_names_are_serialized() {
    let root = TempFolder::new();
    let daemon = Daemon::start_env("local-race", &[("POD_GIT", "pod-test-no-such-git.exe")]);
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let pipe = daemon.pipe.clone();
            let p = params(root.path(), "same");
            std::thread::spawn(move || {
                podd::client::Client::connect(&pipe)
                    .unwrap()
                    .call::<TaskCreateLocal>(&p)
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    for r in results.into_iter().filter(|r| r.is_err()) {
        assert_eq!(rpc_code(r), codes::TASK_EXISTS);
    }
    assert_eq!(
        daemon
            .client()
            .call::<TaskList>(&TaskListParams::default())
            .unwrap()
            .tasks
            .len(),
        1
    );
}

#[test]
fn local_mode_never_changes_existing_git_metadata() {
    let root = TempFolder::new();
    std::fs::create_dir(root.path().join(".git")).unwrap();
    std::fs::write(root.path().join(".git/HEAD"), b"ref: refs/heads/main\n").unwrap();
    std::fs::write(root.path().join("original.txt"), b"user owned\n").unwrap();
    let daemon = Daemon::start_env("local-git", &[("POD_GIT", "pod-test-no-such-git.exe")]);
    let mut c = daemon.client();
    let t = c
        .call::<TaskCreateLocal>(&params(root.path(), "with-git"))
        .unwrap();
    assert_eq!(
        rpc_code(c.call::<TaskCreateLocal>(&params(root.path(), "WITH-GIT"))),
        codes::TASK_EXISTS
    );
    c.call::<TaskRemove>(&TaskRemoveParams {
        task: t.id,
        force: true,
        delete_branch: true,
    })
    .unwrap();
    assert_eq!(
        std::fs::read(root.path().join(".git/HEAD")).unwrap(),
        b"ref: refs/heads/main\n"
    );
    assert_eq!(
        std::fs::read(root.path().join("original.txt")).unwrap(),
        b"user owned\n"
    );
}
