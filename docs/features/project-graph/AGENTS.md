# 프로젝트 그래프·A2A 코드 수정 지침

## 그래프와 A2A의 진입점

- 그래프의 앱 화면·모델은 [project_graph.rs](../../../crates/pod-app/src/project_graph.rs)와 [model.rs](../../../crates/pod-app/src/project_graph/model.rs)다. [모델 시험](../../../crates/pod-app/src/project_graph/tests.rs)은 소속·배치·관계, [그래프 UI QA](../../../crates/pod-app/src/project_graph/qa.rs)는 저장소 전환·터미널 포커스·복원을 검증한다.
- 에이전트 기록은 [history.rs](../../../crates/pod-app/src/project_graph/history.rs)(소속·중복 제거·정렬)와 [history_view.rs](../../../crates/pod-app/src/project_graph/history_view.rs)(구역·발견 상태·설정 버튼·대기·막힘 이유)다. 에이전트 트리 [tree.rs](../../../crates/pod-app/src/tree.rs) 머리의 **프로젝트 기록 보기**가 [model.rs](../../../crates/pod-app/src/project_graph/model.rs)의 `current_project`(선택 → 포커스 터미널 → 열린 그래프 → 유일한 프로젝트)로 프로젝트를 정해 `Workspace::open_project_history`를 부른다. 발견된 세션 요청은 [세션 UI](../../../crates/pod-app/src/sessions_ui.rs)의 공용 함수로만 보낸다. [기록 시험](../../../crates/pod-app/src/project_graph/history_tests.rs)이 두 로컬 폴더·접두사 충돌·중첩 저장소·worktree·명시 연결, Pod 기록, 중복 제거, 발견 상태, 그래프 불변을 검증한다. 세션 찾기 자체를 바꿀 때에는 [세션 찾기 지침](../session-discovery/AGENTS.md)을 함께 읽는다.
- 외부 피어는 [project_a2a.rs](../../../crates/pod-app/src/project_a2a.rs), [설정](../../../crates/pod-app/src/project_a2a/config.rs), [전송·재검증](../../../crates/pod-app/src/project_a2a/net.rs)에 있다. [피어 단위 시험](../../../crates/pod-app/src/project_a2a/tests.rs)과 [피어 UI QA](../../../crates/pod-app/src/project_a2a/qa.rs)를 함께 본다.
- 표준 클라이언트는 [pod-a2a](../../../crates/pod-a2a/src/lib.rs), CLI는 [pod a2a](../../../crates/pod-cli/src/a2a.rs)에서 시작한다. [wire·정책·loopback 시험](../../../crates/pod-a2a/tests)과 [CLI 계약 시험](../../../crates/pod-cli/tests/a2a_cli.rs)을 확인한다.

## 유지할 계약

- 그래프는 podd의 명시적인 Task·터미널 기록으로 소속을 정하고 부모 관계를 그린다. 상태만 바뀌면 배치가 유지되며, 잘못된 부모 기록이나 순환에서도 노드가 남아야 한다. 기존 소스 이벤트를 사용하고 저장소 전환은 하나의 패널을 갱신한다.
- 프로젝트는 `ProjectKey`다. 로컬 폴더는 정규화한 경로로 구분하고 공용 `@local` 저장소 이름이나 표시 이름으로 묶지 않는다. 경로 비교는 `pod_discover::matching`의 경로 요소 경계 규칙을 쓴다.
- 에이전트 기록은 그래프에 노드·연결을 더하지 않는다. 발견된 세션의 소속은 명시 연결, 가장 깊은 프로젝트 루트, podd의 `match` 순이며, Pod 터미널과는 `running.pod_terminal`·`TaskInfo.agent_session`·재개 인자의 세션 id로만 합친다(제목 비교 금지). 세션 찾기 기본 off·읽기 전용, 숨김·미리보기 설정, 보호된 `sessions.resume`을 그대로 쓰고 자동으로 스캔·재개하지 않는다. 켜기 전에는 podd가 보관한 미리보기 설정을 보이고, 미리보기를 끄며 켜는 선택은 한 번의 `sessions.settings`로 보낸다. 설정 변경과 세션별 재개는 `sessions_ui`의 대기 상태로 한 번만 보내고, 재개 대기는 새 터미널이 목록에 나타나거나 거절될 때 끝난다. 열기·막힘 표시는 podd의 `state`·`running.pod_terminal`·`cwd_exists`만 쓴다. 지도 공간을 위해 에이전트가 있는 그래프에서는 접힌 채 시작하고, 트리에서 열면 같은 프로젝트의 배율·위치를 유지한 채 펼친다.
- 외부 피어 설정과 초안·결과는 프로젝트별로 격리한다. 사용자 검토를 거친 텍스트와 A2A 문맥만 전송하며 전송 직전 주소·인증 일치를 확인한다. 불명확한 응답은 사용자의 재검토 전까지 재전송하지 않는다. 구역이 열려 있을 때 해당 작업 ID만 조회하며, 원격 상태는 앱의 로컬 에이전트 상태 및 Run과 독립적이다.
- 지원하는 A2A 버전·메서드·네트워크 및 인증 규칙의 원본은 [CLI와 클라이언트 가이드](../../a2a-client.md)다. Pod 내부 Run·권한을 건드릴 때에는 [오케스트레이션 지침](../orchestration/AGENTS.md)을 함께 읽는다.

## 검증과 문서 갱신

- 그래프는 `cargo test --locked -p pod-app project_graph`(기록과 트리 진입은 `project_graph::history`, 트리 모델은 `tree::`), 앱의 외부 피어는 `cargo test --locked -p pod-app project_a2a`, CLI와 공유 클라이언트는 `cargo test --locked -p pod-a2a`와 `cargo test --locked -p pod-cli a2a`로 확인한다. [기능 검증](validation.md)에서 UI·SDK fixture 절차와 통과 기준을 확인한다.
- 조작·피어 설정이 바뀌면 [사용 가이드](README.md), 지원 메서드·토큰·전송 대상이 바뀌면 [클라이언트 원본](../../a2a-client.md)과 [개인정보 설명](../../../PRIVACY.md)도 검토한다. 재현 절차는 기능 검증 문서에 갱신하고 날짜별 결과는 [공용 결과 기록](../../27-feature-validation-results.md)에 쌓는다.
