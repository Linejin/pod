# 프로젝트 그래프·A2A 검증

이 문서는 그래프와 A2A의 반복 검증 절차를 관리한다. 격리된 사용자 설정·데몬·시험 저장소의 준비, A/U/R 판정과 증거 기록은 [공통 검증 계획](../../26-feature-validation.md#2-판정과-실행-환경)을 따른다. 아래 ID는 날짜별 결과와 같은 ID를 사용한다.

| ID | 기능 | 절차와 통과 기준 |
|---|---|---|
| GRAPH01 | 프로젝트 에이전트 그래프 | 저장소 두 개에 Task·자식 에이전트·셸을 구성한다. 저장소 행에서 마우스와 키보드로 열고, 해당 프로젝트의 에이전트 상태와 명시적 부모 관계를 확인한다. 좁은 창과 고대비에서 버튼과 선택 노드가 보이고 기존 터미널이 열려야 한다. 원형 노드를 클릭·Enter/Space로 펼치면 같은 표면이 같은 자리에서 중간 크기 프레임을 거쳐 카드가 되고(동작 줄이기에서는 즉시), 매 프레임 연결선 끝이 부모 오른쪽·자식 왼쪽 가장자리에 붙어 있어야 한다. 한 번에 하나만 펼쳐지고 카드 상단 클릭·Escape로 접히며, 카드의 터미널 열기 버튼(포인터·Tab+Enter)으로만 터미널이 열려야 한다. 822 px 고밀도 열에서 펼친 카드와 버튼이 보이는 열 안에 있어야 한다. 큰 그래프와 좁은 오른쪽 독에서 빈 곳 드래그로 화면 밖 노드에 닿고(노드·카드 버튼 위 누름은 클릭으로 남음), 창 밖 놓기·포커스 이탈에 드래그가 끝나며, 도구·Ctrl+휠(포인터 고정)·+/-/0·맞춤 뒤 모든 노드와 연결 끝이 보이는 영역 안에 있고, 배율을 바꾼 상태의 펼침 프레임마다 연결선이 부착되어야 한다. 상태 갱신·리사이즈에 배율이 유지되고 저장소 전환 시 초기화되어야 한다. 다른 저장소로 전환한 직후 정상 종료한 뒤 선택과 패널이 복원되는지 확인한다. U+A. |
| GRAPH02 | 프로젝트 에이전트 기록 | 격리된 데몬 상태와 fixture 세션 폴더(`POD_DISCOVER_CLAUDE_DIR`·`POD_DISCOVER_CODEX_DIR`, 실제 사용자 세션 금지)로, 이름 앞부분이 같은 로컬 폴더 두 개(`app`, `app-old`)와 중첩 저장소가 있는 Git 저장소를 준비한다. 로컬 폴더 작업 행의 **에이전트 그래프** 버튼(마우스·Tab+Enter)으로 열고 다른 폴더로 바꾸어, 각 프로젝트에 자기 Pod 에이전트(종료된 터미널과 목록에 없는 Task 터미널 포함)와 자기 폴더·worktree의 세션만 보이는지 확인한다. 세션 찾기가 꺼져 있으면 Pod 기록과 **세션 찾기 켜기**만 보이고 아무것도 스캔·실행되지 않아야 한다. 켠 뒤 Pod 밖 세션의 출처(`cli`, `vscode` 등)와 마지막 활동이 보이고, Pod 터미널에서 실행 중이거나 Task가 id를 기록한 세션은 한 줄로 합쳐지며 제목만 같은 세션은 따로 남아야 한다. 숨긴 세션·미리보기 설정, 불러오기 실패의 **다시 시도**, `sessions.changed`·재연결 후 갱신, **이 세션 재개**의 새 터미널을 확인한다. 그래프에 에이전트가 있으면 기록은 접힌 한 줄로 시작하고 지도 배치와 연결은 그대로여야 한다. 에이전트 트리(Ctrl+Shift+E)를 열어 아무것도 고르지 않았을 때(프로젝트 둘 이상) 안내와 **발견된 세션 전체 보기**가, 트리에서 터미널을 고른 뒤 현재 프로젝트 이름과 **프로젝트 기록 보기**가 보이고, 누르면 그 프로젝트의 그래프가 기록을 펼친 채 열리며 같은 프로젝트에서는 배율이 유지되는지 확인한다. 꺼진 상태에서 첫 프롬프트 설정(기본 켜짐)이 보이고 **첫 프롬프트 없이 켜기**가 `{enabled: true, preview: false}` 한 번 뒤 스캔만 보내는지, 설정 실패가 구역에 남고 **다시 시도**가 같은 변경을 보내는지, 켠 뒤 미리보기·끄기 버튼이 페이지와 같은 설정을 보내는지 확인한다. Pod 셸 터미널에서 실행 중인 세션은 **터미널 열기**로 그 터미널이 열리고, 다른 앱에서 실행 중이거나 폴더가 없는 세션은 버튼 없이 이유가 보이며, **이 세션 재개**를 연달아 눌러도 `sessions.resume`이 한 번만 가고 새 터미널이 목록에 나타날 때까지 "재개 중…"이어야 한다. **저장소 밖 linked worktree(2026-11-26)**: fixture 저장소를 등록하고 저장소 폴더 밖에 `git worktree add`로 worktree를 만든 뒤, 그 하위 폴더와 이름 앞부분만 같은 형제 폴더(`<이름>-old`)에 가짜 Claude 세션을 둔다. 저장소의 **프로젝트 기록 보기**에 worktree 세션만 worktree 폴더 이름과 함께 보이고, 형제 폴더 세션은 어느 저장소에도 붙지 않으며, **이 세션 재개**가 가짜 공급자를 원래 worktree cwd에서 실행해야 한다. U+A. |
| A2A01 | 표준 A2A CLI | 허가된 로컬 테스트 피어에서 카드·전송·조회·목록·취소와 이어지는 입력을 실행한다. JSON-RPC의 `A2A-Version: 1.0`과 표준 필드, 오류 및 종료 코드를 확인한다. HTTP loopback은 명시 옵션을 켠 경우에만 허용하고, TLS fixture에서 토큰의 대상과 실패 후 재전송 여부를 검사한다. A+R. |
| A2A02 | 프로젝트 그래프의 외부 A2A 피어 | 피어 설정이 다른 저장소 두 개와 격리된 SDK fixture를 준비한다. 피어 선택, 카드·기술 확인, 메시지 검토와 전송, 원격 작업·답장·계속 보내기를 검사한다. 프로젝트 전환과 접기에서 상태·조회 범위가 정확하고, 결과가 불명확한 전송은 명시적 재검토를 거쳐 같은 ID로 재전송되는지 확인한다. A+U+R. |

## 기록 진입과 세션 설정의 범위 검토 (2026-11-26)

- **사용자가 하려는 일**: 에이전트 화면(트리)에서 지금 작업 중인 저장소·로컬 폴더의 지난 Pod 에이전트와 Pod 밖 세션을 찾고, 세션 찾기를 켤지와 첫 프롬프트를 저장할지 미리 알고 고르며, 기록에서 실행 중인 터미널을 열거나 끝난 세션을 한 번 재개한다. 처음 쓰는 사람은 이름 없는 그래프 아이콘을 몰라도 들어갈 수 있어야 하고, 기존 사용자는 그래프·배율·저장한 설정을 그대로 기대한다.
- **포함**: 트리 아래에 고정된 현재 프로젝트 줄과 **프로젝트 기록 보기**, 프로젝트가 없을 때의 안내와 전체 페이지 진입, 접힌 줄의 구성 요약, 켜기 전 미리보기 설정 표시와 미리보기를 끄며 켜기(페이지·기록 모두), 켠 뒤 미리보기·끄기 버튼의 기록 쪽 거울, 설정 거절의 화면 오류와 같은 변경 재시도, 설정 변경·세션별 재개의 중복 전송 방지와 "재개 중…" 표시, podd의 `running.pod_terminal`로 실행 중 터미널 열기, 다른 앱·없는 폴더의 막힘 이유.
- **함께 검토하고 미룬 것**: 숨기기·작업으로 등록은 기록 줄에 넣지 않았다(전체 페이지에서 계속 가능하고, 줄마다 버튼이 늘면 좁은 독에서 읽기 어렵다). 사이드바 선택을 트리 맥락에 직접 쓰는 것은 사이드바·레이아웃 소유 파일 수정이 필요해 미뤘다(사이드바 행 선택은 열린 그래프가 따라가므로 그 그래프 프로젝트로 반영된다). 실패한 설정 뒤 목록 재조회와 podd 쪽 변경은 기존 계약·백엔드 담당 범위라 바꾸지 않았다.

## 자동 검사 진입점

저장소 루트에서 관련 명령을 실행한다.

| ID | 명령 | 확인 위치 |
|---|---|---|
| GRAPH01 | `cargo test --locked -p pod-app project_graph` | [그래프 모델 시험](../../../crates/pod-app/src/project_graph/tests.rs)과 [앱 UI QA](../../../crates/pod-app/src/project_graph/qa.rs) |
| GRAPH02 | `cargo test --locked -p pod-app project_graph::history`, `cargo test --locked -p pod-app sessions_ui`, `cargo test --locked -p pod-discover matching`, `cargo test --locked -p podd --test discovery` | [기록 모델·화면·트리 진입 시험](../../../crates/pod-app/src/project_graph/history_tests.rs), [발견된 세션 페이지 시험](../../../crates/pod-app/src/sessions_ui/tests.rs), [cwd 일치 시험](../../../crates/pod-discover/src/matching.rs), [linked worktree 루트 읽기 시험](../../../crates/podd/src/server/discovery/worktrees.rs), [daemon discovery 시험](../../../crates/podd/tests/discovery.rs)의 `discovery_links_sessions_in_linked_worktrees` |
| A2A01 | `cargo test --locked -p pod-a2a`, `cargo test --locked -p pod-cli a2a`, `cargo test --locked -p pod-cli --test a2a_cli` | [loopback·wire·접속 정책](../../../crates/pod-a2a/tests), [CLI 단위 시험](../../../crates/pod-cli/src/a2a.rs), [CLI 통합 시험](../../../crates/pod-cli/tests/a2a_cli.rs) |
| A2A02 | `cargo test --locked -p pod-app project_a2a` | [피어 설정·상태 시험](../../../crates/pod-app/src/project_a2a/tests.rs)과 [피어 UI QA](../../../crates/pod-app/src/project_a2a/qa.rs) |

실제 SDK 경로에서는 준비한 격리 fixture의 주소를 `POD_A2A_UI_FIXTURE`로 지정한 뒤 `cargo test --locked -p pod-app official_sdk_fixture_flow_when_configured -- --nocapture`를 실행한다. 주소가 없으면 해당 SDK 흐름을 건너뛴다. headless UI 결과와 실제 Windows 창에서의 마우스·키보드·표시 결과는 각각 기록한다.

이전 실행 범위와 남은 항목은 [11월 24일 후속 기능 결과](../../27-feature-validation-results.md#2026-11-24-후속-기능-검증)와 [결합 검증](../../27-feature-validation-results.md#2026-11-24-결합-검증)에 있다.
