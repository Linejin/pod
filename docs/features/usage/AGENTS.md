# 사용 한도 코드 수정 지침

- [앱 usage](../../../crates/pod-app/src/usage.rs)와 [Codex 조회](../../../crates/pod-app/src/usage/codex.rs), [Claude 캐시](../../../crates/pod-app/src/usage/claude.rs), [pod-hook 수집기](../../../crates/pod-hook/src/statusline.rs)를 확인한다. [앱 시험](../../../crates/pod-app/src/usage/tests.rs)과 [수집기 시험](../../../crates/pod-hook/tests/statusline.rs)이 대응한다.
- Codex 조회는 읽기 전용으로 유지하고 앱에서 Claude 설정을 자동 편집하지 않는다. 초기화가 지났거나 오래된 값을 최신 한도로 표시하지 않으며, 서로 다른 프로필·계정의 값을 섞지 않는다. 로그·캐시에 토큰, 대화 본문, 원본 보고를 남기지 않는 계약을 유지한다.
- 자동 검증은 `cargo test --locked -p pod-app usage:: -- --test-threads=1`과 `cargo test --locked -p pod-hook --test statusline -- --test-threads=1`이다. 실제 Codex와 셸별 수집기 확인은 [가이드의 조건과 명령](../../usage/ai-usage-monitor.md#확인-방법)을 따른다. 상태 표시줄 변경은 좁은 창·키보드·고대비·레이아웃 전환을 함께 확인한다.
- 지원 서비스·연결·캐시 변경은 [사용 한도 가이드](../../usage/ai-usage-monitor.md)와 [USAGE01](../../26-feature-validation.md#후속-기능-검증-계획), 데이터 범위는 [개인정보 설명](../../../PRIVACY.md), 공용 표시줄은 [워크스페이스 지침](../workspaces/AGENTS.md)을 확인한다.
