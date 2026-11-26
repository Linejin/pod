# 변경 기록

Pod 릴리스마다 사용자에게 보이는 변경을 짧게 적는다. 버전은 루트 `Cargo.toml`의
`[workspace.package] version`, 태그는 `v<버전>`이다(절차: [docs/14 §2.1](docs/14-install.md#21-릴리스)).
태그 없이 만든 설치 파일은 `<버전>-dev.<sha>` 이름표를 단다.

## 미출시

- Ctrl+N과 `pod task new --local PATH NAME`에서 Git 없는 로컬 폴더 작업을 만들고 복원·제거할 수 있다. 제거와 실패 롤백은 원본 폴더·파일을 보존한다. [사용법](docs/08-tasks.md#9-로컬-폴더-작업-2026-11-25)
- 새 원격 머신의 기본 경로를 Tailscale로 변경했다. 설정에서 기기를 선택하거나 MagicDNS 이름/IP를 입력하고, CLI의 `machine peers`, `machine add`, `machine set-target`, `--machine`으로 같은 검증 경로를 쓴다. 기존 SSH 프로필은 자동 전환하지 않는다. 실제 두 장치 tailnet 연결은 미검증이다. [사용법](docs/17-remote.md#tailscale-기본-연결-2026-11-25)
- 에이전트 터미널에 실험적 CLI / 채팅 전환을 추가한다. 확인된 로컬 Codex 세션만 대화와 후속 입력을 제공하고, 확인 불가·미지원·승인 대기는 CLI로 안내한다. [지원 및 검증 범위](docs/usage/agent-cli-chat.md)
- 명령 팔레트에서 웹 브라우저를 열어 로컬 개발 서버와 웹페이지를 편집기 도크에서 볼 수 있다. [사용법](docs/13-editor-and-lsp.md#편집기-브라우저)
- 프로젝트 에이전트 관계 지도에서 원형 노드를 제자리에서 상세 카드로 펼치고 **터미널 열기**로 이동한다. 지도는 드래그로 이동하고 Ctrl+휠, 확대·축소, **맞춤**으로 탐색한다. [사용법](docs/features/project-graph/README.md#프로젝트-에이전트-그래프)
- 프로젝트 그래프에 **에이전트 기록**을 추가했다. 종료된 Pod 에이전트와, 세션 찾기를 켜면 Orca·VS Code 등 Pod 밖에서 같은 Claude Code·Codex 기록 폴더에 남긴 그 프로젝트 폴더의 세션을 최근 순으로 보고 재개한다. 로컬 폴더 작업 행에도 **에이전트 그래프** 버튼이 생겼고, 로컬 폴더는 정규화한 경로로 구분한다. [사용법](docs/features/project-graph/README.md#프로젝트-에이전트-기록)
- 에이전트 트리 아래에 고정된 **프로젝트 기록 보기**로 현재 프로젝트의 에이전트 기록을 연다. 세션 찾기를 켜기 전에 첫 프롬프트 설정(기본 켜짐)을 보이고 **첫 프롬프트 없이 켜기**를 고를 수 있으며, 설정 실패는 화면에서 다시 시도한다. 재개는 한 번만 보내 "재개 중…"으로 표시하고, Pod 터미널에서 실행 중인 세션은 그 터미널을 연다. [사용법](docs/features/project-graph/README.md#프로젝트-에이전트-기록)
- `pod a2a`로 A2A 1.0 JSON-RPC 에이전트 카드와 메시지·작업을 다룬다. [지원 범위](docs/a2a-client.md)
- 프로젝트 그래프에서 외부 A2A 피어에 보낼 메시지를 검토하고 원격 작업 상태·답장을 볼 수 있다. [사용법](docs/features/project-graph/README.md#외부-a2a-피어)
- 상태 표시줄에 Codex와 Claude Code의 남은 한도와 초기화 카운트다운을 표시한다. [Claude Code 연결 방법](docs/usage/ai-usage-monitor.md)
- 열린 파일이나 부모 폴더의 이름을 바꾼 뒤에도 미저장 편집과 언어 서버의 새 경로를 유지한다. [검증 범위](docs/27-feature-validation-results.md#2026-11-24-추가-검증)
- 2026-11-10 리뷰 수정(`docs/review/2026-11-10`): 개발 빌드 이름표, 공개 스크립트 검사 강화, CI 워크플로 파일.

## 0.1.0 (태그 없음, 2026-11-08 ~ 2026-11-10)

첫 사전 알파. 데몬(`podd`)이 소유하는 ConPTY 터미널, 에이전트 상태 감지(훅·OSC 7501·추정),
작업별 git worktree, diff 리뷰와 줄 댓글, 그룹·게이트, LSP 편집기, GitHub PR, 샌드박스 JS 확장,
SSH 원격(일부), 세션 찾기, 워커·코디네이터 오케스트레이션, 사용자별 설치 프로그램.
