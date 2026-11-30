# Pod

**여러 코딩 에이전트를 띄우고 → 지켜보고 → 검토해서 → 머지하는 네이티브 IDE.**

Pod는 Claude Code·Codex 같은 터미널 에이전트를 작업(Git worktree 또는 로컬 폴더)별로 여러 개 동시에 돌리고, 각 에이전트의 상태(작업 중·승인 필요·완료·오류)를 한눈에 보여 주며, Git 작업 결과를 diff로 검토해 에이전트에게 코멘트를 돌려보내는 데스크톱 앱이다. Rust와 GPUI로 만든 네이티브 앱이고, 터미널은 별도 데몬(`podd`)이 들고 있어서 앱을 꺼도 에이전트는 계속 돈다.

> **상태: pre-alpha.** Windows 10/11(x64)이 먼저다. macOS/Linux는 아직 지원하지 않는다. API·설정·데이터 형식은 예고 없이 바뀔 수 있다.

## 기능

- **원격 머신** — 새 데스크톱/CLI 연결은 Tailscale 기기를 선택하거나 MagicDNS 이름/IP를 입력한다. 검증된 사설 메시 IP 위에 시스템 OpenSSH와 기존 Pod 연결을 사용하며, 저장된 SSH 프로필도 유지한다. [설정·사용법과 검증 범위](docs/17-remote.md#tailscale-기본-연결-2026-11-25)
- **에이전트 CLI / 채팅 보기(실험적)** — 확인된 로컬 Codex 세션의 대화와 상태를 같은 터미널 패널에서 본다. [지원 조건·전송 제한·검증 범위](docs/usage/agent-cli-chat.md)
- **죽지 않는 터미널** — 데몬 `podd` + holder 프로세스가 터미널을 유지한다. 앱을 다시 시작하거나 업그레이드해도 세션이 남고, 다시 붙으면 화면이 복원된다. 번들 ConPTY, 한글 IME, 넓은 글자, 스크롤백, 선택·복사 지원.
- **에이전트 상태 감지** — 3계층: 에이전트 훅(Claude Code·Codex) > OSC 7501 상태 시퀀스 > 휴리스틱(타이틀·화면 패턴·프로세스). 상태마다 출처와 신뢰도를 함께 보여 준다. 다른 도구도 [OSC 7501 규격](docs/04-status-detection-research.md#44-pod-osc-상태-규격-v1-제안)으로 Pod에 상태를 보낼 수 있다.
- **Git 작업 = worktree + 터미널 트리** — Git 작업을 만들면 브랜치 `pod/<이름>`의 worktree와 에이전트 터미널이 생긴다. 에이전트는 `pod run/send/wait`으로 하위 에이전트를 띄우고 기다릴 수 있다.
- **로컬 폴더 작업** — Ctrl+N에서 Git 없는 기존 폴더를 선택해 작업과 터미널을 관리한다. 작업을 제거해도 원본 폴더와 파일은 보존한다. [사용법](docs/08-tasks.md#9-로컬-폴더-작업-2026-11-25)
- **리뷰** — 작업 diff, 라인·범위 코멘트, 코멘트를 에이전트 터미널로 전달(작업 중이면 끝날 때까지 대기).
- **오케스트레이션** — 같은 프롬프트를 여러 에이전트에 나눠 맡기고 비교·선택(그룹), 사람 승인 지점(Gate), 부모-자식 에이전트 트리.
- **프로젝트 에이전트 그래프** — 사이드바의 저장소 또는 로컬 폴더 행에서 관계 지도를 열고, 원형 노드를 상세 카드로 펼쳐 **터미널 열기**로 이동한다. **에이전트 기록**에서 종료된 Pod 에이전트를 확인하고, 세션 찾기를 켜면 같은 프로젝트의 Claude Code·Codex 기록도 볼 수 있다. [그래프와 기록 사용법](docs/features/project-graph/README.md)
- **그래프의 외부 A2A 피어** — 프로젝트에 설정한 피어를 골라 메시지를 검토하고 보낸 뒤 원격 작업 상태와 답장을 본다. [피어 설정과 사용법](docs/features/project-graph/README.md#외부-a2a-피어)
- **AI 사용 한도** — 하단 상태 표시줄에서 Codex와 설정을 연결한 Claude Code의 남은 사용량과 초기화까지 남은 시간을 본다. [지원 범위와 Claude Code 연결](docs/usage/ai-usage-monitor.md)
- **편집기** — 파일 트리, 빠른 열기(Ctrl+P), 탭 편집기, LSP(진단·완성·정의 이동·참조·이름 바꾸기).
- **편집기 브라우저** — 명령 팔레트(Ctrl+K)에서 **웹 브라우저 열기**를 실행해 로컬 개발 서버나 웹페이지를 편집기 도크에서 본다. [사용법](docs/13-editor-and-lsp.md#편집기-브라우저)
- **명령 팔레트(Ctrl+K)**, 다크·라이트·고대비 테마, 키보드만으로 조작, 접근성 이름.
- **`pod` CLI** — 앱 없이도 터미널·작업·리뷰·게이트를 다룰 수 있다. `pod a2a`로 A2A 1.0 JSON-RPC를 지원하는 외부 에이전트의 카드를 확인하고 메시지 전송, 작업 조회·취소를 할 수 있다. [A2A CLI 사용법](docs/a2a-client.md)

## 스크린샷

| | |
|---|---|
| ![Codex가 작업을 끝낸 화면](docs/e2e/01-cli-task-done.png) | ![여러 에이전트에 나눠 맡긴 그룹](crates/pod-app/screenshots/orch/02-group-working.png) |
| 작업 터미널에서 Codex가 작업을 끝낸 모습 | 그룹: 같은 프롬프트를 여러 에이전트에 |
| ![리뷰 패널](crates/pod-app/screenshots/review/01-review-panel.png) | ![게이트 승인함](crates/pod-app/screenshots/orch/05-gates-inbox.png) |
| 리뷰: diff와 라인 코멘트 | 게이트(사람 승인) 받은편지함 |

## 설치와 빌드

- **설치 프로그램**: 사용자별(관리자 권한 없음) Inno Setup 설치 파일과 포터블 zip. 만드는 방법과 업그레이드·제거 동작은 [docs/14-install.md](docs/14-install.md).
- **Code signing policy**: [미승인 정책 초안](CODE_SIGNING_POLICY.md). SignPath Foundation OSS 지원은 [신청 준비 중](docs/install/signpath.md)이며 아직 제공·승인되지 않았습니다. Unsigned 빌드는 Smart App Control 호환 배포본이 아닙니다. [개인정보·네트워크 설명 초안](PRIVACY.md).
- **소스에서 빌드** (Windows, Rust stable msvc):

  ```powershell
  powershell -ExecutionPolicy Bypass -File tools/fetch-conpty.ps1   # 번들 ConPTY (고정 버전·SHA-256)
  cargo build --release -p pod-app -p podd -p pod-cli -p pod-hook
  .\target\release\pod-app.exe
  ```

- **에이전트 훅(선택)**: `pod hooks install`이 Claude Code·Codex 전역 설정에 Pod 훅을 추가한다(백업, 다른 도구의 훅 보존, Pod 밖에서는 아무 일도 하지 않음). 제거는 `pod hooks uninstall`. 자세한 내용은 [docs/07](docs/07-pod-status.md).

## 문서

- [기능 목차](docs/features/README.md)에서 사용법, 설계, 검증과 코드 수정 지침을 찾는다.
- 설치·배포는 [설치 가이드](docs/14-install.md), 앱과 서비스의 공통 계약은 [데몬·프로토콜](docs/03-podd-p0.md)과 [위협 모델](docs/22-threat-model.md)을 본다.
- 시험 환경과 판정은 [검증 계획](docs/26-feature-validation.md), 실행 근거는 [날짜별 검증 결과](docs/27-feature-validation-results.md)에 있다.
- 작업 시작은 [기여 가이드](CONTRIBUTING.md)와 [저장소 작업 지침](AGENTS.md), Orca로 나눠 작업할 때의 브랜치·정리 규칙은 [코디네이터·워커 운영 규칙](docs/coordinator-worker-rules.md), 보안 문제 보고는 [SECURITY.md](SECURITY.md)를 본다.

## 라이선스

[Apache License 2.0](LICENSE). 의존성은 Apache/MIT 호환 라이선스만 쓰며 `cargo deny`로 검사한다. 번들 구성 요소의 고지는 설치 패키지의 `THIRD-PARTY-NOTICES.txt`와 [crates/pod-ui/THIRD-PARTY.md](crates/pod-ui/THIRD-PARTY.md)에 있다.

Pod는 독립 프로젝트다. Anthropic(Claude Code), OpenAI(Codex) 및 그 밖의 IDE·터미널 제품과 제휴하거나 그들의 보증을 받지 않았다. 각 상표는 해당 소유자의 것이다.

---

## English summary

**Pod is a native desktop IDE for running several coding agents at once — launch, watch, review, merge.** Each task gets its own git worktree and agent terminals; a separate daemon (`podd`) keeps terminals alive across app restarts and upgrades. Agent status (working / needs approval / done / error) is detected from agent hooks (Claude Code, Codex), OSC 7501 status sequences, and heuristics, and is shown with its source. Pod also has a diff review panel that sends line comments back to the agent, fan-out groups with compare-and-pick, human approval gates, an editor with LSP, and a `pod` CLI.

- **Status:** pre-alpha, Windows 10/11 x64 first.
- **Build:** `tools/fetch-conpty.ps1`, then `cargo build --release -p pod-app -p podd -p pod-cli -p pod-hook`. Installer: [docs/14-install.md](docs/14-install.md). Docs are mostly in Korean.
- **License:** Apache-2.0. Pod is an independent project and is not affiliated with or endorsed by Anthropic, OpenAI, or any other IDE or terminal product.
