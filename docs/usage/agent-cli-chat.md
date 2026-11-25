# 같은 에이전트의 CLI / 채팅 보기

2026-11-25 · 실험적 기능 · 기준: `improvements/stability-foundation`의 `8f9509a`.

## 사용 방법과 지원 조건

에이전트 터미널 위의 **CLI / 채팅**으로 보기를 바꾼다. 일반 셸에는 버튼이 없다.
기존 TerminalView·VT·터미널 ID·attach 연결을 유지하며 전환이 프로세스 종료,
세션 생성·재개 또는 작업 생성을 요청하지 않는다. CLI의 입력·선택·스크롤과
채팅 초안은 각 패널에 남는다. 도킹·레이아웃 포커스는 현재 보기를 따른다.
기존 Pod 버튼을 사용하며 새 애니메이션은 없다.
에이전트 패널에서 `Ctrl+Shift+H`로도 전환한다. 후속 입력의 Enter는 보내기와
같은 검사를 거친다. 일반 셸에는 이 단축키 컨텍스트를 설치하지 않는다.

| 조건 | 동작 |
|---|---|
| Codex App Server **0.172.0**, 인증된 Pod 세션 훅, 해당 터미널 아래 단일 Codex CLI, 같은 ID·cwd의 로드된 thread | 사용자/응답 텍스트·상태 조회. 유휴 상태이고 CLI 초안이 없을 때 후속 전송 |
| CLI의 명시적 `--remote unix://절대경로` | 해당 소켓에 직접 연결. App Server를 자동으로 시작하지 않음 |
| remote 경로 없는 기본 실행, `--no-daemon`, 별도 `--profile`, TCP 원격 주소, 다른/불명 버전 | 거절하고 CLI 안내. CLI의 CODEX_HOME을 추정하지 않음 |
| ephemeral thread | 기록 조회가 거절되어 미지원 |
| Claude Code 2.1.332 | 실행 중 CLI의 구조화 연결 미지원. `-p`/`--resume`으로 두 번째 작성자를 만들지 않음 |
| 훅 없음, guessed 발견, 다른 터미널, 프로세스 교체, 여러 에이전트 | 내용 요청 전에 거절 |
| 같은 세션을 다른 살아 있는 Pod 터미널도 소유 | 거절 |
| 응답 중 | 조회 가능, 전송 대기 |
| 승인/사용자 입력 대기 | CLI에서 수동 처리. 자동 승인 없음 |
| 연결 끊김/오류 | 이전 내용을 현재 확인된 대화처럼 표시하지 않음. 초안 보존, 읽기 재확인 |
| 전송 결과 불명 | 자동 재전송 없음. 채팅 전송을 잠그고 CLI 확인 안내 |

훅은 기존 설치·권한 절차를 따른다. 채팅은 훅 설치, 발견 켜기, 폴더 신뢰,
승인 설정을 바꾸지 않는다. 공유 App Server가 Pod 터미널 환경을 물려받지 않아
인증된 훅을 전달하지 못하면 **세션 확인 불가**다. CLI를 계속 사용한다.
프로세스 이름이나 실행 인자의 임의 UUID는 대화 접근 권한으로 인정하지 않는다.
지원 대상으로 설정한 같은 소켓·thread에 Pod 밖의 별도 작성자를 연결하는 구성은
검증 범위 밖이다. 공급자 API에는 유휴 상태를 전제로 한 원자적 `turn/start`가 없다.
Pod 안에서는 터미널 입력과 채팅 전송을 같은 잠금으로 직렬화하고, 다른 살아 있는
Pod 터미널의 동일 세션 바인딩은 거절한다.

`/new` 등으로 세션이 바뀌면 기존 채팅은 이전 ID에 고정되어 새 대화에 초안을
보내지 않는다. 새 세션은 패널을 닫고 다시 열어 선택한다. 앱 재시작·패널 닫기
후 초안 복원은 미지원이다. 메시지·초안을 디스크에 저장하지 않기 때문이다.

## 데이터·프로토콜 경계

`agent.chat.read {terminal, session?}`는 선택한 로컬 터미널만 조회한다.
인증된 훅 ID, 현재 프로세스 조상·생성 시각, 공급자 ID·cwd를 대조한다.
[세션 발견](../18-session-discovery.md)은 계속 옵트인이며 발견 캐시나 cwd
추정을 권한으로 사용하지 않는다.

공식 `thread/read`, `thread/items/list`를 사용한다. 페이지 API 미지원인
기존 저장 thread는 `thread/read`의 `includeTurns`로 읽는다. 최근 100개 항목의
사용자/assistant 텍스트만 표시하고 오래된 항목이 있으면 한계를 알린다.
긴 대화는 CLI에서 확인한다. 프레임은 1 MiB, 화면 텍스트는 512 KiB로 제한한다.
도구 출력·reasoning 항목·알림은 표시/보관하지 않고, rollout 파일이나 전체
세션 인덱스를 읽지 않는다.
화면을 열었을 때와 2초 간격으로 조회한다. 토큰 단위 스트리밍은 아니며,
진행 중 텍스트는 공급자가 조회 결과에 반영한 범위만 표시된다. CLI 출력 처리는
보기와 관계없이 계속된다.

`agent.chat.send {terminal, session, ticket, text}`는 일회용 권한을 소비한 뒤
기존 thread에 `turn/start`를 한 번 요청한다. 모델·cwd·샌드박스·승인 정책은
바꾸지 않는다. 중복 호출은 같은 receipt를 돌려주고, 쓰기/연결 유실은 `unknown`으로
남겨 재전송을 막는다. 재시작한 데몬은 이전 권한을 거절한다. 입력은 최대 32 KiB.
제품 경로에는 자동 Enter, PTY 입력, `thread/start`, `thread/resume`, 자동 승인이 없다.
CLI의 실제 입력은 기존 전송 권한을 무효화한다. Enter를 쳤다는 이유만으로
입력이 처리됐다고 간주하지 않는다. 공급자의 인증된 완료 훅과 유휴 상태를
함께 확인한다. 채팅 전송 직후 일시적인 idle 응답도 완료로 취급하지 않는다.
후속 전송은 같은 `turn_id`를 가진 인증된 Stop을 기다린다. CLI 입력에는
UserPromptSubmit/Stop의 turn ID가 필요하다. 이전 turn의 지연된 Stop은 새 전송을
열지 않는다. 훅이나 turn ID가 누락되면 CLI에서 계속한다.
전송의 최종 상태 검사와 쓰기 동안 CLI 입력은 직렬화되어 잠시 대기할 수 있다
(소켓 요청별 제한 8초). 실제 셸에는 채팅 전송 경로가 열리지 않는다.

추가 메서드는 기존 v22 요청/응답을 바꾸지 않는다. 구버전 podd는 화면에 연결
불가로 표시된다. worker allowlist와 모바일 API에는 추가하지 않았다. Pod는
대화·초안의 별도 파일/로그를 만들지 않는다. 공급자의 기존 저장·네트워크 정책은
계속 적용된다.

Codex control socket은 HTTP Upgrade 후 RFC6455이다. AF_UNIX에는 기존 잠금
파일의 `uds_windows`, 핸드셰이크·프레임에는 `tungstenite`(MIT/Apache-2.0,
handshake만 활성화)를 사용한다. TCP/TLS 연결은 사용하지 않는다.
공식 참고: [Codex App Server](https://learn.chatgpt.com/docs/app-server),
[Claude programmatic mode](https://code.claude.com/docs/en/headless).

## 검증 절차

```powershell
cargo test -p pod-protocol --lib
cargo test -p podd --lib server::chat::tests
cargo test -p podd --lib server::rpc::worker
cargo test -p pod-app chat_ui::tests -- --test-threads=1
cargo check -p pod-app
powershell -NoProfile -File tools/check-docs.ps1
```

Fixture는 Codex/Claude 구분, 상태·ID·cwd 거절, 전송 경합·중복·불명 결과 fence,
로컬 경로 제한을 다룬다. GPUI 시험은 응답 중 반복 전환, TerminalView·세션·
메시지·초안·포커스 유지, 두 번 클릭 한 번 전송, 승인·실패·재연결, 작업 격리,
일반 셸을 확인한다.

라이브 시험은 native `codex.exe`를 `POD_CHAT_LIVE_CODEX`에 지정한 뒤 실행한다.
새 임시 폴더·일반 thread에서 도구 없는 두 메시지를 보낸다. 기존 대화를
읽거나 대화 텍스트를 검증 로그에 남기지 않는다. 새 시험 대화에는 공급자의
일반 보관 정책이 적용된다. Pod가 별도 사본을 만들지는 않는다.

```powershell
cargo test -p podd --lib server::chat::tests::live_codex_shared_session_followup -- --ignored --nocapture
```

실제 TUI/UI 시험은 별도다. Pod 소유 CLI와 같은 App Server, 인증된 훅을 준비한다.
응답 중 CLI→채팅→CLI 반복 후 채팅 후속 메시지가 CLI에도 보이는지 확인한다.
ID·PID·cwd는 같고 사용자 메시지는 한 개만 늘어야 한다. 승인 대기 때 보내기는
꺼지고 CLI 수동 승인만 동작해야 한다. 두 작업 초안, 중복 패널, 연결 유실,
다크/라이트·100%/150%, Tab/F6/Enter·동작 줄이기도 확인한다.
App Server API 시험은 실제 TUI/UI 시험을 대체하지 않는다.
합성 화면은 `pod-app --ui-fixture --fixture-scene agent-chat --no-sound`로 열 수 있다.
설정은 임시 `POD_APP_CONFIG_DIR`로 격리한다. [라이트 화면](../images/agent-cli-chat-light.png)과
[다크 화면](../images/agent-cli-chat-dark.png)은 합성 메시지를 사용한 실제 앱 캡처이며
공급자 연결 증거는 아니다. 다크 캡처는 동작 줄이기를 켜고 확인했다.

## 실행 결과와 통합 전달

환경: Windows 11 build 26200, Rust/Cargo 1.100.0, Codex CLI 0.172.0,
Claude Code 2.1.332. 대상은 기준 `8f9509a` 위의 이 브랜치 작업본이다.

| 검사 | 결과 |
|---|---|
| `cargo test -p pod-protocol --lib` | 31개 통과. 추가 RPC 및 v22 기존 형식 검사 |
| `cargo test -p podd --lib` | 최종 191개 통과, 라이브 1개 기본 제외. chat fixture 8개·worker allowlist 포함 |
| `cargo test -p podd --test protocol_wire` | 10개 통과, golden 생성 1개 제외 |
| `cargo test -p pod-app chat_ui::tests -- --test-threads=1` | 2개 통과. 단축키·잘못된 세션·불명 전송 재시도 거절 포함 |
| `cargo test -p pod-app native_qa:: -- --test-threads=1` | 기존 27개 통과. 도킹·7개 레이아웃·키보드·IME·DPI 회귀 포함 |
| `cargo check -p pod-app` | 통과 |
| `cargo clippy -p podd -p pod-protocol -p pod-app --all-targets -- -D warnings` | 최종 통과 |
| 위 라이브 API 명령 (`POD_CHAT_LIVE_CODEX` 지정) | 최종 1개 통과, 10.12초. 같은 thread의 사용자 메시지 2개·후속 응답·재접속 확인. 실제 `turn/completed` 알림을 기다림 |
| 실제 앱 화면 | 라이트/다크 합성 화면 캡처 및 CLI→채팅 버튼 왕복 후 입력란 복귀 확인. 실제 공급자 TUI와 연결한 시험은 아님 |
| `cargo build -p podd -p pod-hook -p pod-cli -p pod-app` | 통과. 중간 재시도는 실행 중인 합성 화면 exe 잠금(os error 5)으로 실패했고, 시험 창 종료 후 재실행 통과 |
| `powershell -NoProfile -File tools/check-docs.ps1` | 통과 |
| `git diff --check` | 통과 |
| `cargo fmt --all -- --check` | 실패: 기준 브랜치의 `crates/pod-editor/tests/save_ui.rs:493` 서식. 이 작업의 Rust 파일은 개별 rustfmt 적용 |
| 변경 Rust 파일에 `rustfmt --check --edition 2024 --config skip_children=true` | 통과 |
| `cargo deny check` | 실행 실패: `no such command: deny`. 라이선스/취약점 자동 검사 미실행 |
| `cargo build -p pod-app` 단독 재빌드 | 실패: GPUI 재컴파일 중 디스크 부족(os error 112). 보안 설정 변경이나 다른 OS 대체 없음 |

초기 라이브 시험은 ephemeral 기록 조회 거절 및 완료 확인 전 기록을 읽는 문제로
실패했다. 일반 시험 thread와 실제 완료 알림 대기로 수정 후 위 최종 시험이 통과했다.
초기 전체 daemon 시험의 RPC 개수 단언 2개 실패도 새 메서드 수 반영 후 재검증했다.
Windows Smart App Control의 4551 차단은 이 실행에서 발생하지 않았다.

**아직 완료하지 못한 범위:** Pod용 인증 훅을 가진 실제 Codex TUI와 Pod 채팅의
전체 연결·왕복·후속 입력 시험. 현재 사용자 Codex 훅에는 Pod 명령이 없어 수행하지
않았으며, 사용자 홈의 훅/신뢰 설정을 변경하지 않았다. Claude Code의 동일 실행 중
TUI 연결, 기본 daemon 경로의 실제 소유권 증명, 오래된 대화 페이지 탐색,
토큰 단위 스트리밍, 100%/150% 배율별 수동 확인도 남아 있다. 따라서 이 결과를
일반 Codex/Claude 세션에 대한 전면 지원이나 요청 전체의 완료로 해석하지 않는다.

중앙 `docs/24-improvements.md`와
`docs/25-improvement-execution.md`는 워커 규칙에 따라 편집하지 않는다.
코디네이터는 통합 시 이 결과·미검증 범위를 `docs/25`,
`docs/26-feature-validation.md`, `docs/27-feature-validation-results.md`에 반영한다.

이 브랜치의 문서 변경: `README.md`, `CHANGELOG.md`, `PRIVACY.md`,
`docs/18-session-discovery.md`, `docs/19-worktree-sessions-orchestration.md`,
`docs/22-threat-model.md`, 이 가이드와 `docs/images/agent-cli-chat-{light,dark}.png`.
