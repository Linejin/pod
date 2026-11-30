//! `pod` output across the whole daemon refactor (card D-T3,
//! docs/20-refactor/daemon.md §3; results in
//! docs/20-refactor/daemon-validation.md): the integrated tree prints what
//! the pre-refactor master `64e9530` printed.
//!
//! - `help_tree_matches_the_baseline`: `--version`, the help page of every
//!   command (walked from `pod --help`), `guide` and `server schema`, as exit
//!   code and FNV-64 fingerprints of stdout/stderr. No daemon is involved.
//! - `terminal_flow_matches_the_baseline`: a user's session on an isolated
//!   daemon: status, run a fake agent, wait for idle, send, wait for output,
//!   list, stop the daemon keeping the terminal, start it again, see the
//!   terminal rediscovered, send again, kill, remove, stop. Exit code,
//!   stdout (JSON compared as JSON) and stderr of every command.
//!
//! The file is self-contained on purpose (no dev dependencies, only
//! `podd::client` and `podd::protocol`, which pod-cli reaches on both trees),
//! so the same file builds on `64e9530`, where the golden at the end was
//! recorded: `POD_ACCEPTANCE_OUT=<dir> <test exe>` writes `<dir>/<test>.txt`
//! instead of comparing. A refactor never rewrites the golden. Normalized:
//! temp root, pipe, binary directory, the version, `*_ms`/`*_at`/pid/uptime/
//! `since`/`turn` values and the digits after `pid`/`uptime`/`up` in text.
//!
//! Needs `podd.exe`, `pod-holder.exe` and `examples/fake-agent.exe` next to
//! `pod.exe` (`cargo build -p podd --example fake-agent -p pod-cli --bin
//! pod`). Everything the daemon writes stays under a temp root and USERNAME
//! is a run id, so the default pipe is never the user's.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use podd::client::Client;
use podd::protocol::*;
use serde_json::{Map, Value, json};

const POD: &str = env!("CARGO_BIN_EXE_pod");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const OUT_ENV: &str = "POD_ACCEPTANCE_OUT";

fn bin_dir() -> PathBuf {
    Path::new(POD).parent().unwrap().to_path_buf()
}

fn fixture(rel: &str) -> PathBuf {
    let p = bin_dir().join(rel);
    assert!(
        p.exists(),
        "{} missing: cargo build -p podd --example fake-agent -p pod-cli --bin pod \
         (tests do not run cargo)",
        p.display()
    );
    p
}

// Own copy on purpose, not `pod_test_support::wait::until`: this file must
// also compile on the 64e9530 baseline, where the golden is recorded and that
// crate does not exist (docs/20-refactor/daemon-validation.md, "공용 helper
// 예외").
fn until<T>(what: &str, secs: u64, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn fnv64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn check(name: &str, golden: &str, got: &[String]) {
    let text = got.join("\n") + "\n";
    if let Some(dir) = std::env::var_os(OUT_ENV) {
        let p = PathBuf::from(dir).join(format!("{name}.txt"));
        std::fs::write(&p, &text).unwrap();
        eprintln!("recorded {}", p.display());
        return;
    }
    // The raw string starts with a line break (CRLF in an autocrlf checkout).
    let golden = golden.trim_start_matches(['\r', '\n']);
    let want: Vec<&str> = golden.lines().collect();
    let have: Vec<&str> = text.lines().collect();
    if want == have {
        return;
    }
    let first = want
        .iter()
        .zip(&have)
        .position(|(a, b)| a != b)
        .unwrap_or(want.len().min(have.len()));
    panic!(
        "{name}: differs from the baseline at line {} ({} vs {} lines)\n\
         baseline: {}\n     got: {}\n\nall got:\n{text}",
        first + 1,
        want.len(),
        have.len(),
        want.get(first).unwrap_or(&"<end>"),
        have.get(first).unwrap_or(&"<end>"),
    );
}

// ───────────────────────────── a temp profile ─────────────────────────────

struct Env {
    root: PathBuf,
    run_id: String,
    pipe: String,
    /// (text, placeholder), longest first.
    replace: Vec<(String, String)>,
    daemon: Option<Child>,
    got: Vec<String>,
}

impl Drop for Env {
    fn drop(&mut self) {
        if let Some(mut d) = self.daemon.take() {
            if let Ok(mut c) = Client::connect(&self.pipe) {
                let _ = c.call::<ServerStop>(&StopParams { kill: true });
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline && !matches!(d.try_wait(), Ok(Some(_))) {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = d.kill();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

impl Env {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let run_id = format!("pod-accept-{tag}-{}-{nanos}", std::process::id());
        let root = std::env::temp_dir().join(&run_id);
        for d in ["home", "roaming", "local", "tmp", "state", "agents"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let pipe = format!(r"\\.\pipe\{run_id}");
        let mut replace: Vec<(String, String)> = Vec::new();
        let mut add = |p: &Path, mark: &str| {
            let mut spellings = vec![p.display().to_string()];
            if let Ok(long) = std::fs::canonicalize(p) {
                let s = long.display().to_string();
                spellings.push(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string());
            }
            for s in spellings {
                let s = s.trim_end_matches('\\').to_string();
                for v in [s.clone(), s.replace('\\', "/")] {
                    replace.push((v.to_lowercase(), mark.into()));
                    replace.push((v, mark.into()));
                }
            }
        };
        add(&root, "<ROOT>");
        add(&bin_dir(), "<BIN>");
        add(&std::env::temp_dir(), "<TMP>");
        replace.push((pipe.clone(), "<PIPE>".into()));
        replace.push((run_id.clone(), "<RUN>".into()));
        replace.push((VERSION.into(), "<VERSION>".into()));
        replace.sort_by_key(|(s, _)| std::cmp::Reverse(s.len()));
        replace.dedup();
        Self {
            root,
            run_id,
            pipe,
            replace,
            daemon: None,
            got: Vec::new(),
        }
    }

    fn text(&self, s: &str) -> String {
        let mut s = s.replace("\r\n", "\n");
        for (from, to) in &self.replace {
            s = s.replace(from.as_str(), to);
        }
        mask_numbers_after(
            &s,
            &["pid ", "pid=", "pid: ", "uptime ", "uptime: ", " up "],
        )
    }

    fn value(&self, key: Option<&str>, v: &Value) -> Value {
        if let Some(k) = key
            && volatile(k)
            && !v.is_null()
        {
            return json!("<n>");
        }
        // Bundled or system ConPTY is the machine's setup, not behaviour (a CI
        // runner picked the system one once); command_contract masks it too.
        if key == Some("conpty") && v.is_string() {
            return json!("<CONPTY>");
        }
        match v {
            Value::String(s) => json!(self.text(s)),
            Value::Array(a) => Value::Array(a.iter().map(|x| self.value(None, x)).collect()),
            Value::Object(m) => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.sort();
                let mut out = Map::new();
                for k in keys {
                    out.insert(k.clone(), self.value(Some(k), &m[k]));
                }
                Value::Object(out)
            }
            other => other.clone(),
        }
    }

    /// `pod` with this profile: temp-only home, app data and default pipe.
    fn pod(&self, args: &[&str]) -> (i32, String, String) {
        let out = Command::new(POD)
            .args(args)
            // `pod run` starts terminals in the caller's directory.
            .current_dir(self.root.join("tmp"))
            .env("USERNAME", &self.run_id)
            .env("USERPROFILE", self.root.join("home"))
            .env("HOME", self.root.join("home"))
            .env("APPDATA", self.root.join("roaming"))
            .env("LOCALAPPDATA", self.root.join("local"))
            .env("TEMP", self.root.join("tmp"))
            .env("TMP", self.root.join("tmp"))
            .env_remove("POD_SOCKET")
            .env_remove("POD_TERMINAL_ID")
            .env_remove("POD_DAEMON")
            .stdin(Stdio::null())
            .output()
            .expect("run pod");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    /// `pod --pipe <pipe> <args>`, recorded.
    fn step(&mut self, args: &[&str]) -> (i32, String) {
        let mut full = vec!["--pipe", self.pipe.as_str()];
        full.extend_from_slice(args);
        let full: Vec<String> = full.iter().map(|s| s.to_string()).collect();
        let full: Vec<&str> = full.iter().map(String::as_str).collect();
        let (code, stdout, stderr) = self.pod(&full);
        let shown = match serde_json::from_str::<Value>(&stdout) {
            Ok(v) if args.contains(&"--json") => {
                serde_json::to_string(&self.value(None, &v)).unwrap()
            }
            _ => format!("{:?}", self.text(&stdout)),
        };
        let line = format!(
            "pod {} -> exit {code} stdout {shown} stderr {:?}",
            self.text(&args.join(" ")),
            self.text(&stderr)
        );
        self.got.push(line);
        (code, stdout)
    }

    fn start_daemon(&mut self) {
        let podd = fixture("podd.exe");
        let state = self.root.join("state");
        let child = Command::new(podd)
            .env(
                "POD_DISCOVER_CLAUDE_DIR",
                state.join("agent-stores").join("claude"),
            )
            .env(
                "POD_DISCOVER_CODEX_DIR",
                state.join("agent-stores").join("codex"),
            )
            .env("POD_DISCOVER_PROCESSES", "off")
            .env("POD_MODS_DIR", state.join("extensions"))
            .env("USERNAME", &self.run_id)
            .env_remove("POD_SOCKET")
            .env_remove("POD_TERMINAL_ID")
            .args(["--pipe", &self.pipe, "--holder"])
            .arg(fixture("pod-holder.exe"))
            .arg("--state-dir")
            .arg(&state)
            .arg("--worktrees-root")
            .arg(self.root.join("worktrees"))
            .stdin(Stdio::null())
            .spawn()
            .expect("spawn podd");
        let pipe = self.pipe.clone();
        until("podd listening", 15, || Client::connect(&pipe).ok());
        self.daemon = Some(child);
    }

    fn wait_daemon_exit(&mut self) {
        let mut d = self.daemon.take().expect("a daemon");
        until("podd exit", 15, || {
            matches!(d.try_wait(), Ok(Some(_))).then_some(())
        });
    }
}

/// Values that differ from run to run by nature: times, process ids and the
/// status engine's turn counter.
fn volatile(k: &str) -> bool {
    k.ends_with("_ms")
        || k.ends_with("_at")
        || k.ends_with("_pid")
        || k.starts_with("uptime")
        || ["ms", "pid", "since", "turn"].contains(&k)
}

/// Digits right after one of `marks` become `<n>`.
fn mask_numbers_after(s: &str, marks: &[&str]) -> String {
    let mut out = s.to_string();
    for m in marks {
        let mut res = String::new();
        let mut rest = out.as_str();
        while let Some(i) = rest.find(m) {
            res.push_str(&rest[..i + m.len()]);
            rest = &rest[i + m.len()..];
            let n = rest.chars().take_while(|c| c.is_ascii_digit()).count();
            if n > 0 {
                res.push_str("<n>");
                rest = &rest[n..];
            }
        }
        res.push_str(rest);
        out = res;
    }
    out
}

/// Names under `Commands:` of a help page (not `help`).
fn subcommands(help: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in help.lines() {
        if line == "Commands:" {
            inside = true;
            continue;
        }
        if inside {
            if !line.starts_with("  ") {
                break;
            }
            if line.starts_with("   ") {
                continue;
            }
            let name = line.split_whitespace().next().unwrap_or_default();
            if !name.is_empty() && name != "help" {
                out.push(name.to_string());
            }
        }
    }
    out
}

// ───────────────────────────── tests ─────────────────────────────

#[test]
fn help_tree_matches_the_baseline() {
    let mut e = Env::new("help");
    let (code, out, err) = e.pod(&["--version"]);
    let line = format!(
        "version -> exit {code} stdout {:?} stderr {:?}",
        e.text(&out),
        e.text(&err)
    );
    e.got.push(line);
    let mut queue: Vec<Vec<String>> = vec![Vec::new()];
    let mut pages = 0;
    while let Some(path) = queue.pop() {
        let mut args: Vec<&str> = path.iter().map(String::as_str).collect();
        args.push("--help");
        let (code, out, err) = e.pod(&args);
        pages += 1;
        let line = format!(
            "help [{}] -> exit {code} stdout {:016x} ({} lines) stderr {:016x}",
            path.join(" "),
            fnv64(&e.text(&out)),
            out.lines().count(),
            fnv64(&e.text(&err))
        );
        e.got.push(line);
        for sub in subcommands(&out).into_iter().rev() {
            let mut p = path.clone();
            p.push(sub);
            queue.push(p);
        }
    }
    let pipe = e.run_id.clone();
    for args in [vec!["guide"], vec!["--pipe", &pipe, "server", "schema"]] {
        let (code, out, err) = e.pod(&args);
        let line = format!(
            "{} -> exit {code} stdout {:016x} ({} lines) stderr {:?}",
            e.text(&args.join(" ")),
            fnv64(&e.text(&out)),
            out.lines().count(),
            e.text(&err)
        );
        e.got.push(line);
    }
    assert!(pages > 40, "only {pages} help pages");
    let got = std::mem::take(&mut e.got);
    check("cli-help", HELP_GOLDEN, &got);
}

#[test]
fn terminal_flow_matches_the_baseline() {
    let fake = fixture("examples/fake-agent.exe").display().to_string();
    let mut e = Env::new("flow");
    let log = e
        .root
        .join("agents")
        .join("pastes.log")
        .display()
        .to_string();
    e.step(&["server", "status"]);
    e.start_daemon();
    e.step(&["server", "status"]);
    e.step(&["--json", "server", "status"]);
    e.step(&["--json", "ls"]);
    let loop_arg = format!("paste-loop:{log}");
    e.step(&[
        "run", "--name", "agent", "--cols", "80", "--rows", "24", "--", &fake, &loop_arg,
    ]);
    e.step(&["wait", "agent", "--status", "idle", "--timeout", "30"]);
    e.step(&["send", "agent", "hello acceptance"]);
    e.step(&[
        "wait",
        "agent",
        "--output",
        "> hello acceptance",
        "--timeout",
        "30",
    ]);
    e.step(&[
        "--json",
        "wait",
        "agent",
        "--status",
        "idle",
        "--timeout",
        "30",
    ]);
    e.step(&["--json", "ls"]);
    e.step(&["--json", "status", "agent"]);

    // Stop the daemon, keep the terminal; a new daemon rediscovers it.
    e.step(&["server", "stop"]);
    e.wait_daemon_exit();
    e.step(&["server", "status"]);
    e.start_daemon();
    e.step(&["--json", "ls"]);
    e.step(&["wait", "agent", "--status", "idle", "--timeout", "30"]);
    e.step(&["send", "agent", "after restart"]);
    e.step(&[
        "wait",
        "agent",
        "--output",
        "> after restart",
        "--timeout",
        "30",
    ]);
    e.step(&["wait", "agent", "--status", "idle", "--timeout", "30"]);
    let pastes = std::fs::read_to_string(&log).unwrap_or_default();
    let line = format!("agent submissions {:?}", e.text(&pastes));
    e.got.push(line);

    e.step(&["kill", "agent"]);
    e.step(&["wait", "agent", "--exit", "--timeout", "30"]);
    e.step(&["rm", "agent"]);
    e.step(&["--json", "ls", "--all"]);
    e.step(&["server", "stop", "--kill"]);
    e.wait_daemon_exit();
    let got = std::mem::take(&mut e.got);
    check("cli-flow", FLOW_GOLDEN, &got);
}

// ───────────────────────────── golden (recorded on 64e9530) ─────────────────────────────
// Protocol v20 (docs/17 R4) changed exactly three lines, re-recorded and
// reviewed: `guide` (it prints the protocol number), `server schema` (two
// methods' worth of schema more) and the `server status` protocol.
// Protocol v21 (rm-o2, docs/19 §20) changed the same kinds of lines:
// `guide`, `server schema` (hello `worker`, status `endpoint`, decide
// `person`) and `server status` (protocol 21, `endpoint: full`).
// Protocol v22 (rm-r5, docs/17 R5): `guide`, `server schema` (fs.* and
// review.diff/blob, the hello file limits) and `server status` (22).
// `pod a2a` (docs/a2a-client.md) added one command: the `pod --help` page
// (one line more) and the seven `help [a2a ...]` pages, re-recorded and
// reviewed; no other line changed.
// `pod sessions show` (docs/18 §8) changed `help [sessions]` (one line more),
// added `help [sessions show]` and `server schema` (the additive
// `sessions.transcript`); no other line changed.

const HELP_GOLDEN: &str = r##"
version -> exit 0 stdout "pod <VERSION>\n" stderr ""
help [] -> exit 0 stdout d59bab437df6d0bf (41 lines) stderr cbf29ce484222325
help [run] -> exit 0 stdout 8f2400b3a52e4eee (19 lines) stderr cbf29ce484222325
help [ls] -> exit 0 stdout c345523c271685c5 (10 lines) stderr cbf29ce484222325
help [keep] -> exit 0 stdout b8fdd06f7b1031f6 (13 lines) stderr cbf29ce484222325
help [send] -> exit 0 stdout beb86aefb434967c (15 lines) stderr cbf29ce484222325
help [keys] -> exit 0 stdout b15947611bdf3032 (13 lines) stderr cbf29ce484222325
help [read] -> exit 0 stdout 735b7df36af3f30d (15 lines) stderr cbf29ce484222325
help [wait] -> exit 0 stdout 132812e7c03af824 (18 lines) stderr cbf29ce484222325
help [resize] -> exit 0 stdout 480953dde3c47ef9 (14 lines) stderr cbf29ce484222325
help [attach] -> exit 0 stdout 4ce89203288494df (14 lines) stderr cbf29ce484222325
help [status] -> exit 0 stdout 48c17afce54f0757 (12 lines) stderr cbf29ce484222325
help [ack] -> exit 0 stdout e66817499d4bb737 (12 lines) stderr cbf29ce484222325
help [hooks] -> exit 0 stdout 71471bdb58509881 (15 lines) stderr cbf29ce484222325
help [hooks install] -> exit 0 stdout 706b24a1edfc4a0f (55 lines) stderr cbf29ce484222325
help [hooks uninstall] -> exit 0 stdout f036ec5417402324 (47 lines) stderr cbf29ce484222325
help [hooks status] -> exit 0 stdout d7836a5fac72e86b (47 lines) stderr cbf29ce484222325
help [kill] -> exit 0 stdout dc28fb6809eb15af (12 lines) stderr cbf29ce484222325
help [rm] -> exit 0 stdout 1ef2e27b6e96f033 (13 lines) stderr cbf29ce484222325
help [repo] -> exit 0 stdout 54774daa435d080e (18 lines) stderr cbf29ce484222325
help [repo add] -> exit 0 stdout a4bc173b1c6b550f (13 lines) stderr cbf29ce484222325
help [repo ls] -> exit 0 stdout eb7dfa428ddc2e8d (9 lines) stderr cbf29ce484222325
help [repo rm] -> exit 0 stdout 80c124ac0fb22a23 (12 lines) stderr cbf29ce484222325
help [repo config] -> exit 0 stdout 0be4c5f461c8422e (13 lines) stderr cbf29ce484222325
help [repo trust] -> exit 0 stdout 4a5a7778b1877b9e (15 lines) stderr cbf29ce484222325
help [repo set] -> exit 0 stdout 1115eac9b5ba76ed (16 lines) stderr cbf29ce484222325
help [task] -> exit 0 stdout db70fa3f548608a0 (23 lines) stderr cbf29ce484222325
help [task new] -> exit 0 stdout 77b031dc1b0aff02 (26 lines) stderr cbf29ce484222325
help [task ls] -> exit 0 stdout 2ca5b8b8e98a9c3d (10 lines) stderr cbf29ce484222325
help [task show] -> exit 0 stdout 6f947dc41dc5b61a (12 lines) stderr cbf29ce484222325
help [task diff] -> exit 0 stdout c627b50bdc9d2794 (12 lines) stderr cbf29ce484222325
help [task touch] -> exit 0 stdout 135e04fb885e3a98 (13 lines) stderr cbf29ce484222325
help [task rm] -> exit 0 stdout 088c66ee28eef182 (14 lines) stderr cbf29ce484222325
help [task archive] -> exit 0 stdout bc24d4f0e8ce6527 (14 lines) stderr cbf29ce484222325
help [task unarchive] -> exit 0 stdout d18ee3f2d939fd97 (13 lines) stderr cbf29ce484222325
help [task resume] -> exit 0 stdout 5ba64ad2b0c5681e (14 lines) stderr cbf29ce484222325
help [task cleanup] -> exit 0 stdout dba512c5b235401e (11 lines) stderr cbf29ce484222325
help [task suggest-name] -> exit 0 stdout 75f0af3cfa8c4cd9 (12 lines) stderr cbf29ce484222325
help [review] -> exit 0 stdout 6c50a3da3f6beae0 (19 lines) stderr cbf29ce484222325
help [review add] -> exit 0 stdout 6271508e1b817665 (18 lines) stderr cbf29ce484222325
help [review ls] -> exit 0 stdout 4345d7e18431deab (13 lines) stderr cbf29ce484222325
help [review send] -> exit 0 stdout 64ce3a1cdb86100a (17 lines) stderr cbf29ce484222325
help [review resolve] -> exit 0 stdout 523665476fbb27f4 (14 lines) stderr cbf29ce484222325
help [review rm] -> exit 0 stdout 0b6e20da4121eeda (12 lines) stderr cbf29ce484222325
help [review deliveries] -> exit 0 stdout 6fcaf1c5a836265c (12 lines) stderr cbf29ce484222325
help [review cancel] -> exit 0 stdout 31a62109037dc8d4 (12 lines) stderr cbf29ce484222325
help [group] -> exit 0 stdout 5f40d67e6568aa22 (19 lines) stderr cbf29ce484222325
help [group new] -> exit 0 stdout 740669c7a567ff92 (17 lines) stderr cbf29ce484222325
help [group ls] -> exit 0 stdout 34375978ca9f12e4 (10 lines) stderr cbf29ce484222325
help [group show] -> exit 0 stdout e4c8a3a019c3040b (12 lines) stderr cbf29ce484222325
help [group compare] -> exit 0 stdout c371b9a10976e272 (12 lines) stderr cbf29ce484222325
help [group check] -> exit 0 stdout 897eb654444292b8 (16 lines) stderr cbf29ce484222325
help [group pick] -> exit 0 stdout e233f57ba3076e6b (16 lines) stderr cbf29ce484222325
help [group rm] -> exit 0 stdout 67e398b8134efb11 (12 lines) stderr cbf29ce484222325
help [orch] -> exit 0 stdout 4e0e1363ef016673 (26 lines) stderr cbf29ce484222325
help [orch run] -> exit 0 stdout 4e2dcaf5cee9dfb1 (15 lines) stderr cbf29ce484222325
help [orch run new] -> exit 0 stdout 0467905f7760a09a (10 lines) stderr cbf29ce484222325
help [orch run ls] -> exit 0 stdout b7579955204121ad (8 lines) stderr cbf29ce484222325
help [orch run show] -> exit 0 stdout 906feb38c1e5e652 (10 lines) stderr cbf29ce484222325
help [orch item] -> exit 0 stdout 6365ec2acd234461 (15 lines) stderr cbf29ce484222325
help [orch item add] -> exit 0 stdout d3078ade23c3425b (13 lines) stderr cbf29ce484222325
help [orch item ls] -> exit 0 stdout c3aca54fef555695 (9 lines) stderr cbf29ce484222325
help [orch item reopen] -> exit 0 stdout 8cc8d2db8ddffbd2 (12 lines) stderr cbf29ce484222325
help [orch worker] -> exit 0 stdout 4d19899624d765a8 (20 lines) stderr cbf29ce484222325
help [orch worker start] -> exit 0 stdout 6915c47cc54606e5 (23 lines) stderr cbf29ce484222325
help [orch worker show] -> exit 0 stdout 1e66aaa3d7eb4dbb (10 lines) stderr cbf29ce484222325
help [orch worker read] -> exit 0 stdout 5417f550c7b36af1 (13 lines) stderr cbf29ce484222325
help [orch worker stop] -> exit 0 stdout a22c511d5f26ba9f (12 lines) stderr cbf29ce484222325
help [orch worker abandon] -> exit 0 stdout 053f5d78f5455304 (12 lines) stderr cbf29ce484222325
help [orch worker keep] -> exit 0 stdout bccf68149ac79406 (12 lines) stderr cbf29ce484222325
help [orch worker release] -> exit 0 stdout 8e238b85f86ff8cf (12 lines) stderr cbf29ce484222325
help [orch worker pr] -> exit 0 stdout 4e427b920151997a (18 lines) stderr cbf29ce484222325
help [orch workers] -> exit 0 stdout 203cfab8e116a882 (10 lines) stderr cbf29ce484222325
help [orch queue] -> exit 0 stdout d7d2e7317288a84f (10 lines) stderr cbf29ce484222325
help [orch limits] -> exit 0 stdout f02952d19765f9dd (11 lines) stderr cbf29ce484222325
help [orch gate] -> exit 0 stdout d1afa939bb206d7a (14 lines) stderr cbf29ce484222325
help [orch gate request] -> exit 0 stdout d2bc8ba5f327037f (17 lines) stderr cbf29ce484222325
help [orch gate decide] -> exit 0 stdout fbb514c39a375790 (15 lines) stderr cbf29ce484222325
help [orch send] -> exit 0 stdout 0202a8244e806b72 (17 lines) stderr cbf29ce484222325
help [orch check] -> exit 0 stdout 119bca05ec68a115 (13 lines) stderr cbf29ce484222325
help [orch reply] -> exit 0 stdout b2a80eb6101f37ae (12 lines) stderr cbf29ce484222325
help [orch ask] -> exit 0 stdout 0fa0643155612c64 (12 lines) stderr cbf29ce484222325
help [orch done] -> exit 0 stdout f203992322cc5c88 (14 lines) stderr cbf29ce484222325
help [orch wait] -> exit 0 stdout c721099bbc474ba5 (10 lines) stderr cbf29ce484222325
help [orch commit] -> exit 0 stdout 3723368a05fdffed (15 lines) stderr cbf29ce484222325
help [gate] -> exit 0 stdout 7ac1ebf4e66b5cef (17 lines) stderr cbf29ce484222325
help [gate request] -> exit 0 stdout be5f71d186fc08d5 (18 lines) stderr cbf29ce484222325
help [gate ls] -> exit 0 stdout 247926ad54d9babc (12 lines) stderr cbf29ce484222325
help [gate show] -> exit 0 stdout 48f934f1fb6b5e70 (10 lines) stderr cbf29ce484222325
help [gate approve] -> exit 0 stdout e9ef3fe943ef71e1 (12 lines) stderr cbf29ce484222325
help [gate reject] -> exit 0 stdout 0f12c1018b2c99e0 (11 lines) stderr cbf29ce484222325
help [pr] -> exit 0 stdout 84ef30baf568dd7b (16 lines) stderr cbf29ce484222325
help [pr status] -> exit 0 stdout 9af9a822af688965 (13 lines) stderr cbf29ce484222325
help [pr create] -> exit 0 stdout 31cae783d034adbd (18 lines) stderr cbf29ce484222325
help [pr merge] -> exit 0 stdout cbcf227a904aa7f9 (14 lines) stderr cbf29ce484222325
help [pr open] -> exit 0 stdout 997e9a6ba2188533 (13 lines) stderr cbf29ce484222325
help [sessions] -> exit 0 stdout dde0acfbc065c139 (19 lines) stderr cbf29ce484222325
help [sessions list] -> exit 0 stdout eb4a247d71c2e6a5 (10 lines) stderr cbf29ce484222325
help [sessions scan] -> exit 0 stdout 9bd2d7cfd5bda8b4 (10 lines) stderr cbf29ce484222325
help [sessions settings] -> exit 0 stdout 1657ab3e8acb04a8 (11 lines) stderr cbf29ce484222325
help [sessions register] -> exit 0 stdout 4ce6740e7da95fc8 (14 lines) stderr cbf29ce484222325
help [sessions resume] -> exit 0 stdout 6743e43803200cef (13 lines) stderr cbf29ce484222325
help [sessions hide] -> exit 0 stdout 2e67a2baba041cc7 (13 lines) stderr cbf29ce484222325
help [sessions show] -> exit 0 stdout f85258a57fa613fd (15 lines) stderr cbf29ce484222325
help [mobile] -> exit 0 stdout 2dd01e2906d7d04e (17 lines) stderr cbf29ce484222325
help [mobile devices] -> exit 0 stdout 8d04fa4953aba426 (9 lines) stderr cbf29ce484222325
help [mobile revoke] -> exit 0 stdout be7ee926e59086c1 (13 lines) stderr cbf29ce484222325
help [mobile policy] -> exit 0 stdout 635875f6d9dde682 (16 lines) stderr cbf29ce484222325
help [mobile audit] -> exit 0 stdout ae04b4aac76812f9 (11 lines) stderr cbf29ce484222325
help [mobile settings] -> exit 0 stdout fbb0d93b4df36d68 (10 lines) stderr cbf29ce484222325
help [server] -> exit 0 stdout 2caa342ecae13ba2 (15 lines) stderr cbf29ce484222325
help [server status] -> exit 0 stdout 6ea28e5fcbab0ee4 (9 lines) stderr cbf29ce484222325
help [server stop] -> exit 0 stdout 3beff316d8eb0eb5 (10 lines) stderr cbf29ce484222325
help [server schema] -> exit 0 stdout ad1f625422f24fb1 (9 lines) stderr cbf29ce484222325
help [remote-stdio] -> exit 0 stdout 6e55f30197e6ce08 (9 lines) stderr cbf29ce484222325
help [machine] -> exit 0 stdout a8c350ea23576ff2 (18 lines) stderr cbf29ce484222325
help [machine add] -> exit 0 stdout 91da7be6a9beaba2 (18 lines) stderr cbf29ce484222325
help [machine list] -> exit 0 stdout a9e9245b41a7a46a (9 lines) stderr cbf29ce484222325
help [machine peers] -> exit 0 stdout de41b626950188a0 (9 lines) stderr cbf29ce484222325
help [machine set-target] -> exit 0 stdout 15e3ba63f257a839 (14 lines) stderr cbf29ce484222325
help [machine remove] -> exit 0 stdout 285ca1186b7a6fe4 (12 lines) stderr cbf29ce484222325
help [machine test] -> exit 0 stdout 88ca2517681c8d79 (12 lines) stderr cbf29ce484222325
help [guide] -> exit 0 stdout 08c2d4cc8ca97a9c (14 lines) stderr cbf29ce484222325
help [guide orchestration] -> exit 0 stdout a5983fa0f323c15a (10 lines) stderr cbf29ce484222325
help [guide install] -> exit 0 stdout a383dc8373e16346 (27 lines) stderr cbf29ce484222325
help [a2a] -> exit 0 stdout 67aabd8cb22cde03 (15 lines) stderr cbf29ce484222325
help [a2a card] -> exit 0 stdout 3b7188bf76e03ac1 (14 lines) stderr cbf29ce484222325
help [a2a send] -> exit 0 stdout 7f38f4af03fcf529 (25 lines) stderr cbf29ce484222325
help [a2a task] -> exit 0 stdout 2893379946b0bfd8 (15 lines) stderr cbf29ce484222325
help [a2a task show] -> exit 0 stdout 596614e30e682461 (20 lines) stderr cbf29ce484222325
help [a2a task list] -> exit 0 stdout 39aa8f1b5779ebff (22 lines) stderr cbf29ce484222325
help [a2a task cancel] -> exit 0 stdout 59686bb90c79733c (19 lines) stderr cbf29ce484222325
guide -> exit 0 stdout c52b43dc98440dd9 (8 lines) stderr ""
--pipe <RUN> server schema -> exit 0 stdout 75a703c2de35401a (39900 lines) stderr ""
"##;

const FLOW_GOLDEN: &str = r##"
pod server status -> exit 3 stdout "podd is not running (<PIPE>)\n" stderr ""
pod server status -> exit 0 stdout "podd <VERSION> running: pid <n>, pipe <PIPE>, up <n>s, terminals 0 (0 running)\n" stderr ""
pod --json server status -> exit 0 stdout {"endpoint":"full","pid":"<n>","pipe":"<PIPE>","protocol":22,"running":0,"started_ms":"<n>","state_dir":"<ROOT>\\state","terminals":0,"uptime_ms":"<n>","version":"<VERSION>"} stderr ""
pod --json ls -> exit 0 stdout {"retention_ms":"<n>","terminals":[]} stderr ""
pod run --name agent --cols 80 --rows 24 -- <BIN>\examples/fake-agent.exe paste-loop:<ROOT>\agents\pastes.log -> exit 0 stdout "t1\n" stderr ""
pod wait agent --status idle --timeout 30 -> exit 0 stdout "t1 idle (turn 0)\n" stderr ""
pod send agent hello acceptance -> exit 0 stdout "" stderr ""
pod wait agent --output > hello acceptance --timeout 30 -> exit 0 stdout "t1 matched\n" stderr ""
pod --json wait agent --status idle --timeout 30 -> exit 0 stdout {"outcome":"matched","status":{"badge":"idle","blocked_children":0,"confidence":0.9,"hooks_accepted":0,"hooks_rejected":0,"records":0,"running_children":0,"since":"<n>","source":"osc","state":"idle","turn":"<n>"},"terminal":{"argv":["<BIN>\\examples/fake-agent.exe","paste-loop:<ROOT>\\agents\\pastes.log"],"attached":0,"cols":80,"conpty":"<CONPTY>","created_ms":"<n>","cwd":"<ROOT>\\tmp","holder_pid":"<n>","id":"t1","killed":false,"lost":false,"name":"agent","pid":"<n>","rows":24,"state":"running","status":{"badge":"idle","blocked_children":0,"confidence":0.9,"hooks_accepted":0,"hooks_rejected":0,"records":0,"running_children":0,"since":"<n>","source":"osc","state":"idle","turn":"<n>"}},"waited_ms":"<n>"} stderr ""
pod --json ls -> exit 0 stdout {"retention_ms":"<n>","terminals":[{"argv":["<BIN>\\examples/fake-agent.exe","paste-loop:<ROOT>\\agents\\pastes.log"],"attached":0,"cols":80,"conpty":"<CONPTY>","created_ms":"<n>","cwd":"<ROOT>\\tmp","holder_pid":"<n>","id":"t1","killed":false,"lost":false,"name":"agent","pid":"<n>","rows":24,"state":"running","status":{"badge":"idle","blocked_children":0,"confidence":0.9,"hooks_accepted":0,"hooks_rejected":0,"records":0,"running_children":0,"since":"<n>","source":"osc","state":"idle","turn":"<n>"}}]} stderr ""
pod --json status agent -> exit 0 stdout {"badge":"idle","blocked_children":0,"confidence":0.9,"hooks_accepted":0,"hooks_rejected":0,"records":0,"running_children":0,"since":"<n>","source":"osc","state":"idle","turn":"<n>"} stderr ""
pod server stop -> exit 0 stdout "podd stopped (1 running terminal(s) stay alive in their holders)\n" stderr ""
pod server status -> exit 3 stdout "podd is not running (<PIPE>)\n" stderr ""
pod --json ls -> exit 0 stdout {"retention_ms":"<n>","terminals":[{"argv":["<BIN>\\examples/fake-agent.exe","paste-loop:<ROOT>\\agents\\pastes.log"],"attached":0,"cols":80,"conpty":"<CONPTY>","created_ms":"<n>","cwd":"<ROOT>\\tmp","holder_pid":"<n>","id":"t1","killed":false,"lost":false,"name":"agent","pid":"<n>","rows":24,"state":"running","status":{"badge":"idle","blocked_children":0,"confidence":0.9,"hooks_accepted":0,"hooks_rejected":0,"records":0,"running_children":0,"since":"<n>","source":"osc","state":"idle","turn":"<n>"}}]} stderr ""
pod wait agent --status idle --timeout 30 -> exit 0 stdout "t1 idle (turn 1)\n" stderr ""
pod send agent after restart -> exit 0 stdout "" stderr ""
pod wait agent --output > after restart --timeout 30 -> exit 0 stdout "t1 matched\n" stderr ""
pod wait agent --status idle --timeout 30 -> exit 0 stdout "t1 idle (turn 2)\n" stderr ""
agent submissions "hello acceptance\n<<<END pastes=0>>>\nafter restart\n<<<END pastes=0>>>\n"
pod kill agent -> exit 0 stdout "t1 killed (code 1)\n" stderr ""
pod wait agent --exit --timeout 30 -> exit 0 stdout "t1 exited (code 1)\n" stderr ""
pod rm agent -> exit 0 stdout "t1 removed\n" stderr ""
pod --json ls --all -> exit 0 stdout {"retention_ms":"<n>","terminals":[]} stderr ""
pod server stop --kill -> exit 0 stdout "podd stopped (killed 0 running terminal(s))\n" stderr ""
"##;
