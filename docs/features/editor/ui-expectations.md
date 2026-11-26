# Editor UI expectation fixes

## Scope review (2026-11-26)

Baseline: development `057c36b`. Users should be able to open Ctrl+P in a narrow
editor, read filenames from their left edge, select with the keyboard, and open
the intended file. Keep the wide popup centered, but fit its width to its owning
editor viewport, including split docks and scaled windows.

Users entering a familiar development address should reach the intended HTTP
loopback server; ordinary bare hosts default to HTTPS. Explicit HTTP(S) stays
unchanged. Reject other schemes and embedded credentials. Browser tabs should
survive layout restoration as workspace chrome. Restore an empty address field
and explain how to continue by entering a URL; do not persist page URLs or start
WebView2/network navigation on restore. Remember-page opt-in is deferred: blank
tab restoration completes the workspace workflow without adding sensitive URL
storage or changing the existing WebView2 profile policy.

Users without quota data should see an unavailable state, while remaining quota
and reset states stay intact. `pod-app --help`/`-h` should print usage and exit
before layout, GUI, providers or daemon initialization; malformed/unknown flags
should report an error and exit nonzero. Preserve all existing valid switches
and the release GUI subsystem. No workspace commands/dialogs, project graph,
session discovery, wire protocol, provider collection or dependency changes.

## Acceptance procedure

- Render Ctrl+P with synthetic filenames at 822×674 and 800×600 logical pixels,
  100% and 150% scale, plus a narrower editor viewport and a wide viewport.
  Inspect painted popup/row bounds against the owner viewport, filename left
  edge, wide centering, and Down/Enter selection.
- Test bare localhost/IPv4/IPv6, ordinary bare hosts, explicit HTTP(S), invalid
  schemes, controls, whitespace and credentials. Persist and rebuild the browser
  dock tab; require an empty address, no native browser/pending navigation, and
  the same tab when the open-browser command is invoked again.
- Test unavailable quota in compact status and details, live remaining values,
  and expired reset values. See the [usage guide](../../usage/ai-usage-monitor.md).
- Test help, unknown flags, missing values and existing valid flags. Run the
  newly built executable only with a unique private fixture environment under
  ignored target/qa; check output/exit codes and unchanged layout/state files.
  Never probe an older app executable or a user daemon.
  `cargo test --locked -p pod-app --test cli -- --nocapture` uses Cargo's newly
  built executable, child-only private homes, a unique pipe/worktree/state
  location, a disabled daemon executable override and an empty provider PATH.
  It retains identity/output evidence under `target/qa/editor-cli-*`.
- Run relevant editor/app regression checks, formatting, diff checks and
  `powershell -NoProfile -File tools/check-docs.ps1`. Record blocked checks as
  blocked, including Smart App Control error 4551; do not switch environments.

## Verification (2026-11-26)

Windows, local `Linejin/fix-editor-ui` worktree based on `057c36b`, default debug
test profile, worktree-local Cargo target. No dependency or protocol change.
The implemented scope matches the review above; the popup also limits its height
and scrolls long result lists in short editor panes.

The following freshly built app test executable was used while Cargo was building
the separate CLI integration executable (same toolchain/environment):

```powershell
$appTest = './target/debug/build/pod-app/c43930d3ce38d5d0/out/pod_app-c43930d3ce38d5d0.exe'
& $appTest browser_panel --test-threads=1 --nocapture
& $appTest args_tests --test-threads=1 --nocapture
& $appTest quick_open_fits_narrow_app_editor_viewport --test-threads=1 --nocapture
& $appTest native_qa::editor --test-threads=1
& $appTest layout:: --test-threads=1
& $appTest usage:: --test-threads=1
```

| Check | Result |
|---|---|
| `cargo test --locked -p pod-editor -- --test-threads=1` | 127 passed (97 unit, 9 LSP lifecycle, 10 save UI, 6 tab/LSP, 5 tab UI); 2 real rust-analyzer checks ignored; child Git hooks path set to a new empty target/qa directory |
| `cargo test --locked -p pod-app --bin pod-app --no-run` | Build passed |
| App `browser_panel` | 5 passed, 1 ignored (real WebView2 runtime test) |
| App `args_tests` | 2 passed |
| App `quick_open_fits_narrow_app_editor_viewport` | Passed all 9 viewport/scale cases |
| App `native_qa::editor` | 8 passed, including existing save/close, tab and tree interactions |
| App `layout::` | 9 passed, including existing terminal/editor/chrome persistence |
| App `usage::` | 25 passed, 3 ignored (live Codex, shell collector smoke, extra style sweep) |
| `cargo test --locked -p pod-editor --test tabs_ui quick_open_painted_bounds_fit_owner_and_keyboard_still_opens_selection -- --nocapture` | 1 passed: 8 viewport/scale cases, 20 synthetic files, Page Down/Down/Enter |
| `cargo test --locked -p pod-app --test cli -- --nocapture` | 1 passed: 5 process invocations; help exits 0, unknown/malformed/missing arguments exit 2 |
| `cargo test --locked -p pod-hook --test statusline -- --test-threads=1` | 7 passed |
| `cargo fmt --all -- --check` | Passed after formatting owned changes |
| `git diff --check` | Passed |
| `powershell -NoProfile -File tools/check-docs.ps1` | Passed: 1093 relative paths, 146 Markdown sections |

App paint-phase bounds, in logical pixels (100% scale; 125% and 150% also pass):

| Window | Editor x / width | Popup x / width | Filename x / width |
|---|---|---|---|
| 822×674 | 248 / 574 | 256 / 558 | 269 / 46 |
| 800×600 | 248 / 552 | 256 / 536 | 269 / 46 |
| 1440×960 | 248 / 1192 | 524 / 640 | 537 / 46 |

The editor-only test additionally verifies long filenames at 480×360 and 150%
scale, popup centering and selected-row visibility after keyboard scrolling.
These are real GPUI layout/paint-phase bounds with DirectWrite metrics on the
headless test platform, not a native compositor screenshot.

CLI evidence is retained in ignored `target/qa/editor-cli-H83Fu1`: five
`*-identity.txt`, stdout and stderr files, plus the untouched 36-byte layout
sentinel. The first help process was PID 28624, executable
`target/debug/pod-app.exe`, pipe `pod-editor-cli-15480-editor-cli-H83Fu1`;
the expected state path was inside the fixture's `local/pod/state` and was never
created. Each child received private config, app-data, homes, worktree and mods
paths; provider PATH was empty and daemon startup was disabled. No user app,
user daemon, installed provider, user hook, credential or remote connection was used
for these startup checks.

The tested app executable SHA-256 is
`70DC2232311E5553AAC8370DCA0E697E027DEAA1B4EA1A612EF55AF650CB7818`.
Cargo emitted existing missing-lints-inheritance warnings for the two spike
manifests; all commands above completed successfully. No error 4551 occurred.

Docs updated: `docs/13-editor-and-lsp.md`, `docs/features/editor/README.md`,
`docs/features/editor/AGENTS.md`, this scope/acceptance/results document,
`docs/features/usage/README.md`, `docs/usage/ai-usage-monitor.md`.

Remaining limits: native WebView2 navigation, compositor screenshots, release
GUI-subsystem console attachment and actual provider accounts were not exercised.
The Windows subsystem attribute is unchanged. No security setting was altered.

Coordinator integration documentation: carry these results into docs/25, docs/26
and docs/27; update shared README/CHANGELOG and the app/installation CLI guide as
appropriate. The existing PRIVACY browser statement (starts only on navigation,
separate WebView2 profile) remains true; tab-only restoration can be clarified
there without adding URL retention. No shared document was edited by this worker.
