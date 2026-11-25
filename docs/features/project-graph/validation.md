# 프로젝트 그래프·A2A 검증

이 문서는 그래프와 A2A의 반복 검증 절차를 관리한다. 격리된 사용자 설정·데몬·시험 저장소의 준비, A/U/R 판정과 증거 기록은 [공통 검증 계획](../../26-feature-validation.md#2-판정과-실행-환경)을 따른다. 아래 ID는 날짜별 결과와 같은 ID를 사용한다.

| ID | 기능 | 절차와 통과 기준 |
|---|---|---|
| GRAPH01 | 프로젝트 에이전트 그래프 | 저장소 두 개에 Task·자식 에이전트·셸을 구성한다. 저장소 행에서 마우스와 키보드로 열고, 해당 프로젝트의 에이전트 상태와 명시적 부모 관계를 확인한다. 좁은 창과 고대비에서 버튼과 선택 노드가 보이고 기존 터미널이 열려야 한다. 다른 저장소로 전환한 직후 정상 종료한 뒤 선택과 패널이 복원되는지 확인한다. U+A. |
| A2A01 | 표준 A2A CLI | 허가된 로컬 테스트 피어에서 카드·전송·조회·목록·취소와 이어지는 입력을 실행한다. JSON-RPC의 `A2A-Version: 1.0`과 표준 필드, 오류 및 종료 코드를 확인한다. HTTP loopback은 명시 옵션을 켠 경우에만 허용하고, TLS fixture에서 토큰의 대상과 실패 후 재전송 여부를 검사한다. A+R. |
| A2A02 | 프로젝트 그래프의 외부 A2A 피어 | 피어 설정이 다른 저장소 두 개와 격리된 SDK fixture를 준비한다. 피어 선택, 카드·기술 확인, 메시지 검토와 전송, 원격 작업·답장·계속 보내기를 검사한다. 프로젝트 전환과 접기에서 상태·조회 범위가 정확하고, 결과가 불명확한 전송은 명시적 재검토를 거쳐 같은 ID로 재전송되는지 확인한다. A+U+R. |

## 자동 검사 진입점

저장소 루트에서 관련 명령을 실행한다.

| ID | 명령 | 확인 위치 |
|---|---|---|
| GRAPH01 | `cargo test --locked -p pod-app project_graph` | [그래프 모델 시험](../../../crates/pod-app/src/project_graph/tests.rs)과 [앱 UI QA](../../../crates/pod-app/src/project_graph/qa.rs) |
| A2A01 | `cargo test --locked -p pod-a2a`, `cargo test --locked -p pod-cli a2a`, `cargo test --locked -p pod-cli --test a2a_cli` | [loopback·wire·접속 정책](../../../crates/pod-a2a/tests), [CLI 단위 시험](../../../crates/pod-cli/src/a2a.rs), [CLI 통합 시험](../../../crates/pod-cli/tests/a2a_cli.rs) |
| A2A02 | `cargo test --locked -p pod-app project_a2a` | [피어 설정·상태 시험](../../../crates/pod-app/src/project_a2a/tests.rs)과 [피어 UI QA](../../../crates/pod-app/src/project_a2a/qa.rs) |

실제 SDK 경로에서는 준비한 격리 fixture의 주소를 `POD_A2A_UI_FIXTURE`로 지정한 뒤 `cargo test --locked -p pod-app official_sdk_fixture_flow_when_configured -- --nocapture`를 실행한다. 주소가 없으면 해당 SDK 흐름을 건너뛴다. headless UI 결과와 실제 Windows 창에서의 마우스·키보드·표시 결과는 각각 기록한다.

이전 실행 범위와 남은 항목은 [11월 24일 후속 기능 결과](../../27-feature-validation-results.md#2026-11-24-후속-기능-검증)와 [결합 검증](../../27-feature-validation-results.md#2026-11-24-결합-검증)에 있다.
