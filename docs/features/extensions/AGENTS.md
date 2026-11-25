# 확장 코드 수정 지침

- [pod-mods](../../../crates/pod-mods/src)의 런타임과 manager, [daemon 모드 연결](../../../crates/podd/src/server/mods.rs), [앱 확장 UI](../../../crates/pod-app/src/mods_ui.rs)가 진입점이다. [manager 시험](../../../crates/pod-mods/tests/manager.rs), [daemon 모드 시험](../../../crates/podd/tests/mods.rs), [확장 UI 시험](../../../crates/pod-app/src/mods_ui/tests.rs)을 본다.
- capability 승인과 프로젝트 범위를 유지한다. 모드의 메모리·이벤트·실행 시간 한도는 위반한 모드에만 적용하고, 승인된 argv와 대상만 실행한다. 검증을 거친 레이아웃 프리셋만 앱에 전달한다.
- `cargo test --locked -p pod-mods`, `cargo test --locked -p pod-app mods_ui`, `& ./tools/test-daemon-refactor.ps1 -Test @("mods")`로 확인한다. 앱에서 명령·프리셋이 바뀌면 [모드 QA](../../../crates/pod-app/tools/mods-qa.ps1)와 [워크스페이스 지침](../workspaces/AGENTS.md)을 확인한다.
- manifest·capability·JS API·프리셋 변경은 [16 확장](../../16-extensions.md), 절차와 판정은 [MOD 항목](../../26-feature-validation.md#github와-확장), 신뢰 경계 변경은 [위협 모델](../../22-threat-model.md)을 갱신한다.
