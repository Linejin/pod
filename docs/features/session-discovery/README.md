# 외부 세션 발견

**발견된 세션**에서 기능을 켜거나 `pod sessions scan --enable`을 실행하면 이 PC의 외부 Claude Code·Codex 세션을 볼 수 있다. 목록에서 프로젝트에 연결하거나 숨길 수 있고, 재개 가능한 세션은 원래 작업 디렉터리의 새 Pod 터미널에서 이어진다. 기본값·미리보기·읽는 데이터와 전체 조작은 [세션 찾기 가이드](../../18-session-discovery.md)에 있다. Pod가 이미 관리하는 Task의 세션 수명은 [작업과 워크스페이스](../workspaces/README.md)를 본다.

[DISC01–03](../../26-feature-validation.md#외부-세션과-원격과-모바일)에서 스캔 설정·등록·중복 실행 방지의 통과 기준을 확인한다. 파서와 설정 저장 및 UI 변경은 [코드 수정 지침](AGENTS.md)에서 대응 시험을 찾는다.
