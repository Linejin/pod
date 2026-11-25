# 터미널과 에이전트 상태

앱에서 터미널 패널을 분리해도 데몬과 holder가 프로세스를 유지한다. 같은 터미널에 다시 붙어 출력과 스크롤백을 보고 입력할 수 있다. 앱 사용과 attach 연결은 [앱의 터미널 구조](../../09-pod-app.md#22-attach-sink-attachrs-panelrs), 위젯과 IME는 [터미널 뷰](../../06-terminal-view.md), CLI와 수명은 [데몬 가이드](../../03-podd-p0.md)에 있다.

Claude Code·Codex 훅, OSC 7501, 휴리스틱에서 상태와 출처를 얻는다. 선택적 훅 설치·제거와 상태 우선순위는 [상태 엔진 가이드](../../07-pod-status.md), OSC 형식과 관측 배경은 [감지 연구](../../04-status-detection-research.md)에 있다. 저장소의 그래프 조작은 [프로젝트 그래프](../project-graph/README.md)를 본다.

에이전트 패널의 실험적 **CLI / 채팅** 보기에서 지원 조건을 만족하는 로컬 Codex 세션의 대화를 보고 후속 입력을 보낼 수 있다. [사용법, 지원 조건과 전송 제한](../../usage/agent-cli-chat.md)

[TERM01–09·STATE01–04 절차](../../26-feature-validation.md#터미널과-상태-감지)는 입출력 순서와 재시작, 실제 IME·에이전트 확인 범위를 설명한다. 증거는 [기능별 실행 결과](../../27-feature-validation-results.md), 변경 검증은 [코드 수정 지침](AGENTS.md)에서 찾는다.
