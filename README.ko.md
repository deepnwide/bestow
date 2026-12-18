<div align="center">

# bestow — 하사하노라

**AI 에이전트가 비밀을 보지 않고 쓰게 합니다.**

비밀은 팝업에 한 번 입력합니다. 값은 파이프를 타고 그 값이 필요한 명령에게만 갑니다.<br>
채팅에도, 파일에도, 모델의 컨텍스트에도 남지 않습니다.

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

[English](README.md) · 한국어 · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

<img src="docs/img/popup.png" width="520" alt="bestow 팝업: 에이전트가 비밀 값을 요청하고, 값을 받을 명령이 그대로 보인다">

</div>

---

## 왜 필요한가

Claude Code, Codex 같은 코딩 에이전트는 토큰과 비밀번호를 자주 필요로 합니다. 흔히 쓰는 우회 방법은 모두 값이 샙니다.

| 흔한 방법 | 비밀이 남는 곳 |
|---|---|
| 채팅에 키를 붙여넣기 | 모델 컨텍스트, 대화 기록, 로그 |
| "키는 `~/secrets.txt`에 있어" | 에이전트가 `cat`하는 순간 결국 컨텍스트로 들어감 |
| `export API_KEY=…` | 셸 기록, `env`, 에이전트 컨텍스트 |

`bestow`의 규칙은 하나입니다. **에이전트에게는 파이프만 주고, 값은 주지 않습니다.**

## 동작 방식

```bash
bestow github-token | gh auth login --with-token
```

```mermaid
sequenceDiagram
    participant A as AI 에이전트
    participant B as bestow
    participant U as 사용자 (팝업)
    participant C as gh auth login
    A->>B: bestow github-token | gh …
    B->>B: stdout이 파이프인가? 전체 명령줄 읽기
    B->>U: "에이전트가 비밀 값을 요청합니다" + 실행될 명령
    U-->>B: 토큰 입력 (가려짐)
    B->>C: 파이프로만 토큰 전달
    C-->>A: "Logged in" (토큰 없음)
```

1. `bestow`는 stdout이 **파이프**일 때만 동작합니다. 에이전트가 단독으로 실행하면 출력이 파일로 캡처되어 값이 컨텍스트에 들어가므로, 이 경우는 거부합니다.
2. 부모 셸의 명령줄을 읽어 **파이프라인 전체**를 팝업에 보여줍니다. 누가 비밀을 받는지 정확히 확인할 수 있습니다.
3. 가려진 입력칸에 값을 입력하면 파이프로만 쓰이고, 화면에는 출력되지 않습니다.

### 위험한 명령은 먼저 경고합니다

값이 화면에 보이게 되는 경우, 예를 들어 `cat`, `tee`, `base64`로 넘기거나 `$(…)`로 받는 경우에는 입력창 **전에** 경고창이 뜹니다. 기본 버튼은 **거부**입니다.

<img src="docs/img/popup-warning.png" width="300" alt="경고: 받는 명령 'cat'은 값을 출력할 수 있습니다">

### sudo, git, ssh 비밀번호: `bestow-askpass`

`sudo`, `git`, `ssh`는 stdin이 아니라 터미널에서 비밀번호를 묻습니다. 대신 모두 *askpass* 프로그램을 지정할 수 있으므로, 그 자리에 `bestow-askpass`를 넣습니다.

```bash
SUDO_ASKPASS="$(command -v bestow-askpass)" sudo -A brew services restart postgresql
GIT_ASKPASS="$(command -v bestow-askpass)" git push
SSH_ASKPASS="$(command -v bestow-askpass)" SSH_ASKPASS_REQUIRE=force ssh host uptime
```

<img src="docs/img/askpass-sudo.png" width="520" alt="sudo 요청 팝업, 실행될 명령 표시">

- 비밀번호는 `sudo` / `git` / `ssh`에게만 전달됩니다.
- git이 아이디와 비밀번호를 둘 다 물으면 팝업이 두 번 뜹니다. 아이디 칸은 가리지 않습니다.
- 셸에서 `bestow-askpass`를 직접 실행하면 거부합니다. sudo/ssh/git이 아닌 프로그램이 부르면 경고창을 먼저 띄웁니다.

## 설치

### 가장 빠른 방법: 에이전트에게 맡기기

Claude Code, Codex, Gemini CLI 등 코딩 에이전트에게 아래 한 줄을 붙여넣으세요.

```text
Install bestow by following https://raw.githubusercontent.com/deepnwide/bestow/main/INSTALL.md
```

에이전트가 Rust가 있는지 확인하고, 실행 파일을 설치하고, 자기 스킬 폴더에 스킬을 넣은 뒤, 사용자와 함께 시험 팝업을 띄웁니다. 에이전트가 따르는 단계는 [INSTALL.md](INSTALL.md)에서 볼 수 있습니다.

### 직접 설치

> **요구 사항:** macOS, Rust 1.85 이상 (`brew install rustup && rustup default stable`)

**1. 실행 파일 설치**

```bash
cargo install --git https://github.com/deepnwide/bestow --locked
command -v bestow bestow-askpass   # 둘 다 나와야 합니다 (~/.cargo/bin)
```

**2. 에이전트에게 알려주기 (스킬)**

스킬은 에이전트에게 `bestow`를 언제, 어떻게 쓰는지 알려줍니다. 평소에는 짧은 설명만 로드되고, 필요할 때 본문을 읽습니다. 쓰는 에이전트에 맞는 줄을 실행하세요.

```bash
# Claude Code
mkdir -p ~/.claude/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.claude/skills/bestow/SKILL.md

# Codex, Gemini CLI, Antigravity, GitHub Copilot, OpenCode, Cursor, Windsurf, Amp
mkdir -p ~/.agents/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.agents/skills/bestow/SKILL.md
```

<details>
<summary>에이전트별 스킬 폴더 (각 제공사 문서 기준)</summary>

| 에이전트 | 사용자 전체 | 프로젝트 |
|---|---|---|
| Claude Code | `~/.claude/skills/` | `.claude/skills/` |
| OpenAI Codex | `~/.agents/skills/` | `.agents/skills/` |
| Gemini CLI | `~/.gemini/skills/` 또는 `~/.agents/skills/` | `.gemini/skills/` 또는 `.agents/skills/` |
| Antigravity | `~/.gemini/config/skills/` 또는 `~/.agents/skills/` | `.agents/skills/` |
| GitHub Copilot | `~/.copilot/skills/` 또는 `~/.agents/skills/` | `.github/skills/`, `.agents/skills/` |
| OpenCode | `~/.config/opencode/skills/` 또는 `~/.agents/skills/` | `.opencode/skills/`, `.agents/skills/` |
| Cursor | `~/.cursor/skills/` 또는 `~/.agents/skills/` | `.cursor/skills/`, `.agents/skills/` |
| Windsurf | `~/.agents/skills/` | `.agents/skills/` |
| Amp | `~/.config/amp/skills/` 또는 `~/.agents/skills/` | `.agents/skills/` |

</details>

그 밖의 에이전트는 [`skills/bestow/SKILL.md`](skills/bestow/SKILL.md) 내용을 지침 파일(예: `AGENTS.md`)에 붙여넣으세요.

**3. 시험해 보기**

```bash
bestow demo | wc -c
```

팝업에 아무 값이나 입력하면 글자 수만 출력됩니다.

## 사용법

| 받는 명령이 비밀을 읽는 곳 | 형태 |
|---|---|
| stdin | `bestow <id> \| <명령> --password-stdin` |
| 파일 경로 | `<명령> --password-file <(bestow <id>)` |
| 터미널 프롬프트 (sudo, git, ssh) | `SUDO_ASKPASS=… sudo -A …` (위 참고) |

옵션:

| 옵션 | 뜻 |
|---|---|
| `--newline` | 끝에 `\n`을 붙입니다 (한 줄 단위로 읽는 명령용) |
| `BESTOW_LANG=en\|ko\|ja\|zh` | 팝업 언어를 고정합니다 (기본값: macOS 언어) |

stdin으로 받는 대표적인 일회성 설정:

```bash
bestow github-token | gh auth login --with-token
bestow ghcr-token   | docker login ghcr.io -u USER --password-stdin
```

### Provider: 다른 곳에서 입력받기

기본으로는 macOS 팝업에서 값을 입력합니다. *provider*는 그 대신 값을 받아오는 프로그램입니다(예: 폰에서 입력). `BESTOW_PROVIDER=/경로` 또는 `~/.config/bestow/config`의 `provider = …`로 지정합니다. 에이전트는 그대로 `bestow <id> | <명령>`을 씁니다. [provider 규약](docs/provider.md)을 참고하세요.

## 보안 모델

**bestow가 보장하는 것**

- stdout이 파이프가 아니면 값을 절대 출력하지 않습니다.
- 값을 다시 꺼내는 명령이 없습니다. bestow는 아무것도 저장하지 않습니다.
- 매번 사용자가 팝업에서 전체 명령을 보고 승인해야 합니다.

**막지 못하는 것**

- **사용자가 나쁜 명령을 승인하는 경우.** 팝업이 안전장치입니다. 꼭 읽어 주세요. 경고는 흔한 유출(`| cat`, `$(…)`)을 잡지만 모든 경우를 잡지는 못합니다.
- **받는 프로그램이 나중에 값을 다시 출력하는 경우.** 예: `gh auth token`
- **sudo/git/ssh와 이름이 같은 악성 프로그램.** `bestow-askpass`는 호출자를 이름으로 확인하고, 팝업에 호출자의 명령줄을 보여줍니다.
- **이미 같은 사용자 권한으로 실행 중이며 프로세스 메모리를 읽을 수 있는 프로그램.**

전체 위협 모델: [docs/security-model.md](docs/security-model.md). 취약점 제보는 [SECURITY.md](SECURITY.md)를 참고하세요.

## 상태와 로드맵

`bestow`는 초기 단계(v0.1)입니다. macOS와 Claude Code에서 시험했습니다.

- [x] 팝업 승인과 함께 쓰는 `bestow <id> | cmd`
- [x] `$(…)`와 출력하는 명령에 대한 경고
- [x] sudo / git / ssh용 `bestow-askpass`
- [x] 영어, 한국어, 일본어, 중국어(간체). 시스템 언어를 따름
- [ ] 환경변수로 읽는 도구용 `bestow exec <id> --env NAME -- cmd` (출력 가림 포함)
- [ ] 폰(iOS / Android)에서 종단간 암호화로 승인
- [ ] Windows, Linux
- [ ] 웹 로그인용 브라우저 확장

## 관련 프로젝트

- [psst](https://github.com/Michaelliv/psst): 에이전트용 로컬 비밀 금고입니다. 비밀을 환경변수로 주입합니다. 비밀을 저장하고 매번 승인받지는 않습니다. bestow는 아무것도 저장하지 않고 매번 묻습니다.

## 기여

이슈와 PR을 환영합니다. [CONTRIBUTING.md](CONTRIBUTING.md)를 참고하세요.

## 라이선스

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
