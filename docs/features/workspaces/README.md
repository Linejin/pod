# 작업과 워크스페이스

## 저장소와 Task

등록한 Git 저장소에서 Task를 만들면 선택한 기준 ref에서 worktree를 열고 셸이나 에이전트를 시작한다. 앱 사이드바에서 저장소·작업·터미널을 고를 수 있고, CLI에서는 `pod repo`와 `pod task`를 사용한다. 생성·보관·재개의 옵션은 [Task API와 CLI](../../08-tasks.md), setup·기본 탭·명령 신뢰·브리프 전달은 [워크트리 세션 수명주기](../../19-worktree-sessions-orchestration.md#3-워크트리-세션-수명주기)를 본다.

**Ctrl+N → 로컬 폴더** 또는 `pod task new --local PATH NAME`으로 기존 로컬 폴더에서도 작업을 만들고 그 폴더에서 터미널을 시작할 수 있다. 작업을 제거하면 Pod의 작업 기록과 터미널을 정리하고 원본 파일을 보존한다. [로컬 폴더 사용법과 확인 범위](../../08-tasks.md#9-로컬-폴더-작업-2026-11-25)

## 앱 화면 기반

도크 패널의 열기·분할·닫기와 재시작 복원, 레이아웃·테마·설정, 명령 팔레트(Ctrl+K), 키보드·접근성, 상태 알림과 응답함의 공용 동작을 다룬다. 화면 구조는 [Pod 앱](../../09-pod-app.md), 컴포넌트와 토큰은 [UI 디자인](../../10-ui-design.md), 초기 화면 실험은 [UI 스파이크](../../02-ui-spike-notes.md)에 있다. 영역별 동작은 [기능 목차](../README.md)에서 찾는다.

TASK01–09는 [저장소와 Task](../../26-feature-validation.md#저장소와-task), UI01–08은 [앱 화면과 조작](../../26-feature-validation.md#앱-화면과-조작)에서 검증한다. [작업 생성 실패와 앱 복원의 실행 결과](../../27-feature-validation-results.md#2026-11-24-추가-검증)와 [코드 수정 지침](AGENTS.md)을 참고한다.
