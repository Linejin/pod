//! Opening a project and removing a task: the decisions the New Task,
//! Open Repository and remove-task dialogs make, kept free of GPUI so they
//! are unit-tested (docs/08 §9, docs/features/workspaces).

use podd::protocol::{AgentKind, codes};

use crate::source::{SourceError, TaskSpec};
use crate::strings as s;
use crate::vm::{Capabilities, TaskVm};

/// The New Task dialog's first tab: an existing folder when nothing is
/// registered yet (a newcomer's Ctrl+N), Git otherwise. Never the folder tab
/// when the daemon cannot create one.
pub(crate) fn starts_local(repos: usize, caps: Capabilities) -> bool {
    repos == 0 && caps.local_tasks
}

/// The final button names what it starts.
pub(crate) fn create_label(agent: AgentKind) -> &'static str {
    match agent {
        AgentKind::Claude => s::CREATE_AND_START_CLAUDE,
        AgentKind::Codex => s::CREATE_AND_START_CODEX,
        _ => s::CREATE_AND_OPEN_SHELL,
    }
}

/// The task name a folder suggests when the name field is empty: its last
/// path component, reduced to what podd accepts (`[A-Za-z0-9._-]`, 1–64,
/// no leading `.`/`-`, no `..`, no trailing `.`/`.lock`, no device name).
/// `None` when nothing usable is left (e.g. a Korean-only name): the user types one.
pub(crate) fn folder_task_name(path: &str) -> Option<String> {
    let last = path
        .trim()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()?;
    let mut name = String::new();
    for c in last.chars() {
        let c = if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            c
        } else {
            '-'
        };
        // No runs of '-' and no "..".
        if (c == '-' || c == '.') && name.ends_with(c) {
            continue;
        }
        name.push(c);
    }
    let mut name = name.trim_matches(['-', '.']).to_string();
    if let Some(stem) = name.strip_suffix(".lock") {
        name = stem.trim_end_matches(['-', '.']).to_string();
    }
    name.truncate(64);
    let name = name.trim_end_matches(['-', '.']).to_string();
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && ["COM", "LPT"].contains(&&stem[..3])
            && stem.as_bytes()[3].is_ascii_digit());
    (!name.is_empty() && !last.ends_with(':') && !device).then_some(name)
}

/// What the New Task dialog holds when the user presses the create button.
#[derive(Clone, Debug, Default)]
pub(crate) struct TaskForm {
    /// The existing-folder tab is selected.
    pub local: bool,
    /// Existing folder path (folder tab).
    pub folder: Option<String>,
    /// Selected registered repository (Git tab).
    pub repo: Option<String>,
    /// Path to register first (Git tab, "저장소 추가").
    pub repo_path: Option<String>,
    pub name: Option<String>,
    pub base: Option<String>,
    pub agent: Option<AgentKind>,
    pub prompt: Option<String>,
}

/// The request a form makes: the repository to register first (Git tab
/// only) and the task. The folder tab never registers a repository and
/// never carries a base ref, so it cannot run Git work.
pub(crate) fn task_request(
    form: TaskForm,
    caps: Capabilities,
) -> Result<(Option<String>, TaskSpec), &'static str> {
    let agent = form.agent.unwrap_or(AgentKind::Shell);
    let prompt = if agent == AgentKind::Shell {
        None
    } else {
        form.prompt
    };
    if form.local {
        if !caps.local_tasks {
            return Err(s::LOCAL_TASKS_NEED_A_NEWER_PODD);
        }
        let Some(folder) = form.folder else {
            return Err(s::ENTER_AN_EXISTING_FOLDER);
        };
        let Some(name) = form.name.or_else(|| folder_task_name(&folder)) else {
            return Err(s::ENTER_A_TASK_NAME);
        };
        return Ok((
            None,
            TaskSpec {
                local_path: Some(folder),
                repo: String::new(),
                name,
                base: None,
                agent,
                prompt,
                cols: None,
                rows: None,
            },
        ));
    }
    let Some(name) = form.name else {
        return Err(s::ENTER_A_TASK_NAME);
    };
    if form.repo.is_none() && form.repo_path.is_none() {
        return Err(s::CHOOSE_A_REPOSITORY_OR_ENTER_ITS_PATH);
    }
    let add = if form.repo.is_none() {
        form.repo_path
    } else {
        None
    };
    Ok((
        add,
        TaskSpec {
            local_path: None,
            repo: form.repo.unwrap_or_default(),
            name,
            base: form.base,
            agent,
            prompt,
            cols: None,
            rows: None,
        },
    ))
}

/// The error a failed local create shows: an older podd without
/// `task.createLocal` gets the update explanation, not its raw message.
pub(crate) fn local_create_error(e: &SourceError) -> String {
    if e.code == Some(codes::METHOD_NOT_FOUND) {
        s::LOCAL_TASKS_NEED_A_NEWER_PODD.into()
    } else {
        e.message.clone()
    }
}

/// What removing `task` does, line by line, for the confirmation dialog.
/// `running`: its terminals that are still running; `unsaved`: editor
/// files with unsaved edits.
pub(crate) fn removal_lines(
    task: &TaskVm,
    running: &[String],
    unsaved: &[String],
    delete_branch: bool,
) -> Vec<String> {
    let folder = task.worktree.clone().unwrap_or_default();
    let mut lines = Vec::new();
    if running.is_empty() {
        lines.push(s::REMOVE_NO_RUNNING_TERMINAL.to_string());
    } else {
        lines.push(format!(
            "{} {}",
            s::REMOVE_STOPS_RUNNING_TERMINALS,
            running.join(", ")
        ));
    }
    if task.local {
        lines.push(format!("{} {folder}", s::REMOVE_LOCAL_KEEPS_FOLDER));
    } else {
        lines.push(format!("{} {folder}", s::REMOVE_GIT_DELETES_WORKTREE));
        let branch = task.branch.clone().unwrap_or_default();
        lines.push(if delete_branch {
            format!("{} {branch}", s::REMOVE_GIT_DELETES_BRANCH)
        } else {
            format!("{} {branch}", s::REMOVE_GIT_KEEPS_BRANCH)
        });
    }
    if !unsaved.is_empty() {
        lines.push(if task.local {
            format!(
                "{} ({}) {}",
                s::REMOVE_UNSAVED_LOCAL,
                unsaved.len(),
                unsaved.join(", ")
            )
        } else {
            crate::tr!(REMOVE_TASK_UNSAVED_BODY; ; task.id, unsaved.len(), unsaved.join(", "))
        });
    }
    lines.push(s::REMOVE_CANCEL_CHANGES_NOTHING.into());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(local_tasks: bool) -> Capabilities {
        Capabilities {
            tasks: true,
            local_tasks,
            ..Default::default()
        }
    }

    #[test]
    fn a_newcomer_with_no_repository_starts_on_the_folder_tab() {
        assert!(starts_local(0, caps(true)));
        assert!(
            !starts_local(1, caps(true)),
            "registered repo: Git tab as before"
        );
        assert!(
            !starts_local(0, caps(false)),
            "older podd: never the folder tab"
        );
    }

    #[test]
    fn the_create_button_names_what_it_starts() {
        assert_eq!(create_label(AgentKind::Shell), "만들고 셸 열기");
        assert_eq!(create_label(AgentKind::Claude), "만들고 Claude 시작");
        assert_eq!(create_label(AgentKind::Codex), "만들고 Codex 시작");
    }

    #[test]
    fn folder_names_become_valid_task_names() {
        assert_eq!(folder_task_name(r"C:\work\notes").as_deref(), Some("notes"));
        assert_eq!(
            folder_task_name("C:/work/my notes/").as_deref(),
            Some("my-notes")
        );
        assert_eq!(folder_task_name(r"D:\a..b.lock\").as_deref(), Some("a.b"));
        assert_eq!(folder_task_name(r"C:\x\.hidden").as_deref(), Some("hidden"));
        assert_eq!(
            folder_task_name(r"C:\x\프로젝트"),
            None,
            "user types a name"
        );
        assert_eq!(folder_task_name(r"C:\"), None, "a drive is not a name");
        assert_eq!(folder_task_name(r"C:\x\con"), None, "device name");
        assert_eq!(folder_task_name(&"a".repeat(80)).map(|n| n.len()), Some(64));
    }

    #[test]
    fn a_local_folder_never_registers_git_or_starts_an_agent_by_default() {
        let (add, spec) = task_request(
            TaskForm {
                local: true,
                folder: Some(r"C:\work\plain".into()),
                // Left over from the Git tab: must not leak into a local request.
                repo: Some("sample".into()),
                repo_path: Some(r"C:\work\plain".into()),
                base: Some("main".into()),
                ..Default::default()
            },
            caps(true),
        )
        .unwrap();
        assert_eq!(add, None, "no repo.add for a folder");
        assert_eq!(spec.local_path.as_deref(), Some(r"C:\work\plain"));
        assert_eq!(spec.base, None, "no branch base");
        assert_eq!(spec.repo, "");
        assert_eq!(spec.agent, AgentKind::Shell, "a shell, not a provider");
        assert_eq!(spec.name, "plain", "named after the folder");
    }

    #[test]
    fn a_shell_never_carries_a_prompt() {
        let (_, spec) = task_request(
            TaskForm {
                local: true,
                folder: Some("C:/p".into()),
                name: Some("p".into()),
                prompt: Some("hi".into()),
                ..Default::default()
            },
            caps(true),
        )
        .unwrap();
        assert_eq!(spec.prompt, None);
    }

    #[test]
    fn git_tab_keeps_its_rules() {
        let form = |repo: Option<&str>, path: Option<&str>, name: Option<&str>| TaskForm {
            repo: repo.map(Into::into),
            repo_path: path.map(Into::into),
            name: name.map(Into::into),
            base: Some("dev".into()),
            ..Default::default()
        };
        assert_eq!(
            task_request(form(None, None, Some("x")), caps(true)).unwrap_err(),
            s::CHOOSE_A_REPOSITORY_OR_ENTER_ITS_PATH
        );
        assert_eq!(
            task_request(form(Some("r"), None, None), caps(true)).unwrap_err(),
            s::ENTER_A_TASK_NAME
        );
        let (add, spec) = task_request(form(None, Some("C:/r"), Some("x")), caps(false)).unwrap();
        assert_eq!(add.as_deref(), Some("C:/r"), "registers first");
        assert_eq!((spec.local_path, spec.base.as_deref()), (None, Some("dev")));
        let (add, spec) =
            task_request(form(Some("r"), Some("C:/r"), Some("x")), caps(true)).unwrap();
        assert_eq!((add, spec.repo.as_str()), (None, "r"));
    }

    #[test]
    fn an_older_podd_gets_an_explanation_not_a_git_fallback() {
        let form = TaskForm {
            local: true,
            folder: Some("C:/p".into()),
            name: Some("p".into()),
            ..Default::default()
        };
        assert_eq!(
            task_request(form, caps(false)).unwrap_err(),
            s::LOCAL_TASKS_NEED_A_NEWER_PODD
        );
        let old = SourceError {
            code: Some(codes::METHOD_NOT_FOUND),
            message: "unknown method".into(),
        };
        assert_eq!(local_create_error(&old), s::LOCAL_TASKS_NEED_A_NEWER_PODD);
        let other = SourceError {
            code: Some(codes::INVALID_PARAMS),
            message: "not a directory".into(),
        };
        assert_eq!(local_create_error(&other), "not a directory");
    }

    #[test]
    fn removal_says_what_happens_to_the_folder_terminals_and_edits() {
        let mut local = crate::source::TestBackend::task("@local/notes", "notes", "", &["t1"]);
        local.local = true;
        local.worktree = Some(r"C:\work\notes".into());
        let lines = removal_lines(&local, &["t1".into()], &[], false);
        assert!(lines[0].contains("t1"), "{lines:?}");
        assert!(
            lines[1].contains(r"C:\work\notes") && lines[1].contains("보존"),
            "{lines:?}"
        );
        assert!(!lines.iter().any(|l| l.contains("브랜치")), "{lines:?}");
        let lines = removal_lines(&local, &[], &["a.txt".into()], false);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("a.txt") && l.contains("원본 파일")),
            "{lines:?}"
        );

        let mut git = crate::source::TestBackend::task("sample/fix", "fix", "sample", &["w1"]);
        git.worktree = Some("C:/wt/fix".into());
        let keep = removal_lines(&git, &[], &[], false);
        assert!(
            keep.iter()
                .any(|l| l.contains("C:/wt/fix") && l.contains("삭제")),
            "{keep:?}"
        );
        assert!(
            keep.iter()
                .any(|l| l.contains("pod/fix") && l.contains("남깁니다")),
            "{keep:?}"
        );
        let del = removal_lines(&git, &[], &[], true);
        assert!(
            del.iter()
                .any(|l| l.contains("pod/fix") && l.contains("브랜치도 삭제")),
            "{del:?}"
        );
        assert!(del.last().unwrap().contains("취소"), "{del:?}");
    }
}
