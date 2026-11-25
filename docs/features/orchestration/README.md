# 오케스트레이션

## 그룹과 Gate

같은 요청을 독립 worktree의 에이전트에 나눠 맡기고 결과를 비교·검사해 승자를 고른다. Gate는 에이전트가 승인이나 선택을 기다리는 지점이며 앱 응답함이나 CLI에서 답한다. 앱 조작은 [오케스트레이션 화면](../../09-pod-app.md#81-화면과-조작), 백엔드와 CLI는 [리뷰·그룹·Gate 설계](../../11-review-and-orchestration-backend.md)를 본다.

## Run과 워커

Run은 의존관계가 있는 Item과 워커를 추적한다. CLI `pod orch`와 앱 보드에서 진행을 보고, 워커는 메일·질문·완료 보고를 사용한다. [CLI 명령](../../19-worktree-sessions-orchestration.md#6-pod-orch-cli-에이전트용), [앱 구현](../../19-worktree-sessions-orchestration.md#15-구현-상태--s7-앱-브랜치-sjin-choiorch-s7), [워크트리 세션과 오케스트레이션](../../19-worktree-sessions-orchestration.md)을 본다.

검증은 [GROUP·GATE](../../26-feature-validation.md#리뷰와-그룹과-gate)와 [ORCH01–14](../../26-feature-validation.md#run과-워커-오케스트레이션), [실제 에이전트로 진행한 기록](../../12-e2e-verification.md)에서 시작한다. 권한·영속성 검증은 [코드 수정 지침](AGENTS.md)에 연결한다.
