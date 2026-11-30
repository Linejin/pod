//! Session cwd -> registered repository / task worktree (docs/18 §4).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Comparable form of a Windows path: `\\?\` prefix removed, `/` -> `\`,
/// lower case, no trailing separator (except a drive root `c:\`).
pub fn norm_path(p: &str) -> String {
    let p = p.trim();
    let p = match p.strip_prefix(r"\\?\UNC\") {
        Some(r) => format!(r"\\{r}"),
        None => p.strip_prefix(r"\\?\").unwrap_or(p).to_string(),
    };
    let mut s: String = p.replace('/', "\\").to_lowercase();
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    if s.len() == 2 && s.ends_with(':') {
        s.push('\\');
    }
    s
}

/// Is `child` equal to `parent` or inside it (on a path-component boundary)?
pub fn is_within(child: &str, parent: &str) -> bool {
    let (c, p) = (norm_path(child), norm_path(parent));
    if p.is_empty() {
        return false;
    }
    c == p
        || (c.starts_with(&p) && (p.ends_with('\\') || c.as_bytes().get(p.len()) == Some(&b'\\')))
}

/// What a session's cwd belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CwdMatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// The linked Git worktree root (as given) that holds the cwd, when that
    /// root won and no task matched. Optional on the wire: older daemons omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<String>,
}

impl CwdMatch {
    pub fn is_empty(&self) -> bool {
        self.repo.is_none() && self.task.is_none()
    }
}

/// One root of a registered repository. A repository's linked Git worktrees
/// are separate entries with the same `name` and `linked: true`.
pub struct RepoPath<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub linked: bool,
}

pub struct TaskPath<'a> {
    pub id: &'a str,
    pub repo: &'a str,
    pub worktree: &'a str,
}

/// The task whose worktree holds `cwd` (deepest wins) with its repository,
/// else the repository whose checkout or linked worktree root holds it
/// (deepest root wins; a linked winner is reported in `worktree`).
pub fn match_cwd(cwd: &str, repos: &[RepoPath], tasks: &[TaskPath]) -> CwdMatch {
    if cwd.trim().is_empty() {
        return CwdMatch::default();
    }
    if let Some(t) = tasks
        .iter()
        .filter(|t| is_within(cwd, t.worktree))
        .max_by_key(|t| norm_path(t.worktree).len())
    {
        return CwdMatch {
            repo: Some(t.repo.to_string()),
            task: Some(t.id.to_string()),
            worktree: None,
        };
    }
    let repo = repos
        .iter()
        .filter(|r| is_within(cwd, r.path))
        // At equal depth a registered checkout beats a linked root (a
        // worktree the user registered as its own repository).
        .max_by_key(|r| (norm_path(r.path).len(), !r.linked));
    CwdMatch {
        repo: repo.map(|r| r.name.to_string()),
        task: None,
        worktree: repo.filter(|r| r.linked).map(|r| r.path.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes() {
        assert_eq!(norm_path(r"C:/Users/Me/Repo/"), r"c:\users\me\repo");
        assert_eq!(norm_path(r"\\?\C:\Repo"), r"c:\repo");
        assert_eq!(norm_path(r"\\?\UNC\srv\share\x"), r"\\srv\share\x");
        assert_eq!(norm_path("C:"), r"c:\");
        assert_eq!(norm_path(r"C:\"), r"c:\");
    }

    #[test]
    fn within_respects_component_boundaries() {
        assert!(is_within(r"C:\src\pod", r"c:\SRC\Pod\"));
        assert!(is_within(r"C:\src\pod\crates\x", r"C:\src\pod"));
        assert!(!is_within(r"C:\src\pod-old", r"C:\src\pod"));
        assert!(is_within(r"C:\anything", r"C:\"));
        assert!(!is_within(r"C:\x", ""));
    }

    #[test]
    fn task_beats_repo_and_deepest_wins() {
        let repos = [
            RepoPath {
                name: "pod",
                path: r"C:\src\pod",
                linked: false,
            },
            RepoPath {
                name: "inner",
                path: r"C:\src\pod\vendor\inner",
                linked: false,
            },
        ];
        let tasks = [TaskPath {
            id: "pod/feat",
            repo: "pod",
            worktree: r"C:\Users\me\pod\worktrees\pod\feat",
        }];
        assert_eq!(
            match_cwd(r"c:\users\me\pod\worktrees\pod\feat\crates", &repos, &tasks),
            CwdMatch {
                repo: Some("pod".into()),
                task: Some("pod/feat".into()),
                worktree: None,
            }
        );
        assert_eq!(
            match_cwd(r"C:\src\pod\vendor\inner\x", &repos, &tasks)
                .repo
                .as_deref(),
            Some("inner")
        );
        assert_eq!(
            match_cwd(r"C:\src\pod", &repos, &tasks).repo.as_deref(),
            Some("pod")
        );
        assert!(match_cwd(r"D:\elsewhere", &repos, &tasks).is_empty());
        assert!(match_cwd("", &repos, &tasks).is_empty());
    }

    fn linked_fixture() -> [RepoPath<'static>; 2] {
        [
            RepoPath {
                name: "pod",
                path: r"C:\src\pod",
                linked: false,
            },
            RepoPath {
                name: "pod",
                path: r"C:\orca\ws\pod-feat",
                linked: true,
            },
        ]
    }

    #[test]
    fn linked_root_matches_its_repo() {
        let m = match_cwd(r"c:\orca\ws\pod-feat\crates", &linked_fixture(), &[]);
        assert_eq!(m.repo.as_deref(), Some("pod"));
        assert_eq!(m.worktree.as_deref(), Some(r"C:\orca\ws\pod-feat"));
        assert!(m.task.is_none());
        // The main checkout is not a linked root.
        let main = match_cwd(r"C:\src\pod\crates", &linked_fixture(), &[]);
        assert_eq!(main.repo.as_deref(), Some("pod"));
        assert!(main.worktree.is_none());
    }

    #[test]
    fn linked_root_respects_prefix_boundary() {
        assert!(match_cwd(r"C:\orca\ws\pod-feat-old", &linked_fixture(), &[]).is_empty());
        assert!(
            match_cwd(r"C:\orca\ws\pod-feat-old\x", &linked_fixture(), &[])
                .worktree
                .is_none()
        );
    }

    #[test]
    fn deeper_linked_root_beats_outer_repo() {
        let repos = [
            RepoPath {
                name: "outer",
                path: r"C:\x",
                linked: false,
            },
            RepoPath {
                name: "inner",
                path: r"C:\x\wt",
                linked: true,
            },
        ];
        let m = match_cwd(r"C:\x\wt\a", &repos, &[]);
        assert_eq!(m.repo.as_deref(), Some("inner"));
        assert_eq!(m.worktree.as_deref(), Some(r"C:\x\wt"));
        let outer = match_cwd(r"C:\x\other", &repos, &[]);
        assert_eq!(outer.repo.as_deref(), Some("outer"));
        assert!(outer.worktree.is_none());
    }

    #[test]
    fn registered_checkout_beats_equal_linked_root() {
        for order in [false, true] {
            let mut repos = vec![
                RepoPath {
                    name: "pod",
                    path: r"C:\orca\ws\pod-feat",
                    linked: true,
                },
                RepoPath {
                    name: "feat",
                    path: r"c:\ORCA\ws\pod-feat\",
                    linked: false,
                },
            ];
            if order {
                repos.reverse();
            }
            let m = match_cwd(r"C:\orca\ws\pod-feat\x", &repos, &[]);
            assert_eq!(m.repo.as_deref(), Some("feat"));
            assert!(m.worktree.is_none());
        }
    }

    #[test]
    fn task_beats_linked_root() {
        let tasks = [TaskPath {
            id: "pod/feat",
            repo: "pod",
            worktree: r"C:\orca\ws\pod-feat",
        }];
        assert_eq!(
            match_cwd(r"C:\orca\ws\pod-feat\src", &linked_fixture(), &tasks),
            CwdMatch {
                repo: Some("pod".into()),
                task: Some("pod/feat".into()),
                worktree: None,
            }
        );
    }

    #[test]
    fn worktree_field_is_optional_on_the_wire() {
        let old: CwdMatch = serde_json::from_str(r#"{"repo":"pod"}"#).unwrap();
        assert!(old.worktree.is_none());
        let json = serde_json::to_string(&CwdMatch {
            repo: Some("pod".into()),
            ..CwdMatch::default()
        })
        .unwrap();
        assert_eq!(json, r#"{"repo":"pod"}"#);
    }
}
