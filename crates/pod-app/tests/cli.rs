//! Exercise Cargo's newly built app only, with a private child environment.
//! Even a startup regression cannot reach a user daemon, providers or layout.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn help_and_invalid_args_exit_without_app_side_effects() {
    let qa = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/qa");
    std::fs::create_dir_all(&qa).unwrap();
    // Keep evidence; never remove an earlier run's artifacts.
    let fixture = tempfile::Builder::new()
        .prefix("editor-cli-")
        .tempdir_in(qa)
        .unwrap()
        .keep();
    let fixture = fixture.canonicalize().unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_pod-app"))
        .canonicalize()
        .unwrap();
    assert_eq!(exe.file_stem().unwrap(), "pod-app");
    let pipe = format!(
        "pod-editor-cli-{}-{}",
        std::process::id(),
        fixture.file_name().unwrap().to_string_lossy()
    );
    let config = fixture.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let layout = config.join("layout.json");
    let sentinel = b"fixture layout must remain untouched";
    std::fs::write(&layout, sentinel).unwrap();
    let local = fixture.join("local");
    let state = local.join("pod/state").join(&pipe);
    for (index, (args, code)) in [
        (vec!["--help"], 0),
        (vec!["-h"], 0),
        (vec!["--unknown-flag"], 2),
        (vec!["--duration", "invalid"], 2),
        (vec!["--command"], 2),
    ]
    .into_iter()
    .enumerate()
    {
        let mut command = Command::new(&exe);
        command.env_clear();
        for key in ["SystemRoot", "WINDIR", "SystemDrive"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        for (key, dir) in [
            ("LOCALAPPDATA", "local"),
            ("APPDATA", "roaming"),
            ("POD_APP_CONFIG_DIR", "config"),
            ("USERPROFILE", "home"),
            ("HOME", "home"),
            ("CLAUDE_CONFIG_DIR", "claude"),
            ("CODEX_HOME", "codex"),
            ("POD_MODS_DIR", "mods"),
            ("POD_USAGE_DIR", "usage"),
            ("POD_WORKTREES_ROOT", "worktrees"),
            ("TEMP", "tmp"),
            ("TMP", "tmp"),
        ] {
            let path = fixture.join(dir);
            std::fs::create_dir_all(&path).unwrap();
            command.env(key, path);
        }
        command
            .env("POD_SOCKET", &pipe)
            .env("PATH", fixture.join("empty-bin"))
            .env("POD_DAEMON", fixture.join("no-daemon.exe"))
            .current_dir(fixture.join("worktrees"))
            .args(["--ui-fixture", "--pipe", &pipe])
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW: preserve redirected output.
        }
        let mut child = command.spawn().unwrap();
        let pid = child.id();
        std::fs::write(
            fixture.join(format!("{index}-identity.txt")),
            format!(
                "pid={pid}\nexe={}\npipe={pipe}\nstate={}\nargs={args:?}\n",
                exe.display(),
                state.display()
            ),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!(
                    "app did not exit for {args:?}; fixture {}",
                    fixture.display()
                );
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let output = child.wait_with_output().unwrap();
        std::fs::write(fixture.join(format!("{index}-stdout.txt")), &output.stdout).unwrap();
        std::fs::write(fixture.join(format!("{index}-stderr.txt")), &output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(code));
        if code == 0 {
            assert!(String::from_utf8_lossy(&output.stdout).contains("Usage: pod-app"));
            assert!(output.stderr.is_empty());
        } else {
            assert!(String::from_utf8_lossy(&output.stderr).contains("Run pod-app --help"));
            assert!(output.stdout.is_empty());
        }
        assert_eq!(std::fs::read(&layout).unwrap(), sentinel);
        assert_eq!(std::fs::read_dir(&config).unwrap().count(), 1);
        assert!(!state.exists(), "no daemon state created");
        assert_eq!(std::fs::read_dir(&local).unwrap().count(), 0);
    }
    eprintln!("private CLI evidence: {}", fixture.display());
}
