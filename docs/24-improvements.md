# Pod 개선 과제와 기능 로드맵

작성일: 2026-11-13 · 상태: 검토용 제안 · 대상: Windows 공개 오픈소스 배포

Pod의 우선 개선 과제는 편집 내용 보존, 워커 정리와 상태 저장의 신뢰성, 첫 작업을 시작하고 결과를 검증하는 흐름이다. 기능 측면에서는 기존 worktree·세션·오케스트레이션·리뷰 기능을 연결하여 사용자가 실행 설정과 결과의 근거를 확인하고 작업을 다시 이어갈 수 있게 하는 데 집중한다.

## 1 검토 기준과 상태

- 제품 소스 기준: 로컬 `main e3b4db8`. 설치 전용 worktree `SJin-Choi/pod-signed-installer`의 `ad0003e`는 설치·서명 준비 변경을 포함한다. 이후 원격 main의 기능을 이 소스의 구현 상태로 섞지 않는다.
- Astra 워커 3명이 UI·편집기·성능, 데몬·보안·오케스트레이션, 품질·배포·제품 경험을 독립 검토했다. 주요 편집 유실·잠금·정리 경로와 보안 신고 설정은 추가로 대조했다.
- **코드 확인**은 현재 제어 흐름을 확인했다는 뜻이다. 장애 재현이나 해당 회귀 테스트 통과를 뜻하지 않는다. **검증 제안**은 보장 범위의 공백, **기능 제안**은 기존 기능을 확장하는 요구사항이다.
- 설치 EXE·ZIP 생성과 SHA-256 검증은 [설치 빌드](https://github.com/Linejin/pod/actions/runs/43347742977)에서 성공했다. [후속 원격 CI](https://github.com/Linejin/pod/actions/runs/43354301201)는 Windows·deny·Linux 모두 성공했다. 두 실행은 소스와 검증 범위가 다르며, 패키징 성공을 네이티브 UI·이전 버전 업그레이드 검증으로 해석하지 않는다.
- 아래 과제는 초기 검토 목록이며, 후속 구현 상태는 각 ID와 [작업 실행 기록](25-improvement-execution.md)에 갱신한다. 기능 제안의 담당자·일정·출시 범위는 확정하지 않았다. 과거 검토 문서에서 이미 해결된 문제는 다시 현존 결함으로 집계하지 않는다.

우선순위는 P1(유실·정지 위험 또는 초기 배포의 핵심 흐름), P2(일상 사용과 운영 개선), P3(후속 정비)로 구분한다. 규모 S는 국소 변경, M은 도메인·화면·회귀 검증을 함께 다루는 변경, L은 저장·프로토콜·상호작용 설계가 필요한 변경이다. 개발 기간의 약속은 아니다.

## 2 초기 검토 당시 기능과 확장할 부분

| 당시 제공하던 기능 | 추가로 필요한 사용자 행동 |
|---|---|
| Task 생성, worktree, setup·기본 탭·archive 설정과 명령 hash 승인 | 앱에서 실제 적용 설정을 확인하고 첫 작업을 쉽게 시작하기 |
| Claude·Codex·사용자 argv 선택 | 모델·추론 옵션을 포함한 이름 붙인 실행 프로필을 저장하고 결과의 실행 조건 확인하기 |
| Run·Item·의존관계·Worker·재시도·Gate·메일 | 묶음 실행 전에 계획을 검토하고, 보고 완료와 독립 검증 통과를 구분하기 |
| 동시 워커 수·CPU·메모리·디스크·깊이 제한 | 목표별 시간·시도 예산과 신규 실행 일시정지를 운영하기 |
| 파일명 빠른 열기, 파일 내 찾기, LSP 정의·참조 찾기 | 작업 전체의 문자열을 찾고 탐색 경로를 뒤로 따라가기 |
| Diff·의견·해결·전달·그룹 비교·check·최종 선택 | 검토한 변경 버전을 기억하고, 수정 후 재검토할 부분만 찾기 |
| 외부 파일 변경 감지, 저장 전 stamp 확인, 디스크와 버퍼 비교 | 사용자와 에이전트의 동시 수정을 기준 버전과 함께 병합하기 |
| 탭·커서 복원, 에이전트 세션 찾기·재개, holder 재연결 | 미저장 본문을 복구하고, 마지막 확인 이후의 작업 상황과 복구 선택지 확인하기 |
| Worker 정리 화면과 Task 보관·재개 엔진 | 일반 Task와 Run 전체의 보관·자원 반환 계획을 한곳에서 검토하기 |
| GitHub PR 생성·checks·리뷰·병합 | GitHub 이슈를 확인한 후 작업 요청으로 가져오기 |

기반 문서: [작업](08-tasks.md), [편집기](13-editor-and-lsp.md), [PR](15-forge-and-pr.md), [세션 찾기](18-session-discovery.md), [오케스트레이션](19-worktree-sessions-orchestration.md).

## 3 안정성과 품질 개선 목록

### 데이터 보존과 실행 수명

| ID | 우선순위와 상태 | 발생 조건과 영향 | 개선과 완료 기준 | 규모 |
|---|---|---|---|---|
| B01 | P1 · 구현·회귀 검증 완료 | 수정 전 깨끗한 열린 파일을 rename한 뒤 편집하면 옛 경로를 캡처한 구독 때문에 dirty·전체 저장·닫기 경고·LSP 경로가 누락될 수 있었다. | 에디터 entity로 현재 경로를 조회하고 rename 때 provider·언어·진단을 재연결한다. 미저장 본문으로 LSP를 다시 열고 옛 경로의 예약 sync를 취소했다. 관련 UI·LSP 시험 10개 통과. | M |
| B02 | P1 · 구현·결합 검증 완료 | 수정 전 설정 저장은 config→engine, worker lost 처리는 engine→config 순으로 잠가 동시에 실행되면 교착할 수 있었다. | 설정 복제본을 잠금 없이 저장한 후 engine→config 순으로 반영한다. 결정적 barrier 회귀와 B03–B05 결합 검증 통과. 상세 결과는 [실행 기록](25-improvement-execution.md)을 따른다. | S–M |
| B03 | P1 · 구현·결합 검증 완료 | 수정 전 자동 release 선정 이후 keep·사람 입력이 들어오면 보존 요청 후에도 터미널이 종료될 수 있었다. | engine 잠금 아래 현재 상태와 기한을 다시 검사하고 release claim을 설치한다. claim 전 keep·입력은 보존하며 이후 keep은 거부한다. 결정적 경합·claim 해제와 B05 결합 검증 통과. | M |
| B04 | P1 · 구현·결합 검증 완료 | 수정 전 출력 archive 쓰기 실패를 로그만 남기고 강제 rm을 계속하여 터미널 출력 보관본이 유실될 수 있었다. | 자동 보관 실패 시 자원을 유지하고 오류·재시도를 제공한다. 제거 전·후 저장 실패와 재시작 복구도 검증했다. 명시적 수동 release의 기존 강제 정리 동작은 유지한다. | M |
| B05 | P1 · 구현·회귀 검증 완료 | 수정 전 mark_ready·end_attempt·set_worker 등이 메모리를 먼저 바꾸어, 저장 실패 후 재시도가 누락될 수 있었다. | Run 복제본을 저장한 뒤 메모리에 반영한다. ID 예약·queue admission도 실패 시 새 실행을 잃지 않도록 수정했다. 실패 주입 회귀 검사 10개와 기존 검사를 워커에서 통과했으며 통합 브랜치에 반영했다. 범위와 제한은 [실행 기록](25-improvement-execution.md)에 있다. | M |
| B06 | P2 · 수정·자동 검증 완료 | 수정 전 다른 줄·파일 의견을 시작하면 기존 미저장 초안을 교체했다. | 위치별 초안을 보존하고 돌아왔을 때 같은 입력을 복원한다. 신규 회귀와 전체 GUI 4개 package 검사 통과, 실제 native 검사는 진행 중이다. | S–M |
| B07 | P2 · 수정·자동 검증 완료 | 수정 전 지연 저장 성공 응답이 전송 후 추가 입력까지 제거했다. | 같은 input entity와 전송한 원문이 일치할 때만 초안을 닫는다. 위치 전환·지연 응답·실패·재시도 회귀 통과. | S |
| B08 | P2 · 수정·자동 검증 완료 | 수정 전 reload가 크기 정책을 반영하지 않아 편집 가능 여부와 LSP가 이전 상태로 남았다. | large·강조·provider·LSP 열기/닫기와 예약 sync를 재평가한다. 증가·축소·처음부터 큰 파일 및 B01 인접 회귀를 통과했다. | M |
| B09 | P2 · 수정·자동 검증 완료 | 수정 전 reload 실패 시 충돌 상태·배너가 사라졌다. | 읽기 성공 후에만 충돌을 해제한다. 실제 Windows 공유 잠금으로 실패·원문 유지·재시도를 검사했다. | S |
| B10 | P2 · core 수정·집중 검증 완료 | 수정 전 read/read_dir 실패를 부재처럼 처리하여 복구되지 않은 상태에서 쓰거나 기존 ID를 재사용할 수 있었다. | 실제 읽기 오류를 진단하고 불완전 복구에는 쓰기 fence를 적용한다. 기존 Run 디렉터리 ID를 예약한다. 신규 회귀 5개 포함 core 150개 통과, daemon 결합 검증은 진행 중이다. | M |
| B11 | P2 · core 수정, daemon 작업 중 | 연계 review/check 이벤트의 Lagged와 메일 저장 전 dedup 때문에 알림이 영구 누락될 수 있다. | core의 event·수신 Run별 idempotent journal API와 모호한 append 복구를 구현·집중 검증했다. daemon durable source 재조정과 overflow·수신 실패·restart·기존 payload 호환 회귀를 진행한다. | M |

관련 코드:

- B01: [rename](../crates/pod-editor/src/ui/workspace/tree.rs#L271), [버퍼 구독](../crates/pod-editor/src/ui/workspace/buffers.rs#L115), [닫기 판정](../crates/pod-editor/src/ui/workspace/tabs.rs#L688), [전체 저장](../crates/pod-editor/src/ui/workspace/files.rs#L27).
- B02: [설정 잠금](../crates/podd/src/server/orch_runs/state.rs#L175), [lost 처리](../crates/podd/src/server/orch_runs/supervisor.rs#L200).
- B03·B04: [정리 대상 선정](../crates/podd/src/server/orch_runs/supervisor.rs#L338), [release와 keep](../crates/podd/src/server/orch_runs/workers.rs#L309).
- B05: [attempt 변이와 저장](../crates/pod-orch/src/engine/attempts.rs#L215). 완료 보고의 기존 write-ahead 복구가 모든 상태 전이의 보장을 뜻하지는 않는다.
- B06·B07: [초안 교체](../crates/pod-app/src/review/controller.rs#L374), [비동기 저장](../crates/pod-app/src/review/controller.rs#L498), [입력 표시](../crates/pod-app/src/review/view.rs#L635).
- B08·B09: [버퍼 reload](../crates/pod-editor/src/ui/workspace/files.rs#L372), [충돌 응답](../crates/pod-editor/src/ui/workspace/files.rs#L407).
- B10·B11: [저장소 읽기](../crates/pod-orch/src/store.rs#L40), [상태 복구](../crates/pod-orch/src/engine/persistence.rs#L19), [연계 메일](../crates/podd/src/server/orch_runs/supervisor.rs#L33).

### 검증과 배포 운영

| ID | 우선순위와 상태 | 개선할 부분 | 완료 기준 | 규모 |
|---|---|---|---|---|
| B12 | P1 · 운영 상태 확인 | 2026-11-13 API 조회에서 비공개 취약점 신고가 disabled인데 SECURITY.md는 그 채널만 안내한다. 유지관리자가 활성화하거나 대체 비공개 연락처를 제공한다. | 외부 기여자가 문서대로 비공개 신고를 시작할 수 있다. | S |
| B13 | P2 · 검증 제안 | 네이티브 클릭·DPI·한글 IME·실제 gate/review 흐름을 현재 SHA의 릴리스 검증에 연결한다. | 작업 생성→터미널 입력→리뷰 의견→게이트 응답, 키보드·IME·실제 마우스 실행 기록을 남긴다. 이미지 비교나 내부 메서드 호출만으로 대체하지 않는다. | L |
| B14 | P2 · 검증 제안 | 패키징 성공 뒤 설치·실행·이전 버전에서의 업그레이드·제거를 검사한다. 같은 설치 파일 재설치와 구버전 호환 시험을 구분한다. | 이전 holder PID·출력·재접속 유지, 새 터미널의 새 바이너리 사용, PATH·제거 결과를 동일 실행에 기록한다. | M |
| B15 | P2 · 검증 제안 | 일반 CI에서 ignore/skip되는 실제 rust-analyzer·Codex 연동을 별도 integration lane으로 운영한다. | 릴리스 후보마다 도구 버전과 실제 실행 결과를 남기고, 미실행은 통과와 구분한다. 임시 HOME과 로그인 불필요한 검사부터 사용한다. | M |
| B16 | P2 · 문서 확인 | CONTRIBUTING 등의 CI 비활성·권한 없음 설명을 현재 운영과 맞추고, 현행 가이드와 과거 개발 기록을 구분한다. | 신규 기여자가 현재 필수 검사·빌드·배포 경로를 한곳에서 찾을 수 있다. | S |
| B17 | P3 · 구성 확인 | 최소 Rust 1.99, CI stable, 패키징 1.100.0의 역할을 명시하고 재현 가능한 버전 기준을 공유한다. | 최소·권장·배포 버전과 artifact의 정확한 toolchain을 기록하고 선택한 MSRV를 실제 검사한다. | S–M |
| B18 | P2 · 성능 가설 | 많은 탭 복원과 외부 일괄 변경 중 동기 파일 I/O의 UI 지연을 측정한다. 측정 후 활성 탭 우선 복원·지연 로딩·백그라운드 처리를 선택한다. | 1·20·100개 탭과 일괄 변경의 p95 입력 지연·최대 프레임 시간을 기록하고 합의한 기준을 충족한다. | M |
| B19 | P2 · 접근성 검증 제안 | 편집기의 저장 재시도·덮어쓰기·reload·LSP 신뢰 버튼을 공용 semantic control로 통일한다. | Tab·Enter·Space·UIA Invoke·실제 낭독에서 이름·포커스·실행 결과가 일치한다. | M |
| B20 | P2 · 수정·집중 검증 완료 | 수정 전 같은 청크 안의 OSC working→idle 보고에서 완료 턴이 누락됐다. | 보고를 순서대로 재계산하여 청크 경계와 무관하게 턴을 센다. 신규 회귀 4개 포함 core 150개 통과. daemon 결합 검증은 진행하며 과거 시간 초과의 직접 원인으로 단정하지 않는다. | M |
| B22 | P1 · 수정·실제 화면 검증 완료 | 편집기 브라우저(D1): 페이지가 로드되고 입력을 받는데도 도크 영역에 앱 배경만 그려졌다. 원인: gpui-pre-windows 0.3.11이 DirectComposition 대상을 `topmost=TRUE`로 만들어 GPUI 화면이 WebView2 자식 창을 덮었다. 같은 바이너리에서 `GPUI_DISABLE_DIRECT_COMPOSITION=1`만 바꾼 A/B로 확인했다. 수정: 앱 시작 시 사용자가 지정하지 않았으면 이 값을 1로 둔다(`4bbd0df`, 통합 `5db3038`). | 실제 화면 캡처에서 페이지 색과 제목이 보인다: 첫 로드, 탭 전환 후 복귀, 크기 변경, 96↔144 DPI, 팔레트·설정 열고 닫기, 두 번째 페이지. 나머지 UI도 정상이다. 사용자가 값 0을 직접 지정하면 결함이 다시 나타난다(문서화). GPUI를 올릴 때 이 변수 이름이 바뀌면 조용히 회귀할 수 있으므로 실제 캡처로 다시 확인한다. | M |
| B23 | P1 · 접근성 · 등록 | 2026-11-30 정적 점검. 클릭만 받고 포커스·role이 없는 요소가 있다: Gate의 **터미널 열기**(`gates.rs:317`), Gate 개수 배지(`orch.rs:566`), 리뷰 댓글 카드(`review/view.rs:484`), 리뷰 확인 체크 `☑/☐`(`review/view.rs:790`, 체크 상태 미노출), 편집기 오버레이 **취소 (Esc)**(`render_overlays.rs:432`, `:446`). 키보드만 쓰는 사람은 Gate 처리와 리뷰 확인을 할 수 없다. WCAG 2.1.1·4.1.2. | 공용 `IconButton`·`semantic_button`·체크박스로 바꾸거나 role·`aria_label`·`aria_toggled`·포커스를 붙인다. Tab·Enter·Space와 UIA Invoke·Toggle로 같은 동작이 되고 이름과 상태가 낭독된다. | S–M |
| B24 | P2 · 접근성 · 수정·검증 완료 (W4 `3778a43`, 통합 `f40b629`) | 2026-11-30 팔레트 대비 계산(64개 팔레트). 텍스트 2,944개 조합과 포커스 링은 모두 통과했다. 컨트롤 테두리 `border.control`이 hover·선택 배경 위에서 3:1 미만인 경우가 21건 있다(최저 quiet-violet light 2.67:1). workbench dark 주 버튼 배경과 패널 배경의 대비는 2.95:1이다. WCAG 1.4.11. | 해당 팔레트 값을 보정한다. `pod-ui/tests/theme_keys.rs`에 텍스트 4.5:1과 비텍스트 3:1 대비 검사를 추가해 모든 테마·모드에서 회귀를 막는다. | S |
| B25 | P2 · 접근성 · 등록 | 리뷰 파일 목록 행(`review/view.rs:294`)과 빠른 열기 결과 행(`quick_open.rs:261`)에 목록 항목 role과 선택 상태가 없다. 단축키는 있다. WCAG 4.1.2. | 목록·항목 role, `aria_selected`, 위치 정보를 노출한다. UIA 트리에서 목록 구조와 현재 항목이 보인다. | S |
| B26 | P1 · 접근성 검증 제안 | 실제 Narrator·NVDA 낭독과 터미널 출력의 스크린리더 노출을 한 번도 확인하지 않았다(UI08 미실행). 오류 배너 버튼은 B19에 남아 있다. | 잠금 해제된 Windows 세션에서 주요 흐름 5개를 실제 낭독으로 검사한다: 첫 화면, 작업 만들기, 터미널, 리뷰, 설정. 이름·읽기 순서·상태 변경 알림을 기록하고, 실패는 별도 B 항목으로 분리한다. | M |
| B27 | P2 · 시험 안정성 · 등록 | `project_graph::qa::the_repo_action_takes_clicks_across_its_whole_advertised_height`(`crates/pod-app/src/project_graph/qa.rs:782`)가 병렬 실행에서 간헐적으로 실패한다. E4 측정: W4 기준 `49be080` 2/10, W4 이후 5/13. 같은 단언에서 실패하며, 테마를 바꾸는 다른 QA 시험과 전역 상태를 공유하는 것으로 보인다. | 테마를 바꾸는 시험이 끝날 때 스타일을 되돌리거나 잠금을 공유한다. 또는 단독 실행 규칙(`#[ignore]`)으로 옮긴다. `cargo test -p pod-app` 병렬 10회 연속 통과. CI에서 `--ignored` 단독 실행 시험을 돌리는 단계도 함께 검토한다. | S |
| B21 | P2 · 수정·holder 검증 완료 | 현재 Cargo OUT_DIR 배치에서 bundle이 holder 옆 대신 build 폴더에 복사되어 inbox provider를 사용했다. 같은 길이의 다른 DLL과 잠긴 오래된 파일도 감지하지 못했다. | 두 출력 레이아웃을 처리하고 실제 바이트를 비교해 원자적으로 교체한다. 잠긴 오래된 파일은 보존하고 오류를 명시한다. 전체 holder 계약 7개 통과, 전체 결합 검증은 진행 중이다. | S–M |

관련 자료: [보안 신고](../SECURITY.md), [CI](../.github/workflows/ci.yml), [설치 시험](../tools/installer/test-install.ps1), [실제 LSP 시험](../crates/pod-editor/tests/lsp_lifecycle.rs), [시각 QA의 검증 범위](../tools/visual/README.md), [세션 복원](../crates/pod-editor/src/ui/workspace/session.rs), [편집기 배너](../crates/pod-editor/src/ui/workspace/render_panels.rs).

B20은 1차 결합 검증에서 발견했고, [청크 입력](../crates/pod-status/src/engine/input.rs#L78), [상태·턴 재계산](../crates/pod-status/src/engine.rs#L314), [턴 기반 감독](../crates/podd/src/server/orch_runs/supervisor.rs#L291)을 대조했다. 1차 B01–B05에서는 미수정이었으며, [2026-11-18 기능 검증](27-feature-validation-results.md)에서 재현·수정·집중 회귀를 완료했다.

B21 근거는 [번들 build helper](../crates/podd/build_support.rs)와 [실제 holder 계약 시험](../crates/podd/tests/holder_contract.rs)이다. 개발 빌드 배치의 결함이며, vendor에서 별도로 복사하는 설치 stage가 같은 결함을 가진다고 단정하지 않는다.

설정 버튼 무응답 제보는 **별도 재현 과제**다. 설치본에서 Ctrl+, 및 접근성 명령으로 설정이 열리는 것까지 확인했으며, 실제 마우스 hit-test와 제목 표시줄 경로의 원인은 미확정이다. B13에서 마우스와 단축키를 비교하는 재현을 추가한다.

## 4 기능 개선 제안

아래 15개는 구현을 승인한 목록이 아니라 우선순위를 정하기 위한 요구사항이다. 기존 기능이 있는 항목은 그 기반을 재사용한다.

| ID | 기능 | 현행 범위 | 추천 우선순위 | 규모 |
|---|---|---|---|---|
| F01 | 첫 작업 시작 안내 | 저장소·Task 생성, 훅 안내 있음 | P1 | M |
| F02 | 프로젝트 설정 화면 | repo.config·repo.set 및 CLI 있음 | P1 | M |
| F03 | 에이전트와 모델 실행 프로필 | agent 종류·사용자 argv·일부 기본값 있음 | P1 | M–L |
| F04 | 변경 버전에 연결된 검증 결과 | 완료 보고·그룹 check·PR checks 있음 | P1 | M |
| F05 | 워커 묶음 실행 계획 미리보기 | Item·의존관계·Worker 시작·queue 있음 | P2 | M |
| F06 | Run 시간과 시도 예산 | 동시성·CPU·메모리·디스크 제한 있음 | P2 | M |
| F07 | 문제 해결 화면과 진단 복사 | 개별 서버·훅·SSH 진단 있음 | P1 | M |
| F08 | 미저장 편집과 리뷰 초안 복구 | 탭·커서·저장된 의견 복원 있음 | P1 | M |
| F09 | 버전별 리뷰 진행도와 재검토 | Diff·의견 해결·전달 있음 | P1 | M–L |
| F10 | 현재 작업의 파일 본문 검색 | 파일명·파일 내 찾기·LSP 검색 있음 | P2 | M |
| F11 | 사용자와 에이전트 변경의 3-way 병합 | 변경 감지·stamp·디스크 비교 있음 | P2 | L |
| F12 | 작업 복귀 요약과 선택적 복구 | 세션 발견·재개·holder 재연결 있음 | P2 | M–L |
| F13 | 편집과 리뷰 탐색의 뒤로와 앞으로 | 정의·참조 이동·탭 MRU 있음 | P2 | S–M |
| F14 | GitHub 이슈에서 작업 만들기 | PR 연동 있음, 이슈 연결은 기존 기획 항목 | P2 | M |
| F15 | 일반 작업과 Run의 보관 및 정리 계획 | Worker 정리 UI·Task 보관 엔진 있음 | P2 | M |

### F01 첫 작업 시작 안내

**사용자 상황:** worktree나 Pod CLI를 모르는 사용자가 설치 후 첫 에이전트 작업을 시작한다.

- **최소 범위:** 빈 화면에서 Git·선택 에이전트 존재 확인→기존 저장소 선택→새 worktree 위치·기준 브랜치 안내→요청 입력→기존 Task 생성으로 연결한다. 시작 후 상태와 리뷰 위치를 짧게 안내하며 건너뛰기·중단 후 재개를 제공한다.
- **완료 기준:** 정상 환경의 새 사용자가 CLI 문서 없이 작업을 시작하고 diff를 연다. 도구가 없으면 실행 전에 이유와 설치 안내를 본다.
- **제외:** 긴 제품 투어, 에이전트 자동 설치, 로그인 대행, 예제의 자동 실행·커밋. [기획의 MVP 제외](01-plan.md#43-범위-밖-범위-통제)인 온보딩 투어와 구분하며, 제한된 첫 작업 안내도 범위 추가로 검토한다.
- **기반과 선행:** [기존 생성 폼](../crates/pod-app/src/workspace/dialogs.rs#L229), [훅 안내](../crates/pod-app/src/hooks_prompt.rs). F07의 읽기 전용 도구 탐지와 공유한다.

### F02 프로젝트 설정 화면

**사용자 상황:** 새 worktree마다 반복하는 의존성 준비와 개발 서버 실행을 프로젝트별로 설정한다.

- **최소 범위:** worktree 위치, setup 명령·모드, 기본 터미널 탭, archive 명령을 조회하고 개인 override를 편집한다. 저장소 값·개인 값·실제 적용값을 나란히 보여 주고 기존 명령 hash 승인에 연결한다.
- **완료 기준:** CLI와 앱의 유효 설정이 일치한다. 한 절만 override해도 다른 저장소 값은 유지되며, 설정 변경 후 신규 Task에 적용될 값을 미리 본다. 명령 hash가 달라지면 다시 승인을 요구한다.
- **제외:** 새 스크립트 실행 엔진, 패키지 관리자 자동 실행, 저장소 설정 자동 커밋, 개인 override를 이용한 신뢰 경계의 무의식적 우회.
- **기반:** [설정 타입](../crates/pod-protocol/src/session_protocol.rs), [설정과 승인](../crates/podd/src/server/repo_config.rs), [기존 CLI](../crates/pod-cli/src/session.rs). 개인 override UI부터 시작한다.

### F03 에이전트와 모델 실행 프로필

**사용자 상황:** 분석·구현·리뷰용 agent/model 설정을 이름으로 선택하고 결과의 실행 조건을 확인한다.

- **최소 범위:** 로컬 프로필에 agent 종류·실행 파일·인자 배열·지원되는 model/effort 옵션을 저장한다. Task·Group·Worker에서 선택하고 실행 직전 실제 적용값과 출처를 보여 준다. Attempt에는 비밀값을 뺀 설정 snapshot/hash를 기록한다.
- **완료 기준:** 예를 들어 Astra 모델을 요청했을 때 지원되지 않으면 시작 전 명시적으로 알린다. 다른 모델로 조용히 대체하지 않는다. 프로필 수정·삭제 이후에도 과거 적용값은 남고 재시도 시 유지/변경 여부를 선택한다. 공백·한글 경로와 인자 배열이 보존된다.
- **제외:** 공급자 간 동일한 추론 옵션 가정, API 키 복제·기록, 전역 설정 덮어쓰기, 프로필 선택에 따른 권한 완화. 실행 종류를 단순 argv로 바꾸어 기존 Codex 전용 안전 보정을 우회하지 않는다.
- **기반:** [AgentSpec](../crates/pod-protocol/src/protocol.rs), [시작 DTO](../crates/pod-protocol/src/orch_run_protocol.rs), [agent 시작 보정](../crates/podd/src/server/agent_launch.rs), [worker 시작](../crates/pod-cli/src/orch_run.rs). 타입·프로필 snapshot 정책을 먼저 정한다.

### F04 변경 버전에 연결된 검증 결과

**사용자 상황:** 워커의 성공 보고와 실제 검사 통과를 구별하고, 검사한 코드가 현재 결과와 같은지 확인한다.

- **최소 범위:** attempt/generation·Task·commit 또는 작업 스냅샷·명령 ID와 설정 hash·exit code·실행 시각·제한된 로그를 검증 기록으로 연결한다. 보고 완료·미검증·통과·실패·오래된 결과를 구분한다. 기존 Group check를 재사용하고, 검증 통과를 후속 Item 시작 조건으로 선택할 수 있게 한다.
- **완료 기준:** 보고만 제출하면 미검증이다. 검사 후 코드가 바뀌면 기존 결과는 오래됨으로 바뀌며, 다른 generation의 결과를 재사용하지 않는다. 실패·취소·timeout을 성공과 구분한다.
- **제외:** 워커 본문의 “테스트 통과”를 실행 증거로 승격, 임의 저장소 명령 자동 신뢰, 검증 성공을 merge 승인으로 취급.
- **기반과 선행:** [완료 모델](../crates/pod-orch/src/model.rs), [완료 처리](../crates/pod-orch/src/engine/completion.rs), [그룹 check](../crates/pod-protocol/src/orch_protocol.rs). B05·B11 개선, 명령 승인·프로세스 제한·로그 보존 정책이 필요하다.

### F05 워커 묶음 실행 계획 미리보기

**사용자 상황:** 여러 워커가 무엇을 어디에서 실행할지 검토한 뒤 시작한다.

- **최소 범위:** 부작용 없는 계획에 저장소·base·Item과 의존관계·프로필·worktree와 터미널 수·setup 신뢰 상태·자원 대기 이유를 표시한다. 승인한 plan hash를 실행 직전 현재 대상·설정과 대조한다.
- **완료 기준:** 미리보기는 Task·터미널·Attempt를 만들지 않는다. 승인 후 repo/base/setup/profile이 바뀌면 차이를 보여 주고 다시 검토한다. 계획의 순환·누락 의존성을 시작 전에 알린다.
- **제외:** 계획 승인을 이후 merge·권한 확대·추가 명령의 포괄 승인으로 사용, 정확한 대기 시간·비용 예측, worktree를 보안 sandbox라고 표시.
- **기반:** [worker 시작](../crates/podd/src/server/orch_runs/launch.rs), [DAG와 시작 타입](../crates/pod-protocol/src/orch_run_protocol.rs), [게이트 정책](../crates/podd/src/server/orch_runs/gates.rs). F03의 적용 설정을 표시한다.

### F06 Run 시간과 시도 예산

**사용자 상황:** 한 목표에 허용할 시간과 새 시도 수를 정하고, 초과하면 현재 작업은 보존하면서 추가 시작을 멈춘다.

- **최소 범위:** Run별 경과시간·신규 Attempt 수 예산과 경고 임계값, 새 시작 일시정지·계속을 제공한다. 신규 worker·retry·하위 Run admission에 적용하고, 이유와 해제 주체를 기록한다.
- **완료 기준:** 재시작해도 예산과 pause가 유지되고 동시 시작·하위 Run으로 한도를 우회하지 않는다. 기존 worker의 보고·메일·안전한 종료는 가능하다.
- **제외:** 기본 강제 kill, 실행 중 모델 프로세스의 정지 보장, 제공되지 않는 token·비용의 정확한 추정. 금액 한도는 신뢰할 수 있는 usage를 제공하는 공급자에 한해 별도 검토하고 나머지는 미측정으로 표시한다.
- **기반:** [기존 자원 한도](../crates/podd/src/server/orch_limits.rs), [admission](../crates/pod-orch/src/engine/admission.rs), [자원 판정](../crates/pod-orch/src/resource.rs). B02·B03·B05가 선행한다.

### F07 문제 해결 화면과 진단 복사

**사용자 상황:** “실행이 안 됨”, “완료인데 작업 중으로 보임”, “LSP가 안 됨”의 원인을 찾고 이슈 작성에 필요한 정보를 준비한다.

- **최소 범위:** 앱·daemon 버전/연결, holder 상태, ConPTY 출처, Git·선택 agent·gh 경로, 훅 상태와 마지막 확인 시각을 읽기 전용으로 집계한다. 수동 재확인과 비밀 제거된 JSON 미리보기·복사를 제공한다.
- **완료 기준:** 도구 누락·오래된 훅·daemon 미실행을 구분하고 항목별 다음 조치를 제시한다. 진단이 daemon을 새로 시작하거나 설정을 바꾸지 않는다. 토큰·터미널 원문·프로젝트 내용은 기본 출력에서 제외하고 경로 포함 여부도 미리 보여 준다.
- **제외:** 자동 로그 업로드, 자동 수정·훅 재설치·daemon 종료, telemetry 서비스. 지원용 원문 로그 추가는 별도 선택이다.
- **기반:** [서버 상태](../crates/pod-cli/src/commands/server.rs), [훅 점검](../crates/pod-app/src/hooks_prompt.rs), [SSH 진단 UI](../crates/pod-app/src/machines_ui.rs). 기존 개선 목록의 통합 진단 제안을 이 기능에 통합한다.

### F08 미저장 편집과 리뷰 초안 복구

**사용자 상황:** 앱이 종료된 뒤 저장 전 코드 수정과 리뷰 의견을 회수한다.

- **최소 범위:** 변경 버퍼와 비어 있지 않은 의견 초안을 Task별 로컬 checkpoint로 보존한다. 경로·디스크 기준 stamp·의견 위치를 함께 저장하고, 재시작 시 복구·비교·다른 이름 저장·버리기를 제공한다. 보관량과 기간을 정한다.
- **완료 기준:** 강제 종료 후 마지막 checkpoint까지 원문을 회수한다. 디스크 변경·파일 삭제·Task 삭제에서도 자동 덮어쓰기 없이 처리하고, 저장 완료·명시적 폐기 후에는 복구본을 제거한다.
- **제외:** 사용자 파일 자동 덮어쓰기, 클라우드 동기화, 전체 편집 히스토리, 에이전트 대화 복제. 복구본도 소스와 비밀을 포함할 수 있으므로 로컬 보존·폐기 정책을 명시한다.
- **기반과 선행:** [탭·커서 세션](../crates/pod-editor/src/ui/workspace/session.rs), [리뷰 상태](../crates/pod-app/src/review.rs). B01·B06·B07을 먼저 수정한다.

### F09 버전별 리뷰 진행도와 재검토

**사용자 상황:** 많은 파일을 검토하던 중 에이전트가 수정했을 때 새로 바뀐 부분을 우선 확인한다.

- **최소 범위:** 파일별 검토 완료를 diff fingerprint에 연결해 저장한다. 변경 시 검토 후 변경됨으로 전환하고 미검토·재검토 필터와 다음 대상 이동을 제공한다. 지난 확인 이후 비교는 사용자가 만든 checkpoint 하나부터 지원한다.
- **완료 기준:** 동일 내용 refresh는 표시를 유지한다. 내용 변경·rename·삭제와 앱 재시작을 처리하며, 의견 해결과 해당 버전의 검토 완료를 구분한다. 무효화된 검토 표시를 승인 근거로 사용하지 않는다.
- **제외:** 자동 승인·의견 해결, AI의 검토 완료 판정, 모든 과거 스냅샷 영구 보존.
- **기반:** [리뷰 모델](../crates/pod-app/src/review/model.rs), [diff 갱신·의견 제어](../crates/pod-app/src/review/controller.rs). F04와 revision 식별 규칙을 공유하고 B06·B07을 선행한다.

### F10 현재 작업의 파일 본문 검색

**사용자 상황:** 파일명이나 심볼을 몰라도 오류 메시지·설정 키를 worktree 전체에서 찾는다.

- **최소 범위:** 현재 Task의 문자열 검색, 대소문자·경로 포함/제외, 파일별 문맥·줄 번호, 편집기 이동, 취소·결과 상한을 제공한다. 기본 제외 규칙은 기존 색인과 맞춘다.
- **완료 기준:** ignore·이진 파일·한글·큰 파일·검색 중 변경을 처리한다. 이전 query 결과가 새 query를 덮지 않으며 올바른 파일·줄로 이동한다. UI를 막지 않고 취소와 상한을 표시한다.
- **제외:** 여러 저장소 통합 검색, 의미 검색·임베딩, 전체 일괄 치환, 원격 검색 서비스.
- **기반:** [파일명 빠른 열기](../crates/pod-editor/src/ui/quick_open.rs), [LSP 탐색](../crates/pod-editor/src/ui/workspace/lsp_actions.rs). 원격 worktree 검색은 별도 전송·권한 설계 후 검토한다.

### F11 사용자와 에이전트 변경의 3-way 병합

**사용자 상황:** 사용자는 함수 A를, 에이전트는 함수 B를 수정했을 때 양쪽 변경을 보존한다.

- **최소 범위:** 마지막으로 읽은 기준·현재 버퍼·최신 디스크를 비교해 겹치지 않는 변경은 미저장 병합 결과로 제시한다. 겹치는 부분은 내 변경·디스크 변경·직접 편집으로 해결하고 최종 저장 때 stamp를 다시 확인한다.
- **완료 기준:** 서로 다른 줄은 양쪽을 보존하고 같은 줄은 미해결 표시한다. 병합 중 세 번째 외부 변경, 인코딩·BOM·줄 끝, 결과 undo를 검사한다.
- **제외:** 자동 저장, Git branch merge/rebase UI, 바이너리·AI 병합, 모든 파일 버전 보관.
- **기반과 선행:** [외부 변경과 저장](../crates/pod-editor/src/ui/workspace/files.rs), [saved 기준 내용](../crates/pod-editor/src/ui/workspace/buffers.rs). B01·B08·B09와 F08의 보존 정책을 먼저 정리한다.

### F12 작업 복귀 요약과 선택적 복구

**사용자 상황:** 어제 작업으로 돌아오거나 daemon이 재시작된 후, 새 변경과 응답할 일을 확인하고 필요한 실행만 이어간다.

- **최소 범위:** Task의 마지막 확인 시각, 변경 파일, 대기 Gate·질문, 리뷰 전달 대기/실패, 최신 관측 PR check를 요약하고 기존 화면으로 연결한다. Run 복구에서는 holder 상태·이전 보고·worktree 변경·남은 검증과 다시 연결·기다리기·새 Attempt 재시도·사람 인수를 제시한다.
- **완료 기준:** 발생 시각과 관측 시각, 오래된 결과를 구분한다. 살아 있는 holder를 중복 실행하지 않고 선택한 Lost만 새 generation으로 재시도한다. 완료 여부가 불명확한 외부 작업은 자동 재실행하지 않는다.
- **제외:** LLM 요약 비용, 네이티브 채팅·대화 복제, 자동 승인·리뷰 전송, PC 재부팅 후 원래 프로세스나 모델 내부 문맥의 완전 복원 보장.
- **기반과 선행:** [세션 재개](18-session-discovery.md), [holder 재연결](../crates/podd/src/server/lifecycle.rs), [Run 감독](../crates/podd/src/server/orch_runs/supervisor.rs). B05·B10·B11이 선행한다. 단순 복귀 요약과 다중 worker 복구는 두 단계로 구현할 수 있다.

### F13 편집과 리뷰 탐색의 뒤로와 앞으로

**사용자 상황:** 리뷰 줄→함수 정의→참조 위치로 이동한 뒤 원래 검토하던 줄로 돌아간다.

- **최소 범위:** Task별 파일·줄·열·리뷰 side의 탐색 history를 제공한다. 명시적 정의·참조·검색·리뷰 이동만 기록하고 일반 커서 움직임은 제외한다. 닫힌 탭은 기존 열기 경로를 재사용한다.
- **완료 기준:** A:10→A:100→B:20의 역순·정순 복귀가 정확하다. 뒤로 간 뒤 새 이동은 forward를 정리하고 삭제·rename 경로를 안전하게 처리한다. 버튼·키·팔레트 동작이 같다.
- **제외:** 편집 undo 대체, 전체 활동 기록, Task 간 전역 history, 터미널 내부 커서 복원.
- **기반:** [탭 MRU](../crates/pod-editor/src/ui/workspace/tabs.rs), [정의·참조 이동](../crates/pod-editor/src/ui/workspace/lsp_actions.rs), [리뷰에서 편집기로 이동](../crates/pod-app/src/review/controller.rs#L410). B01의 경로 식별 정비와 맞춘다.

### F14 GitHub 이슈에서 작업 만들기

**사용자 상황:** OSS 유지관리자가 이슈 URL을 붙여 넣고 내용을 검토한 뒤 Task로 시작한다.

- **최소 범위:** GitHub URL 또는 현재 repo의 이슈 번호를 기존 gh 인증으로 읽고, 제목·본문을 편집 가능한 요청 초안으로 제공한다. 사용자가 확인한 뒤 Task를 만들고 출처 URL·조회 시각을 남긴다. PR 초안에 참조 삽입은 선택 사항이다.
- **완료 기준:** 인증 필요·권한 없음·삭제된 이슈를 구분한다. 다른 저장소 이슈의 출처를 명시하고 확인 전에는 실행하지 않는다. 본문을 Pod 명령이나 승인으로 해석하지 않는다.
- **제외:** Linear·Jira, 양방향 상태 동기화, 자동 댓글·라벨·담당자·종료, 전체 이슈 백그라운드 수집.
- **기반:** [기존 기획](01-plan.md), [PR와 Forge](15-forge-and-pr.md), [Forge 구현](../crates/pod-forge/src/lib.rs). 읽기 전용 URL 단건 가져오기부터 시작한다.

### F15 일반 작업과 Run의 보관 및 정리 계획

**사용자 상황:** 수동 Task와 큰 Run이 쌓였을 때 코드·검증 자료를 남기고 반환할 자원을 선택한다.

- **최소 범위:** 일반 Task도 기존 protected/review/ready 기준으로 표시한다. Run preview에 active/kept/finished, 미결 질문·Gate, dirty/unpushed, 검증 기록과 실제 정리 대상을 제시한다. 기본은 터미널 자원 반환이며 Task 보관·worktree 삭제는 별개 선택이다. 선택한 보고·검증 manifest·로그의 로컬 bundle은 후속 범위로 둔다.
- **완료 기준:** Run에 속하지 않은 Task도 보이고 작업 중·dirty·unmerged는 기본 bulk 선택에서 제외된다. 실행 직전 새 활동·keep·대상 변경을 재검증한다. 보관 실패 시 정리를 보류하고 보관된 Task를 다시 열 수 있다.
- **제외:** 자동 디스크 청소·기한 후 삭제·일괄 force, 로그인 데이터 삭제, 기본 원격 export. bundle에 포함할 원문과 민감정보를 사용자가 확인한다.
- **기반과 선행:** [현재 worker 정리 UI](../crates/pod-app/src/orch_ui/cleanup.rs), [Task 보관](../crates/podd/src/server/task_archive.rs), [worker release](../crates/podd/src/server/orch_runs/workers.rs). B03·B04·B05·B10을 선행한다.

## 5 권장 실행 순서

| 단계 | 우선 결과 | 진입과 완료 조건 |
|---|---|---|
| A 데이터와 수명 보호 | B01–B05, B06–B11의 유실·복구 경로, 설정 클릭 재현 | 결정적 경합·저장 실패·초안 지연 응답 회귀 시험을 마련하고 현재 동작을 확인한다. 저장·정리 관련 기능은 해당 선행 결함 수정 후 확장한다. |
| B 첫 사용과 재현 가능한 실행 | F01·F02·F03·F07, B12·B14·B16·B17 | 첫 작업→실행 설정 확인→diff 열기→진단 복사 흐름과 설치/제거 검증을 확보한다. 일반 사용자를 대상으로 긴 CLI 설정을 요구하지 않는다. |
| C 결과 검증과 리뷰 | F04·F08·F09, B13·B15·B19 | 사용자 입력 보존, 변경 버전과 검사 결과의 일치, 실제 UI·외부 도구 검증을 확인한다. |
| D 많은 작업의 운영 | F05·F06·F10·F12·F13·F15 | 실행 전 계획, 예산, 안전한 재개·정리를 연결한다. UI 비용은 B18 측정으로 우선순위를 조정한다. |
| E 선택 확장 | F11·F14, F15의 보고 bundle | 병합 보존 정책과 외부 데이터 신뢰 경계를 확인한 뒤 기능별로 검토한다. |

각 구현 PR은 관련 ID, 현행과 변경 후 사용자 흐름, 저장·프로토콜 호환성, 오류·취소·재시작 동작, 실제 실행한 검사와 미실행 항목을 연결한다. UI/CLI가 같은 정책을 사용하도록 [확장 가이드](21-extending.md)를 따른다. 위 단계는 고정된 일정이나 모든 항목의 일괄 구현을 뜻하지 않는다.

## 6 범위와 보안 원칙

- 기존 worker endpoint·token·Gate·자원 제한을 유지한다. worktree는 코드 변경을 분리하지만 OS 보안 sandbox가 아니며 full pipe의 same-user 한계를 숨기지 않는다. [현재 권한 경계](19-worktree-sessions-orchestration.md#20-권한-경계와-제한-워커-채널-o2-22-tm-20-브랜치-linejinrm-o2)를 따른다.
- 기능 preview·프로필·템플릿·이슈 본문은 이후의 권한 확대·merge·배포를 포괄 승인하지 않는다. 워커의 텍스트 보고와 daemon이 기록한 실행 결과를 구분한다.
- 원문 로그·미저장 코드·의견 초안·복구본은 민감정보를 포함할 수 있다. 기본 로컬 보존, 제한된 양과 기간, 선택적 export·명시적 폐기를 설계한다.
- 네이티브 채팅·내장 브라우저·다국어 UI·클라우드 동기화·공개 relay 운영·자동 merge는 이번 기본 기능 목록에 넣지 않는다. 기존 MVP 제외·원격 단계의 범위를 바꾸려면 별도 제품 결정을 한다.
- 원격·모바일은 해당 단계의 실제 환경 검증과 [위협 모델](22-threat-model.md)을 따른다. 이 로컬 소스의 기능 제안으로 최신 원격 구현이나 인터넷 출시 완료를 주장하지 않는다.
- 서명 없는 패키지 생성, 공인 서명 완료, SignPath 심사 승인을 구별한다. 공개 배포·신청은 [설치와 서명 준비](install/signpath.md)의 별도 절차다.

## 7 후속 검증 기록

초기 문서 정리에서는 코드와 기존 테스트 assertion을 검토했으며 새 장애 재현·성능 측정·실제 agent 실행·전체 cargo test는 하지 않았다. 초기 로컬 rustc 실행에는 Smart App Control 오류 4551이 있었다. 후속 워커의 실제 구현·검사 결과는 [작업 실행 기록](25-improvement-execution.md)에 별도로 남긴다. 기존 정책 검사 docs·boundaries·workspace 통과와 위에 연결한 원격 CI·패키징 결과는 각각의 범위로만 사용한다.

다음 검토 때는 수정 commit과 회귀 시험을 각 ID에 연결하여 상태를 갱신한다. 기능 항목은 제안→범위 확정→구현→검증의 단계를 구분하고, 코드가 추가된 것만으로 사용자 흐름의 검증 완료로 바꾸지 않는다.
