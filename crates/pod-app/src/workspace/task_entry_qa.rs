//! Native QA of opening a project and removing a task through the real
//! window (scripted backend; nothing is spawned): the 2026-11-26 first-use
//! findings (docs/27) and an older podd without `task.createLocal`.

use gpui_kit::{Bounds, Modifiers, Pixels, Point, point};

use crate::native_qa::{Harness, seed_two_tasks};
use crate::source::{SourceEvent, TestBackend};
use crate::vm::Capabilities;

fn center(b: Bounds<Pixels>) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width / 2.,
        b.origin.y + b.size.height / 2.,
    )
}

fn click(h: &mut Harness, id: &str) {
    let b = h
        .bounds(id)
        .unwrap_or_else(|| panic!("{id} is not on screen"));
    h.cx.simulate_click(center(b), Modifiers::none());
    h.settle();
}

fn calls(h: &Harness, prefix: &str) -> Vec<String> {
    h.backend
        .calls
        .iter()
        .filter(|c| c.starts_with(prefix))
        .cloned()
        .collect()
}

/// Nothing registered, nothing to restore.
fn empty(_: &mut TestBackend) {}

/// Neither Git registration nor a Git task: the local flow sent only `task.createLocal`.
fn assert_no_git_work(h: &Harness) {
    assert!(calls(h, "repo.add").is_empty(), "{:?}", h.backend.calls);
    assert!(calls(h, "task.create ").is_empty(), "{:?}", h.backend.calls);
}

#[test]
fn first_screen_opens_an_existing_folder_as_is() {
    let mut h = Harness::new("entry-first-screen", empty);
    assert!(
        h.bounds("empty-open-folder").is_some(),
        "a visible existing-folder entry on the clean screen"
    );
    assert!(
        h.bounds("empty-open-repo").is_some(),
        "and a separate Git registration entry"
    );
    click(&mut h, "empty-open-folder");
    assert!(h.dialog_open(), "New Task on its folder tab");
    assert!(
        h.focus_name().starts_with("dialog text input (value \"\")"),
        "the folder path field has focus: {}",
        h.focus_name()
    );
    assert!(h.bounds("task-local-unsupported").is_none());
    h.type_text(r"C:\fixtures\plain-notes");
    h.keys("enter");
    assert_eq!(
        calls(&h, "task.createLocal"),
        [r"task.createLocal C:\fixtures\plain-notes plain-notes Shell"],
        "the folder itself, named after it, with a shell (no provider)"
    );
    assert_no_git_work(&h);
    assert!(!h.dialog_open(), "closed after creation");
    let term = h.backend.tasks.last().unwrap().terminals[0].clone();
    assert_eq!(
        h.focused_terminal().as_deref(),
        Some(term.as_str()),
        "its shell opened"
    );
}

#[test]
fn ctrl_n_with_nothing_registered_starts_on_the_folder_tab() {
    let mut h = Harness::new("entry-ctrl-n-empty", empty);
    h.keys("ctrl-n");
    assert!(h.dialog_open());
    h.type_text("C:/work/notes");
    h.keys("enter");
    assert_eq!(
        calls(&h, "task.createLocal"),
        ["task.createLocal C:/work/notes notes Shell"]
    );
    assert_no_git_work(&h);

    // A registered repository keeps Ctrl+N on the Git tab (name first).
    let mut h = Harness::new("entry-ctrl-n-repo", seed_two_tasks);
    h.keys("ctrl-n");
    h.type_text("login-fix");
    h.keys("enter");
    assert!(
        calls(&h, "task.create sample/login-fix Shell").len() == 1,
        "{:?}",
        h.backend.calls
    );
    assert!(calls(&h, "task.createLocal").is_empty());
}

#[test]
fn a_refused_git_registration_recovers_to_the_folder_flow() {
    let mut h = Harness::new("entry-git-refused", |b| {
        b.repo_add_error = Some(r"C:\fixtures\plain is not a git repository".into());
    });
    click(&mut h, "empty-open-repo");
    assert!(h.dialog_open(), "Git registration dialog");
    h.type_text(r"C:\fixtures\plain");
    h.keys("enter");
    assert_eq!(calls(&h, "repo.add"), [r"repo.add C:\fixtures\plain"]);
    assert!(h.dialog_open(), "the refusal stays on screen");
    assert!(
        h.bounds("repo-use-folder").is_some(),
        "with the folder route"
    );
    click(&mut h, "repo-use-folder");
    assert!(h.dialog_open(), "New Task, folder tab");
    let focus = h.focus_name();
    assert!(
        focus.starts_with(&format!(
            "dialog text input (value {:?})",
            r"C:\fixtures\plain"
        )),
        "the refused path is filled in: {focus}"
    );
    h.keys("enter");
    assert_eq!(
        calls(&h, "task.createLocal"),
        [r"task.createLocal C:\fixtures\plain plain Shell"]
    );
    assert_eq!(calls(&h, "repo.add").len(), 1, "no second Git attempt");
    assert!(calls(&h, "task.create ").is_empty());

    // The same refusal inside New Task (Git tab, "저장소 추가").
    let mut h = Harness::new("entry-git-refused-task", |b| {
        b.repo_add_error = Some("is not a git repository".into());
    });
    // New Task on its Git tab (nothing registered: the "저장소 추가" path field).
    let ws = h.ws.clone();
    h.cx.update(|window, cx| {
        ws.update(cx, |w, cx| w.open_task_form(Some(false), None, window, cx))
    });
    h.settle();
    h.type_text("plain");
    // From the name field back to the repository path field.
    h.press("shift-tab");
    h.type_text("C:/fixtures/plain");
    h.keys("enter");
    assert_eq!(calls(&h, "repo.add"), ["repo.add C:/fixtures/plain"]);
    assert!(
        calls(&h, "task.create").is_empty(),
        "no task after the refusal"
    );
    click(&mut h, "task-switch-local");
    h.keys("enter");
    assert_eq!(
        calls(&h, "task.createLocal"),
        ["task.createLocal C:/fixtures/plain plain Shell"],
        "the typed name is kept"
    );
}

#[test]
fn removing_a_task_asks_first_and_cancel_changes_nothing() {
    let mut h = Harness::new("entry-remove", |b| {
        seed_two_tasks(b);
        let mut local = TestBackend::task("@local/notes", "notes", "", &["n1"]);
        local.local = true;
        local.repo = None;
        local.worktree = Some(r"C:\fixtures\notes".into());
        b.tasks.push(local);
        b.terminals.push(TestBackend::terminal(
            "n1",
            "notes shell",
            Some("@local/notes"),
            "idle",
        ));
    });
    let ws = h.ws.clone();
    let tasks = |h: &mut Harness| {
        let ws = h.ws.clone();
        h.cx.update(|_, cx| {
            ws.read(cx)
                .tasks
                .iter()
                .map(|t| t.id.clone())
                .collect::<Vec<_>>()
        })
    };
    let before = tasks(&mut h);
    for id in ["@local/notes", "sample/로그인-수정"] {
        h.cx.update(|window, cx| ws.update(cx, |w, cx| w.open_task_dialog(id.into(), window, cx)));
        h.settle();
        click(&mut h, "task-remove");
        assert!(h.dialog_open(), "{id}: 작업 삭제… opens a confirmation");
        assert!(h.bounds("remove-task-summary").is_some());
        assert!(
            calls(&h, "task.remove").is_empty(),
            "{id}: nothing sent yet"
        );
        click(&mut h, "remove-task-cancel");
        assert!(!h.dialog_open());
        assert!(
            calls(&h, "task.remove").is_empty(),
            "{id}: cancel sends nothing"
        );
        assert!(
            calls(&h, "terminal.kill").is_empty(),
            "{id}: no terminal stopped"
        );
        assert_eq!(tasks(&mut h), before, "{id}: task list unchanged");
        let flagged =
            h.cx.update(|_, cx| ws.read(cx).removal_confirmed.is_empty());
        assert!(flagged, "{id}: no edit marked for discarding");
    }

    // The context menu path asks the same way; confirming removes.
    h.cx.update(|window, cx| {
        ws.update(cx, |w, cx| {
            w.request_remove_task("@local/notes".into(), false, window, cx)
        })
    });
    h.settle();
    assert!(h.dialog_open());
    click(&mut h, "remove-task-ok");
    assert_eq!(calls(&h, "task.remove"), ["task.remove @local/notes"]);
    assert!(!tasks(&mut h).contains(&"@local/notes".to_string()));
}

#[test]
fn an_older_podd_without_create_local_is_explained_not_bypassed() {
    let mut h = Harness::new("entry-old-podd", empty);
    // Same protocol number, no task.createLocal: what the probe reports.
    let _ = h
        .backend
        .events
        .unbounded_send(SourceEvent::Caps(Capabilities {
            tasks: true,
            status: true,
            review: true,
            orch: true,
            rename: true,
            local_tasks: false,
        }));
    h.settle();
    h.keys("ctrl-n");
    assert!(
        h.bounds("task-local-unsupported").is_none(),
        "Ctrl+N stays on the Git tab"
    );
    h.keys("escape");
    click(&mut h, "empty-open-folder");
    assert!(
        h.bounds("task-local-unsupported").is_some(),
        "the folder tab explains the update instead"
    );
    h.type_text("C:/work/notes");
    h.keys("enter");
    assert!(calls(&h, "task.createLocal").is_empty(), "disabled");
    assert_no_git_work(&h);

    // The probe said yes but the daemon answers "method not found".
    let mut h = Harness::new("entry-old-podd-runtime", |b| b.local_unsupported = true);
    click(&mut h, "empty-open-folder");
    h.type_text("C:/work/notes");
    h.keys("enter");
    assert_eq!(calls(&h, "task.createLocal").len(), 1);
    assert_no_git_work(&h);
    assert!(h.dialog_open(), "the explanation stays on screen");
    assert!(
        h.bounds("task-local-unsupported").is_some(),
        "and the folder tab turns off"
    );
    let ws = h.ws.clone();
    assert!(!h.cx.update(|_, cx| ws.read(cx).caps.local_tasks));
    h.keys("enter");
    assert_eq!(calls(&h, "task.createLocal").len(), 1, "no retry");
}

// ---- unsaved-edit discard permission is scoped to one removal attempt ----

/// A Git task whose worktree is a temp folder with one file.
fn notes_worktree() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(dir.path().join("notes.txt"), "원본\n").expect("file");
    let wt = dir.path().to_string_lossy().replace('\\', "/");
    (dir, wt)
}

fn seed_notes(b: &mut TestBackend, wt: &str) {
    b.repos.push(crate::vm::RepoVm {
        name: "sample".into(),
        path: "C:/fixtures/sample".into(),
        default_base: Some("main".into()),
    });
    let mut t = TestBackend::task("sample/notes", "notes", "sample", &["N1"]);
    t.worktree = Some(wt.to_string());
    t.worktree_exists = true;
    b.tasks.push(t);
    let mut term = TestBackend::terminal("N1", "notes shell", Some("sample/notes"), "idle");
    term.cwd = wt.to_string();
    b.terminals.push(term);
}

/// Opens notes.txt in the task's editor and types `text` (unsaved).
fn edit_notes(
    h: &mut Harness,
    text: &'static str,
) -> gpui_kit::Entity<pod_editor::EditorWorkspace> {
    let ws = h.ws.clone();
    h.cx.update(|window, cx| {
        ws.update(cx, |w, cx| {
            w.open_editor(
                "sample/notes",
                Some(("notes.txt".into(), 1, 1)),
                false,
                window,
                cx,
            )
        })
    });
    h.settle();
    let ed =
        h.cx.update(|_, cx| {
            ws.read(cx)
                .live_editors()
                .into_iter()
                .find(|e| e.read(cx).task_id == "sample/notes")
                .map(|e| e.read(cx).editor.clone())
        })
        .expect("editor");
    h.cx.update(|window, cx| {
        if let Some(st) = ed.read(cx).active_editor() {
            st.update(cx, |s, cx| s.insert(text, window, cx));
        }
    });
    h.settle();
    assert_eq!(h.cx.update(|_, cx| ed.read(cx).dirty_paths().len()), 1);
    ed
}

/// "저장하지 않고 삭제" on the confirmation, as the user clicks it.
fn remove_without_saving(h: &mut Harness) {
    let ws = h.ws.clone();
    h.cx.update(|window, cx| {
        ws.update(cx, |w, cx| {
            w.request_remove_task("sample/notes".into(), false, window, cx)
        })
    });
    h.settle();
    click(h, "remove-task-ok");
}

fn permission_left(h: &mut Harness) -> bool {
    let ws = h.ws.clone();
    h.cx.update(|_, cx| ws.read(cx).removal_confirmed.contains("sample/notes"))
}

/// A later `task.removing` the app did not ask for (e.g. `pod task remove`).
fn unrelated_removing(h: &mut Harness, wt: &str) {
    let _ = h.backend.events.unbounded_send(SourceEvent::TaskRemoving {
        id: "sample/notes".into(),
        worktree: wt.into(),
    });
    h.settle();
}

#[test]
fn a_refused_removal_does_not_leave_permission_to_discard_edits() {
    use podd::protocol::codes;
    for (code, cancel_force) in [(codes::TASK_DIRTY, true), (codes::INTERNAL_ERROR, false)] {
        let (_dir, wt) = notes_worktree();
        let mut h = Harness::new("entry-remove-scoped", |b| seed_notes(b, &wt));
        let ed = edit_notes(&mut h, "지우면 안 되는 편집 ");
        // podd refuses before announcing anything (preflight).
        h.backend.remove_error = Some((code, "refused".into()));
        remove_without_saving(&mut h);
        assert_eq!(calls(&h, "task.remove"), ["task.remove sample/notes"]);
        assert!(!permission_left(&mut h), "{code}: revoked with the answer");
        if cancel_force {
            assert!(h.dialog_open(), "the force prompt");
            click(&mut h, "force-remove-cancel");
            assert!(!h.dialog_open());
            assert!(!permission_left(&mut h), "cancel grants nothing");
        }
        // Later, unrelated: the edits are saved, not discarded.
        unrelated_removing(&mut h, &wt);
        assert_eq!(h.cx.update(|_, cx| ed.read(cx).dirty_paths().len()), 0);
        let disk = std::fs::read_to_string(std::path::Path::new(&wt).join("notes.txt")).unwrap();
        assert!(
            disk.contains("지우면 안 되는 편집"),
            "{code}: edits kept: {disk}"
        );
        let ws = h.ws.clone();
        let titles: Vec<String> = h.cx.update(|_, cx| {
            ws.read(cx)
                .toasts
                .iter()
                .map(|t| t.title.to_string())
                .collect()
        });
        assert!(
            titles
                .iter()
                .any(|t| t == crate::strings::TASK_REMOVING_SAVED),
            "{titles:?}"
        );
    }
}

#[test]
fn remove_anyway_carries_the_discard_choice_for_that_attempt_only() {
    use podd::protocol::codes;
    let (_dir, wt) = notes_worktree();
    let mut h = Harness::new("entry-remove-force", |b| seed_notes(b, &wt));
    edit_notes(&mut h, "버릴 편집 ");
    h.backend.remove_error = Some((codes::TASK_DIRTY, "uncommitted changes".into()));
    remove_without_saving(&mut h);
    assert!(h.dialog_open(), "the force prompt");
    // "그래도 삭제": podd announces, then removes.
    h.backend.remove_error = None;
    h.backend.announce_removal = true;
    click(&mut h, "force-remove-ok");
    assert_eq!(
        calls(&h, "task.remove"),
        [
            "task.remove sample/notes",
            "task.remove sample/notes --force"
        ]
    );
    let disk = std::fs::read_to_string(std::path::Path::new(&wt).join("notes.txt")).unwrap();
    assert_eq!(disk, "원본\n", "the user chose to discard: nothing written");
    assert!(!permission_left(&mut h), "revoked after the forced attempt");
    let ws = h.ws.clone();
    let open = h.cx.update(|_, cx| {
        ws.read(cx)
            .live_editors()
            .iter()
            .any(|e| e.read(cx).task_id == "sample/notes")
    });
    assert!(!open, "editor closed with the task");
}
