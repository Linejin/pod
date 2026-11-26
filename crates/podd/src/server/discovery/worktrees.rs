//! Linked Git worktree roots of a registered repository (docs/18 §4): a
//! session that ran in a worktree of the repository outside its folder (for
//! example an Orca worktree) belongs to that repository.
//!
//! Only the small `<checkout>/.git/worktrees/*/gitdir` files are read; no
//! `git` process is spawned. Read only while discovery is on (the callers
//! check `enabled` first).

use std::path::{Path, PathBuf};

#[cfg(test)]
thread_local! {
    /// Calls of [`linked_worktree_roots`] on this thread (tests only).
    pub(super) static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The roots of `repo_checkout`'s linked worktrees, normalized like the
/// registered paths. Each `gitdir` file holds `<root>/.git` (absolute, or
/// relative to its entry folder); whitespace and a trailing newline are
/// trimmed. A `.git` that is a file or missing, an unreadable `worktrees`
/// folder or entry, or a `gitdir` not naming a `.git` gives no root: that is
/// not an error. A root whose folder was deleted (not yet pruned) is kept.
pub(super) fn linked_worktree_roots(repo_checkout: &Path) -> Vec<String> {
    #[cfg(test)]
    READS.with(|r| r.set(r.get() + 1));
    let dir = repo_checkout.join(".git").join("worktrees");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut roots: Vec<String> = entries
        .flatten()
        .filter_map(|e| root_of(&e.path()))
        .map(|r| super::normalized(&r.display().to_string()))
        .collect();
    roots.sort();
    roots.dedup();
    roots
}

fn root_of(entry: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(entry.join("gitdir")).ok()?;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let gitdir = PathBuf::from(text.replace('/', "\\"));
    let gitdir = if gitdir.is_absolute() {
        gitdir
    } else {
        entry.join(gitdir)
    };
    if !gitdir
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case(".git"))
    {
        return None;
    }
    let root = gitdir.parent()?;
    (!root.as_os_str().is_empty()).then(|| root.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let t = std::env::temp_dir().join(format!(
            "podd-linked-{name}-{}-{}",
            std::process::id(),
            crate::now_ms()
        ));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        t
    }

    fn entry(repo: &Path, name: &str, gitdir: &str) {
        let e = repo.join(".git").join("worktrees").join(name);
        std::fs::create_dir_all(&e).unwrap();
        std::fs::write(e.join("gitdir"), gitdir).unwrap();
    }

    fn norm(p: &Path) -> String {
        super::super::normalized(&p.display().to_string())
    }

    #[test]
    fn reads_absolute_forward_slash_and_relative_gitdirs() {
        let t = scratch("abs");
        let repo = t.join("repo");
        let feat = t.join("outside").join("feat");
        std::fs::create_dir_all(&feat).unwrap();
        // Forward slashes plus the trailing newline git writes.
        let fwd = format!("{}\n", feat.join(".git").display()).replace('\\', "/");
        entry(&repo, "feat", &fwd);
        // Relative to the entry folder (`.git/worktrees/rel`).
        std::fs::create_dir_all(t.join("rel-wt")).unwrap();
        entry(&repo, "rel", "../../../../rel-wt/.git\r\n");
        // Not a `.git` path, and an empty file: ignored.
        entry(&repo, "odd", &t.join("odd").display().to_string());
        entry(&repo, "empty", "  \n");
        let roots = linked_worktree_roots(&repo);
        assert_eq!(roots, {
            let mut v = vec![norm(&feat), norm(&t.join("rel-wt"))];
            v.sort();
            v
        });
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn deleted_worktree_folder_is_kept() {
        let t = scratch("gone");
        let repo = t.join("repo");
        let gone = t.join("gone");
        entry(&repo, "gone", &format!("{}\n", gone.join(".git").display()));
        assert_eq!(linked_worktree_roots(&repo), vec![norm(&gone)]);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn dot_git_file_or_missing_worktrees_gives_nothing() {
        let t = scratch("none");
        // `.git` is a file (the checkout is itself a worktree or submodule).
        let file = t.join("file");
        std::fs::create_dir_all(&file).unwrap();
        std::fs::write(file.join(".git"), "gitdir: elsewhere").unwrap();
        assert!(linked_worktree_roots(&file).is_empty());
        // `.git` folder without `worktrees`.
        let plain = t.join("plain");
        std::fs::create_dir_all(plain.join(".git")).unwrap();
        assert!(linked_worktree_roots(&plain).is_empty());
        // `worktrees` is a file.
        std::fs::write(plain.join(".git").join("worktrees"), "x").unwrap();
        assert!(linked_worktree_roots(&plain).is_empty());
        // No checkout at all.
        assert!(linked_worktree_roots(&t.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&t);
    }
}
