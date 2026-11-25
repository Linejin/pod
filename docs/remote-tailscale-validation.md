# Tailscale 원격 머신 검증

2026-11-25 · feature `improvements/tailscale-remote` · 기준 `8f9509a344ea0ab51bde092b34cebd8d31a04e3a`.
Windows PowerShell, Windows MSVC Rust 1.100.0, 이 worktree의 독립 `target` 사용.
제품 동작과 설정은 [원격 가이드](17-remote.md#tailscale-기본-연결-2026-11-25), 경계는 [위협 모델](22-threat-model.md#tailscale-데스크톱cli-추가-경계-2026-11-25).

## 재현 절차와 통과 기준

| 시험 | 절차 / 통과 기준 |
|---|---|
| 기존 프로필·저장 | transport 없는 version 1 파일 로드 → SSH 유지. Tailscale 바인딩 roundtrip, 편집/이름 충돌·유효성 실패 → 기존 파일 바이트/다른 프로필 보존 |
| 피어 해석 | `pod-remote/tests/fixtures/tailscale-running.json`의 짧은 이름/대소문자/전체 이름/IPv4/IPv6 → 같은 명시적 피어. HostName·공개 Addrs·로컬 Self·일반 DNS는 대상에 포함되지 않음 |
| 실패 차단 | 중지·미로그인·기기 승인 필요·필수 상태 누락·손상 JSON·피어 없음·오프라인·만료·이름/IP 충돌 → 진단. CLI double에서 실행 파일 부재/상대 경로/비-exe·5초 초과·4 MiB 초과 → SSH 호출 0, 계정 원문 비노출 |
| 변경 신뢰 | 피어 ID/메시 IP/로컬 ID 변경 → 기존 바인딩 연결 거부. 명시적 재선택 뒤 다른 앱 trust scope. GUI known_hosts 조회와 SSH config HostName은 동일 검증 IP |
| CLI 통합 | `pod machine peers/add/test/set-target`, `pod --machine … ls` → `pod-fake-ssh`를 Tailscale 상태 double 및 SSH bridge로 사용. 기본 Tailscale, 명시적 SSH 전환, unknown/changed host key·사용자 인증 실패 유지 |
| GUI 통합 | `pod-app machines_ui`의 실제 GPUI headless 설정 화면에서 신규 기본값·미검증 저장 거부·fixture 기기 조회/선택·저장·편집 전송 유지. 기존 SSH 편집/삭제 회귀 |
| 재접속·입력 | 실제 controller와 fault proxy fixture에서 피어 변경 후 재접속·attach 거부, 끊김 중 입력 폐기, 입력 중복 0. 기존 host-key/machine_id 변경·입력 응답 유실·remote files 회귀도 실행 |
| 정책 | 관련 crate fmt/clippy, 문서·workspace·crate 경계·vendor 공지·공개 배포 스크립트 자체 시험. 제품 dependency/프로토콜 변경 없음 |

## 실행 결과

검증 대상 기능 커밋은 `d055c0cbe1a39421d7446bd03be062a2beeb7575`다. 기준 커밋 위의 해당 변경 트리에서 실행했으며 이 SHA를 추가하는 후속 커밋은 검증 기록만 수정한다. 중복 재실행을 제외한 관련 테스트 **74개가 통과**했다.

| 명령 | 결과 |
|---|---|
| `cargo build -p pod-cli -p podd -p pod-hook --bins --locked` | 통과. `vendor/conpty` 부재 경고: 이 실행의 holder는 Windows 기본(inbox) ConPTY 사용. 번들 ConPTY 검증으로 간주하지 않음 |
| `cargo build -p pod-app --locked` | 통과 |
| `cargo test -p pod-remote --locked` | **27개 통과**: unit 20, system_ssh 1, Tailscale fixture 6. 실제 Windows 파일 잠금으로 저장 교체 실패를 유도해 기존 바이트 보존 확인 |
| `cargo test -p pod-cli --test remote_ssh --test remote_resilience --test remote_files --locked` | **18개 통과**: remote_files 4, remote_resilience 5(60초 단절 포함), remote_ssh 9(Tailscale 프로세스/CLI fixture 2개 포함) |
| `cargo test -p pod-app machines_ui --locked -- --test-threads=1` | **19개 통과**: GPUI headless 폼/설정과 controller·재접속 fixture 포함 |
| `cargo test -p pod-cli --bin pod context::tests --locked` | **1개 통과**: worker 환경의 원격 대상 우회 금지 |
| `cargo test -p pod-cli --bin pod args::tests --locked` | **9개 통과** |
| `powershell -NoProfile -File tools/test-shortpath.ps1 cargo test -p pod-remote --locked` | 통과: TEMP/TMP의 8.3 경로에서 위 27개 재실행 |
| `powershell -NoProfile -File tools/test-shortpath.ps1 cargo test -p pod-cli --test remote_ssh --locked` | 통과: 같은 8.3 경로에서 SSH/Tailscale 9개 재실행 |
| `cargo clippy -p pod-remote -p pod-cli -p pod-app --all-targets --locked -- -D warnings` | 통과 |
| `cargo fmt -p pod-remote -p pod-cli -p pod-app -- --check` | 통과 |
| `cargo fmt --all -- --check` | **실패**: 기준부터 존재하는 `crates/pod-editor/tests/save_ui.rs:493` closure 서식 차이. 이 작업의 소유 범위가 아니므로 변경하지 않음 |
| `powershell -NoProfile -File tools/check-docs.ps1` | 통과: 상대 경로 773개, Markdown section 59개 |
| `powershell -NoProfile -File tools/check-workspace.ps1` | 통과: members 22, default 20 |
| `powershell -NoProfile -File tools/check-boundaries.ps1` | 통과: client→daemon 금지 경계 등 유지 |
| `powershell -NoProfile -File tools/check-vendor-notices.ps1` | 통과 |
| `powershell -NoProfile -File tools/test-publish-public.ps1` | 격리 fixture 자체 시험 모두 통과. 실제 저장소 push/publish 실행 아님 |
| `git diff --check` | 통과 |

초기 앱 check/test는 `Disableable` import 및 빌드 중 수정된 의존 crate의 이전 artifact 참조로 실패했고 수정 후 위 명령을 다시 실행해 통과했다. 실패한 시도를 통과로 계산하지 않는다. Cargo가 표시한 spike 2개 manifest lint 상속 경고는 기존 기준의 경고다. Smart App Control 차단은 발생하지 않았고 보안 설정 우회나 다른 OS로의 시험 대체는 하지 않았다. 새 dependency가 없어 cargo-deny 재실행은 범위에서 제외했다. 전체 workspace build/test/clippy 통과를 주장하지 않는다.

### 네이티브 화면 검증

`--ui-fixture --fixture-scene machine-add`를 추가했고 실제 계정/네트워크 없이 동일 폼과 fixture 피어를 표시한다. 네이티브 캡처 시작 전 여유 메모리가 7.74 GB, 재확인 시 5.01 GB여서 `tools/visual/README.md`의 8 GB 시작 조건을 만족하지 못했다. 이 작업의 캡처 앱은 실행되지 않았으며 다른 worktree의 앱/작업을 중지하지 않았다. 다크·라이트 PNG, UIA 캡처, 100%·150% 배율, 스크린 리더·네이티브 키보드, release visual compare는 **미실행**이다. GPUI headless 통과는 이 항목의 대체 증거가 아니다. 통합 전 여유 자원이 확보된 환경에서 release 빌드와 격리 fixture 캡처를 수행하고 변경 화면을 검토해야 한다.

## 실제 환경 시험의 남은 범위

준비된 테스트용 두 장치와 해당 tailnet/SSH 권한을 확인받지 않았으므로 실제 tailnet 접속은 실행하지 않는다. Tailscale 설치/로그인, ACL, 방화벽, SSH 설정, 실제 사용자 프로필을 변경하지 않는다. 실제 SSH 로그인, 두 Windows 호스트, 직접 연결/DERP 전환, ACL 차단, 실제 키 교체, 장치 절전·재시작·장시간 단절은 미검증이다. fixture나 닫힌 localhost 포트의 OpenSSH client 시험은 이 범위의 대체 증거가 아니다.

후속 실기 시험은 사용자 제공 테스트 장치만 사용해 목록 선택 → 수동 fingerprint 확인 → 연결/앱 machine_id 승인 → 테스트 작업·터미널·파일 편집 → 네트워크 단절/재접속 → 입력 중복 0을 확인한다. 이름/IP/키 변경 시 기존 신뢰로 진행하지 않는 것도 확인한다. 변경할 시스템 설정이 필요하면 그 변경의 별도 권한을 먼저 확인한다.

## 통합 담당자에게 전달할 문서 영향

이 브랜치는 중앙 로드맵/실행 기록을 수정하지 않는다. 통합 담당자는 `docs/25-improvement-execution.md`, `docs/26-feature-validation.md`, `docs/27-feature-validation-results.md`에 이 파일의 최종 커밋·검증 결과·미실행 범위를 연결한다. 과거 날짜의 결과는 보존한다.

Docs: updated -- README.md, CHANGELOG.md, PRIVACY.md, docs/17-remote.md, docs/22-threat-model.md, docs/remote-tailscale-validation.md.
