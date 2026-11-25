# 리뷰와 PR

작업에서 변경 파일과 diff를 열고 줄·범위에 의견을 적어 에이전트에게 전달한다. 작업 중인 에이전트에 대한 전달은 큐에서 기다린다. [리뷰 화면과 조작](../../09-pod-app.md#71-화면과-조작)과 [리뷰 백엔드](../../11-review-and-orchestration-backend.md)가 사용·설계 원본이다. [diff 스파이크](../../05-diff-spike.md)는 초기 뷰어 검증 기록이다.

GitHub 연결에서는 PR 탭에서 작업 브랜치와 PR 상태·checks를 확인하고, 허용된 원격에 푸시·PR 생성·병합을 요청할 수 있다. 명령·지원 범위와 확인 절차는 [GitHub·PR 가이드](../../15-forge-and-pr.md)에 있다. 결과를 비교하고 승자를 선택하는 그룹은 [오케스트레이션](../orchestration/README.md)이 다룬다.

검증은 [REVIEW01–04](../../26-feature-validation.md#리뷰와-그룹과-gate), [PR01–03](../../26-feature-validation.md#github와-확장), [실제 에이전트 E2E](../../12-e2e-verification.md)에서 시작한다. [코드 수정 지침](AGENTS.md)은 앱과 daemon·forge 시험을 연결한다.
