<div align="center">

# bestow — 비밀은 간직하고, 권한만 승인하세요.

bestow는 macOS용 오픈소스 CLI입니다. AI가 명령을 실행하면 Mac 입력창에서 받을 프로그램을 확인하고 비밀번호나 토큰을 입력하세요. bestow가 표준 입력으로 전달합니다.

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

[English](README.md) · 한국어 · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

</div>

**bestow 1.0.0 · macOS CLI**

```sh
bestow github-token | gh auth login --with-token
```

github-token은 요청을 구분하는 이름입니다. 명령에는 실제 토큰을 적지 않습니다. Mac만으로 쓸 수 있습니다. 폰을 연결하지 않으면 bestow는 외부 요청을 보내지 않습니다. 수신 명령과 별도로 설정한 입력 프로그램은 자체적으로 통신할 수 있습니다.

## macOS CLI 설치

아래 문장을 복사해 Claude Code나 Codex 등 작업 중인 AI에게 보내세요.

**공식 서명 배포판 설치 (권장)**

```text
Mac에 bestow 공식 서명 배포판을 설치해 주세요. SHA-256, Simhong 서명과 Apple 공증을 확인하세요. 배포판이 없거나 검증에 실패하면 멈춰 주세요. 기존 파일 교체, PATH 변경, 소스 빌드 전에는 물어보세요. bestow demo | wc -c 를 실행하면 제가 테스트 값을 입력할게요. 폰은 연결하지 마세요.
https://github.com/deepnwide/bestow/releases
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

<details>
<summary>소스 빌드를 맡길 때 쓸 문구</summary>

```text
Mac에 bestow를 공식 저장소의 소스에서 빌드해 설치해 주세요. 검토할 커밋을 먼저 보여주고 빌드 스크립트 실행, 의존성 설치, 기존 파일 교체, PATH 변경 전에는 물어보세요. 해당 커밋의 INSTALL.md에 따라 소스 설치 후 bestow demo | wc -c 를 실행하면 제가 테스트 값을 입력할게요. 폰은 연결하지 마세요.
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

</details>

### [릴리스 설치](https://github.com/deepnwide/bestow/releases)

bestow에서 공식 배포하는 서명된 CLI를 권장합니다.

공식 릴리스에서 Mac에 맞는 tar.gz와 SHA256SUMS를 ~/Downloads에 받으세요. 받은 태그의 소스를 확인하고 해당 폴더에서 실행하세요. vX.Y.Z를 받은 태그로 바꾸세요. 설치 도구가 SHA-256, Developer ID 서명과 Apple 공증을 확인합니다.

```sh
python3 -I scripts/install-cli.py release ~/Downloads vX.Y.Z
```

### 소스 빌드

Xcode 명령줄 도구와 최신 안정판 Rust가 필요합니다. 빌드할 커밋을 검토한 뒤 변경 사항이 없는 저장소 폴더에서 실행하세요. 직접 빌드한 파일에는 배포 서명과 공증이 없습니다. bestow를 ~/.local/bin에 설치합니다. 기존 파일은 덮어쓰지 않습니다.

```sh
python3 -I scripts/install-cli.py source
```

[INSTALL.md](INSTALL.md) · [SKILL.md](skills/bestow/SKILL.md)

```sh
export PATH="$HOME/.local/bin:$PATH"
bestow --version
bestow --help
```

### Mac에서 시험해 보기

```sh
bestow demo | wc -c
```

Mac 입력창에 abc를 입력하세요. 터미널에 바이트 수 3이 표시됩니다.

## 시크릿 갱신

기본 사용법은 `bestow <id> | 명령`입니다. AI에 원문을 직접 보내지 않고 폰이나 Mac에서 수신 프로그램과 인자를 확인한 뒤 입력합니다. 셸은 오른쪽 명령을 즉시 실행합니다. 그 명령의 출력은 AI가 볼 수 있고 거부하면 빈 입력을 받을 수 있으니, 입력값을 출력하지 않는 명령을 쓰세요.

```sh
bestow github-token | gh auth login --with-token
bestow registry | docker login --username USER --password-stdin
```

승인 전에는 실행하면 안 되는 갱신 작업에는 `--`를 쓰세요. 승인 후에만 프로그램을 실행하고 표준 출력과 오류 출력을 숨깁니다. 두 방식 모두 일반 CLI에 관리자 설정이 필요 없습니다.

아이디와 비밀번호를 함께 바꾸려면 `env-login`을 사용하세요. 폰에서 파일 경로와 두 키 이름을 확인하고 각 입력란에 값을 넣으면 한 번에 저장됩니다. 키 하나만 바꿀 때는 `env-file`을 사용하세요. 빌드 확인은 `bestow --version`으로 합니다.

```sh
bestow login -- env-login .env USERNAME PASSWORD
bestow deploy-key -- env-file .env API_KEY
bestow deploy-key -- gh secret set API_KEY --repo OWNER/REPO
bestow worker-key -- wrangler secret put API_KEY --name WORKER
bestow github-token -- gh auth login --with-token
```

## 선택 기능 · 폰에서 승인하기

자리를 비운 동안에도 명령을 확인하고 값을 입력하려면 iOS 또는 Android용 bestow 앱을 연결하세요. Mac에서만 쓸 때는 이 단계를 건너뛰세요.

컴퓨터 한 대에는 폰 한 대만 연결됩니다. 새 폰과 양쪽에서 확인을 마치면 이전 폰 연결이 해제됩니다. 교체를 취소하면 이전 연결이 유지됩니다.

```sh
bestow pair
```

Mac에서 위 명령을 실행하세요. Mac에 표시되는 개인용 QR 코드를 bestow 앱으로 스캔하고, 두 화면의 여섯 자리가 같을 때만 양쪽에서 확인하세요.

<details>
<summary>AI에게 페어링 시작 요청하기</summary>

```text
설치된 bestow의 --help에서 폰 연결 지원을 확인하고 Mac에서 bestow pair를 실행해 주세요. 제가 직접 스캔하고 두 기기에서 번호를 비교해 확인할게요. QR, 확인 번호, 비밀 값은 캡처하지 마세요.
```

</details>

## 보호 범위

bestow의 정상 출력에는 원문이 남지 않습니다. 수신 프로그램은 별도로 저장하거나 기록할 수 있습니다. .env 파일은 평문이며 나중에 읽기 권한이 있는 프로그램도 볼 수 있습니다. 로컬 도구와 래퍼 경로를 꼭 확인하세요. 작업 폴더와 CLI 로그인 상태를 유지하며 같은 계정의 악성 프로그램까지 차단하지는 않습니다.

sudo는 `bestow mac-admin -- sudo /usr/bin/명령 인자`로 실행하세요. macOS에서 `sudo -S`의 파이프 수신자를 검증할 수 없습니다. sudo가 암호를 요구할 때만 bestow가 입력을 요청합니다.

지원하는 Apple 시스템 도구의 askpass 환경 변수에는 `bestow`를 지정합니다. 호출자나 전체 명령을 확인할 수 없으면 거부합니다. 외부 입력 프로그램은 `BESTOW_PROVIDER`나 사용자 설정으로 지정합니다. 처음 사용하거나 변경된 프로그램은 Mac에서 확인합니다.

[Security](docs/security-model.md) · [Providers](docs/provider.md) · [Security reports](SECURITY.md)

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

## 관련 프로젝트

- [psst](https://github.com/Michaelliv/psst): 에이전트용 로컬 비밀 금고입니다. 비밀을 환경변수로 주입합니다. 비밀을 저장하고 매번 승인받지는 않습니다. bestow는 매번 입력을 요청하며, 파일 갱신을 지정하면 해당 파일에 저장합니다.

## 기여

이슈와 PR을 환영합니다. [CONTRIBUTING.md](CONTRIBUTING.md)를 참고하세요.

## 라이선스

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
