# 개선 작업 실행 기록

시작일: 2026-11-13 · 최근 기록: 2026-11-26

## 현재 상태

2026-11-26 기준. 인수인계용 요약이다. 변경 이력은 아래 날짜별 기록, 테스트 명령과 근거는 [기능 검증 결과](27-feature-validation-results.md)에 둔다. 제품 변경을 통합하거나 검증·빌드 상태가 바뀌면 이 요약을 갱신한다.

| 항목 | 현재 상태 |
|---|---|
| 소스 | `development`가 통합 브랜치이며 작업 위치는 `pod-improvements` worktree다. 이 요약을 추가하기 직전 문서까지 포함한 기준은 `e78a1c0`이고, 검증된 제품 소스는 `2f149e99422feb05615f93e8252d2ddbf254423b`다. `main`의 확인된 기준은 `e3b4db8`이다. |
| 검증된 Windows 빌드 | 이 worktree의 `target/verified-release/2f149e9/`에 `pod-app.exe`, `podd.exe`, `pod.exe`, `pod-holder.exe`, `pod-hook.exe`, ConPTY 동반 파일을 보관했다. 같은 폴더의 `SHA256.json`으로 7개 파일의 해시를 모두 대조했다. `target/`은 Git에서 제외된다. 이전 `build/development` worktree의 `a44a3e3`은 비교용 기준이다. |
| 실행 환경 | 2026-11-30: `pod-development-build`를 `5db3038`로 맞추고 다시 빌드했다. 기본 파이프 `podd-Sejin`에서 새 데몬(PID 13820)이 그 폴더의 `target\release\podd.exe`로 실행 중이다. 교체 전 이미 이전 데몬(PID 27504)과 holder(PID 17920)는 종료돼 있었고 터미널은 0개였다. 이전 바이너리는 같은 폴더에 `*.old-a44a3e3`로 보관했다. 이 빌드는 서명·설치 패키지가 아니며 `verified-release`처럼 별도 검증하지 않았다. 현재 런타임은 `pod server status --json`으로 확인한다. |

### 반영된 흐름

- 로컬 폴더·Git 작업, Tailscale 원격 연결, CLI·채팅 전환, 프로젝트 관계 지도의 노드 펼침·줌·드래그가 통합됐다. 편집기 내장 브라우저, AI 사용 한도와 초기화 표시, 표준 외부 A2A 피어 조작의 사용법과 코드 진입점은 [기능 목차](features/README.md)에서 찾는다.
- 첫 화면에서 기존 폴더를 직접 열 수 있다. 작업 삭제는 종료 대상과 파일 처리 범위를 확인한 뒤 진행한다. 이전 데몬이 로컬 폴더 생성을 지원하지 않으면 실행 전에 안내한다. [작업 사용법](features/workspaces/README.md)
- 에이전트 화면에서 현재 프로젝트 기록을 열 수 있다. Pod 기록과 공유 Claude Code·Codex 저장소의 해당 프로젝트 세션을 함께 보며, 외부 검색 전에 미리보기 여부를 선택할 수 있다. 세션 재개 실패는 이전 터미널을 보존하고 중복 실행을 막으며, 세션 수가 같은 내용 변경도 갱신한다. [그래프와 기록](features/project-graph/README.md), [세션 찾기](18-session-discovery.md)
- 좁은 창의 파일 검색 잘림, 스킴 없는 로컬 개발 주소, 재시작 시 빈 브라우저 탭 복원, 사용량 미확인 문구와 `pod-app --help` 동작을 수정했다. [편집기](features/editor/README.md), [사용 한도](features/usage/README.md)

### 검증과 남은 범위

- 세 Orca 워커가 화면에서 예상한 동작을 먼저 기록하고 실제 Windows 창에서 조작했다. 프로젝트 열기·삭제·이전 데몬 안내, 프로젝트 기록·미리보기·재개, 편집기·브라우저·사용량을 재검증했다. 릴리스 도움말과 데몬 동작은 격리 환경에서 별도로 확인했다. [통합 릴리스 Windows 재검증](27-feature-validation-results.md#통합-릴리스-windows-재검증)
- [남은 실환경 항목 검증](27-feature-validation-results.md#2026-11-26-남은-실환경-항목-검증) 결과:
  - 최종 빌드의 새 Git worktree, 실제 Claude Code 재개·중복 보호, 브라우저 클립보드: PASS.
  - WebView 페이지 픽셀: FAIL. 결함 D1, [B22](24-improvements.md)로 등록했다.
  - 실제 두 장치 Tailscale: 장치가 없어 BLOCKED.
  - 실제 Codex: 사용자 결정으로 실행하지 않았다.
  - 가짜 공급자와 루프백 결과를 실제 계정이나 원격 장치 결과로 확대해 해석하지 않는다.
- Orca 등 다른 도구가 만든 linked worktree의 세션을 프로젝트 기록에 연결하는 작업은 `16712ff`로 통합했다. [아래 기록](#2026-11-26-linked-worktree-세션-연결)
- B22(WebView 페이지가 그려지지 않음)는 `5db3038`로 수정해 통합했다. [아래 기록](#2026-11-26-편집기-브라우저-표시-수정-b22)
  - 다른 공급자 홈과 앱 전용 저장소 읽기는 이 PC에서 필요한 근거가 없어 보류했다. Orca의 Claude 세션은 공용 기록 폴더에 있었다.
- 최종 제품 변경은 설치 패키지나 서명 배포물로 다시 만들기 전이다. 초기 QA의 격리 예외, 남은 테스트 디렉터리, 워커 증거 경로는 [첫 사용 흐름 검증 기록](27-feature-validation-results.md#2026-11-26-첫-사용-흐름-windows-ui-검증)에 남겨 두었다.
- 작업을 이어갈 때 `git status --short --branch`와 `git log -1 --oneline`으로 현재 브랜치를 먼저 확인한다. 새 기능은 사용자가 화면에서 예상하는 흐름과 통과 기준을 먼저 적고, 기능 지침을 읽은 뒤 별도 Orca worktree에서 작업한다. [기능 구현 전 검토](../CONTRIBUTING.md#기능-구현-전-검토), [첫 사용 회귀 절차](26-feature-validation.md#첫-사용-흐름-회귀-검증)

## 작업 기준

- 통합 브랜치: `development`. 기존 통합 브랜치 `improvements/stability-foundation`의 `8cba947`에서 시작했다.
- 통합 worktree: `C:/Users/Sejin/orca/workspaces/pod/pod-improvements`
- 시작 기준: 설치 준비 브랜치 `SJin-Choi/pod-signed-installer`의 `ad0003e0495e509f361dda404622fedcda1d6c64`. 제품 소스는 검토 기준 `e3b4db8`과 같다.
- 요구사항: [개선 과제와 기능 로드맵](24-improvements.md).
- `main`/`master`에는 병합하지 않는다. 원격 브랜치 갱신·PR·릴리스도 이번 작업에 포함하지 않는다.
- 워커는 통합 브랜치의 초기 문서 커밋을 기준으로 별도 브랜치와 worktree에서 작업한다. 결과는 검토 후 통합 브랜치에만 반영한다.

## 2026-12-01 chrono 제거와 CI 복구

브랜치 `Linejin/pod-chrono-removal`(기준 `development@d924607`). 주인이 고른 방식 B다.

- `chrono`(RUSTSEC-2026-0543)를 기본 의존성 그래프에서 뺐다. `gpui-pre-scheduler` 0.3.11을 원본 그대로 `vendor/`에 넣고(`0b5ddc6`), `Clock::utc_now`를 `SystemTime`으로 바꿨다(`ee1d81e`, gpui-pre의 `PlatformClock`과 접근성 디버그 `rendered_at` 포함). GPUI 날짜 컴포넌트(Calendar·TimeField, gpui-component의 `calendar`·`date_picker`·`time_field`)는 기본이 아닌 `date-time` feature로 옮겼다(`31945b2`). Pod 크레이트는 이 API를 쓰지 않는다. 출처·변경 파일은 각 `vendor/*/POD-PATCHES.md`에 있다.
- 공개 API 변화(vendor): `scheduler::Clock::utc_now() -> SystemTime`, `TestClock::set_utc_now(SystemTime)`, `scheduler::SystemTime` 재수출. 날짜 컴포넌트는 `date-time` feature가 있어야 보인다. 접근성 디버그 JSON의 `rendered_at`은 UTC(`...Z`)다.
- fmt 2곳(`e647823`), clippy `items_after_test_module` 2곳(`b73421a`)을 고쳤다. 1차 통합 `cd5c28f`.
- CI(`46419445264`): deny 통과, windows는 기존 테스트 문제로 실패했다. 고친 것: usage smoke의 8.3 짧은 경로 비교(`f5ffb07`), `schema-v22.json`에 추가 항목만 반영하고 개수 상수를 맞춤(`9fdd6fe`, 아래), 이미 통합된 CLI 변경(`d055c0c`, `621a1da`)의 명령 계약 bless(`265778d`), `eb93c44`의 시험 도우미 변경으로 깨진 Env 브리프 시험(`3ba4341`). 2차 CI(`46536581849`)에서 pod-editor quick-open 시험의 같은 8.3 경로 비교를 고쳤다. TEMP/TMP를 8.3 짧은 경로로 둔 로컬 워크스페이스 시험은 1,754 통과·0 실패였다.
- schema golden: 추가된 것은 `agent.chat.read`·`agent.chat.send`·`task.createLocal` 메서드와 `TaskKind` 정의, `TaskInfo` 등의 `kind` 필드다(차이 17개 모두 추가, 프로토콜 22·최소 11 유지). `wire-v22.json`은 그대로이고 `v22_baseline.rs`는 wire 표 비교에만 쓴다.
- 로컬 검증: `cargo fmt --check`, clippy(워크스페이스, `-D warnings`), `cargo deny check`(0.22.2) 통과. `cargo tree -i chrono --workspace -e all`은 패키지를 찾지 못한다. 번들 ConPTY로 워크스페이스 시험 1,753 통과·1 실패(위 Env 브리프, 이후 수정·통과). `pod-app` 시험은 병렬 실행에서 가끔 흔들렸다(6회 중 2회, 매번 다른 시험, 단독 실행은 통과).
- PR #1(`improvements/stability-foundation-clean`)은 이전 백업이라 건드리지 않았다. `development` 기준 draft PR로 대체할지는 주인 결정 사항이다.

## 2026-11-30 UI 다듬기 W5·W6 통합

[UI 다듬기 계획](superpowers/plans/2026-11-30-ui-refinement-agents.md)의 평가 루프를 거쳐 통합했다. 라운드별 판정은 `target/qa/ui-refine/loop-ledger.md`에 있다.

| 단계 | 통과한 커밋 | 병합 | 평가 |
|---|---|---|---|
| W5 공용 컴포넌트 (버튼 3종, 분절, 상태 표시, 배지·필드, 단색 에이전트 마크, B25 목록 role) | `ecbe5a1` | `43327f0` | E5 3라운드 pass (1: UIA 위치 오류 P1 2건, 2: Info 버튼 강등 P1, 3: pass) |
| W6 작업대 화면 (사이드바·에이전트 트리·상태줄·제목줄 조용하게, 도장에 모양+글자, Gate 배지 B23, ink-seal 그래프 맞춤) | `a8743e7` | `fe9241f` | E6 1라운드 pass, 후속 수정분 2라운드 pass |

**병합 결과 검증 (코디네이터, `fe9241f`):**
- `cargo test --locked -p pod-ui` 53 통과
- `cargo test --locked -p pod-app` 578 통과 / 0 실패
- `cargo clippy --locked -p pod-ui -p pod-app -p pod-editor -- -D warnings` 통과

**남은 점:**
- 전역 테마를 공유하는 병렬 불안정 시험이 남아 있다(B27, `theme.rs` style_switch, machines_ui 배너 시험). 모두 단독 실행에서는 통과한다.
- 툴킷 입력란의 비활성 상태가 UIA에 노출되지 않는다(외부 라이브러리 한계).
- a2a 버튼은 장면이 없어 코드와 시험으로만 확인했다.
- W7(대화상자·설정·실행 보드·리뷰·Gate, B23·B25)은 E7 2라운드 pass(`3cc5c71`) 뒤 `a877c13`로 통합했다. 이름 바꾸기 미리보기의 기존 키보드 결함(포커스가 편집기에 남아 Enter·Tab이 동작하지 않음)도 승인 범위 안에서 함께 고쳤다.
- `a877c13` 검증(코디네이터): pod-ui 53 통과, pod-editor 129 통과, clippy 통과. pod-app은 580 통과 / 1 실패였다. 실패한 시험은 B27(`the_repo_action_takes_clicks_across_its_whole_advertised_height`)이며 단독 실행 3/3 통과다. B27은 W4 이후 빈도가 늘었으므로 G3 전에 고친다.
- E7이 W5 공용 버튼 결함 두 가지를 재현했다. Enter/Space 한 번에 두 번 실행되는 결함(P1)과 비활성 버튼이 Tab에 멈추는 결함(P2)이다. 수정 워커 W5b가 고쳤다(`d4384e9`, E5b pass, 통합 `2eae449`). 이제 키보드·클릭·UIA 호출이 한 경로로 정확히 한 번 실행되고 비활성 버튼은 Tab에서 빠진다(`crates/pod-ui/tests/button_keys.rs`). 남은 P3: 사이드바 머리 버튼에서 Ctrl/Shift/Alt+Enter가 선택 행을 연다.

## 2026-11-30 worktree 정리와 증거 보관

사용자 요청으로 끝난 Orca worktree 23개를 제거했다(`orca worktree rm`). 대상은 `development`에 병합됐거나 커밋 없이 검증만 한 것이고, 수정 중인 파일과 실행 중인 워커가 없음을 확인했다. 브랜치는 그대로 두었다.

- **증거 경로가 바뀌었다.** 이 문서와 [기능 검증 결과](27-feature-validation-results.md)가 가리키는 `<worktree>/target/qa/...`는 이제 `pod-improvements/target/qa-archive/<worktree>/...`에 있다(Git 제외, 67 MB).
- **보관한 파일:** md, json, png, log, txt, jsonl, html, csv, ps1, py만 옮겼다. 실행 파일 복사본은 버렸다. 해시는 각 보고서에 남아 있다.
- **제거한 worktree:**
  - 기능: `feat-linked-worktree-sessions`, `feat-session-transcript-view`, `fix-*` 5개, `pod-project-agent-history`
  - 검증: `qa-*` 6개
  - UI 다듬기: `ui-w1`–`ui-w3`, `ui-e1`–`ui-e3`의 라운드별 평가 worktree
- **남긴 worktree:**
  - 사용 중: `pod-improvements`, `pod-development-build`, 원래 체크아웃(`main`), 실행 중인 `ui-w4-tokens-theme`과 `ui-e4-r1`
  - 사용자 결정으로 유지: `pod-coordinator-rules`(병합 전 운영 규칙 문서), `pod-signed-installer`(커밋하지 않은 변경), `pod-ai-usage-monitor`(추적하지 않는 `reports/`)
  - `coordination-improvements`와 `coordination-validation`은 Git worktree가 아닌 폴더라 대상에서 뺐다.
- 이후 정리(같은 규칙, [AGENTS.md](../AGENTS.md#cleaning-up-finished-worktrees)): `ui-e4-r1`(E4 1라운드 판정 뒤), `ui-w4-tokens-theme`·`ui-e4-r2`(W4 통합 `f40b629` 뒤). 증거는 `qa-archive/<이름>/`에 있다.
- E6 평가 worktree `ui-e6-r1`·`ui-e6-r2`를 판정 기록 뒤 정리했다. 새 규칙에 따라 증거는 `C:/Users/Sejin/orca/qa-archive/pod/<이름>/`에 보관했다(개수 대조).
- Orca가 worktree를 만들 때 생긴 `Linejin/*` 자리 브랜치 20개를 지웠다. 모두 `origin/main` `37fe228`를 가리켜 고유 커밋이 없고, 실제 작업은 `ui/`·`feat/`·`fix/` 브랜치에 있다. 아직 worktree가 있는 `Linejin/ui-e5-*`, `ui-e7-r1`, `ui-w5`–`ui-w7`은 남겼다.
- C 드라이브가 가득 차(여유 1.6 GB, os error 112) E5 3라운드가 멈췄다. 판정이 기록된 평가 worktree `ui-e5-r1`·`ui-e5-r2`·`ui-e7-r1`을 같은 규칙으로 보관(`C:/Users/Sejin/orca/qa-archive/pod/`) 후 제거하고 자리 브랜치 3개를 지워 여유 공간이 88.5 GB가 됐다. 평가자 worktree는 빌드 산출물이 커서(한 개 20 GB 이상) 판정 직후 정리해야 한다.
- 보관 위치 이전(2026-11-30): `cargo clean`에 지워지지 않도록 증거 보관 위치를 `C:/Users/Sejin/orca/qa-archive/pod/<worktree>/`로 정했다([운영 규칙 5](coordinator-worker-rules.md#5-완료-후-worktree브랜치-정리)). 기존 `pod-improvements/target/qa-archive/`의 23개 폴더(2,216개 파일)를 그대로 두고 새 위치로 복사해 폴더별 파일 수가 같음을 확인했다.
- 브랜치(2026-11-30): worktree가 이미 없는 `Linejin/fix-*` 4개, `Linejin/pod-project-agent-history`, `Linejin/qa-*` 3개, `improvements/agent-cli-chat`·`agent-node-expansion`·`local-folder-tasks`·`tailscale-remote`는 모두 `development`의 조상이라 주인 결정(반영된 브랜치는 끝 SHA 기록 후 로컬 삭제, 원격 유지)에 따라 `git branch -d`로 지웠다. 끝 SHA는 `C:/Users/Sejin/orca/qa-archive/pod/branch-tips-2026-11-30.txt`에 있다.

## 2026-11-30 발견된 세션의 대화 보기

**작업과 통합:** Orca 워커가 `8caa867`에서 브랜치 `feat/session-transcript-view`로 작업했다. 원본 `6a5a4a0`…`3f8c022`를 `0884fce`로 통합했다. [설계](superpowers/specs/2026-11-30-session-transcript-view-design.md), [계획](superpowers/plans/2026-11-30-session-transcript-view.md)

**동작:**
- 프로젝트 기록 행과 **발견된 세션** 페이지에 **대화 보기**가 생겼다. 누르면 읽기 전용 도크 탭이 열린다.
- 다른 앱에서 실행 중이면 2초마다 새 대화를 이어 받고, 입력할 방법은 없다.
- 끝난 세션은 기존 **이 세션 재개**를 제공한다.
- 데몬의 `sessions.transcript`는 세션 찾기가 켜져 있고 스캔 목록에 있는 세션만, 요청할 때 읽는다. 본문은 캐시·파일·로그에 남기지 않는다.
- CLI는 `pod sessions show [--follow]`.

**검증 (워커 보고):**

| 시험 | 결과 |
|---|---|
| `pod-discover` | 52 통과 |
| `podd` discovery | 4 통과 |
| `libs_wire_snapshots` | 5 통과 |
| `protocol_wire` | 11 통과 |
| `pod-app` sessions_ui | 23 통과 |
| `pod-app` project_graph | 57 통과 |
| clippy | 통과 |

- `cargo test -p pod-cli`는 `command_contract` 한 건이 실패한다(종료 코드 101). 기준 `8caa867`에서도 같은 실패가 재현된다. 원인은 이전 agent.chat·task.createLocal·TaskKind 스키마 변경이 계약 기준 파일에 반영되지 않은 것이다. 이번 변경은 자기 항목만 추가했다. 기준 파일 정리는 별도로 남는다.

**실제 창 DISC04 PASS:**
- 사용자가 승인해(2026-11-30) 격리 데몬에서만 프로세스 감지를 켰다.
- 가짜 `claude.exe`로 "다른 앱에서 실행 중"을 재현했다.
- 실제 프로세스 정보는 증거에서 가렸고, 테스트 데몬을 종료한 것을 확인했다.
- 증거: `feat-session-transcript-view/target/qa/transcript-view/report.md`

**남은 점:**
- 실행 상태는 마지막 스캔 기준이다. 다른 앱이 끝난 것을 탭이 알기까지 최대 2분 걸린다.
- 원격 머신 탭은 실제 창에서 확인하지 않았다.

## 2026-11-26 편집기 브라우저 표시 수정 (B22)

**작업과 통합:** Orca 워커가 `c2aade7`에서 브랜치 `fix/webview-visible`로 작업했다. 원본 `4bbd0df`를 `5db3038`로 통합했다.

**원인:** gpui-pre-windows 0.3.11은 DirectComposition 대상을 `topmost=TRUE`로 만들어, 앱 화면을 WebView2 자식 창 위에 합성한다.
- 같은 릴리스 바이너리에서 `GPUI_DISABLE_DIRECT_COMPOSITION=1`만 바꾸어 비교했다.
- 기본값에서는 도크 영역의 페이지 픽셀이 0개였다.
- 1로 설정하면 같은 자식 창 위치에 페이지와 제목이 보였다.

**수정:** `pod-app`의 `main` 첫 문장에서, 사용자가 값을 지정하지 않았을 때 이 변수를 1로 설정한다. 의존성과 `Cargo.lock`은 바뀌지 않았다.

**검증 (워커 보고):**
- `browser_panel` 시험 6개 통과(1개 기본 제외).
- 설치된 WebView2 루프백 시험 1개 통과.
- fmt와 문서 검사 통과.
- 격리된 릴리스 앱의 실제 BitBlt·Orca 캡처에서 다음 상태 모두 페이지가 보였다: 첫 로드, 탭 전환, 크기 변경, DPI 이동, 팔레트·설정 열고 닫기, 두 번째 페이지.
- 증거: `fix-webview-visible/target/qa/webview-d1/report.md`

**남은 점:**
- `cargo clippy --all-targets -D warnings`에 기존 오류 1건(`main.rs` `items_after_test_module`)이 있다. `c2aade7`에서도 재현된다.
- 창 전체가 GPUI의 HWND 스왑 체인 경로를 쓰게 됐다. 크기 변경의 부드러움은 눈으로만 확인했다.
- 근본 대안(GPUI 패치 또는 composition 호스팅 WebView2)은 의존성 변경이 필요해 보류했다.

## 2026-11-26 linked worktree 세션 연결

**문제:** 사용자는 Orca에서 연 Claude 세션을 Pod 프로젝트 기록에서 찾지 못했다. 그 세션은 공용 `~/.claude`에 정상 기록돼 있었다. 다만 작업 경로가 등록 저장소 `C:\mincoding\pod\pod` 밖에 있는 linked worktree(`orca\workspaces\pod\*`)였고, Pod는 경로 접두사로만 소속을 정했다.

**설계와 범위:** [설계](superpowers/specs/2026-11-26-linked-worktree-sessions-design.md)와 [계획](superpowers/plans/2026-11-26-linked-worktree-sessions.md)에 사용자가 고른 방식과 보류 범위를 남겼다. 처음 요청한 다른 공급자 홈과 앱 전용 저장소 읽기는 근거가 없어 보류했다.

**작업과 통합:** Orca 워커가 `c36c979`에서 브랜치 `feat/linked-worktree-sessions`로 작업했다. 원본 `8bef195`…`0ead55a`를 `16712ff`로 통합했다.

**바뀐 동작:**
- 세션 찾기가 켜져 있을 때만 데몬이 등록 저장소의 `.git/worktrees/*/gitdir`을 읽는다. 그 linked worktree 루트를 저장소의 추가 루트로 판정한다.
- 판정 결과에 선택 필드 `match.worktree`를 더했다.
- 앱 기록은 그 루트를 자기 깊이로 비교하고, 기록 행에 worktree 폴더 이름을 보인다.
- 기존 규칙은 유지한다: 명시 연결, Pod 작업 우선, 같은 깊이에서는 등록 체크아웃 우선.

**검증 (워커 보고):** 모든 명령이 종료 코드 0이었다.

| 범위 | 결과 |
|---|---|
| `pod-discover` | 24+13+5 통과 |
| `podd --test discovery` | 3 통과 |
| `libs_wire_snapshots` | 5 통과 |
| `protocol_wire` | 11 통과 |
| `pod-app project_graph` | 56 통과 |
| `pod-app sessions_ui` | 16 통과 |
| clippy `-D warnings`, 문서 검사 | 통과 |

- `pod-cli sessions`는 해당 시험이 0개였다. CLI 코드는 바뀌지 않았고, 실제 실행 출력은 `-> lw-repo (match)`였다.
- 실제 창: 격리 릴리스 앱에서 저장소 밖 worktree의 가짜 세션만 기록에 보였고, 행이 `c0ffee00 · lw-feat · qa-branch-label`로 끝났다. 재개는 원래 worktree cwd에서 실행됐다.
- golden은 선택 필드만 수동으로 반영했다. 기존 golden 차이(agent.chat 등)는 2026-12-01 해결했다: `schema-v22.json`에 `agent.chat.read`·`agent.chat.send`·`task.createLocal`·`TaskKind`를 추가했고(추가 항목만, 프로토콜 22 유지), 개수 상수와 `pod-cli` 명령 계약도 맞췄다. [chrono 제거 통합](#2026-12-01-chrono-제거와-ci-복구)
- 증거: `feat-linked-worktree-sessions/target/qa/linked-worktree/report.md`
- `development`의 병합 결과는 브랜치 코드와 같다(사이 커밋은 문서만). 그래서 시험을 다시 실행하지 않았다.

## 2026-11-26 첫 사용 흐름 수정 통합

Orca Run `run_a2ecb395cecd`의 네 워커가 `development`의 `057c36b`를 기준으로 별도 worktree에서 작업했다. [첫 사용 검증 결과](27-feature-validation-results.md#2026-11-26-첫-사용-흐름-windows-ui-검증)의 불일치를 다음과 같이 병합했다.

| 변경 | 원본 | 병합 | 관련 검증 |
|---|---|---|---|
| 세션 재개 보존·중복 보호·목록 갱신 | `eb93c44` | `74d6f9f` | TASK08, DISC01–03 |
| 기존 폴더 진입·삭제 확인·이전 데몬 안내 | `8360107`, `e17e152` | `6022831`, `855d149` | UI01, LOCAL01, TASK09 |
| 좁은 파일 검색·브라우저·사용량 상태·도움말 | `675ae5e` | `18503b5` | EDIT02, BROWSER01, USAGE01 |
| 에이전트 기록 진입·미리보기·재개 조작 | `fc24d7e` | `2f149e9` | GRAPH02, DISC01–03 |

세션 가이드의 충돌은 새 화면 조작과 데몬 검증 절차를 모두 포함하도록 해결했다. 데몬 시험 실행기에는 네이티브 가짜 재개 프로그램 빌드를 추가했다(`62c6887`). [수정 검증 결과](27-feature-validation-results.md#2026-11-26-첫-사용-흐름-수정-검증)

## 2026-11-26 프로젝트 에이전트 기록

Orca 워커가 `development`의 `8ef089d`에서 별도 worktree로 작업했다. 원본 `fd8a635`를 `fcdbb7a`로 통합했다. [기능 검증 결과](27-feature-validation-results.md#2026-11-26-프로젝트-에이전트-기록-검증)

- 사용자는 이미 작업하던 로컬 폴더나 Git 저장소에서 이전 에이전트를 찾고 이어서 작업할 수 있어야 한다. 이를 위해 각 프로젝트에서 그래프를 열고, 종료된 Pod 기록과 외부 세션을 프로젝트별로 조회하고, 재개 가능한 세션을 이어가는 흐름을 포함했다.
- 외부 세션은 기존 옵트인과 재개 보호를 적용한다. 같은 프로젝트의 실제 경로와 세션 식별자로 소속과 중복을 판단한다. 앱 자체 저장소나 별도 공급자 홈에만 있는 기록은 출처·접근 방식별 지원이 필요하므로 이번 범위에서 보류했다.
- [기능 구현 전 검토](../CONTRIBUTING.md#기능-구현-전-검토)를 공통 지침과 PR 템플릿에 추가했다. 이번 흐름의 수용 기준은 [GRAPH02](features/project-graph/validation.md)에 반영했다.

## 2026-11-25 development 통합

기능별 문서가 반영된 `8cba947`를 기준으로 로컬 `development`를 만들었다. 네 기능의 원래 브랜치와 커밋 이력을 보존한 채 아래 순서로 병합했다.

| 작업 | 원본 커밋 | 병합 커밋 | 기능 문서 |
|---|---|---|---|
| 로컬 폴더 작업 | `621a1da` | `1475f46` | [작업·워크스페이스](features/workspaces/README.md) |
| Tailscale 원격 연결 | `d055c0c`, `a92feaa` | `3b35d80` | [원격](features/remote/README.md) |
| 에이전트 CLI / 채팅 보기 | `14b75ed` | `840aa20` | [터미널](features/terminals/README.md) |
| 관계 지도, 노드 확장, 줌·드래그·맞춤 | `31b4676`, `9a2237a` | `9d58a8c` | [프로젝트 그래프·A2A](features/project-graph/README.md) |

병합 과정에서 로컬 작업과 채팅의 추가 RPC를 함께 시험하도록 v22 호환성 검사를 갱신했다. 그래프 사용법과 검증은 기능별 문서에서 관리한다. 운영 규칙 초안과 별도 모바일 작업은 기존 브랜치에 있다.

병합된 이 네 작업과 기능 문서 작업의 Orca worktree 5개는 커밋이 `development`에 포함됐고 미커밋 파일이 없음을 확인한 뒤 삭제했다. 원래 브랜치는 보관했다. 그래프의 Windows 캡처 4장은 통합 worktree의 `target/captures/agent-node-expansion/`으로 복사하고 파일 해시를 대조했다.

Windows 통합 빌드와 앱·데몬·CLI·원격·v22 호환성 시험 결과는 [development 통합 검증](27-feature-validation-results.md#2026-11-25-development-통합-검증)에 기록했다.

## 2026-11-25 기능별 문서 구조

문서 워커의 `316d42d`를 통합 브랜치에 반영했다. [기능 목차](features/README.md)에서 10개 영역의 사용·설계 문서와 코드 수정 지침을 찾을 수 있다. [그래프·A2A 사용법](features/project-graph/README.md)과 [검증 절차](features/project-graph/validation.md)는 기능 디렉터리에서 관리한다. 공용 앱 문서와 검증 계획의 기존 섹션에서 새 위치로 연결된다.

Windows 통합 worktree에서 `tools/check-docs.ps1`(경로 1016개, 섹션 117개), 해당 스크립트와 `tools/check-doc-impact.ps1`의 자체 시험, `git diff --check 8f9509a HEAD`가 통과했다. 변경 범위가 문서와 정합성 검사여서 제품 빌드와 동작 시험은 생략했다.

## 2026-11-24 통합과 검증

| 변경 | 통합 커밋 | 확인 범위 |
|---|---|---|
| 설치 패키지 의존성 및 로컬 터미널·worktree 회귀 | `0b4c81a`, `0d59615` | 배포 정책 재검사와 로컬 daemon 집중 검사. 새 설치 패키지는 미생성. |
| 프로젝트 에이전트 그래프 | `9d0ada5`, `b76298e` | 좁은 저장소 행, 노드 선택, 저장소 전환 직후 종료·복원 결함을 수정하고 Windows 앱에서 재검증. |
| A2A 1.0 JSON-RPC 클라이언트와 CLI | `82833d7`, `afb7f9d` | 통합 코어·CLI 검사와 별도 워커의 표준 SDK 상호운용 시험. |
| AI 사용 한도 모니터, 좁은 창 카운트다운, Claude 설정 복사 | `a68f371`~`3f961aa` | 워커의 자동·셸 fixture 검사와 로그인된 Codex 읽기 확인. 통합 Windows 앱의 표시·접근성·캐시 흐름 검증 80개 통과. |

소스별 결과와 남은 범위는 [기능 검증 결과](27-feature-validation-results.md)에, 반복 절차는 [기능 검증 계획](26-feature-validation.md#후속-기능-검증-계획)에 기록한다.

### 통합 검증 브랜치

`improvements/combined-validation`에는 편집기 브라우저(`f4b66c9`), A2A 그래프 UI(`1346a88`, `4e65e19`), 문서 정합성 감사와 CI 검사(`687f639`, `d14af9e`)를 함께 반영했다. 사용량 모니터의 실제 Windows 검증은 기존 worktree의 `3f961aa`에서 마쳤다. [결합 검증 결과](27-feature-validation-results.md#2026-11-24-결합-검증)

## 1차 작업 배치

새 기능이 의존하는 데이터 보존·실행 수명 결함 B01–B05부터 시작한다. 나머지 결함과 기능 제안은 후속 배치이며, 이 문서의 시작만으로 전체 완료를 의미하지 않는다.

| 워커 | 과제 | 소유 범위 | 완료 조건 | 상태 |
|---|---|---|---|---|
| editor-rename | B01: rename 후 dirty·저장·LSP 경로 | `crates/pod-editor` | 파일·폴더 rename 후 편집과 저장·닫기·LSP 회귀 검사, 국소 수정 커밋 | 검토·통합 완료 |
| daemon-lifecycle | B02–B04: 잠금 순서, keep과 release 경합, 출력 보관 실패 | `crates/podd/src/server/orch_runs` 및 해당 데몬 회귀 검사 | 결정적 동시 실행·보관 실패 시험, 실패 시 데이터·프로세스 보존 | 검토·통합·결합 검사 완료 |
| orch-persistence | B05: 메모리 선변경과 저장 실패 | `crates/pod-orch` | 관련 전이에 저장 실패를 주입하고 메모리·디스크·재시작 일관성 확인 | 검토·통합 완료 |

모델은 앞서 요청한 `gpt-6-astra`를 사용한다. 워커끼리 공유 파일을 수정하지 않으며, 소유 범위를 넓혀야 하면 코디네이터에게 먼저 알린다. 공용 문서와 통합은 코디네이터가 담당한다.

## 검증과 통합

1. 각 워커가 현재 제어 흐름과 기존 회귀 시험을 확인하고 재현 가능한 실패 조건을 만든다.
2. 최소 수정 후 관련 검사 명령·종료 코드·실행하지 못한 이유를 보고한다.
3. 코디네이터가 diff·회귀 범위·호환성과 작업 간 충돌을 검토한다.
4. 통합 브랜치에만 워커 커밋을 반영하고 필요한 결합 검사를 수행한다.
5. 과제 ID별 구현 커밋·검증 결과·남은 제한을 기록한다. 구현과 검증 완료를 구분한다.

로컬 Rust 도구는 Smart App Control 오류 4551로 차단될 수 있다. 보안 설정을 바꾸지 않으며, 실행하지 못한 cargo 검사를 성공으로 기록하지 않는다. 기존 원격 CI의 성공은 새 변경 검증으로 재사용하지 않는다.

## 결과 기록

### 시작 기록

- Run: `run_b2d83d8d7f6a`
- 공통 기준 커밋: `d7d20cb17ce8156e8c4cad80d2fb41364ed32522`
- 세 워커 모두 `gpt-6-astra`, effort `high`로 시작 영수증의 `ready`를 확인했다.
- 세 워커 브랜치의 기준 커밋 포함 여부와 `main` ref가 기존 `e3b4db8`에서 바뀌지 않았음을 확인했다.

| 워커 | 브랜치 | worktree | Task / Dispatch |
|---|---|---|---|
| editor-rename | `SJin-Choi/pod-fix-editor-rename` | `C:/Users/Sejin/orca/workspaces/pod/pod-fix-editor-rename` | `task_53f3a981aea5` / `ctx_401f1f4a16b3` |
| daemon-lifecycle | `SJin-Choi/pod-fix-daemon-lifecycle` | `C:/Users/Sejin/orca/workspaces/pod/pod-fix-daemon-lifecycle` | `task_d952c97d0bc8` / `ctx_f4d52a9c1f98` |
| orch-persistence | `SJin-Choi/pod-fix-orch-persistence` | `C:/Users/Sejin/orca/workspaces/pod/pod-fix-orch-persistence` | `task_f2dbdfc36250` / `ctx_fa8fa5a5601b` |

### B05 상태 저장 실패 처리

- 워커 커밋: `f7995fa9b4a4ee50f0ad9cb650e62bc4dcdac8d0`
- 통합 커밋: `d8304406b810e1a9b9f1a1fa5b66c42f38a301b4` (`improvements/stability-foundation`에 cherry-pick).
- 변경: Attempt 관련 전이는 Run 복제본을 저장한 뒤 메모리에 반영한다. ID counter도 index 저장 후 확정한다. Queue 대기 판정을 먼저 저장하고 마지막에 시작을 승인하여 다른 Run의 저장 실패 때문에 실행 정보가 소모되지 않도록 했다.
- 검토: 코디네이터가 변경 제어 흐름과 실패 주입 검사를 확인했다. 기존 completion journal은 유지하며 mail·read receipt를 Run 교체 중 보존한다. 워커 소유 범위 밖 파일 변경은 없다.

워커 환경의 실제 검사 결과:

| 명령 | 결과 |
|---|---|
| `cargo test -p pod-orch --locked` | 통과: 단위 시험 50개(신규 실패 주입 회귀 10개 포함), wire snapshot 4개, doc test 0개 |
| `cargo clippy -p pod-orch --all-targets --locked -- -D warnings` | 통과 |
| `cargo fmt -p pod-orch -- --check` | 통과 |
| `git diff --check` | 통과 |

이 워커 실행에서는 SAC 차단이 발생하지 않았다. 초기 환경의 차단을 현재 검사의 미실행 사유로 재사용하지 않는다. 코드 변경 없이 동일 커밋을 통합했으므로 동일 crate 검사를 중복 실행하지 않았으며, 데몬 변경과 결합한 검사는 해당 워커 완료 후 판단한다.

통합 worktree에서 docs 색인, crate boundaries, workspace policy 검사를 모두 통과했다.

남은 제한: Run snapshot 복제 비용, Run 저장 실패 후 예약 ID의 빈 번호, 여러 Run의 대기 판정이 일부만 저장될 수 있는 동작은 허용한다. 기존 fsync 없는 저장의 전원 손실 보장은 바뀌지 않는다. Item·mail·wake 전체 트랜잭션과 B10 읽기 실패 복구는 이번 수정 범위 밖이다.

데몬 워커에는 `crates/podd/src/server/orch_runs.rs`의 최소 상태 필드 변경도 승인했다. 프로토콜 변경 없이 잠금·release claim을 조정하기 위한 범위 확장이며 다른 워커와 파일 소유가 겹치지 않는다.

### B01 rename 후 편집·저장·LSP 보존

- 워커 커밋: `08bdeb359ddc21d6945a9477876f28c7951ec204`
- 통합 커밋: `94db1bd`.
- 변경: 변경·편집 이벤트가 에디터 entity로 현재 경로를 찾도록 수정했다. Rename 때 같은 에디터 entity를 유지하며 LSP provider·언어 강조·진단·dirty 이벤트 경로를 갱신한다. 기존 예약 sync를 취소하고 미저장 본문으로 새 URI를 연다.
- 검토: 실제 rename 폼, 저장·닫기 경고, 파일·부모 폴더와 배경 버퍼, provider 4종, 확장자 전환, 옛 이름 재사용에 대한 회귀 범위를 확인했다. 새 회귀 5개는 기존 동작 검사를 포함하여 10개 시험으로 실행했다.

워커의 `cargo test -p pod-editor --test save_ui --test tabs_lsp`는 10개 모두 통과했다. 변경 파일 rustfmt와 `git diff --check`도 통과했다. 기존 소스를 임시 복원한 반증 검사에서는 dirty 누락과 LSP 본문·언어·옛 이름 재사용 관련 회귀 시험이 예상대로 실패했고, 구현 복원 후 전체 대상 시험을 통과했다.

SAC 차단은 없었다. 실제 GPUI workspace와 scripted LSP 서버를 이용한 시험이며, 네이티브 마우스 수동 검사와 실제 rust-analyzer 검증은 하지 않았다.

### B02–B04 데몬 잠금과 자동 정리

| 과제 | 워커 커밋 | 통합 커밋 |
|---|---|---|
| B02 | `7fc37f67489bce258aea7a6929e36936791b9167` | `6d70e82` |
| B03 | `7540354fc5f7d3556310d606e8cb7ea3d5a3fceb` | `b1267a7` |
| B04 | `8d48579877a8717e99b04a9f2ed71f62fa667060` | `615fcb9` |

- B02: RPC의 기존 ops 잠금으로 설정 쓰기를 직렬화한다. 설정 복제본을 별도로 저장한 뒤 engine→config 순으로 확정하여 반대 잠금 순서를 없앴다. 저장 실패는 유효 설정을 바꾸지 않는다.
- B03: 자동 정리 직전에 Finished·기한을 재검사하고 daemon 내 release claim을 설치한다. Keep·사람 입력은 같은 engine 잠금으로 조정한다. Claim 전 보존 요청은 프로세스를 보호하고, claim 이후 keep은 명시적으로 거부한다. 보관·제거 I/O 동안 상태 잠금을 잡지 않으며 오류·취소 시 claim을 해제한다.
- B04: 자동 보관 실패는 제거 전에 중단하고 기존 상태 문자열로 재시도 가능한 오류를 표시한다. 보관 경로를 제거 전에 저장하여 터미널이 사라진 뒤에도 최종 상태 저장을 재시도할 수 있다. 명시적 수동 release의 기존 보관 실패 시 강제 제거 동작은 유지한다.
- 검토: 코디네이터가 잠금 순서, RPC ops 직렬화, claim 생명주기, 오류 처리와 결정적 경합·실제 archive 쓰기 실패 검사를 확인했다. 프로토콜 스키마 변경은 없다.

워커 기준의 검사 결과:

| 명령 | 결과 |
|---|---|
| `cargo test -p podd --lib config_publication_does_not_block_engine_holder_reading_release_policy` | 통과: 1개 |
| `cargo build -p podd --example fake-agent -p pod-hook -p pod-cli --bin pod --bin pod-hook` | 통과: 통합 시험 도구 빌드 |
| `cargo test -p podd --test orch_runs automatic_release_ -- --nocapture` | B03 단계 통과: 2개 |
| `cargo test -p podd --test orch_runs archive_failure -- --nocapture` | 통과: 2개 |
| `cargo test -p podd --lib server::orch_runs -- --nocapture` | 최종 구현 통과: 10개 |
| `cargo test -p podd --test orch_runs` | **전체 실패: 21개 통과, 기존 waiting-worker escalation 시험 1개 시간 초과. 신규 회귀 4개는 통과** |
| `cargo test -p podd --test orch_runs a_waiting_worker_is_not_a_missed_done_and_is_woken -- --exact --nocapture` | 단독 재실행 통과: 1개. 전체 실행 실패의 원인은 미확정 |
| 변경 파일 rustfmt 및 `git diff --check` | 통과 |

단독 통과를 근거로 전체 시험을 통과 처리하지 않는다. SAC 차단은 없었고 vendor/conpty 부재에 따른 기존 inbox ConPTY fallback 경고가 있었다.

### 후속 결합 검증 완료

- 후속 Task: `task_9f8f8b8ec01a`, Dispatch: `ctx_21c6e5872f20`.
- 같은 데몬 워커의 별도 브랜치에 B05 커밋을 cherry-pick하여 결합 검사를 수행하도록 승인했다. 통합 worktree나 main/master는 수정하지 않는다.
- 보관 경로 저장 실패 시 제거 전 보존, 제거 후 Released 저장 실패 시 보관 경로·claim 해제·재시도/재시작 복구를 결정적으로 검사한다.
- 결합한 데몬 lib·전체 orch_runs 시험을 실행하고, 앞선 병렬 실행 시간 초과를 조사한다. 시간 제한 완화나 성공할 때까지 재실행하는 방식으로 결과를 숨기지 않는다.
- 보완 워커 커밋: `fe0683a12c9f54e91391c332824af9b3ec5cab7c`, 통합 커밋: `328ba1e7491282cd8aa3a9674a49fb8bb6b10329`.
- 보완 변경은 실제 저장 실패를 주입하는 회귀 시험 2개, 제거 직후의 debug 전용 rendezvous, 기존 시간 초과의 실패 시 진단 출력이다. 릴리스 빌드 동작과 기존 시간 제한·assertion을 바꾸지 않았다.

워커가 B02–B05를 결합한 환경에서 실행한 결과:

| 명령 | 결과 |
|---|---|
| `cargo test -p pod-orch --lib` | 통과: 50개 |
| `cargo test -p podd --lib server::orch_runs` | 통과: 10개 |
| `cargo test -p podd --test orch_runs` | 통과: 24개, 기본 병렬 실행, 앞서 시간 초과한 시험 포함 |
| `cargo test -p podd --test orch_runs persistence_failure -- --nocapture` | 최종 통과: 2개. 전체 대상 통과 후 claim 해제 검사의 결정적 rendezvous를 보강한 최종 파일로 실행 |
| 변경 파일 rustfmt 및 `git diff --check` | 통과 |

보관 경로 저장 실패는 터미널 제거 전에 멈추고 원래 출력·메모리·디스크 상태를 유지했다. 제거 후 Released 저장 실패는 유효한 archive 경로와 Finished·재시도 기한을 유지했다. 두 경우 모두 claim 해제를 확인했으며, 후자는 장애가 남은 상태의 데몬 재시작 이후에도 보관본으로 읽기와 재시도가 가능했다. 장애 제거 후 최종 Released 저장까지 완료했다.

초기 보완 시험 개발 중에는 Windows 경로 문자열 구분자 비교 오류와 fake-agent 결과 파일 기록 전에 제거된 시험 순서 오류가 있었다. Path 비교와 명시적 handshake로 수정했다. 직전 시험 프로세스가 실행 파일을 점유한 LNK1104 빌드 실패도 한 차례 있었고, 해당 프로세스 종료 후 검사를 실행했다. 이 실패들을 최종 제품 회귀 실패나 SAC 차단으로 잘못 분류하지 않는다.

코디네이터는 보완 diff와 실제 검사 로그를 검토한 뒤 보완 커밋만 반영했다. `git diff --exit-code`로 통합 브랜치의 `crates/podd`·`crates/pod-orch`가 결합 검증 워커와, `crates/pod-editor`가 편집기 워커와 정확히 일치함을 확인했다. 검증된 동일 소스의 시험을 중복 실행하지 않았다.

### 시간 초과 조사와 후속 과제 B20

최종 결합 실행에서는 과거 시간 초과가 재발하지 않았다. 이전의 21개 통과·1개 실패 결과는 위 기록에 유지한다. 새 실패 진단에는 관측된 턴·상태·터미널 출력·입력·메일을 포함한다.

진단용 임시 시험에서 같은 OSC working→idle 보고를 각각 입력하면 Idle·turn=1, 한 청크로 입력하면 Idle·turn=0이었다. `feed_output`이 청크 내 보고를 모두 반영한 뒤 한 번 재계산하고, `recompute`가 관측된 Working 상태를 떠날 때만 turn을 올리기 때문이다. 기존 fake-agent는 working·명령 실행·결과 파일 기록·idle 사이에 daemon 관측 확인을 하지 않는다.

이는 청크 경계에 따라 턴이 누락되는 메커니즘의 재현이다. 과거 실패의 원본 PTY 프레임은 남아 있지 않으므로 그 시간 초과의 직접 원인으로 확정하지 않는다. 이 문제는 [로드맵 B20](24-improvements.md)에 미수정 후속 과제로 추가했으며, `pod-status`나 알림 로직을 이번 배치에서 수정하지 않았다. 진단용 시험은 잘못된 동작을 정답으로 고정하지 않도록 제품 회귀 시험에 넣지 않았다.

### 1차 배치 완료 범위

B01–B05와 결합 회귀 검증까지 통합 브랜치에 반영했다. B06 이후 및 기능 제안 F01–F15는 미구현 후속 목록이다. 실제 rust-analyzer·수동 네이티브 UI·전체 workspace 시험·새 설치 EXE 생성은 이번 배치에서 검증하지 않았다. `main`/`master` 병합, 원격 push, PR·릴리스 발행은 하지 않는다.

최종 통합 문서 검사: docs 색인·crate boundaries·workspace policy·`git diff --check` 통과. 이 로드맵과 실행 기록의 상대 링크 84개가 존재하는 것도 확인했다.
