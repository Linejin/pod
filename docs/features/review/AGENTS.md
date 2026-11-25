# 리뷰·PR 코드 수정 지침

- 리뷰 진입점은 [앱 리뷰](../../../crates/pod-app/src/review.rs), [podd 리뷰](../../../crates/podd/src/server/review.rs), [diff 라이브러리](../../../crates/pod-diff/src/lib.rs)다. [리뷰 UI QA](../../../crates/pod-app/src/review/qa.rs)와 [daemon orchestration 시험](../../../crates/podd/tests/orchestration.rs)에서 초안·저장·전달을 확인한다.
- PR은 [PR 패널](../../../crates/pod-app/src/pr_panel.rs), [PR RPC](../../../crates/podd/src/server/pr.rs), [pod-forge](../../../crates/pod-forge/src/lib.rs)에 있다. [PR 통합 시험](../../../crates/podd/tests/pr.rs)과 [앱 PR QA](../../../crates/pod-app/src/pr_qa.rs)는 가짜 forge 경로를 검증한다.
- diff 기준 ref와 before/after 위치를 일치시키고 stale 위치를 명확히 표시한다. 늦은 저장 응답이 새 입력을 지우지 않게 한다. 재시작에도 전달 큐를 보존하고 확인되지 않은 제출을 임의로 반복하지 않는다. PR 쓰기는 확인한 대상·방식만 사용하고 checks·오류·성공을 구분한다.
- `& ./tools/test-daemon-refactor.ps1 -Test @("orchestration", "files", "pr")`, `cargo test --locked -p pod-app review`, `cargo test --locked -p pod-app pr_qa`, `cargo test --locked -p pod-forge`를 사용한다. 실제 GitHub 쓰기 검증은 [외부 도구 절차](../../26-feature-validation.md#실제-도구-연동)의 지정 시험 저장소에서 한다.
- 리뷰는 [09 리뷰 섹션](../../09-pod-app.md#71-화면과-조작)과 [11 백엔드](../../11-review-and-orchestration-backend.md), PR은 [15 GitHub·PR](../../15-forge-and-pr.md), 판정 변경은 [REVIEW](../../26-feature-validation.md#리뷰와-그룹과-gate)·[PR](../../26-feature-validation.md#github와-확장) 항목을 갱신한다.
