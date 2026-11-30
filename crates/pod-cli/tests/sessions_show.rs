//! `pod sessions show` against an isolated podd and a synthetic Claude store
//! (docs/18 §8): role-prefixed lines, collapsed tool outputs, and `--follow`
//! printing appended turns until the daemon goes away.
//!
//! Needs `podd.exe` and `pod-holder.exe` next to `pod.exe` (`cargo build -p
//! podd`). Every path the daemon would use stays under a temp root.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use podd::client::Client;
use podd::protocol::*;

const POD: &str = env!("CARGO_BIN_EXE_pod");
const ID: &str = "99999999-2222-4333-8444-555555555555";

struct Env {
    root: PathBuf,
    pipe: String,
    daemon: Option<Child>,
}

impl Env {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("pod-sshow-{tag}-{}-{nanos}", std::process::id());
        let root = std::env::temp_dir().join(&name);
        for d in ["local", "roaming", "home", "state", "worktrees", "mods"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        Env {
            root,
            pipe: format!(r"\\.\pipe\{name}"),
            daemon: None,
        }
    }

    fn command(&self, program: &Path) -> Command {
        let mut c = Command::new(program);
        let r = &self.root;
        c.env("LOCALAPPDATA", r.join("local"))
            .env("APPDATA", r.join("roaming"))
            .env("USERPROFILE", r.join("home"))
            .env("POD_WORKTREES_ROOT", r.join("worktrees"))
            .env("POD_MODS_DIR", r.join("mods"))
            .env("POD_DISCOVER_CLAUDE_DIR", r.join("agents").join("claude"))
            .env("POD_DISCOVER_CODEX_DIR", r.join("agents").join("codex"))
            .env("POD_DISCOVER_PROCESSES", "off")
            .env("POD_PR_POLL", "off")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null());
        for k in ["POD_SOCKET", "POD_TERMINAL_ID", "POD_DAEMON", "POD_HOLDER"] {
            c.env_remove(k);
        }
        c
    }

    fn start_daemon(&mut self) {
        let podd = Path::new(POD).with_file_name("podd.exe");
        let holder = podd.with_file_name("pod-holder.exe");
        assert!(
            podd.exists() && holder.exists(),
            "{} / pod-holder.exe missing: build them first (cargo build -p podd)",
            podd.display()
        );
        let child = self
            .command(&podd)
            .arg("--pipe")
            .arg(&self.pipe)
            .arg("--holder")
            .arg(&holder)
            .arg("--state-dir")
            .arg(self.root.join("state"))
            .arg("--worktrees-root")
            .arg(self.root.join("worktrees"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn podd");
        self.daemon = Some(child);
        let deadline = Instant::now() + Duration::from_secs(10);
        while Client::connect(&self.pipe).is_err() {
            assert!(Instant::now() < deadline, "podd did not listen");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn session_file(&self) -> PathBuf {
        self.root
            .join("agents")
            .join("claude")
            .join("projects")
            .join("demo")
            .join(format!("{ID}.jsonl"))
    }

    fn pod(&self, args: &[&str]) -> Command {
        let mut c = self.command(Path::new(POD));
        c.arg("--pipe").arg(&self.pipe).args(args);
        c
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        if let Ok(mut c) = Client::connect(&self.pipe) {
            let _ = c.call::<ServerStop>(&StopParams { kill: true });
        }
        if let Some(mut d) = self.daemon.take() {
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = d.try_wait() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = d.kill();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn line(kind: &str, cwd: &Path, content: serde_json::Value) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    serde_json::json!({
        "type": kind,
        "sessionId": ID,
        "cwd": cwd.display().to_string(),
        "timestamp": format_ts(now),
        "message": {"role": if kind == "user" {"user"} else {"assistant"}, "content": content},
    })
    .to_string()
        + "\n"
}

/// RFC 3339 of Unix seconds (UTC).
fn format_ts(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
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

fn setup(tag: &str) -> Env {
    let mut env = Env::new(tag);
    let cwd = env.root.join("home");
    let f = env.session_file();
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let body = line("user", &cwd, "Fix the login bug".into())
        + &line(
            "assistant",
            &cwd,
            serde_json::json!([
                {"type": "text", "text": "Looking."},
                {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "cat auth.rs"}}
            ]),
        )
        + &line(
            "user",
            &cwd,
            serde_json::json!([{"type": "tool_result", "tool_use_id": "t1", "content": "SECRET-OUTPUT"}]),
        );
    std::fs::write(&f, body).unwrap();
    env.start_daemon();
    let mut c = Client::connect(&env.pipe).unwrap();
    c.call::<SessionsScan>(&SessionsScanParams {
        enable: true,
        include_hidden: false,
    })
    .unwrap();
    env
}

#[test]
fn show_prints_role_prefixed_lines_with_collapsed_tool_output() {
    let env = setup("show");
    let out = env.pod(&["sessions", "show", ID]).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines[0].starts_with(&format!("claude:{ID} (")) && lines[0].contains("read-only"),
        "{stdout}"
    );
    assert_eq!(
        &lines[1..],
        [
            "user: Fix the login bug",
            "agent: Looking.",
            "tool Bash: cat auth.rs",
            "  (output: 13 chars; --tool-output shows it)",
        ],
        "{stdout}"
    );
    assert!(!stdout.contains("SECRET-OUTPUT"), "collapsed by default");

    let out = env
        .pod(&["sessions", "show", "--tool-output", &format!("claude:{ID}")])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("  | SECRET-OUTPUT"));

    // Unknown session: an error exit.
    let out = env
        .pod(&["sessions", "show", "00000000-0000-4000-8000-000000000000"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn follow_prints_appended_turns_and_exits_when_the_daemon_closes() {
    let env = setup("follow");
    let mut child = env
        .pod(&["sessions", "show", "--follow", ID])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, rx) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        for l in BufReader::new(stdout).lines() {
            let Ok(l) = l else { break };
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let wait_for = |want: &str| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(l) if l == want => return,
                Ok(_) => {}
                Err(e) => panic!("no {want:?}: {e}"),
            }
        }
    };
    wait_for("user: Fix the login bug");
    {
        let cwd = env.root.join("home");
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(env.session_file())
            .unwrap();
        f.write_all(
            line(
                "assistant",
                &cwd,
                serde_json::json!([{"type": "text", "text": "Appended turn"}]),
            )
            .as_bytes(),
        )
        .unwrap();
    }
    wait_for("agent: Appended turn");

    let mut c = Client::connect(&env.pipe).unwrap();
    let _ = c.call::<ServerStop>(&StopParams { kill: true });
    let deadline = Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("pod sessions show --follow did not exit after the daemon stopped");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(!status.success(), "a lost daemon is an error exit");
}
