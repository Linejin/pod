# 세션 발견 코드 수정 지침

- [pod-discover](../../../crates/pod-discover/src), [daemon discovery](../../../crates/podd/src/server/discovery.rs), [CLI sessions](../../../crates/pod-cli/src/sessions.rs), [앱 세션 UI](../../../crates/pod-app/src/sessions_ui.rs)가 스캔·설정과 등록·재개를 잇는다. [파서 fixture 시험](../../../crates/pod-discover/tests/parsers.rs), [daemon discovery 시험](../../../crates/podd/tests/discovery.rs), [앱 시험](../../../crates/pod-app/src/sessions_ui/tests.rs)에서 동작을 확인한다.
- 기본 off와 로컬 읽기 전용을 유지한다. 기능이나 미리보기를 끌 때 기존 캐시와 메모리의 삭제·실패 재시도 계약을 지킨다. 깨진 기록의 읽기 예산, cwd의 경로 요소 경계와 원래 cwd 재개, 다른 터미널에서 실행 중인 세션의 중복 실행 보호를 유지한다.
- `cargo test --locked -p pod-discover`, `cargo test --locked -p pod-app sessions_ui`, `& ./tools/test-daemon-refactor.ps1 -Test @("discovery", "sessions")`를 실행한다. 격리된 저장소와 세션 fixture를 사용하며 기존 사용자 세션 데이터는 시험 입력으로 쓰지 않는다.
- 출처·캐시·재개 변경은 [18 세션 찾기](../../18-session-discovery.md), 판정은 [DISC 절차](../../26-feature-validation.md#외부-세션과-원격과-모바일), 읽거나 보관하는 데이터 변경은 [개인정보 설명](../../../PRIVACY.md)에도 반영한다.
