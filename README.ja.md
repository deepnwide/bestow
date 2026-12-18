<div align="center">

# bestow

**AI エージェントに、シークレットを見せずに使わせる。**

シークレットはポップアップに一度だけ入力します。値はパイプを通って、それを必要とするコマンドにだけ渡ります。<br>
チャットにも、ファイルにも、モデルのコンテキストにも残りません。

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

[English](README.md) · [한국어](README.ko.md) · 日本語 · [简体中文](README.zh-CN.md)

<img src="docs/img/popup.png" width="520" alt="bestow のポップアップ: エージェントがシークレットを要求し、受け取るコマンドがそのまま表示される">

</div>

---

## なぜ必要か

Claude Code や Codex などのコーディングエージェントは、トークンやパスワードを頻繁に必要とします。よくある回避策はどれも値が漏れます。

| よくあるやり方 | シークレットが残る場所 |
|---|---|
| チャットにキーを貼り付ける | モデルのコンテキスト、会話ログ、各種ログ |
| 「キーは `~/secrets.txt` にあるよ」 | エージェントが `cat` した時点でコンテキストに入る |
| `export API_KEY=…` | シェル履歴、`env`、エージェントのコンテキスト |

`bestow` のルールはひとつです。**エージェントに渡すのはパイプだけ。値は渡さない。**

## 仕組み

```bash
bestow github-token | gh auth login --with-token
```

```mermaid
sequenceDiagram
    participant A as AI エージェント
    participant B as bestow
    participant U as あなた (ポップアップ)
    participant C as gh auth login
    A->>B: bestow github-token | gh …
    B->>B: stdout はパイプ? コマンドライン全体を読む
    B->>U: 「エージェントがシークレットを要求しています」+ 実行されるコマンド
    U-->>B: トークンを入力 (マスク表示)
    B->>C: パイプでのみトークンを渡す
    C-->>A: "Logged in" (トークンなし)
```

1. `bestow` は stdout が**パイプ**のときだけ動作します。エージェントが単独で実行すると出力はファイルにキャプチャされ、値がコンテキストに入ってしまうため、その場合は拒否します。
2. 親シェルのコマンドラインを読み取り、**パイプライン全体**をポップアップに表示します。誰がシークレットを受け取るのかを正確に確認できます。
3. マスクされた入力欄に値を入力すると、パイプにだけ書き込まれ、画面には出力されません。

### 危険なコマンドには先に警告します

値が見えてしまう場合、たとえば `cat`、`tee`、`base64` に渡す、`$(…)` で受け取るといった場合は、入力欄の**前に**警告が表示されます。既定のボタンは**拒否**です。

<img src="docs/img/popup-warning.png" width="300" alt="警告: 受け取るコマンド 'cat' は値を出力する可能性があります">

### sudo、git、ssh のパスワード: `bestow-askpass`

`sudo`、`git`、`ssh` は stdin ではなくターミナルでパスワードを尋ねます。どれも *askpass* プログラムを指定できるので、そこに `bestow-askpass` を設定します。

```bash
SUDO_ASKPASS="$(command -v bestow-askpass)" sudo -A brew services restart postgresql
GIT_ASKPASS="$(command -v bestow-askpass)" git push
SSH_ASKPASS="$(command -v bestow-askpass)" SSH_ASKPASS_REQUIRE=force ssh host uptime
```

<img src="docs/img/askpass-sudo.png" width="520" alt="sudo 用の bestow-askpass ポップアップ、実行されるコマンドを表示">

- パスワードは `sudo` / `git` / `ssh` にだけ渡ります。
- git がユーザー名とパスワードの両方を尋ねる場合、ポップアップが2回表示されます。ユーザー名の欄はマスクされません。
- シェルから `bestow-askpass` を直接実行すると拒否します。sudo/ssh/git 以外のプログラムから呼ばれた場合は、先に警告を表示します。

## インストール

### いちばん速い方法: エージェントに任せる

Claude Code、Codex、Gemini CLI などのコーディングエージェントに、次の1行を貼り付けてください。

```text
Install bestow by following https://raw.githubusercontent.com/deepnwide/bestow/main/INSTALL.md
```

エージェントが Rust の有無を確認し、バイナリをインストールし、自分のスキルフォルダにスキルを置いて、あなたと一緒にテスト用のポップアップを表示します。エージェントが従う手順は [INSTALL.md](INSTALL.md) で確認できます。

### 手動インストール

> **必要なもの:** macOS、Rust 1.85 以上 (`brew install rustup && rustup default stable`)

**1. バイナリをインストール**

```bash
cargo install --git https://github.com/deepnwide/bestow --locked
command -v bestow bestow-askpass   # 両方見つかれば OK (~/.cargo/bin)
```

**2. エージェントに教える (スキル)**

スキルは、`bestow` をいつ・どう使うかをエージェントに伝えます。普段は短い説明だけが読み込まれ、必要なときに本文が読まれます。使っているエージェントに合う行を実行してください。

```bash
# Claude Code
mkdir -p ~/.claude/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.claude/skills/bestow/SKILL.md

# Codex, Gemini CLI, Antigravity, GitHub Copilot, OpenCode, Cursor, Windsurf, Amp
mkdir -p ~/.agents/skills/bestow && curl -fsSL https://raw.githubusercontent.com/deepnwide/bestow/main/skills/bestow/SKILL.md -o ~/.agents/skills/bestow/SKILL.md
```

<details>
<summary>エージェント別のスキルフォルダ (各ベンダーのドキュメントより)</summary>

| エージェント | ユーザー全体 | プロジェクト |
|---|---|---|
| Claude Code | `~/.claude/skills/` | `.claude/skills/` |
| OpenAI Codex | `~/.agents/skills/` | `.agents/skills/` |
| Gemini CLI | `~/.gemini/skills/` または `~/.agents/skills/` | `.gemini/skills/` または `.agents/skills/` |
| Antigravity | `~/.gemini/config/skills/` または `~/.agents/skills/` | `.agents/skills/` |
| GitHub Copilot | `~/.copilot/skills/` または `~/.agents/skills/` | `.github/skills/`, `.agents/skills/` |
| OpenCode | `~/.config/opencode/skills/` または `~/.agents/skills/` | `.opencode/skills/`, `.agents/skills/` |
| Cursor | `~/.cursor/skills/` または `~/.agents/skills/` | `.cursor/skills/`, `.agents/skills/` |
| Windsurf | `~/.agents/skills/` | `.agents/skills/` |
| Amp | `~/.config/amp/skills/` または `~/.agents/skills/` | `.agents/skills/` |

</details>

その他のエージェントでは、[`skills/bestow/SKILL.md`](skills/bestow/SKILL.md) の内容を指示ファイル (例: `AGENTS.md`) に貼り付けてください。

**3. 試す**

```bash
bestow demo | wc -c
```

ポップアップに何か入力すると、文字数だけが表示されます。

## 使い方

| 受け取るコマンドがシークレットを読む場所 | 形 |
|---|---|
| stdin | `bestow <id> \| <コマンド> --password-stdin` |
| ファイルパス | `<コマンド> --password-file <(bestow <id>)` |
| ターミナルのプロンプト (sudo, git, ssh) | `SUDO_ASKPASS=… sudo -A …` (上記参照) |

オプション:

| オプション | 意味 |
|---|---|
| `--newline` | 末尾に `\n` を付けます (1行単位で読むコマンド向け) |
| `BESTOW_LANG=en\|ko\|ja\|zh` | ポップアップの言語を固定します (既定: macOS の言語) |

stdin で受け取る代表的な初期設定:

```bash
bestow github-token | gh auth login --with-token
bestow ghcr-token   | docker login ghcr.io -u USER --password-stdin
```

### プロバイダー: 別の場所で入力する

既定では macOS のポップアップで値を入力します。*プロバイダー*は、その代わりに値を返すプログラムです (例: スマートフォンで入力)。`BESTOW_PROVIDER=/パス` または `~/.config/bestow/config` の `provider = …` で指定します。エージェントは引き続き `bestow <id> | <コマンド>` を使います。[プロバイダーのプロトコル](docs/provider.md)を参照してください。

## セキュリティモデル

**bestow が保証すること**

- stdout がパイプでなければ、値を決して出力しません。
- 値を取り出すコマンドはありません。bestow は何も保存しません。
- 使うたびに、コマンド全体を表示したポップアップでの承認が必要です。

**防げないこと**

- **あなたが悪いコマンドを承認した場合。** ポップアップが安全装置です。必ず読んでください。警告はよくある漏えい (`| cat`、`$(…)`) を検出しますが、すべてではありません。
- **受け取ったプログラムが後で値を出力する場合。** 例: `gh auth token`
- **sudo/git/ssh と同じ名前の悪意あるプログラム。** `bestow-askpass` は呼び出し元を名前で確認し、ポップアップに呼び出し元のコマンドラインを表示します。
- **同じユーザー権限ですでに動いていて、プロセスのメモリを読めるもの。**

脅威モデルの全体: [docs/security-model.md](docs/security-model.md)。脆弱性の報告は [SECURITY.md](SECURITY.md) を参照してください。

## ステータスとロードマップ

`bestow` は初期段階 (v0.1) です。macOS と Claude Code で検証しています。

- [x] ポップアップ承認付きの `bestow <id> | cmd`
- [x] `$(…)` と出力系コマンドへの警告
- [x] sudo / git / ssh 用の `bestow-askpass`
- [x] 英語・韓国語・日本語・簡体字中国語。システムの言語に追従
- [ ] 環境変数で読むツール向けの `bestow exec <id> --env NAME -- cmd` (出力マスク付き)
- [ ] スマートフォン (iOS / Android) からエンドツーエンド暗号化で承認
- [ ] Windows、Linux
- [ ] Web ログイン用のブラウザ拡張

## 関連プロジェクト

- [psst](https://github.com/Michaelliv/psst): エージェント向けのローカルなシークレット保管庫で、シークレットを環境変数として注入します。シークレットを保存し、使用ごとの承認はありません。bestow は何も保存せず、毎回尋ねます。

## コントリビュート

Issue と Pull Request を歓迎します。[CONTRIBUTING.md](CONTRIBUTING.md) を参照してください。

## ライセンス

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
