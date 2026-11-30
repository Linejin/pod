# Privacy and network behavior — draft

This is a source-based disclosure for the current Windows pre-alpha, prepared for
maintainer review before a public binary release and SignPath application. It is
not a completed legal/privacy audit. The maintainer's privacy contact, final
third-party policy links, retention commitments and release-specific verification
are **not yet supplied**. Do not substitute a blanket “no data is transferred”
statement for this draft.

## Behavior found in the source

| Feature | Data / destination / trigger | Control and source evidence |
|---|---|---|
| Agent CLI/chat view (experimental) | Explicitly opening Chat reads only the selected, authenticated local terminal's Codex thread over its local control socket. Follow-up text goes to that agent, whose service and retention policies apply. | Pod keeps displayed text and drafts in panel memory only; no transcript cache or content log. It does not scan rollout files or show tool/reasoning items. [Limits and verification](docs/usage/agent-cli-chat.md). |
| Session discovery (opt-in, off by default) | When turned on, podd reads metadata of the local Claude Code and Codex session records (folder, times, title, optionally the first prompt) and the running agent processes, and stores those summaries in `<state_dir>\sessions\cache.json`. **대화 보기** / `pod sessions show` additionally reads one session's conversation (user and agent text, tool calls; tool outputs collapsed) from its record, only when the user asks for it and only while discovery is on. Nothing is sent over the network. | The conversation is returned to the app or CLI only: it is not cached, not written to the state folder and not logged (the log holds counts and the byte cursor). The app keeps it in the tab's memory and drops it when the tab closes; the saved layout holds only the tab name and it is not restored. Turning discovery off refuses further reads and clears an open tab. [Session discovery §8](docs/18-session-discovery.md#8-대화-보기-읽기-전용-2026-11-30) |
| Local terminals, daemon and hooks | Terminal input/output, working directories, agent status and task state are exchanged over local named pipes and stored on the PC. Logs/terminal output can include secrets printed by other programs. | [client transport](crates/pod-client/src/transport.rs), [installation/data locations](docs/14-install.md). Hooks are optional and modify agent configuration after confirmation. |
| Coding agents and commands | Pod launches user-selected terminal commands, including Claude Code and Codex. Those tools can send source, prompts, terminal context and credentials to their configured services. | Review the chosen tool's configuration and current privacy policy. These programs are not included in the installer; their independent behavior is not covered by a zero-network guarantee. |
| AI usage limits | While the app is open, the installed Codex app server can query the signed-in account's limits. Pod keeps normalized limits and an account-ID hash in memory. With user-configured Claude Code `statusLine`, the local collector stores reported limits, timestamps and a profile identifier under `%LOCALAPPDATA%\Pod\usage`. | The Claude setup is opt-in. Remove the collector from Claude Code settings to disconnect it, and use **기록 지우기** in the usage details to clear its cache. [Collection and retention](docs/usage/ai-usage-monitor.md) |
| A2A CLI | An explicit `pod a2a` command fetches a named peer's Agent Card and sends the requested message text, task/context identifiers or task query to its selected JSON-RPC interface. The interface receives a Bearer token if the user supplies one and the card declares that scheme. | The user selects the peer and may specify a card-advertised interface. Card discovery uses no Bearer token. [A2A transport and authentication](docs/a2a-client.md#safety-rules) |
| A2A project graph | Selecting a configured peer fetches its Agent Card. Reviewing and sending a message transmits the reviewed text and associated A2A identifiers. The open project section can refresh active tasks by ID, and it keeps drafts and remote results in app memory. | The user sets peer URLs and optional credential sources in the app profile and reviews each send. Closing the section stops periodic task refreshes. [Project A2A controls](docs/features/project-graph/README.md#외부-a2a-피어) |
| GitHub pull requests | Git and `gh` contact the repository's configured remote/GitHub service. Push/PR operations can transmit commits, branch names, PR text and review metadata. | [gh commands](crates/pod-forge/src/gh.rs), [PR service](crates/podd/src/server/pr.rs). Review pushes and remote permissions before use. |
| Background PR refresh | Open task PRs are refreshed every **120 seconds** while an app lifecycle subscriber is connected. This contacts the configured GitHub repository without a new click for every poll. | `POD_PR_POLL=off` disables polling; it does not disable explicitly requested Git/GitHub operations. See [PR service](crates/podd/src/server/pr.rs). |
| Remote machines | New profiles use an already installed/logged-in Tailscale client as the private network path. Read-only local `tailscale status --json` identifies the selected peer; raw status, user/account records and login URLs are not logged or saved. The profile stores the entered name/IP, local and peer device IDs and selected mesh IP. System OpenSSH sends Pod protocol and terminal/task/file data to that verified IP; keys/ssh-agent authenticate the SSH user. Existing SSH profiles keep their chosen host. Sessions can reconnect with backoff, rechecking the peer binding each time. | [Tailscale discovery](crates/pod-remote/src/tailscale.rs), [SSH entry point](crates/pod-remote/src/ssh.rs), [enforced options](crates/pod-remote/src/ssh/config.rs), [machine controller](crates/pod-app/src/machines_ui/controller.rs). Disconnect/remove the profile to stop Pod connections. Pod does not install, log in, change ACL/firewall/SSH configuration, or stop the user's separate Tailscale service. |
| Open terminal links | Clicking an HTTP(S) link invokes the default browser, which contacts the selected address under the browser's policies. | [terminal link handler](crates/pod-app/src/term_links.rs). |
| Editor browser | The WebView2 tab loads the address the user enters and any subsequent page or subresource requests. The WebView2 runtime stores site cookies, storage and cache in the Pod app configuration folder under `browser-profile`. | The browser starts on navigation and uses its own WebView2 profile. Pod neither injects native objects nor exposes an app message bridge to pages. [Browser controls and scope](docs/13-editor-and-lsp.md#편집기-브라우저) |
| Extensions | The reviewed JavaScript sandbox does not expose `fetch`, WebSocket or arbitrary process/filesystem modules. This is a limited sandbox observation, not an audit of all dependencies or launched commands. | [sandbox tests](crates/pod-mods/src/runtime.rs). |

Local data locations include `%LOCALAPPDATA%\pod\state`, `podd.log`,
`%APPDATA%\pod`, and worktrees under `%USERPROFILE%\pod\worktrees` (or configured
paths). Uninstallation offers optional data cleanup; worktrees, external agent
profiles and optional retained hooks require separate handling. See the uninstall
documentation before sharing logs or removing data.

No dedicated Pod analytics/telemetry uploader or automatic update checker was
found in the inspected first-party source search. This is **not proof of no
outbound traffic**: framework dependencies, OS services, LSP servers, Git credential
helpers, hooks, extensions and user-launched processes require further audit.
The HTTP dependencies in Cargo.lock are not, by themselves, evidence of what is
sent. Mobile/LAN plans in docs are not evidence that a listener is shipped; the
release's actual enabled features must be checked.

## Required before application / release

Maintainers must confirm the intended disclosure and contact channel, audit the
release build and its dependencies, exercise default and configured network
behavior, supply the relevant GitHub/agent/remote-service privacy policy links,
and document data access/retention and available opt-outs. If data is collected
and sent to systems not specified by the user, the Foundation requires a privacy
policy shown during installation and installer options to disable that behavior.
The current installer has **not** been changed to claim those requirements are
met. Resolve any such findings before asking for approval.
