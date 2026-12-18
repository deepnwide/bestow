<div align="center">

# bestow

**让 AI 代理使用你的密钥，却永远看不到它。**

密钥只需在弹窗中输入一次，值会通过管道直接交给需要它的命令。<br>
不进入聊天，不写入文件，也不进入模型的上下文。

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · 简体中文

<img src="docs/img/popup.png" width="520" alt="bestow 弹窗：代理正在请求密钥，并显示将接收它的完整命令">

</div>

---

## 为什么需要它

Claude Code、Codex 等编程代理经常需要令牌和密码。常见的变通做法都会泄露：

| 常见做法 | 密钥最终所在之处 |
|---|---|
| 把密钥粘贴到聊天里 | 模型上下文、对话记录、日志 |
| “密钥在 `~/secrets.txt` 里” | 代理一 `cat`，它还是进了上下文 |
| `export API_KEY=…` | shell 历史、`env`、代理的上下文 |

`bestow` 只有一条规则：**给代理的是管道，而不是值。**

## 工作原理

```bash
bestow github-token | gh auth login --with-token
```

```mermaid
sequenceDiagram
    participant A as AI 代理
    participant B as bestow
    participant U as 你 (弹窗)
    participant C as gh auth login
    A->>B: bestow github-token | gh …
    B->>B: stdout 是管道吗？读取完整命令行
    B->>U: “代理正在请求一个密钥” + 将要执行的命令
    U-->>B: 输入令牌 (已遮蔽)
    B->>C: 仅通过管道传递令牌
    C-->>A: "Logged in" (不含令牌)
```

1. 只有当 stdout 是**管道**时，`bestow` 才会运行。代理单独运行它时，输出会被捕获到文件中，值就会进入上下文，因此会被拒绝。
2. 它读取父 shell 的命令行，并在弹窗中显示**整条管道命令**，让你清楚看到谁会收到密钥。
3. 你在遮蔽的输入框中输入值，它只会写入管道，不会打印出来。

### 危险命令会先发出警告

如果值可能被显示出来，例如传给 `cat`、`tee`、`base64`，或用 `$(…)` 捕获，会在输入框**之前**先弹出警告。默认按钮是**拒绝**。

<img src="docs/img/popup-warning.png" width="300" alt="警告：接收命令 'cat' 可能会打印该值">

### sudo、git、ssh 密码：`bestow-askpass`

`sudo`、`git`、`ssh` 在终端中询问密码，而不是从 stdin 读取。它们都支持 *askpass* 程序，把它指向 `bestow-askpass` 即可：

```bash
SUDO_ASKPASS="$(command -v bestow-askpass)" sudo -A brew services restart postgresql
GIT_ASKPASS="$(command -v bestow-askpass)" git push
SSH_ASKPASS="$(command -v bestow-askpass)" SSH_ASKPASS_REQUIRE=force ssh host uptime
```

<img src="docs/img/askpass-sudo.png" width="520" alt="用于 sudo 的 bestow-askpass 弹窗，显示将要执行的命令">

- 密码只会交给 `sudo` / `git` / `ssh`。
- 如果 git 同时询问用户名和密码，会出现两个弹窗。用户名输入框不遮蔽。
- 直接在 shell 中运行 `bestow-askpass` 会被拒绝。如果调用方不是 sudo/ssh/git，会先显示警告。

## 安装

### 最快的方式：交给你的代理

把下面这一行粘贴给 Claude Code、Codex、Gemini CLI 或其他编程代理：

```text
Install bestow by following https://raw.githubusercontent.com/deepnwide/bestow/main/INSTALL.md
```

代理会检查 Rust、安装可执行文件、把技能放进它自己的技能目录，并和你一起弹出测试弹窗。代理遵循的步骤见 [INSTALL.md](INSTALL.md)。

### 手动安装

> **要求：** macOS，Rust 1.85 及以上 (`brew install rustup && rustup default stable`)

**1. 安装可执行文件**

```bash
cargo install --git https://github.com/deepnwide/bestow --locked
command -v bestow bestow-askpass   # 两个都应能找到 (~/.cargo/bin)
```

**2. 告诉你的代理 (技能)**

技能会告诉代理何时、如何使用 `bestow`。平时只加载简短描述，需要时才读取正文。选择与你的代理对应的那一行：

```bash
# Claude Code
mkdir -p ~/.claude/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.claude/skills/bestow/SKILL.md

# Codex, Gemini CLI, Antigravity, GitHub Copilot, OpenCode, Cursor, Windsurf, Amp
mkdir -p ~/.agents/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.agents/skills/bestow/SKILL.md
```

<details>
<summary>各代理的技能目录 (来自各厂商文档)</summary>

| 代理 | 用户级 | 项目级 |
|---|---|---|
| Claude Code | `~/.claude/skills/` | `.claude/skills/` |
| OpenAI Codex | `~/.agents/skills/` | `.agents/skills/` |
| Gemini CLI | `~/.gemini/skills/` 或 `~/.agents/skills/` | `.gemini/skills/` 或 `.agents/skills/` |
| Antigravity | `~/.gemini/config/skills/` 或 `~/.agents/skills/` | `.agents/skills/` |
| GitHub Copilot | `~/.copilot/skills/` 或 `~/.agents/skills/` | `.github/skills/`, `.agents/skills/` |
| OpenCode | `~/.config/opencode/skills/` 或 `~/.agents/skills/` | `.opencode/skills/`, `.agents/skills/` |
| Cursor | `~/.cursor/skills/` 或 `~/.agents/skills/` | `.cursor/skills/`, `.agents/skills/` |
| Windsurf | `~/.agents/skills/` | `.agents/skills/` |
| Amp | `~/.config/amp/skills/` 或 `~/.agents/skills/` | `.agents/skills/` |

</details>

其他代理：把 [`skills/bestow/SKILL.md`](skills/bestow/SKILL.md) 的内容粘贴到它的指令文件中 (例如 `AGENTS.md`)。

**3. 试一试**

```bash
bestow demo | wc -c
```

在弹窗中随便输入些内容，你只会看到字符数。

## 用法

| 接收命令从哪里读取密钥 | 写法 |
|---|---|
| stdin | `bestow <id> \| <命令> --password-stdin` |
| 文件路径 | `<命令> --password-file <(bestow <id>)` |
| 终端提示 (sudo, git, ssh) | `SUDO_ASKPASS=… sudo -A …` (见上文) |

选项：

| 选项 | 含义 |
|---|---|
| `--newline` | 末尾追加 `\n` (适用于按行读取的命令) |
| `BESTOW_LANG=en\|ko\|ja\|zh` | 固定弹窗语言 (默认：macOS 系统语言) |

从 stdin 读取的典型一次性设置：

```bash
bestow github-token | gh auth login --with-token
bestow ghcr-token   | docker login ghcr.io -u USER --password-stdin
```

### Provider：在别处输入

默认在 macOS 弹窗中输入值。*provider* 是代替弹窗返回值的程序 (例如在手机上输入)。用 `BESTOW_PROVIDER=/路径` 或 `~/.config/bestow/config` 中的 `provider = …` 指定。代理仍然使用 `bestow <id> | <命令>`。详见 [provider 协议](docs/provider.md)。

## 安全模型

**bestow 保证的**

- 除非 stdout 是管道，否则绝不输出值。
- 没有可以读回值的命令。bestow 不存储任何东西。
- 每次使用都需要你在显示完整命令的弹窗中批准。

**无法防护的**

- **你批准了一条有问题的命令。** 弹窗就是安全检查，请认真阅读。警告能发现常见的泄露 (`| cat`、`$(…)`)，但不是全部。
- **接收程序之后再次打印该值**，例如 `gh auth token`。
- **与 sudo/git/ssh 同名的恶意程序。** `bestow-askpass` 按名称检查调用方，并在弹窗中显示调用方的命令行。
- **已经以你的用户身份运行、能读取进程内存的程序。**

完整威胁模型：[docs/security-model.md](docs/security-model.md)。如需报告漏洞，请参阅 [SECURITY.md](SECURITY.md)。

## 状态与路线图

`bestow` 处于早期阶段 (v0.1)，已在 macOS 与 Claude Code 上测试。

- [x] 带弹窗批准的 `bestow <id> | cmd`
- [x] 对 `$(…)` 和会打印的命令发出警告
- [x] 用于 sudo / git / ssh 的 `bestow-askpass`
- [x] 英语、韩语、日语、简体中文，跟随系统语言
- [ ] 面向读取环境变量的工具的 `bestow exec <id> --env NAME -- cmd` (含输出遮蔽)
- [ ] 通过手机 (iOS / Android) 端到端加密批准
- [ ] Windows 与 Linux
- [ ] 用于网页登录的浏览器扩展

## 相关项目

- [psst](https://github.com/Michaelliv/psst)：面向代理的本地密钥库，以环境变量方式注入密钥。它会存储密钥，每次使用无需批准。bestow 不存储任何东西，每次都会询问。

## 参与贡献

欢迎提交 Issue 和 Pull Request。请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
