# Pod 기능 문서

이 목차는 현재 통합 코드의 사용자 기능과 유지보수 경계를 기준으로 한다. 사용법과 설계·검증 위치는 각 기능의 README에서 확인한다. 코드 수정 전에는 관련 기능의 AGENTS를 직접 읽고, 여러 영역이 함께 바뀌면 관련된 지침을 모두 확인한다. 공통 규칙은 [루트 AGENTS](../../AGENTS.md), 문서 갱신 절차는 [기여 가이드](../../CONTRIBUTING.md#문서-관리)에 있다.

| 기능 | 사용법과 설계 | 코드 수정 지침 | 검증 범위 |
|---|---|---|---|
| 작업·워크스페이스 | [Git·로컬 폴더 작업과 앱 화면](workspaces/README.md) | [AGENTS](workspaces/AGENTS.md) | TASK01–09, UI01–08, LOCAL01 |
| 터미널·에이전트 상태 | [터미널, 채팅과 상태 감지](terminals/README.md) | [AGENTS](terminals/AGENTS.md) | TERM01–09, STATE01–04, CHAT01 |
| 프로젝트 그래프·A2A | [그래프와 외부 피어](project-graph/README.md) | [AGENTS](project-graph/AGENTS.md) | GRAPH01–02, A2A01–02 |
| 편집기·브라우저 | [파일, LSP, 웹 탭](editor/README.md) | [AGENTS](editor/AGENTS.md) | EDIT01–08, LSP01–05, BROWSER01 |
| 리뷰·PR | [diff, 의견, GitHub PR](review/README.md) | [AGENTS](review/AGENTS.md) | REVIEW01–04, PR01–03 |
| 오케스트레이션 | [그룹, Gate, Run과 워커](orchestration/README.md) | [AGENTS](orchestration/AGENTS.md) | GROUP01–03, GATE01–02, ORCH01–14 |
| 원격 | [Tailscale, SSH와 원격 터미널](remote/README.md) | [AGENTS](remote/AGENTS.md) | REMOTE01–05, MOBILE01–02, TAILSCALE01 |
| 세션 발견 | [외부 에이전트 세션 탐색·재개](session-discovery/README.md) | [AGENTS](session-discovery/AGENTS.md) | DISC01–03 |
| 사용 한도 | [AI 사용 한도 표시](usage/README.md) | [AGENTS](usage/AGENTS.md) | USAGE01 |
| 확장 | [JS 모드와 레이아웃 프리셋](extensions/README.md) | [AGENTS](extensions/AGENTS.md) | MOD01–04 |

## 공용 기반

- 설치·업그레이드·제거·배포와 SYS01–05는 [설치 가이드](../14-install.md)와 [패키지 검증](../26-feature-validation.md#설치와-실행-기반)에서 다룬다.
- 데몬·holder, 로컬 CLI와 앱의 연결, RPC·버전 호환과 SYS06–08은 [데몬과 프로토콜](../03-podd-p0.md), [공용 계약 확장 가이드](../21-extending.md), [자동 시험 프로필](../26-feature-validation.md#자동-시험-프로필)을 본다. 앱의 데이터 소스와 공용 UI 기반은 [앱 구조](../09-pod-app.md#2-구조)와 [작업·워크스페이스](workspaces/README.md)에 연결된다.
- 공통 신뢰 경계와 데이터 정책은 [위협 모델](../22-threat-model.md), [개인정보 설명 초안](../../PRIVACY.md), [보안 문제 보고](../../SECURITY.md)를 본다.
- 시험 환경·판정·격리·기록은 [공통 검증 계획](../26-feature-validation.md), 날짜별 증거는 [검증 결과](../27-feature-validation-results.md), 실제 에이전트 시나리오는 [E2E 기록](../12-e2e-verification.md)에 있다. 시각·접근성 시험 도구는 [시각 QA](../../tools/visual/README.md)와 [네이티브 QA](../../crates/pod-app/qa/native/README.md)를 본다.
- 설계 배경과 작업 이력은 [기획](../01-plan.md), [리팩터링 기록](../20-refactor/README.md), [개선 과제](../24-improvements.md), [통합 기록](../25-improvement-execution.md)을 본다. 제안과 별도 브랜치의 검증 이력은 각 문서에 기재된 범위를 따른다.
