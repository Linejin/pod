# 작업: Git worktree 또는 로컬 폴더 + 터미널

작성일: 2026-11-08 · 코드: `crates/podd/src/server/tasks.rs`, `crates/podd/src/git.rs`, `crates/pod-cli` · 상위 기획: [01 §1, §4.2 (3), §6 P3](01-plan.md) · 데몬 기반: [03](03-podd-p0.md)

podd에 **저장소 레지스트리**와 **Task 모델**을 더했다. Task 하나는 Git worktree 또는 사용자가 지정한 기존 로컬 폴더와 그 안에서 일하는 터미널(첫 번째는 에이전트 터미널)이다. 아래 §1~8의 Git 동작은 Git 작업에 적용하며, 로컬 작업은 §9를 따른다. 터미널은 P0의 holder 구조를 그대로 쓰므로 데몬을 다시 켜도 Task와 에이전트가 함께 살아 있다. 앱의 Ctrl+N 새 작업 창, 데몬 API와 `pod` CLI에서 생성한다.
다른 제품의 코드를 쓰지 않은 클린룸 구현이다.

---

## 1. 결정

| 항목 | 결정 | 이유 |
|---|---|---|
| 저장 형식 | **JSON 파일 하나** `<state_dir>\tasks\registry.json` | 데이터가 작다(저장소 수십 개, Task 수백 개). 의존성(rusqlite + C 빌드)이 늘지 않는다. 사람이 읽고 고칠 수 있다. holder 기록(`<id>.json`)과 같은 디렉터리 체계라 데몬 재시작 규칙이 같다. 쓰기는 `registry.json.tmp`에 쓴 뒤 `rename`(Windows에서 원자적 교체)한다. 파일이 깨지면 `registry.corrupt-<ms>.json`으로 옮기고 빈 상태로 시작한다(덮어쓰지 않음). 이벤트 로그·검색이 필요해지면(01 §4.2 "SQLite 작업/세션/이벤트 로그") 그때 SQLite로 옮긴다. |
| git 접근 | **`git` CLI** (libgit2 아님) | 사용자·에이전트가 셸에서 보는 동작과 같다(설정·훅·`core.longpaths` 등). 출력은 `--porcelain`/`-z`만 파싱한다. |
| Task id | `<repo>/<name>` | 사람이 읽을 수 있고, worktree 경로(`<root>\<repo>\<name>`)·브랜치(`pod/<name>`)와 1:1이다. 이름만으로도 찾는다(유일할 때). 에이전트 터미널의 **이름**도 Task id라 `pod attach demo/feat-1`이 된다. |
| 기본 에이전트 | `shell` (`powershell -NoLogo`) | 실수로 에이전트 세션(사용량)을 쓰지 않게 한다. UI가 기본값을 바꿀 수 있다. |

## 2. 데이터 모델

```
registry.json
{ "version": 1,
  "repos": [ {name, path, added_ms} ],
  "tasks": [ {id, repo, name, branch, base, base_commit, worktree, agent, prompt?,
              created_ms, parent_task?, parent_terminal?, terminals: ["t3", ...]} ] }
```

- **저장소**: `repo.add`는 git work tree의 **루트**만 받는다. 하위 디렉터리, bare 저장소, linked worktree는 `NOT_A_REPO`로 거절한다(`git rev-parse --path-format=absolute --is-bare-repository --git-dir --git-common-dir --show-toplevel`). 이름은 기본으로 디렉터리 이름이고 `[A-Za-z0-9._-]`만 허용한다(경로·id에 쓰이므로). 이름이 안 맞으면 `name`을 받는다.
- **Task**: `base`는 받은 그대로(또는 기본값) 저장하고, 생성 시점의 커밋 `base_commit`도 저장한다. ahead/behind와 diff는 `base`가 여전히 풀리면 그 ref를, 지워졌으면 `base_commit`을 기준으로 한다.
- **터미널 연결**: Task는 터미널 id만 저장한다. 데몬이 다시 켜지면 holder 재발견(03 §2)으로 터미널이 돌아오고 id로 다시 묶인다. `terminal.rm`으로 지운 터미널은 Task에서도 빠진다. 데몬은 시작할 때 `next_id`를 "Task가 참조하는 가장 큰 id + 1" 이상으로 올려 id 재사용을 막는다.
- **환경 변수**: Task의 터미널에는 P0의 `POD_TERMINAL_ID`·`POD_SOCKET`에 더해 `POD_TASK_ID=<repo>/<name>`이 들어간다.

## 3. API (프로토콜 v3, v4에서 상태 메서드 추가: docs/07 §8)

v2(03 §4)에 다음을 더했다. `terminal.run`에는 `task` 파라미터가 생겼다. 전체 스키마는 `pod server schema`.

| 메서드 | params | result |
|---|---|---|
| `repo.add` | `{path, name?}` | `RepoInfo = {name, path, added_ms, default_base?, tasks}` |
| `repo.list` | `{}` | `{repos: RepoInfo[]}` |
| `repo.remove` | `{repo}` (이름 또는 경로) | `{name}`. Task가 남아 있으면 `REPO_IN_USE`. 디스크는 건드리지 않는다 |
| `task.create` | `{repo, name, base?, agent?, prompt?, parent_terminal?, cols?, rows?}` | `TaskInfo` |
| `task.list` | `{repo?}` | `{tasks: TaskInfo[]}` |
| `task.show` | `{task}` | `TaskInfo` |
| `task.diff` | `{task}` | `{task, base, merge_base, files: DiffFile[], added, deleted}` |
| `task.remove` | `{task, force?, delete_branch?}` | `{id, terminals, worktree_removed, branch_deleted}` |
| `terminal.run` | 기존 + `task?` | `TerminalInfo`. `task`가 있으면 cwd 기본값 = worktree, `POD_TASK_ID` 설정, Task의 터미널 목록에 추가 |

- `agent`: `"claude" | "codex" | "shell" | {"argv": [...]}`. claude/codex는 `prompt`를 CLI의 첫 프롬프트 인자로 넘긴다(`claude "<prompt>"`, `codex "<prompt>"`). shell과 argv에는 prompt를 받지 않는다(`INVALID_PARAMS`).
- `TaskInfo = {id, repo, name, branch, base, base_commit, worktree, agent, prompt?, created_ms, parent_task?, parent_terminal?, terminals: [{id, info?: TerminalInfo}], worktree_exists, git?: TaskGit, git_error?}`
- `TaskGit = {branch?, head?, ahead, behind, dirty, unpushed, last_commit?: {sha, summary, author, time_ms}}`. `task.list`/`task.show` 때마다 계산한다.
  - ahead/behind: `git rev-list --left-right --count <base>...HEAD`
  - dirty: `git status --porcelain=v1 -z --untracked-files=all`의 항목 수(rename의 원본 경로는 세지 않음)
  - unpushed: `git rev-list --count HEAD --not <base> --remotes` = base에도 어떤 원격 추적 브랜치에도 없는 커밋 수(지우면 잃는 커밋)
- `DiffFile = {path, old_path?, status, added?, deleted?, binary}`. `status`는 `A M D R C T`와 추적 안 된 파일 `?`. 리뷰 UI용으로 **worktree 전체**(커밋된 것 + 커밋 안 된 것 + 추적 안 된 것)를 `merge-base(base, HEAD)`와 비교한다. base 쪽에만 생긴 변경은 들어가지 않는다. 구현: `git diff --no-ext-diff --no-textconv -M -z --numstat <mb> --`와 `--name-status`를 경로로 합치고, `git ls-files -z --others --exclude-standard`의 새 파일은 줄 수를 직접 센다(NUL이 있으면 binary, 8 MB 초과면 개수 없음). 바이너리는 `added/deleted = null`.

새 오류 코드:

| 코드 | 이름 | 의미 |
|---|---|---|
| -32006 | `NOT_A_REPO` | 저장소 루트가 아님(하위 디렉터리·bare·linked worktree) |
| -32007 | `REPO_NOT_FOUND` | 등록되지 않은 저장소 |
| -32008 | `REPO_EXISTS` | 같은 경로(대소문자 무시) 또는 같은 이름이 이미 있음 |
| -32009 | `REPO_IN_USE` | Task가 남은 저장소를 지우려 함 |
| -32010 | `TASK_NOT_FOUND` | 없는 Task, 또는 이름이 여러 저장소에 있어 모호함 |
| -32011 | `TASK_EXISTS` | 같은 Task, 브랜치 `pod/<name>`, 또는 worktree 디렉터리가 이미 있음 |
| -32012 | `TASK_DIRTY` | 커밋 안 된 변경이나 unpushed 커밋이 있음. `data = {dirty, unpushed}` |
| -32013 | `GIT_FAILED` | git 명령 실패. 메시지에 git의 stderr |

## 4. 동작

### 4.1 `task.create`
Task 생성·삭제는 데몬 안에서 하나씩 처리한다(`tokio::Mutex`). git 명령은 `spawn_blocking`에서 돈다.

1. 저장소 확인, 이름 검사(`[A-Za-z0-9._-]`, 1–64자, `.`/`-`로 시작 금지, `..`·`.lock` 금지, `CON`/`NUL`/`COM1` 같은 Windows 장치 이름 금지), `git check-ref-format --branch pod/<name>`.
2. 충돌 거절(`TASK_EXISTS`): 같은 Task id, 이미 있는 브랜치 `pod/<name>`(pod 밖에서 만든 것 포함), 이미 있는 worktree 디렉터리.
3. base: 지정이 없으면 기본값 = `origin/HEAD`가 가리키는 브랜치(로컬에 있으면 로컬 이름, 없으면 `origin/<branch>`) → 체크아웃된 브랜치(커밋이 있을 때) → `HEAD`. 커밋으로 풀리지 않으면 `INVALID_PARAMS`.
4. `git worktree add -b pod/<name> <worktrees_root>\<repo>\<name> <base_commit>`. 커밋 id로 만들어 그사이 base가 움직여도 기록과 같다.
5. 에이전트 터미널을 P0의 `terminal.run`으로 시작: cwd = worktree, 이름 = Task id, env `POD_TASK_ID`. 실패하면 worktree와 브랜치를 되돌린다(롤백).
6. 호출자가 Pod 터미널 안이면(`pod`가 자기 환경의 `POD_TERMINAL_ID`를 `parent_terminal`로 보냄, `POD_SOCKET`이 같은 데몬일 때만) 그 터미널과 그 터미널이 속한 Task를 부모로 기록한다. 데몬이 모르는 터미널 id는 무시한다.

**prompt와 `.cmd` shim**: npm으로 설치한 `claude`는 `claude.cmd`라서 `cmd.exe /d /s /c`를 거친다(03 §2.1). cmd는 따옴표 안에서도 `%VAR%`를 확장하고, 프롬프트 안의 `"`는 따옴표 상태를 뒤집어 `& |`가 명령으로 해석될 수 있다(BatBadBut류 문제). 그래서 에이전트가 `.cmd`/`.bat`로 풀릴 때 `" % CR LF`가 든 프롬프트는 `INVALID_PARAMS`로 거절한다. `& | < > ^`는 따옴표 안이라 안전하다. `codex`는 이 PC에서 `codex.exe`(네이티브)로 먼저 풀리므로 제한이 없다.

### 4.2 `task.remove`
1. worktree가 있고 `force`가 아니면 dirty와 unpushed를 계산한다. 하나라도 있으면 `TASK_DIRTY`로 거절하고 아무것도 바꾸지 않는다. (브랜치를 남기는 삭제라도 같은 규칙이다. 요청 명세를 그대로 따랐다.)
2. Task의 터미널을 모두 kill(프로세스 트리 전체, Job Object) 후 release한다. worktree를 쥐고 있는 프로세스가 없어야 디렉터리를 지울 수 있다.
3. 저장소의 `git worktree list --porcelain -z`에 그 경로가 있으면 `git worktree remove [--force] <path>`. 막 죽은 프로세스의 핸들이 늦게 풀릴 수 있어 최대 10초 재시도한다. `force`인데 git이 등록만 지우고 파일을 남기면 직접 지운다. 등록되지 않은 디렉터리는 지우지 않는다(사용자 파일일 수 있음, `worktree_removed=false`).
4. `git worktree prune`, `delete_branch`면 `git branch -D pod/<name>`, 레지스트리에서 삭제.

### 4.3 git 실행 규칙 (`git.rs`)
- 모든 호출: `git -C <dir> -c core.longpaths=true -c core.quotepath=false ...`, `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `LC_ALL=C`, 상속된 `GIT_DIR`/`GIT_WORK_TREE`/`GIT_INDEX_FILE` 등 제거, stdin null, `CREATE_NO_WINDOW`(데몬은 콘솔 없이 분리 실행되므로, 콘솔 앱인 git이 새 창을 띄우지 않게).
- 경로는 인자로 그대로 넘긴다(공백 안전). 출력 경로(`C:/x/y`)는 `\`로 바꾸고, 비교는 대소문자·구분자·끝 `\` 무시. `canonicalize`가 붙이는 `\\?\`는 떼어낸다(git이 받지 않음). 긴 경로는 `core.longpaths`와 Rust std의 자동 `\\?\` 처리에 맡긴다.
- `-`로 시작하는 ref는 거절하고 `rev-parse`/`branch -D`에는 `--end-of-options`를 쓴다(옵션 주입 방지).
- `POD_GIT`으로 git 실행 파일을 바꿀 수 있다.

### 4.4 설정
- worktree 루트: `podd --worktrees-root DIR` > 환경 변수 `POD_WORKTREES_ROOT` > `%USERPROFILE%\pod\worktrees`. Task 기록은 절대 경로를 저장하므로 루트를 바꿔도 기존 Task는 그대로다. `pod`가 데몬을 자동 시작할 때는 `pod`의 환경을 물려주므로 `POD_WORKTREES_ROOT`가 전달된다.

## 5. CLI

```
pod repo add <path> [--name N]           pod repo ls           pod repo rm <name|path>
pod task new <repo> <name> [--base REF] [--agent claude|codex|shell] [--prompt TEXT] [--cols C --rows R] [-- ARGV...]
pod task ls [--repo R]                   pod task show <task>  pod task diff <task>
pod task rm <task> [--force] [--delete-branch]
pod run --task <task> -- <argv>          (Task에 터미널 추가, cwd = worktree)
```

모두 `--json`을 받는다(결과 구조체를 그대로 출력). `<task>`는 `<repo>/<name>` 또는 유일한 이름. 텍스트 출력 예(release 빌드 실제 실행, 데모 파이프 `--pipe podd-demo-tasks`, `POD_WORKTREES_ROOT`=temp):

```
> pod repo add "%TEMP%\pod-demo-tasks\my app" --name demo
demo C:\Users\User\AppData\Local\Temp\pod-demo-tasks\my app (default base main)
> pod task new demo feat-1
demo/feat-1  t1  pod/feat-1  C:\Users\User\AppData\Local\Temp\pod-demo-tasks\wt\demo\feat-1
> pod send demo/feat-1 "Set-Content hello.txt 'a','b'; git add hello.txt; git commit -qm 'add hello'; Set-Content scratch.txt 'x'; echo demo-ok"
> pod task ls
TASK         TERMINALS   BRANCH      AHEAD  BEHIND  DIRTY  LAST COMMIT
demo/feat-1  t1:running  pod/feat-1  1      0       1      6883022d07 add hello
> pod task show feat-1
task       demo/feat-1
agent      shell
branch     pod/feat-1
base       main (created from 5fa727c87d)
worktree   C:\Users\User\AppData\Local\Temp\pod-demo-tasks\wt\demo\feat-1
terminals  t1:running
status     1 ahead, 0 behind, 1 dirty, 1 unpushed
last       6883022d07 add hello (Pod Demo)
> pod task diff feat-1
ST  ADDED  DELETED  PATH
A   +2     -0       hello.txt
?   +1     -0       scratch.txt
2 file(s), +3 -0 against main (5fa727c87d)
> pod task rm feat-1
pod: task demo/feat-1 has 1 uncommitted change(s) and 1 unpushed commit(s); use force     (종료 코드 2)
> pod task rm feat-1 --force --delete-branch
demo/feat-1 removed (terminals: t1; worktree removed; branch deleted)
```

## 6. 검증

- 단위 테스트: 이름 규칙, 에이전트 argv·prompt 규칙, 레지스트리 저장/읽기·이름/경로 조회·모호한 이름·손상 파일 격리, `worktree list --porcelain -z`·`--numstat -z`(rename·binary)·`--name-status -z`·`status -z`(rename 원본)·`rev-list --left-right`·`log` 파서, 경로 비교·`\\?\` 제거, `AgentSpec` 직렬화, CLI 파싱.
- 통합 테스트 `crates/podd/tests/tasks.rs` (실제 podd·pod-holder·git, 저장소와 worktree 루트는 모두 시스템 temp 아래, 경로에 공백 포함):
  1. `repo.add`: 하위 디렉터리·저장소 아닌 곳 → `NOT_A_REPO`, 공백 있는 기본 이름 → `INVALID_PARAMS`, 이름 지정 → 성공(`default_base = main`), 대소문자만 다른 같은 경로 → `REPO_EXISTS`.
  2. `task.create` agent shell → worktree·브랜치·터미널(이름 = Task id) 확인. 같은 이름·잘못된 이름·없는 저장소·없는 base·shell에 prompt·pod 밖에서 만든 `pod/taken` 브랜치 → 각각 오류, 실패한 생성은 worktree를 남기지 않음.
  3. 터미널 안에서 `POD_TASK_ID`와 cwd 확인 → 파일 추가·수정 후 `git commit` → 추적 안 된 파일 하나 → 저장소 쪽 main에 커밋 하나. `task.show`: ahead 1, behind 1, dirty 1, unpushed 1, 마지막 커밋 "add f". `task.diff`: `f.txt A +3 -0`, `README.md M +0 -1`, `notes.txt ? +2`, base 쪽 `other.txt`는 없음, 합계 +5 -1.
  4. 자식 Task(`base = pod/feat-1`, argv 에이전트, `parent_terminal` = 첫 Task의 터미널) → `parent_task = demo/feat-1`, base_commit = 부모 HEAD. `terminal.run {task}`로 터미널 추가 → cwd = worktree, `POD_TASK_ID` 설정, Task 터미널 2개. Task 있는 저장소 `repo.remove` → `REPO_IN_USE`.
  5. **데몬 재시작**: stop(터미널 유지) → 에이전트 프로세스 생존 → 새 데몬에서 Task 2개, 같은 pid의 터미널이 running, send/wait 동작, 새 터미널 id가 Task의 id와 겹치지 않음.
  6. **삭제 규칙**: dirty+unpushed라 `TASK_DIRTY`(`data = {dirty:1, unpushed:1}`), worktree 그대로 → `force + delete_branch`로 성공: 터미널 kill·삭제, 에이전트 프로세스 종료, worktree 디렉터리·브랜치 없음. 깨끗한 자식 Task는 force 없이 삭제(base 브랜치가 지워져 `base_commit` 기준), 브랜치는 남음, `git worktree list`에 메인만 남음. 마지막으로 `repo.remove` 성공.
  7. 레지스트리가 데몬 재시작 뒤에도 남음, 없는 Task → `TASK_NOT_FOUND`, 경로로 `repo.remove`.
- 수동 확인(release): §5의 흐름을 `pod`로 실행. 이어서 `pod task new demo cl --agent claude`(프롬프트 없음)를 한 번 띄워 `pod read demo/cl`로 Claude Code의 시작 화면(새 worktree에 대한 "Is this a project you trust?" 폴더 신뢰 확인)이 worktree 경로와 함께 뜨는 것을 확인하고, 아무 입력 없이 `task rm --force --delete-branch`로 지웠다. codex는 띄우지 않았다.

## 7. 한계와 다음 단계

1. **unpushed 규칙**: 명세대로 브랜치를 남기는 삭제(`delete_branch=false`)도 unpushed 커밋이 있으면 거절한다. 브랜치가 남으면 커밋을 잃지 않으므로, 나중에 "브랜치를 지울 때만 unpushed 검사"로 완화할 수 있다. (§8: `delete_branch`는 이제 병합이 증명된 브랜치만 지운다.)
2. **`.cmd` 에이전트의 prompt 제한**(§4.1): `" % 줄바꿈`이 든 `prompt`는 여전히 받지 않는다. 긴·여러 줄 글은 §8의 **브리프**(`brief`)로 넘긴다.
3. 원격 저장소 작업(fetch/push/PR)은 없다(P4). ahead/behind는 로컬 ref 기준이다.
4. Task 상태(에이전트 idle/working/blocked)는 아직 없다. pod-status 엔진이 붙으면 `TaskInfo`에 터미널 상태를 더한다. 변경 알림(`events.subscribe`)도 아직 없어 UI는 `task.list`를 폴링해야 한다.
5. `task.list`는 Task마다 git을 5번 실행한다(Task 수십 개까지는 문제없음). 많아지면 캐시 + 파일 감시로 바꾼다.
6. fan-out(같은 프롬프트를 N개 Task로)과 자식 Task 트리 조회(`task.list --children`)는 P5에서 parent 기록 위에 올린다.
7. SSH/WSL 저장소는 지원하지 않는다(P6).

## 8. 워크트리 세션 (docs/19 S1–S3)

코드: `server/sessions.rs`(이름·base·브리프·setup·세션 id), `server/repo_config.rs`(`.pod/config.toml`·승인), `server/task_archive.rs`(보관·정리·재개·삭제 규칙), 타입 `session_protocol.rs`, CLI `pod-cli/src/session.rs`, 앱 `pod-app/src/auto_open.rs`. 프로토콜 v14, 모두 추가형. 테스트: `tests/sessions.rs`(S1·S2·S3), 단위 테스트, 앱 `auto_open::tests`.

**`task.create` 추가 필드**

| 필드 | 동작 |
|---|---|
| `name` 생략(`""`) | 단어 목록에서 자동 제안(`-2`, `-3`…). 살아 있는 Task, **지운 Task 이름**(`tasks/retired.json`), 있는 `pod/<name>` 브랜치·worktree 폴더는 건너뛴다. `task.suggest_name {repo}`도 같다. 직접 준 이름은 은퇴 이름이어도 받는다 |
| `base` | 같은 이름이 여러 ref 공간에 있으면 한정한다: `/`가 있으면 `refs/remotes/` 먼저, 아니면 `refs/heads/` 먼저(태그가 브랜치를 가리지 않음). 모호하지 않으면 그대로 |
| `branch` | `pod/<name>` 대신. 이미 있는 브랜치면 그대로 체크아웃(`branch_existed`, Pod는 절대 지우지 않음) |
| `brief` | 길이·문자 제한 없음. `<state>\briefs\<repo>\<name>.md`에 머리말(`brief_version 1`)과 함께 쓰고 `POD_BRIEF`로 알린다. 에이전트에는 안전한 한 줄 `Read the task brief in the file named by POD_BRIEF and carry it out.`(따옴표·`%`·줄바꿈 없음)만 간다. `brief_line`으로 바꿀 수 있고 `{brief_path}` 치환, 같은 문자 검사. `prompt`와 함께 줄 수 없다 |
| 전달 방식 | claude/codex: CLI 첫 인자(`argv`). argv 에이전트, 또는 `wait` 모드 setup이 있을 때: 터미널에 입력+Enter(`typed`, 상태 idle 또는 출력 1.5초 조용할 때, 제출 확인 경로). shell: 입력하지 않음(`env`, 문장이 명령으로 실행되므로) |
| `setup` / `setup_mode` | `run|skip|inherit`(기본 inherit), `parallel|wait`(기본 저장소 설정) |
| `open_hint` | 기본: Pod 터미널 밖에서 만들면 `{focus:true, reason:user}`, 안(`parent_terminal`)이면 `{focus:false, reason:worker}`. `task.changed created`에 실린다 |
| `env` | Task의 모든 터미널(에이전트·setup·탭·재개)에 더하는 환경 변수 |

`TaskInfo` 추가: `lifecycle`(active/archived), `agent_terminal`, `setup {state: running|ok|failed|skipped|untrusted, exit_code, terminal, source, hash}`, `brief {path, first_line, delivery, state: pending|sent|failed, after_setup}`, `agent_session {agent, id, captured_ms, source}`, `branch_existed`. `task.changed`에 `updated` 변경 종류(위 필드가 바뀜)와 `open_hint`.

**`.pod/config.toml`** (스키마는 `RepoConfigFile` 주석, 모르는 키는 오류): `[setup] script, mode`, `[[tabs]] title, command`, `[archive] script`, `[worker] agent, env`. 명령은 Windows PowerShell(`-NoProfile -ExecutionPolicy Bypass -EncodedCommand`, 따옴표 처리 없음)로 worktree에서 실행하고, 종료 코드는 `exit N` > 마지막 네이티브 종료 코드 > 마지막 문장의 `$?` 순이다.
- 새 worktree의 파일(= base 내용)을 읽는다. 명령(setup·tabs·archive)의 SHA-256이 저장소의 `approved_hash`와 같을 때만 실행한다. 승인 전에는 setup을 건너뛰고 `setup: untrusted` + `hash`, 탭도 열지 않는다. 내용이 바뀌면 해시가 달라져 다시 묻는다. 승인은 `repo.set {trust: {hash, approve}}` — 해시가 지금 파일과 다르면 거절.
- 개인 설정 `repo.set {personal: {setup?, tabs?, archive?}}`가 절별로 파일보다 우선하며 승인이 필요 없다. `repo.set {worktrees_root}`로 저장소별 worktree 루트. `repo.config {repo, task?}`가 파일·해시·승인·실제 명령 목록을 보여 준다.
- setup은 Task의 터미널 `<id>:setup`에서 돌고, 끝나면 상태·종료 코드를 기록한다. setup이 시작조차 못 해도 Task 생성은 실패하지 않는다. 탭은 `<id>:<title>` 터미널(`-NoExit`). `wait` 모드에서는 탭과 typed 브리프를 setup이 끝난 뒤(성공·실패 모두) 시작한다. 데몬이 재시작되면 진행 중인 setup 감시와 대기 중인 브리프 입력을 다시 잡는다.

**보관·재개·정리**

| 메서드 | 동작 |
|---|---|
| `task.archive {task, force?, ignore_script_failure?}` | 에이전트가 working/blocked면 `TASK_BUSY`(-32070, force로 무시). archive 스크립트를 **먼저** 실행(10분, `POD_ARCHIVE_TIMEOUT_SECS`). 스크립트와 그 자식 전체가 한 Job Object 트리에 들어가고, 시간 제한은 출력 파이프를 잡은 남은 자식까지 포함한 호출 전체에 걸리며(끝나면 트리를 죽임), 출력은 읽는 동안 마지막 4 KiB만 남긴다(`pod_process::bounded`, orch-03). 실패하거나 승인되지 않았으면 `ARCHIVE_FAILED`(-32071, `data {exit_code, output}`), 아무것도 바꾸지 않음. 그다음 터미널을 모두 닫고 `lifecycle: archived`. worktree·브랜치·세션 id는 남음 |
| `task.unarchive {task, start_agent?}` | active로 돌리고 에이전트를 다시 시작(세션이 있으면 재개) |
| `task.resume {task, session?, agent?}` | 에이전트 터미널이 살아 있으면 `TERMINAL_RUNNING`. 아니면 죽은 터미널을 지우고 새 에이전트 터미널(이름 = Task id, 첫 번째): 세션 id가 있으면 에이전트 자체 명령 `claude --resume <id>` / `codex [--no-daemon -c …] resume <id>`(둘 다 각 CLI의 `--help`로 확인), 없으면 새 에이전트. 세션 id는 `[A-Za-z0-9._:-]`만 |
| `task.cleanup_candidates {repo?, inactive_days?=7}` | **protected**(working/blocked 에이전트, 잠긴·중첩 worktree, setup 진행 중, git 상태 모름, 최근 활동), **review**(dirty, unpushed, base 없음), **ready**(깨끗 + PR 병합 / 보관됨 / N일 비활성) |

- **세션 id 기록**: 에이전트 터미널의 훅 메시지가 받아들여지면 페이로드의 `session_id`를 `agent_session {source: hook}`으로 저장한다(Claude·Codex 훅 모두). 18의 세션 찾기는 아직 병합되지 않아, 찾은 id는 `task.resume {session}`으로 넘기면 된다(`source: user`로 기록). 재개 명령은 `sessions::resume_argv` 하나에 있다.
- **`task.remove` 추가 규칙**: 잠긴(`git worktree lock`) worktree와 안에 다른 worktree가 있는 경로는 force여도 `WORKTREE_LOCKED`(-32072)로 거절. `delete_branch`는 **지금의** 브랜치 끝이 base에 포함되거나, 병합된 PR의 head 커밋(`TaskPr.head_oid`, gh `headRefOid`)과 같을 때만 지우고, 아니면 남기고 `branch_kept`에 이유를 준다(force여도 같음). PR 병합 뒤 커밋을 더한 브랜치, head 커밋을 모르는 옛 기록은 남는다(orch-04). 지운 Task 이름은 은퇴 목록에 들어가고 브리프 파일은 지운다.
- **앱**: `task.changed created`의 `open_hint`로 에이전트 터미널 탭을 연다. `focus:true`면 포커스까지, worker면 탭만 만들고 키보드 포커스와 보이는 탭은 그대로. `POD_APP_AUTO_OPEN=0`으로 끈다.

CLI: `pod task new <repo> [name] [--branch B] [--brief T | --brief-file F|-] [--setup run|skip|inherit] [--wait-setup] [--no-focus]`, `pod task archive|unarchive|resume|cleanup|suggest-name`, `pod repo config|trust <repo> <hash> [--revoke]|set [--setup S] [--archive S] [--worktrees-root D] [--clear-personal]`. `pod task show`에 setup·brief·session 줄.

남은 것: 정리 화면 UI(S7), 보호 단계의 "고정"·"열린 편집기 변경"(데몬이 모름), 워커 배지, 끝난 워커 10분 자동 정리·`[archive] on_release`(S5), sparse-checkout(S8), `handoff = paste`.


## 9. 로컬 폴더 작업 (2026-11-25)

Git 없이 기존 폴더에서 작업한다. Git 설치, `git init`, 저장소 등록, 브랜치와
worktree 생성이 필요 없다. 폴더 안에 `.git`이 있어도 로컬 모드에서는 Git을
호출하거나 변경하지 않는다.

### 앱 사용

1. 등록한 것이 없는 첫 화면에서 **기존 폴더 열기**를 누르거나, 명령 팔레트의
   **기존 폴더 열기** 또는 **Ctrl+N → 로컬 폴더**를 선택한다. 등록한 Git 저장소가
   없으면 Ctrl+N도 **로컬 폴더** 탭에서 열리고, 저장소가 있으면 기존처럼 **Git 작업**
   탭에서 열린다. 탭 아래 안내가 두 방식의 차이(폴더를 그대로 사용 / 저장소에서 별도
   브랜치·worktree 생성)를 설명한다.
2. **찾아보기…**로 기존 폴더를 선택하거나 절대 경로를 입력한다.
3. 작업명을 비우면 폴더 이름(작업명 규칙에 맞게 바꾼 값)을 사용한다. 셸/Claude/Codex를
   선택하고 마지막 버튼(**만들고 셸 열기**, **만들고 Claude 시작**, **만들고 Codex 시작**)
   또는 Enter를 누른다. 기본은 셸이며 공급자 에이전트는 사용자가 고를 때만 시작한다.
   폴더를 선택한 뒤에는 경로 입력란으로 포커스가 돌아온다.
4. 작업 목록의 **작업명 · 로컬 폴더**에서 터미널을 선택한다. 작업의 메뉴에서
   **파일 열기**, **셸 터미널 추가**, **작업 다시 열기**, **작업 상세**, **작업 삭제…**를
   사용한다. Git diff가 없는 로컬 작업의 메뉴에는 **변경 사항 리뷰**를 표시하지 않는다.
   재열기는 실행 중인 터미널을 표시하고, 없으면 기록된 에이전트를 다시 시작한다.

첫 화면의 **Git 저장소 등록**(팔레트 **저장소 열기**)은 Git 체크아웃을 등록하는
기존 흐름이다. 대화상자는 Git 전용임을 먼저 알리고 **찾아보기…**와 경로 입력을
제공한다. 등록이 거절되면(예: Git 저장소가 아닌 폴더) 오류와 함께 **이 폴더를 그대로
열기**를 표시하고, 누르면 같은 경로를 채운 로컬 폴더 탭을 연다. 새 작업의 **저장소
추가** 경로가 거절될 때도 **로컬 폴더로 그대로 사용**을 표시한다. 어느 경우에도 앱이
스스로 Git 초기화, 저장소 등록 재시도, Git 작업 생성으로 바꾸지 않는다.

연결된 podd가 같은 프로토콜 번호의 이전 빌드라 `task.createLocal`이 없으면, 앱은
연결·재연결마다 메서드 이름으로 기능을 확인한다(빈 매개변수 `{}`라 데몬이 매개변수
해석에서 거절하며 작업·폴더·Git을 바꾸지 않는다). 이때 로컬 폴더 탭은 업데이트와
podd 재시작이 필요하다는 안내를 표시하고 만들기를 끈다. 확인 뒤에 `METHOD_NOT_FOUND`가
돌아와도 같은 안내를 표시하고 탭을 끈다. Git 작업으로 대체하거나 설치된 podd를
자동으로 종료하지 않는다.

지정한 폴더가 작업의 루트이자 기본 터미널 cwd이다. 에디터 파일 접근·저장에는
기존 경로 경계와 충돌 검증이 적용된다. 추가 터미널도 같은 작업 id에 연결된다.
데몬 재시작 후 레지스트리와 holder의 id로 다시 연결하며, 폴더가 사라져도 작업
등록은 남는다. 접근 불가·잘못된 경로는 생성/재열기/추가 터미널에서 오류로 표시한다.

### CLI와 API

```powershell
pod task new --local "C:\Users\me\Notes" notes --agent shell
pod task new --local . scratch --agent codex
pod task ls
pod task show @local/notes
pod run --task @local/notes -- powershell -NoLogo
pod task resume @local/notes
pod task rm @local/notes --force --delete-branch
```

`pod task new --local PATH NAME`의 NAME은 필수이며 기존 작업명 규칙을 따른다.
CLI는 상대 경로를 호출자 cwd에서 절대 경로로 변환한다. `--machine`과의 조합은 지원하지 않는다. 로컬 작업명은 대소문자를
무시하고 중복을 거절한다. Git 작업과 같은 이름은 허용하지만 이름만으로 조회할 때
모호하면 전체 id를 사용한다. 같은 폴더에 서로 다른 이름의 작업은 만들 수 있다.

API는 별도 **`task.createLocal`** 메서드다. 예:

```json
{"path":"C:\\Users\\me\\Notes","name":"notes","agent":"shell"}
```

필수 필드는 절대 `path`, `name`이며, 선택 필드는 `agent`, `prompt`,
`parent_terminal`, `cols`, `rows`, `open_hint`이다. agent/프롬프트/실행 명령 검증과
Codex 실행 시 신뢰 검사는 기존 작업과 같다. 로컬 폴더의 `.pod/config.toml` 설정·
setup·archive 스크립트는 실행하지 않는다. `base`, `branch`, `brief`, `setup` 등
지원하지 않는 필드는 API에서 거절하고 CLI에서도 Git 전용 옵션과의 조합을 거절한다.
워커 전용 endpoint의 허용 목록은 확장하지 않는다.

`task.createLocal`은 v22에 추가되는 선택 기능으로 `pod server schema`에서 확인한다.
구형 데몬은 `METHOD_NOT_FOUND`로 실패하며 Git 작업으로 대체하지 않는다.
기존 `task.create` 요청과 Git 응답은 그대로 유지한다. 저장 레코드와 `TaskInfo`에
선택 필드 `kind: "local"`을 추가하며, 필드가 없으면 기존 Git 작업으로 읽는다.
Git 작업은 `kind`를 직렬화하지 않는다. 로컬 id는 `@local/NAME`, `repo`는
실제 저장소와 충돌할 수 없는 예약 표기 `@local`, `worktree`는 지정 폴더 경로다.
`branch`, `base`, `base_commit`은 빈 문자열이며 정상 로컬 작업에는 `git`이 없다.
구형 클라이언트도 기존 필드를 읽을 수 있으나 로컬 전용 UI는 새 앱이 필요하다.

### 제거와 Git 기능

앱의 **작업 삭제…**(작업 상세, 작업 메뉴)는 항상 확인 창을 먼저 연다. 확인 창은
종료할 실행 중 터미널, 원본 폴더의 처리(로컬: 등록만 제거하고 보존, Git: worktree
폴더 삭제와 브랜치 유지·삭제 선택), 편집기의 저장하지 않은 파일을 표시한다.
**작업 유지**는 아무 요청도 보내지 않아 작업·터미널·파일·편집 내용이 그대로 남는다.
저장하지 않은 파일이 있으면 확인 버튼이 **저장하지 않고 삭제**가 되며, 이 버튼을 누를
때만 그 편집을 버린다. 편집을 버릴 권한은 그 삭제 요청 한 번에만 유효하다. 데몬이 미리
거절하거나 오류·연결 끊김으로 끝나면 즉시 회수하고, **그래도 삭제**는 같은 선택으로 새
요청 한 번을 보내며 취소는 아무 권한도 남기지 않는다. 따라서 나중에 관련 없는
`task.removing`(예: `pod task remove`)이 오면 편집은 평소처럼 저장된다. Git 작업에서 데몬이 dirty·unpushed로 거절하면 기존의 **그래도
삭제** 확인과 브랜치 삭제 선택을 그대로 사용한다.

로컬 작업 제거는 등록과 연결된 터미널만 제거한다. **원본 폴더·파일은 삭제하지
않으며 Git도 수정하지 않는다.** `force`와 `delete_branch`를 함께 전달하거나
생성 실패를 롤백해도 동일하다. 제거 응답의 `worktree_removed`, `branch_deleted`는
항상 false다. 등록 저장 실패 시 성공을 반환하지 않으며 생성한 터미널을 정리한다.

`task.diff`, 리뷰 댓글·전달, `review.diff`, `review.blob`, `task.pr.*`는 로컬 작업에 명확한
`INVALID_PARAMS` 오류를 반환한다. 앱의 리뷰 열기는 미지원 안내를 표시하고 상세
창에서 브랜치 삭제 선택은 숨긴다. `task.touch`는 Git 없이 파일 변경 알림을 보낸다.
로컬 작업을 오케스트레이션·원격 프로젝트로 확장하지 않는다.

### 프로젝트 열기와 작업 삭제 개선 (2026-11-26)

[첫 사용 흐름 검증](27-feature-validation-results.md#2026-11-26-첫-사용-흐름-windows-ui-검증)에서
일반 폴더를 가진 사용자가 첫 화면의 **저장소 열기**에서 Git 전용 거절을 받고 다른 경로
안내가 없었으며, **작업 삭제…**가 확인 없이 바로 삭제했다.

- **사용자가 하려는 일**: 처음 쓰는 사람은 이미 가진 폴더를 열어 셸이나 에이전트로
  작업하고, 기존 사용자는 Git 저장소를 등록해 작업마다 worktree를 만든다. 작업을 지울 때는
  무엇이 종료되고 무엇이 남는지 확인한 뒤 결정한다.
- **함께 기대할 동작과 판단**: 폴더 선택기와 경로 입력 둘 다(포함), 폴더 이름으로 작업명
  채우기(포함), 마지막 버튼이 시작할 프로그램을 말하기(포함), Git 등록 실패 후 같은 경로로
  로컬 흐름 복구(포함), 로컬 작업 메뉴에서 Git 전용 리뷰 숨김과 삭제 항목 추가(포함),
  이전 podd 안내(포함). 기존 팔레트 **저장소 열기**, Ctrl+N, Git 작업의 dirty/unpushed
  거절과 브랜치 삭제 선택은 유지한다.
- **보류**: dense 등 다른 레이아웃의 빈 화면 버튼(해당 레이아웃은 시작 버튼이 원래 없고
  사이드바·팔레트로 진입한다), podd 자체의 업데이트·재시작 버튼(설치 경로와 실행 중
  터미널 보호가 필요해 설치 흐름에서 다룬다), 폴더를 Git 저장소로 바꾸는 기능(사용자 파일
  변경이라 범위 밖).

수용 기준과 실제 진입점 시험(`crates/pod-app/src/workspace/task_entry_qa.rs`, 실제 창·스크립트 데몬):

| 기준 | 시험 |
|---|---|
| 첫 화면에 기존 폴더 열기와 Git 저장소 등록이 따로 보이고, 기존 폴더는 `task.createLocal`만 보내며 셸을 연다 | `first_screen_opens_an_existing_folder_as_is` |
| 저장소가 없으면 Ctrl+N이 로컬 폴더 탭, 저장소가 있으면 Git 탭 | `ctrl_n_with_nothing_registered_starts_on_the_folder_tab` |
| Git 등록 거절 후 같은 경로로 로컬 흐름 복구, Git 재시도 없음 | `a_refused_git_registration_recovers_to_the_folder_flow` |
| 작업 삭제…는 확인 창을 열고 취소 시 요청·편집 폐기 표시가 없으며 확인해야 삭제 | `removing_a_task_asks_first_and_cancel_changes_nothing` |
| 이전 podd(능력 없음·`METHOD_NOT_FOUND`)는 안내하고 Git으로 대체하지 않음 | `an_older_podd_without_create_local_is_explained_not_bypassed`, `source::wire_tests::connect_probes_create_local_by_name_without_side_effects` |
| 폴더 이름·요청 구성·삭제 문구 | `workspace::task_entry::tests` |
| 편집 폐기 권한은 삭제 요청 한 번에만 유효: 사전 거절(`TASK_DIRTY` 후 그래도 삭제 취소, 일반 오류) 뒤 관련 없는 `task.removing`은 편집을 저장, 그래도 삭제는 그 요청에만 폐기 적용 | `a_refused_removal_does_not_leave_permission_to_discard_edits`, `remove_anyway_carries_the_discard_choice_for_that_attempt_only` |

**2026-11-26 실행 결과 — `Linejin/fix-ui-project-entry`(기준 `development @ 057c36b`)**

Windows 네이티브 debug 빌드, 작업 트리 전용 `target`. 의존성 추가 없음, Smart App Control 차단 없음.

| 실행 명령 | 결과 |
|---|---|
| `cargo test --locked -p pod-app --bin pod-app -- task_entry wire_tests strings::tests empty_workspace --test-threads=1` | 새 시험 14개(위 표)와 wire golden 통과. 문자열 고정값 1개 실패는 의도한 문구 변경이며 고정값을 갱신했다 |
| `cargo test --locked -p pod-app` (3회) | 2회 547 통과·5 ignored. 1회는 `native_qa::layout_contract::seven_modes_cycle_keeps_panels_dock_focus_requests_and_state`가 전체 병렬 실행에서 dock 너비 1192/1172 차이로 실패했고, 단독 3회는 통과했다. 간헐 실패로 기록한다 |
| `cargo clippy --locked -p pod-app --all-targets -- -D warnings` | 통과 |
| `cargo fmt -p pod-app --check`, `git diff --check` | 통과 |
| `powershell -NoProfile -File tools/check-docs.ps1` | 통과 |

미실행: 실제 창(설치 앱)과 실제 podd를 쓰는 수동 확인, 이전 podd 바이너리와의 실제 연결, 시스템 폴더 선택기 조작, 100%/150% 배율 화면 증거. 위 GPUI 시험은 실제 앱 창 코드를 headless로 그리고 스크립트 데몬에 연결한다. `task.createLocal` 확인 요청이 데몬 상태를 바꾸지 않는 근거는 podd가 매개변수를 먼저 해석하는 구조(`server/rpc/domains.rs`)와 `{}` 해석 실패 시험이며, 실제 podd 통합 시험은 추가하지 않았다.

### 검증 계획과 기록

기준: `improvements/stability-foundation @ 8f9509a`, Windows 네이티브 실행.
`crates/podd/tests/local_tasks.rs`는 Git 실행 파일을 없는 경로로 지정하고 공백·한글
임시 폴더에서 생성, 실제 셸 cwd, 파일 읽기, 추가 터미널, 같은 이름의 동시 생성,
데몬 재시작 복원, 보관/재열기, 경로 소실, 실행 및 저장 실패, 제거 후 원본 보존을
검사한다. 기존 `tasks`, `protocol_wire`, `protocol_compat` 테스트로 Git 경로와 이전
레코드·클라이언트 형식 호환성을 확인한다. 실행 결과와 앱 화면 증거는 같은 절에
기록하며, 중앙 실행·로드맵 문서는 통합 담당자가 갱신한다.

**2026-11-25 실행 결과 — `improvements/local-folder-tasks`**

위 기준에서 시작한 이 기능 변경을 Windows 네이티브 debug 빌드로 검증했다.
의존성을 추가하지 않았으며 Smart App Control 4551 차단은 발생하지 않았다.
번들 `vendor/conpty`가 없는 환경이므로 실제 터미널은 Windows inbox ConPTY를 사용했다.

| 실행 명령 | 결과 |
|---|---|
| `cargo check -p podd -p pod-cli -p pod-app --all-targets` | 통과 |
| `cargo build -p podd --bins --example fake-agent -p pod-hook -p pod-cli --bin pod --bin pod-hook` | 통과, 실제 데몬·holder·테스트 도우미 빌드 |
| `cargo build -p pod-app` | 통과, 실제 앱 UI 실행 |
| `cargo test -p podd --test local_tasks --test tasks --test protocol_wire --test protocol_compat --test sessions --no-fail-fast -- --test-threads=2` | local_tasks 4, tasks 3, protocol_wire 11, protocol_compat 12, sessions 5 통과. 수동 golden 생성용 테스트 1개는 의도된 ignored |
| `cargo test -p pod-app --bin pod-app local_ -- --test-threads=1` | 2 통과: 로컬 작업 매핑, 구형 데몬에 Git 생성 fallback 없음 |
| `cargo test -p pod-app --bin pod-app source::wire_tests -- --test-threads=1` | 3 통과, 기존 wire golden 유지 |
| `cargo test -p pod-app --bin pod-app strings::tests -- --test-threads=1` | 5 통과 |
| `cargo test -p pod-app --bin pod-app native_qa::keyboard -- --test-threads=1` | 5 통과, 기존 키보드·Enter·포커스 흐름 |
| `cargo test -p pod-cli --bin pod args::tests -- --test-threads=2` | 10 통과, 로컬 이름 필수·Git/원격 옵션 충돌 포함 |
| `cargo test -p podd --lib server::rpc::worker -- --test-threads=2` | 1 통과, 로컬 생성도 worker endpoint에서 거절 |
| `cargo clippy -p podd -p pod-protocol -p pod-cli -p pod-app --all-targets -- -D warnings` | 통과 |
| `cargo fmt -p podd -p pod-protocol -p pod-cli -p pod-app --check` | 통과 |
| `git diff --check` | 통과 |
| `powershell -NoProfile -File tools/check-docs.ps1` | 통과 |

통합 테스트는 실제 셸과 데몬을 사용했다. Git 실행 경로를 없는 파일로 설정한
폴더 수명주기 외에, 기존 Git 저장소에 Git 작업과 로컬 작업을 동시에 만들고 로컬
작업을 force/delete_branch로 제거해도 HEAD·원본 파일·기존 Git 작업이 남는 것을
확인했다. 생성·추가 터미널·재개·제거 시 registry 원자적 교체 실패를 주입해
실패가 성공으로 보고되지 않고 신규 터미널이 남지 않는 것도 확인했다.

**실제 앱 확인**

설정·사용량 경로와 `pod-local-folder-qa` pipe/state를 격리하고 `POD_GIT`를 존재하지
않는 실행 파일로 지정했다. 기본 Git 모드, 로컬 모드 전환, Windows 폴더 선택기,
선택 후 입력 포커스, 작업명 입력 후 Enter 생성, 독립 작업 선택, 파일 트리에서
`original.txt` 열기, 메뉴의 셸 추가, 보관 후 **작업 다시 열기**, 작업 상세/제거를
확인했다. 앱이 연결된 상태에서 `pod --pipe pod-local-folder-qa server stop` 후 같은
state/holder로 데몬을 다시 실행해 기존 t1/t2의 id·PID·holder PID·cwd가 유지됐고,
재연결된 앱에서 후속 명령 출력이 보였다.

라이트 테마에서는 Git 저장소 바깥 `%TEMP%/pod-local-ui-*` 폴더를 경로로 지정해
생성하고 cwd를 확인했다. 앱 제거와 CLI
`pod --pipe pod-local-folder-qa task rm @local/light-notes --force --delete-branch`
후 각각 원본 바이트가 보존되고 `.git`이 생기지 않았다. 없는 경로를 제출했을 때
다이얼로그에 오류가 남고 task 목록은 비어 있었다. 테스트 앱과 데몬은 검증 후
종료했으며 원본 폴더는 보존했다.

화면 증거:

- [Git 기본 모드](../crates/pod-app/qa/local-folder-tasks/new-git-dark.png)
- [로컬 모드·다크](../crates/pod-app/qa/local-folder-tasks/new-local-dark.png),
  [로컬 모드·라이트](../crates/pod-app/qa/local-folder-tasks/new-local-light.png)
- [원본 파일 열기](../crates/pod-app/qa/local-folder-tasks/editor-dark.png),
  [추가 터미널 cwd](../crates/pod-app/qa/local-folder-tasks/extra-terminal-dark.png)
- [데몬 재시작 후 같은 셸에서 출력](../crates/pod-app/qa/local-folder-tasks/reconnected-dark.png)
  — 좌하단 경고는 재시작 시 기록된 알림이며 하단 연결 상태와 새 출력으로 복원을 확인했다.
- [로컬 작업 상세·파일 보존 안내](../crates/pod-app/qa/local-folder-tasks/details-dark.png),
  [없는 폴더 오류](../crates/pod-app/qa/local-folder-tasks/missing-folder-dark.png)

미검증 범위: 실제 Claude/Codex 계정으로 유료 에이전트 대화, ACL을 바꿔 접근을
거부한 폴더, release/설치 번들 및 번들 ConPTY, 모든 DPI 조합(100%/150%)은 별도
검증하지 않았다. 경로 소실·일반 파일 경로·읽기 검사와 에이전트 실행/명령 검증의
기존 경로는 위 테스트로 확인했다. 중앙 문서 `docs/25-improvement-execution.md`,
`docs/26-feature-validation.md`, `docs/27-feature-validation-results.md`에는 통합
담당자가 이 절의 결과와 최종 커밋을 반영한다.
