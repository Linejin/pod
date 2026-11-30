# 세션 찾기: 이 PC의 에이전트 세션을 Pod에 등록

2026-11-25 추가: [CLI / 채팅 보기](usage/agent-cli-chat.md)는 선택한 로컬 Pod
터미널의 인증된 훅·현재 프로세스 소유권·공급자 thread를 별도로 검증한다.
발견의 옵트인 기본값은 그대로이며 `guessed`나 cwd 일치만으로 채팅 내용을
읽거나 메시지를 보낼 수 없다. 전환은 `sessions.resume`을 호출하지 않는다.

작성일: 2026-11-10 (대화 보기 §8: 2026-11-30) · 코드: `crates/pod-discover`, `crates/podd/src/server/discovery.rs`·`discovery_protocol.rs`, `crates/pod-cli/src/sessions.rs`, `crates/pod-app/src/sessions_ui.rs` · 관련: [03 (podd 프로토콜)](03-podd-p0.md), [08 (저장소·작업)](08-tasks.md), [04](04-status-detection-research.md)·[07 (상태)](07-pod-status.md)

Pod 밖에서 시작한 Claude Code·Codex 세션(지난 세션과 지금 도는 세션)을 찾아 "발견된 세션" 목록에 보여 주고, Pod 저장소·작업에 연결하고, Pod 터미널에서 이어서 실행(재개)할 수 있게 한다.

---

## 1. 결정

| 항목 | 결정 | 이유 |
|---|---|---|
| 기본값 | **꺼짐**. "발견된 세션" 화면의 설명과 "세션 찾기 켜기" 버튼, 또는 `pod sessions scan --enable`로 켠다 | 다른 앱의 대화 기록(개인 데이터)을 읽는 기능이다. 사용자가 무엇을 읽는지 보고 직접 켜야 한다. 꺼져 있으면 디스크도 프로세스도 읽지 않는다 |
| 첫 프롬프트 미리보기 | 켜면 기본 **켜짐**, 화면·`pod sessions settings --preview off`로 끈다 | 세션을 알아보는 데 가장 쓸모 있는 정보다. 끄면 저장된 요약도 바로 지운다(화면 공유 대비) |
| 접근 | **읽기 전용**. 에이전트 파일을 고치거나 옮기거나 지우지 않고, 에이전트 설정도 쓰지 않는다. 네트워크 없음 | 남의 데이터 저장소다 |
| 저장 | `<state_dir>\sessions\sessions.json`(설정·숨김·연결)과 `cache.json`(스캔 캐시). 끄면 `cache.json`과 메모리의 결과를 지우고 숨김·연결만 남긴다. 요약은 이 PC의 podd 상태에만 있다. 요약이 들어갈 수 있는 파일은 `cache.json`, `cache.json.tmp`, 옛 버전의 `cache.corrupt-*.json`뿐이고, 끄면 셋 다 지운다. 쓰기에 실패한 임시 파일은 바로 지우고, 깨진 `cache.json`은 옮기지 않고 지운다(다음 스캔이 다시 만든다). 디스크 반영(설정 저장·캐시 삭제)이 실패하면 메모리는 이미 꺼짐/비공개로 바뀐 채 `-32043 PERSIST_FAILED`(`data = {paths, error}`)로 알리고, 다음 `sessions.*` 호출과 podd 시작 때 다시 시도한다(security-04) | 다른 상태 파일과 같은 규칙(임시 파일 → rename, 깨진 `sessions.json`은 `.corrupt-<ms>`로 옮김) |
| 범위(v1) | Claude Code, Codex CLI. `Source` 트레이트로 추가 가능 | 나중: Gemini CLI, Aider, OpenCode 등 |
| 재개 | 에이전트 자신의 재개 명령을 **세션의 cwd에서 새 Pod 터미널**로 실행 | 세션 기록은 에이전트가 소유한다. Pod는 대화 내용을 옮기지 않는다 |

## 2. 출처 (관측한 로컬 형식, 2026-11 기준)

형식은 공개 문서가 아니므로 언제든 바뀐다. 파서는 모르는 줄·필드·깨진 줄을 건너뛰고, 아무것도 못 읽으면 그 파일을 빼며 **절대 패닉하지 않는다**.

| 에이전트 | 지난 세션 | 실행 중 |
|---|---|---|
| Claude Code (`CLAUDE_CONFIG_DIR`, 기본 `%USERPROFILE%\.claude`) | `projects\<인코딩된 cwd>\<세션 UUID>.jsonl`. 줄마다 JSON. `sessionId`·`cwd`·`gitBranch`·`version`·`timestamp`, `type:"user"`의 첫 사용자 메시지, `message.model`, `type:"ai-title"`/`"summary"`(제목). 하위 폴더(서브에이전트 기록)는 보지 않는다 | `sessions\<pid>.json`(`pid`·`sessionId`·`cwd`). pid가 살아 있고 프로세스 이름이 맞을 때만 믿는다 |
| Codex CLI (`CODEX_HOME`, 기본 `%USERPROFILE%\.codex`) | `sessions\YYYY\MM\DD\rollout-*.jsonl`. 첫 줄 `session_meta`(id·cwd·timestamp·cli_version·git.branch·source), `turn_context.model`, 첫 `user_message`. 제목은 `session_index.jsonl`(`id`·`thread_name`) | 명령줄에 `resume <UUID>`가 있으면 그 세션. 없으면 같은 cwd에서 프로세스 시작 뒤 수정된 가장 최근 세션(추정, `guessed`) |

**다른 앱이 연 세션(2026-11-26 확인)**: 출처는 공급자의 기록 폴더이지 세션을 띄운 앱이 아니다. Orca, VS Code 확장, 다른 터미널이 Claude Code나 Codex를 실행해도 같은 홈(`CLAUDE_CONFIG_DIR`/`CODEX_HOME`, 없으면 기본 폴더)에 기록하면 그대로 보이고, 시작 방식은 `origin`(Claude entrypoint, Codex `source`)에 남는다. 이 PC의 Orca 작업자 터미널은 `ORCA_CLAUDE_CONFIG_DIR`가 기본 `.claude`를, `CODEX_HOME`·`ORCA_CODEX_HOME`이 기본 `.codex`를 가리켰다(코디네이터가 메타데이터만 확인). podd는 **자기 프로세스의** 환경 변수로 공급자마다 홈 하나만 읽으므로, 다른 홈을 쓰는 호스트의 세션은 podd를 그 `CLAUDE_CONFIG_DIR`/`CODEX_HOME`으로 실행해야 보인다. 저장소 폴더 밖의 Orca worktree(`<Orca 작업 공간>\<이름>`)에서 연 세션은 그 worktree가 등록 저장소의 linked worktree이면 §4 자동 연결로 그 저장소에 속한다(2026-11-26). 앱 고유의 기록은 출처가 아니며 읽지 않는다: Orca는 `%APPDATA%\orca` 아래에 `terminal-history`(작업 공간 경로별), `agent-session-runtimes`(세션별 JSON), `claude-agent-view`, `agent-model-catalog.db`, `codex-runtime-home` 등을 둔다(파일 이름·개수만 확인, 내용은 읽지 않음). 확인 시점의 `codex-runtime-home`에는 JSONL 기록이 없어 Codex 세션은 기본 `.codex\sessions`에 남는 것으로 보였다. Claude 데스크톱 채팅, Gemini CLI·Aider·OpenCode, 다른 IDE의 자체 에이전트 기록도 범위 밖이다.

시험용으로 `POD_DISCOVER_CLAUDE_DIR`·`POD_DISCOVER_CODEX_DIR`가 위치를 덮어쓰고, `POD_DISCOVER_PROCESSES=off`가 프로세스 스캔을 끈다.

**실행 중인 프로세스**: Toolhelp 스냅샷으로 pid·부모·실행 파일 이름을 얻고, 후보(`claude.exe`, `codex.exe`, 명령줄이 에이전트인 `node.exe`)만 명령줄(`NtQueryInformationProcess`)과 cwd(PEB 읽기, 같은 사용자 프로세스만)를 읽는다. `codex app-server`·`mcp` 같은 비대화형 하위 명령은 뺀다. 같은 에이전트의 부모·자식 프로세스(셰임 → 실제 바이너리)는 가장 바깥 하나로 합친다. 실행 파일 이름이 같은 데스크톱 앱(Store 설치 `WindowsApps` 경로, Electron 보조 프로세스의 `--type=`)은 세션이 아니다. 부모 pid가 자식보다 늦게 만들어졌으면 재사용된 pid로 보고 사슬을 끊는다.

**Pod 터미널과 중복 제거**: 조상 사슬에 Pod 터미널의 자식 pid나 holder pid가 있으면 그 Pod 터미널 안의 세션이다(`pod_terminal`). 목록에는 "실행 중 (Pod)"으로 보이고 해당 터미널로 이동만 한다. 그 밖의 실행 중 세션은 "실행 중 (다른 터미널)"이다. 그 PTY는 다른 앱 소유라 Pod가 넘겨받을 수 없다. 읽기 전용으로 보여 주고, 끝난 뒤에만 재개를 연다.

Pod가 직접 재개한 세션은 프로세스 스캔을 기다리지 않는다. 데몬은 성공적으로 실행한
공급자·세션 id를 터미널의 생성 시각·PID·실행 인자와 함께 작업 registry에 기록하고,
현재 holder 정보와 일치하며 실행 중일 때만 `running_pod`로 쓴다. 데몬 재시작 뒤에도
같은 검증을 한다. 두 재개 API는 확인부터 실행·기록까지 직렬화하므로 즉시 재시도와
동시 요청은 `SESSION_RUNNING` 및 알려진 `pod_terminal`을 받는다. 제목, cwd 일치,
호출자가 넣은 환경 변수만으로 실행 중인 에이전트를 인계받지는 않는다. 종료된
터미널의 신원은 중복 실행을 막지 않으며, 명시적 터미널 제거 시 함께 지운다.

## 3. 상태

| 상태 | 조건 | 동작 |
|---|---|---|
| 실행 중 (Pod) | Pod 터미널 안에서 실행 중 | 터미널 열기 |
| 실행 중 (다른 터미널) | Pod 밖에서 실행 중 | 재개 막음(설명 표시) |
| 재개 가능 | cwd가 있고 마지막 활동이 30일 이내 | 재개·작업으로 등록·숨기기 |
| 오래됨 | 30일 넘음, 또는 cwd 폴더가 없음 | 재개 가능(폴더 없으면 막음)·숨기기 |

## 4. 등록·재개

### Resume repair scope (2026-11-26)

The expected workflow is to resume one historical provider session in its original cwd,
including when the associated task already has a shell or a different live agent.
This repair covers failure atomicity, exact-root versus descendant task association,
duplicate launches during process-scan lag and concurrent requests, and content-based
discovery notifications. Existing managed primary-agent resumes, explicit archive/remove,
saved layouts, worker authorization and Codex trust boundaries must remain intact.
UI changes belong to the app worker; new protocol fields, provider formats and takeover of
external processes are deferred because the existing session and terminal fields suffice.

- **자동 연결**: cwd를 등록된 작업 worktree(가장 긴 일치)와 저장소 루트에 맞춰 본다(대소문자·구분자·끝 `\` 무시, 경로 요소 경계). 작업 worktree가 먼저이고, 그다음 가장 깊은 저장소 루트가 이긴다. 저장소 루트는 등록 체크아웃과 그 저장소의 **linked worktree 루트**다(2026-11-26). linked 루트는 세션 찾기가 켜져 있을 때만 `<체크아웃>\.git\worktrees\*\gitdir`에서 읽는다(`git` 실행 없음). 그래서 Orca 등 다른 도구가 저장소 폴더 밖에 만든 worktree의 세션도 그 저장소에 속한다. 같은 깊이면 등록 체크아웃이 linked 루트를 이긴다(worktree를 따로 저장소로 등록한 경우). Pod 작업 worktree도 linked worktree이지만 작업 일치가 먼저라 결과가 바뀌지 않는다. 결과는 `match = {repo?, task?, worktree?}`이다. `worktree`는 linked 루트가 이겼을 때의 그 루트 경로이며, 이전 데몬은 보내지 않는 선택 필드다. 폴더를 지웠지만 아직 prune하지 않은 worktree는 경로로 계속 일치하고 재개는 `cwd_exists: false`로 막힌다. prune된 worktree의 세션은 `sessions.register`로 직접 연결한다. `.git`이 파일이거나 worktree 목록을 읽지 못하는 저장소는 체크아웃만 보며, 다른 저장소의 판정은 이어진다.
- **작업으로 등록** (`sessions.register`): cwd가 작업 worktree면 그 작업에, 저장소면 그 저장소에 세션을 연결한다. 저장소를 모르면 화면이 "저장소 등록"을 제안하고(`add_repo: true`) git 최상위(linked worktree면 주 저장소)를 `repo.add`로 등록한 뒤 연결한다. 저장소 이름은 폴더 이름에서 허용되지 않는 글자를 `-`로 바꾸고, 이미 있으면 `-2`, `-3`…을 붙인다. 새 worktree를 만들지는 않는다: 에이전트는 세션을 **원래 cwd**에서만 재개하기 때문이다.
- **재개** (`sessions.resume`): 설치된 CLI의 `--help`로 확인한 명령만 쓴다(Claude Code 2.1.319, codex-cli 0.159.0).
  - Claude: `claude --resume <UUID>`
  - Codex: `codex --no-daemon -c check_for_update_on_startup=false resume <UUID>` (작업 에이전트와 같은 플래그. `--no-daemon`: 작업이 PTY 안에서 돌게. 폴더 신뢰는 주지 않는다)
  - **세션 cwd가 Pod 작업 worktree의 루트**이고 작업에 기록된 공급자·세션과 같거나, 세션 기록이 없고 작업의 기본 공급자가 같으며 기존 에이전트가 종료됐으면 `task.resume`([19](19-worktree-sessions-orchestration.md)) 경로를 쓴다. 작업의 에이전트 터미널이 되고 `agent_session`(출처 `discovery`)을 기록한다. Codex의 기존 worktree 신뢰 검사를 그대로 적용한다(`.codex`에 Pod 소유가 아닌 파일이 있으면 `untrusted`). 루트 경로만 같거나 셸·다른 에이전트가 실행 중이면 별도 작업 터미널로 추가한다. 기존 에이전트·작업 세션 신원·관련 없는 이전 기록은 유지한다. 하위 폴더의 세션도 원래 cwd에서 별도 터미널로 실행하며 폴더 신뢰를 추가하지 않는다.
  - 세션 id는 UUID 문자(16진수와 `-`)만 받는다. 실행 파일은 `POD_SESSIONS_CLAUDE_EXE`/`POD_SESSIONS_CODEX_EXE`로 바꿀 수 있다(시험용 가짜 실행 파일).
  - 그 밖에는 연결된(없으면 일치한) 작업이 있으면 그 작업의 터미널로(`terminal.run{task}`), cwd는 세션 cwd. 실행 중이면 `SESSION_RUNNING`, cwd가 없으면 `INVALID_STATE`.
- **숨기기** (`sessions.hide`): 목록에서만 뺀다(`include_hidden`으로 보임). 파일은 그대로.

## 5. 한계 (스캔은 낮은 우선순위·증분)

- 출처마다 mtime 최신순 **2000개** 파일까지(목록은 5만 항목까지만 훑음), 파일마다 앞 **256 KiB/400줄**과 끝 **128 KiB**만 읽는다.
- 스캔은 두 단계다. (1) 메타데이터: 출처마다 전체 예산의 같은 몫(절반을 나눔)을 써서 큰 저장소 하나가 다른 출처를 굶기지 않는다. (2) 메시지 수(대략): 남은 절반으로 최신 파일부터 파일 전체를 센다. **16 MiB** 넘는 파일은 세지 않는다. 못 센 파일은 다음 스캔에서 이어서 센다.
- 스캔 한 번에 **10초**, **128 MiB** 읽기 예산. 넘으면 남은 파일은 다음 스캔으로 미루고(이전 결과는 유지) `truncated`를 표시한다. 이 PC 실측(Claude 36개, Codex 34개, 수백 MB): 첫 스캔 약 5초, 이후 증분 스캔은 바뀐 파일만 읽는다.
- (경로, 크기, mtime)이 같은 파일은 캐시를 쓴다. 스캔 스레드는 Windows 백그라운드 모드(CPU·I/O 낮은 우선순위)로 돈다. 프로세스 목록은 약 600개 프로세스에 30 ms 남짓.
- 켜져 있으면 데몬 시작 5초 뒤 한 번, 그 뒤 lifecycle 구독자가 있을 때 2분마다 다시 스캔한다. 세션 수가 같아도 제목·마지막 활동·세션 신원·실행 상태·연결·설정 등 목록 내용이 바뀌면 `sessions.changed`를 보낸다. 스캔 시각만 바뀌거나 같은 설정을 다시 적용한 경우에는 보내지 않는다. 알림의 기존 `{seq, enabled, count, running}` 형식은 유지한다.

## 6. 프로토콜 (v15, `sessions.*`, 추가형)

| 메서드 | params | result |
|---|---|---|
| `sessions.list` | `{include_hidden?}` | `SessionsList = {enabled, preview, scanned_ms?, truncated, sessions: DiscoveredSession[], hidden, unknown_running: [{agent, pid, cwd?, pod_terminal?}]}` |
| `sessions.scan` | `{enable?}` | `SessionsList`. 꺼져 있고 `enable`이 없으면 `DISCOVERY_OFF` |
| `sessions.settings` | `{enabled?, preview?}` | `SessionsList` |
| `sessions.register` | `{session, task?, add_repo?}` | `DiscoveredSession` |
| `sessions.resume` | `{session, name?}` | `TerminalInfo` |
| `sessions.hide` | `{session, hidden?=true}` | `DiscoveredSession` |
| `sessions.transcript` (2026-11-30, v22에 추가) | `{agent?, id, after?}` | `SessionsTranscript = {key, agent, id, items: TranscriptItem[], next, truncated, skipped, reset, state, running?, cwd_exists}`. 꺼져 있으면 `DISCOVERY_OFF`, 목록에 없으면 `SESSION_NOT_FOUND`(§8) |

`DiscoveredSession = {key, agent, id, cwd, title?, preview?, model?, branch?, version?, origin?, started_ms?, last_ms?, messages?, state, running?: {pid, pod_terminal?, guessed}, match?: {repo?, task?}, link?: {repo?, task?}, hidden, cwd_exists, resume_argv}`. `key = "<agent>:<id>"`. `state`: `running_pod | running_other | resumable | stale`.

알림 `sessions.changed {seq, enabled, count, running}`(`status.subscribe`, `lifecycle: true`). 새 오류 코드: `-32040 SESSION_NOT_FOUND`, `-32041 SESSION_RUNNING`, `-32042 DISCOVERY_OFF`, `-32043 PERSIST_FAILED`(변경은 적용됐지만 디스크 반영 실패, 위 §1 저장).

CLI: `pod sessions list [--all] [--json]`, `pod sessions scan [--enable]`, `pod sessions settings [--enabled on|off] [--preview on|off]`, `pod sessions register <key> [--task T] [--add-repo]`, `pod sessions resume <key>`, `pod sessions hide <key> [--show]`, `pod sessions show <key> [--agent claude|codex] [--follow] [--tool-output]`(§8). `<key>`는 `claude:<id>`, `codex:<id>` 또는 유일한 id 앞부분.

## 7. 앱

명령 팔레트 "발견된 세션"이 가운데 독에 페이지를 연다(`sessions_ui.rs`, 기존 pod-ui 컴포넌트와 토큰만 사용). 꺼져 있으면 설명, 저장된 첫 프롬프트 설정(podd가 꺼진 동안에도 보관하며 기본값은 켜짐)과 "세션 찾기 켜기"를 보인다. 미리보기가 켜져 있으면 "첫 프롬프트 없이 켜기"도 있어 `sessions.settings {enabled: true, preview: false}` 한 번으로 켠 뒤 스캔하므로 첫 스캔부터 첫 프롬프트를 읽어 저장하지 않는다. 설정 변경은 한 번에 하나만 보내고(응답 전 버튼은 대기 표시), podd가 거절하면 토스트와 함께 화면에 오류와 같은 변경을 다시 보내는 "다시 시도"가 남는다. 켜져 있으면 미리보기 토글·다시 찾기·세션 카드(제목/미리보기, 에이전트·cwd·브랜치·마지막 활동·메시지 수, 상태 칩, 연결된 작업)와 "이 세션 재개"·"작업으로 등록"(또는 "저장소 등록")·"숨기기". 다른 터미널에서 실행 중이면 버튼 대신 "다른 앱의 터미널에서 실행 중입니다. 그 세션이 끝나면 여기서 재개할 수 있습니다."를 보여 준다. "이 세션 재개"는 세션마다 한 번만 보낸다: podd가 답하고 새 터미널이 작업 공간 목록에 나타날 때까지 상태 칩이 "재개 중…"이고 버튼은 대기한다. 거절되면(실행 중이면 "이미 실행 중인 세션") 대기를 풀고 목록을 다시 읽는다. 버튼마다 접근성 이름(세션 제목 포함)을 붙인다.

프로젝트 그래프의 **에이전트 기록**(2026-11-26)은 같은 `sessions.list` 결과와 설정을 쓰는 두 번째 화면이다. 그 프로젝트(저장소 또는 정규화한 로컬 폴더 경로)에 속한 세션만 Pod 자신의 에이전트 기록과 함께 최근 순으로 보이고, 꺼져 있으면 같은 첫 프롬프트 설정 안내와 두 켜기 버튼을, 켜져 있으면 페이지와 같은 미리보기·끄기 버튼과 페이지로 가는 "발견된 세션 전체 보기"를 보인다. 에이전트 트리 아래에 고정된 **프로젝트 기록 보기**가 현재 프로젝트의 이 기록을 연다. 앱은 `sessions.changed`와 재연결 때 이 페이지나 그래프가 열려 있으면 목록을 다시 읽는다. 소속·중복 제거 규칙은 [프로젝트 그래프](features/project-graph/README.md#프로젝트-에이전트-기록)에 있다.

두 화면의 발견된 세션 줄에는 **대화 보기**가 있어 그 세션의 대화를 읽기 전용 탭으로 연다(§8).

## 8. 대화 보기 (읽기 전용, 2026-11-30)

다른 앱에서 실행 중인 세션은 내용을 **보기만** 하고, 실행 중이 아닌 세션은 내용을 본 뒤 이어서 쓰려는 사용자를 위한 기능이다. 설계: [대화 보기 설계](superpowers/specs/2026-11-30-session-transcript-view-design.md).

- **읽는 시점**: 세션 찾기가 켜져 있고, 사용자가 그 세션의 **대화 보기**(발견된 세션 페이지, 프로젝트 그래프의 에이전트 기록) 또는 `pod sessions show`를 실행했을 때만 읽는다. 스캔·목록 갱신·`sessions.changed`는 대화 본문을 읽지 않는다. 꺼져 있으면 `sessions.transcript`는 인자를 해석하기 전에 `DISCOVERY_OFF`로 거절하고 아무것도 읽지 않는다. 목록에 없는 세션은 `SESSION_NOT_FOUND`이다. 읽을 파일은 스캔한 목록의 경로이며 클라이언트가 경로를 줄 수 없다.
- **저장하지 않음**: 본문은 응답으로만 보내고 `cache.json`·`sessions.json`·로그에 쓰지 않는다. 데몬 로그에는 세션 key, 커서, 항목 수, `truncated`·`skipped`·`reset`만 남는다. 앱은 탭 메모리에만 두고, 탭을 닫으면 버린다. 레이아웃에는 탭 이름(`PodSessionTranscript`)만 저장되고 다시 시작할 때 복원하지 않는다.
- **미리보기 설정과의 관계**: "첫 프롬프트 표시"는 목록에 저장하는 요약만 다룬다. 대화 보기는 사용자가 직접 요청한 것이므로 미리보기가 꺼져 있어도 본문을 보여 주며, 탭의 첫 문구가 이를 알린다("다른 앱의 대화를 요청할 때만 읽고 저장하지 않습니다…").
- **보여 주는 것**: 사용자·에이전트 텍스트와 도구 호출(이름과 입력 요약 한 줄). 도구 출력은 기본으로 접혀 있고 **출력 보기**로 펼친다. 하위 에이전트 기록(Claude `isSidechain`), 메타·시스템 줄, Codex developer·system 메시지와 추론(reasoning)은 넣지 않는다. 사용자 메시지 중 에이전트가 넣은 감싼 문구(`<environment_context>` 등)도 뺀다.
  - Claude: `type:"user"|"assistant"`의 `message.content`(문자열 또는 블록). `text` → 사용자·에이전트, `tool_use` → 도구(이름, 입력 요약), `tool_result` → 같은 응답 안의 `tool_use_id` 도구에 붙이고, 없으면 따로 도구 항목.
  - Codex: `response_item`의 `message`(user·assistant의 텍스트 부분), `function_call`·`custom_tool_call`·`local_shell_call` → 도구, `function_call_output`·`custom_tool_call_output` → `call_id`가 같은 도구의 출력. `{"output": …}` 형태의 출력 문자열은 그 `output`을 쓴다.
  - 알 수 없는 줄, 깨진 줄, 너무 긴 줄은 건너뛰고 개수(`skipped`)만 센다.
- **크기 제한** (`pod_discover::transcript`):

  | 상수 | 값 | 뜻 |
  |---|---|---|
  | `TRANSCRIPT_TAIL_BYTES` | 2 MiB | 첫 요청은 파일 끝에서 이만큼 읽는다(앞에서 잘린 줄은 버리고 `truncated`). 이어 읽기도 한 번에 이만큼까지 |
  | `TRANSCRIPT_MAX_ITEMS` | 500 | 한 응답의 항목 수(끝 읽기는 최신 500개, 넘으면 `truncated`) |
  | `TOOL_OUTPUT_MAX_CHARS` | 4,000자 | 도구 출력 하나(넘으면 `output_truncated`) |
  | `TRANSCRIPT_MAX_LINE_BYTES` | 256 KiB | 한 줄(스캔의 앞부분 창과 같음). 넘는 줄은 메모리에 담지 않고 흘려 보내며 `skipped`에 센다 |

  앱은 실행 중인 세션을 따라가는 동안 최대 2,000개 항목을 메모리에 두고 오래된 것부터 버린다.
- **커서**: `after`는 이전 응답의 `next`(마지막으로 읽은 완전한 줄 바로 뒤 바이트)이다. 에이전트가 아직 쓰는 마지막 줄(줄바꿈 없음)은 읽지 않고 다음 요청에서 받는다. `after`가 파일보다 크거나 줄의 시작이 아니면(파일이 줄었거나 교체됨) `reset: true`와 빈 항목을 보내고, 앱은 끝을 한 번 다시 읽는다. 파일은 `jsonl::open_shared`(읽기·쓰기·삭제 공유)로 읽기만 하고, 데몬은 상태 잠금 밖의 blocking 스레드에서 읽는다.
- **앱 탭**: 가운데 독의 **대화: <제목>** 탭. 실행 상태는 최신 응답과 다시 읽은 목록(`sessions.changed`)에서 정한다.
  - Pod 터미널에서 실행 중: **터미널 열기**(재개를 보이지 않음).
  - 다른 앱의 터미널에서 실행 중: "여기서는 입력할 수 없습니다" 안내만, 버튼 없음. 탭이 열려 있는 동안 약 2초마다 `after = next`로 새 줄을 받는다(요청은 한 번에 하나).
  - 실행 중이 아니고 폴더가 있음: 기존 **이 세션 재개**(`sessions.resume`, §4의 보호 그대로). 폴더가 없으면 그 이유.
  - 탭을 닫거나 실행이 끝나면 요청을 멈춘다. 세션 찾기를 끄면(설정 응답이나 다음 요청의 `DISCOVERY_OFF`) 본문을 지우고 멈춘다. 다른 오류는 이전 내용을 두고 **다시 시도**를 보인다.
  - Pod에서 다른 앱의 실행 중 세션에 입력하는 경로는 없다.
- **CLI**: `pod sessions show <key>`는 같은 요청으로 끝부분을 `user:`·`agent:`·`tool <이름>: <입력>` 줄로 출력한다. 도구 출력은 길이만 보이고 `--tool-output`이면 펼친다. `--follow`는 2초마다 이어 읽고, 데몬 연결이 끊기면 오류로 끝난다. `--json`은 응답을 그대로 출력한다.
- **검증**: [transcript 시험](../crates/pod-discover/tests/transcript.rs), `discovery::transcript_rpc_reads_on_demand_and_never_persists`, `discovery::tests::transcript_is_not_read_while_off_or_unlisted`, [CLI 시험](../crates/pod-cli/tests/sessions_show.rs), [앱 시험](../crates/pod-app/src/sessions_ui/tests.rs), 실제 화면 절차 [DISC04](26-feature-validation.md#외부-세션과-원격과-모바일).
- 보류: 하위 에이전트 대화, 이미지·첨부, 대화 내 검색·내보내기, 원격 머신 탭의 실제 화면 검증(요청은 원격에서도 쓸 수 있다).

## Resume repair acceptance

Use isolated fixtures under ignored `target/qa`: a unique pipe, state/worktree root,
child-only app/provider homes and mods directory. Verify daemon PID, executable,
pipe and state before calls. Build the native `resume-agent` and `fake-agent`
examples first; use their explicit paths, never installed providers or PATH shims.

1. `resume_lifecycle::failed_task_resume_preserves_history_identity_and_persistence`:
   create and exit a terminal with known output; reject an invalid id, fail provider
   spawn, and deny registry replacement. Each failure must keep the task identity,
   lifecycle, terminal list, persisted task and readable scrollback; no replacement
   may remain. Successful retry replaces only the old primary. Failed unarchive
   with agent start must leave the task archived.
2. `resume_lifecycle::discovery_coordinates_root_descendant_concurrent_and_restart_resumes`:
   with process scanning off and an unrelated live primary, resume historical
   sessions at the exact root and a descendant. Preserve primary identity and cwd;
   concurrent requests launch once, immediate retry returns `SESSION_RUNNING` with
   the winning terminal, and a second UUID runs alongside it. Restart the daemon
   with holders alive and repeat the duplicate check. After confirmed exit, resume
   again while retaining unrelated history and live terminals.
3. `resume_lifecycle::managed_codex_root_uses_fixture_and_preserves_trust_boundary`:
   use a real managed Git worktree and native fake Codex. Root resume must honor
   the explicit provider override, become the primary and record discovery origin.
   Foreign `.codex` content must keep `untrusted`; a descendant resume must receive
   no trust override and leave the primary running.
4. `discovery::discovery_end_to_end`: subscribe through the daemon, change the title
   and last activity of one synthetic record without changing count, and require
   `sessions.changed`. Repeat identical scans/settings and require no notification.
   Existing discovery opt-in, privacy persistence failures and original cwd checks
   remain in the same suite. `sessions::s3_archive_remove_guards_and_resume` verifies
   the existing managed lifecycle and the failed-resume scrollback regression.

Commands: `cargo build --locked -p podd --example resume-agent --example fake-agent
-p pod-hook -p pod-cli --bin pod --bin pod-hook`; `cargo test --locked -p podd
--test resume_lifecycle --test discovery`; `cargo test --locked -p podd --test sessions
s3_archive_remove_guards_and_resume`; `cargo test --locked -p pod-discover`.
Run these in the fixture environment above; executed outcomes and limitations belong
in the completion report, then the coordinator's central validation records.
