<div align="center">

# bestow

bestow 是一款开源 macOS 命令行工具。AI 执行命令时，在 Mac 弹窗里核对接收程序并输入密码或令牌，bestow 会通过标准输入将其传给该程序。

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · 简体中文

</div>

**bestow 1.0.0 · macOS CLI**

```sh
bestow github-token | gh auth login --with-token
```

github-token 是请求的名称。不要把令牌本身写入命令。 只用 Mac 即可。未配对时 bestow 不会发起网络请求。接收命令和自行配置的输入程序可独立联网。

## 安装 macOS CLI

复制下面的内容，发给 Claude Code、Codex 或其他编程助手。

**官方签名版（推荐）**

```text
请在 Mac 上安装 bestow 官方签名版。核对 SHA-256、Simhong 签名和 Apple 公证。找不到发布版或验证失败时请停止。替换文件、修改 PATH 或从源码构建前请先询问。运行 bestow demo | wc -c 后由我输入测试值。请勿配对手机。
https://github.com/deepnwide/bestow/releases
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

<details>
<summary>让 AI 从源码构建</summary>

```text
请从官方仓库源码构建 bestow 并安装到 Mac。先展示提交，运行构建脚本、安装依赖、覆盖文件或修改 PATH 前请先询问。按照该提交的 INSTALL.md 从源码安装，运行 bestow demo | wc -c 后我会自行输入测试值。请勿配对手机。
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

</details>

### [安装发布版](https://github.com/deepnwide/bestow/releases)

建议使用 bestow 官方发布的签名版 CLI。

将适合 Mac 芯片的 tar.gz 和 SHA256SUMS 下载到 ~/Downloads。核对下载的版本标签，在该标签对应的源码目录下运行。 将 vX.Y.Z 替换为下载的版本标签。安装工具会验证 SHA-256、Developer ID 签名和 Apple 公证。

```sh
python3 -I scripts/install-cli.py release ~/Downloads vX.Y.Z
```

### 从源码构建

需要 Xcode 命令行工具和稳定版 Rust。检查要构建的提交，在没有本地修改的源码目录运行。自行构建的程序没有分发签名和公证。 bestow 会安装到 ~/.local/bin，不会覆盖已有文件。

```sh
python3 -I scripts/install-cli.py source
```

[INSTALL.md](INSTALL.md) · [SKILL.md](skills/bestow/SKILL.md)

```sh
export PATH="$HOME/.local/bin:$PATH"
bestow --version
bestow --help
```

### 在 Mac 上试用

```sh
bestow demo | wc -c
```

在 Mac 弹窗中输入 abc，终端应显示字节数 3。

## 更新密钥

基本用法为 `bestow <id> | 命令`。在手机或 Mac 上核对接收程序和参数后输入，无需把原文直接发给 AI。右侧命令立即启动，拒绝时会收到空输入。AI 可以看到其输出，请使用不会打印输入值的程序。

```sh
bestow github-token | gh auth login --with-token
bestow registry | docker login --username USER --password-stdin
```

需要等到批准后才执行的更新请使用 `--`。bestow 会在批准后启动程序，并丢弃标准输出和错误输出。两种方式使用普通 CLI 都无需管理员配置。

用 `env-login` 同时更新用户名和密码。请在手机上核对文件路径和两个键名，再分别填写。只更新一个键时使用 `env-file`。运行 `bestow --version` 查看构建版本。

```sh
bestow login -- env-login .env USERNAME PASSWORD
bestow deploy-key -- env-file .env API_KEY
bestow deploy-key -- gh secret set API_KEY --repo OWNER/REPO
bestow worker-key -- wrangler secret put API_KEY --name WORKER
bestow github-token -- gh auth login --with-token
```

## 手机批准（可选）

离开 Mac 时也想确认命令并输入内容，可以配对 iOS 或 Android 版 bestow。只在 Mac 上使用时请跳过这一步。

每台电脑只能配对一部手机。双端确认新手机后会断开旧手机。取消更换会保留原连接。

```sh
bestow pair
```

在 Mac 上运行上述命令，用 bestow 扫描 Mac 显示的私人配对二维码。仅在六位数字完全一致时才在两端确认。

<details>
<summary>让 AI 开始配对</summary>

```text
请先用 bestow --help 检查已安装的 CLI 是否支持手机配对，再在 Mac 上运行 bestow pair。我会自行扫码并在两台设备上核对号码。不要记录二维码、验证码或密钥。
```

</details>

## 保护范围

正常输出不包含原文。接收程序仍可能自行保存或记录密钥。.env 为明文，有读取权限的程序日后可以读取。请仔细核对本地工具的路径。当前工作目录和登录状态会保留。无法防范同一账户下的恶意程序。

请使用 `bestow mac-admin -- sudo /usr/bin/命令 参数`。macOS 无法验证 `sudo -S` 的管道接收方。只有 sudo 要求密码时，bestow 才会请求输入。

可为受支持的 Apple 系统程序设置 `bestow`。无法验证调用者或完整命令时会拒绝请求。可用 `BESTOW_PROVIDER` 或用户配置指定外部输入程序。首次使用或程序变更时须在 Mac 上确认。

[Security](docs/security-model.md) · [Providers](docs/provider.md) · [Security reports](SECURITY.md)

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

## 相关项目

- [psst](https://github.com/Michaelliv/psst)：面向代理的本地密钥库，以环境变量方式注入密钥。它会存储密钥，每次使用无需批准。bestow 每次都会请求输入，并可按明确要求更新指定文件。

## 参与贡献

欢迎提交 Issue 和 Pull Request。请参阅 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
