<div align="center">

# bestow

bestow は macOS 用のオープンソース CLI です。AI がコマンドを実行したら、Mac の入力画面で送信先を確認し、パスワードやトークンを入力します。bestow が標準入力で渡します。

[![CI](https://github.com/deepnwide/bestow/actions/workflows/ci.yml/badge.svg)](https://github.com/deepnwide/bestow/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
![Platform: macOS](https://img.shields.io/badge/platform-macOS-lightgrey)
![Rust](https://img.shields.io/badge/rust-1.85%2B-orange)

[English](README.md) · [한국어](README.ko.md) · 日本語 · [简体中文](README.zh-CN.md)

</div>

**bestow 1.0.0 · macOS CLI**

```sh
bestow github-token | gh auth login --with-token
```

github-token はリクエストの名前です。トークン自体はコマンドに書きません。 Mac だけで使えます。未接続時に bestow は外部通信を行いません。受け取り側のコマンドや独自の入力プロバイダーは別途通信できます。

## macOS CLI のインストール

下の文章をコピーして Claude Code や Codex などに送ってください。

**公式署名版（推奨）**

```text
Mac に bestow の公式署名版をインストールしてください。SHA-256、Simhong の署名、Apple の公証を確認し、配布版がない場合や検証に失敗した場合は中止してください。上書き、PATH の変更、ソースからのビルドは事前に確認してください。bestow demo | wc -c を実行したら私がテスト値を入力します。スマホは接続しないでください。
https://github.com/deepnwide/bestow/releases
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

<details>
<summary>ソースからのビルドを依頼する場合</summary>

```text
公式ソースから Mac に bestow をビルドしてインストールしてください。コミットを提示し、スクリプト実行、依存関係の導入、上書き、PATH の変更は事前に確認してください。そのコミットの INSTALL.md に従い、bestow demo | wc -c を実行したら私がテスト値を入力します。スマホは接続しないでください。
https://github.com/deepnwide/bestow/blob/main/INSTALL.md
```

</details>

### [リリース版](https://github.com/deepnwide/bestow/releases)

bestow が公式に配布する署名済み CLI をおすすめします。

Mac のチップに合う tar.gz と SHA256SUMS を ~/Downloads に保存します。対応するリリースタグを確認し、そのソースのフォルダで実行します。 vX.Y.Z を取得したタグに置き換えます。SHA-256、Developer ID 署名、Apple の公証を検証します。

```sh
python3 -I scripts/install-cli.py release ~/Downloads vX.Y.Z
```

### ソースからビルド

Xcode コマンドラインツールと安定版 Rust が必要です。ビルド対象のコミットを確認し、変更のない作業ツリーで実行します。ローカルビルドには配布署名と公証がありません。 bestow を ~/.local/bin に入れます。既存ファイルは上書きしません。

```sh
python3 -I scripts/install-cli.py source
```

[INSTALL.md](INSTALL.md) · [SKILL.md](skills/bestow/SKILL.md)

```sh
export PATH="$HOME/.local/bin:$PATH"
bestow --version
bestow --help
```

### Mac で試す

```sh
bestow demo | wc -c
```

Mac の入力画面で abc を入力します。ターミナルにバイト数の 3 が表示されます。

## シークレットの更新

基本の使い方は `bestow <id> | コマンド` です。AI に直接値を渡さず、スマホや Mac で受信先と引数を確認して入力します。右側のコマンドはすぐに起動し、拒否時には空の入力を受け取ります。出力は AI にも見えるため、入力値を表示しないツールを使ってください。

```sh
bestow github-token | gh auth login --with-token
bestow registry | docker login --username USER --password-stdin
```

承認後に実行したい更新には `--` を使います。承認後にプログラムを起動し、標準出力と標準エラーを破棄します。通常の CLI に管理者設定は不要です。

ユーザー名とパスワードをまとめて変更するには `env-login` を使います。スマホでファイルのパスと両方のキー名を確認し、それぞれの欄に入力します。キーが一つなら `env-file` を使います。ビルドは `bestow --version` で確認できます。

```sh
bestow login -- env-login .env USERNAME PASSWORD
bestow deploy-key -- env-file .env API_KEY
bestow deploy-key -- gh secret set API_KEY --repo OWNER/REPO
bestow worker-key -- wrangler secret put API_KEY --name WORKER
bestow github-token -- gh auth login --with-token
```

## スマホでの承認（任意）

席を離れていてもコマンドを確認して値を入力したい場合は、iOS または Android 版の bestow を接続します。Mac だけで使う場合はこの手順は不要です。

パソコン1台に接続できるスマホは1台です。両方で新しい接続を確認すると、以前のスマホとの接続が解除されます。途中でキャンセルすれば以前の接続が残ります。

```sh
bestow pair
```

Mac で上のコマンドを実行し、表示された非公開の QR コードを bestow アプリで読み取ります。6 桁の数字が一致する場合のみ両方で確認してください。

<details>
<summary>AI にペアリングの開始を依頼する</summary>

```text
インストール済みの bestow --help でスマホ接続に対応していることを確認し、Mac で bestow pair を実行してください。私が QR を読み取り、両端末の番号を比較して確認します。QR、確認番号、秘密情報を記録しないでください。
```

</details>

## 保護の範囲

通常の出力に値は含まれません。受信プログラムが独自に保存・記録することがあります。.env は平文であり、読み取り権限のあるプログラムが後から読めます。ローカルツールのパスを確認してください。作業フォルダとログインは維持します。同一アカウントのマルウェアは防げません。

sudo は `bestow mac-admin -- sudo /usr/bin/コマンド 引数` で実行します。macOS では `sudo -S` のパイプの受信先を検証できません。sudo がパスワードを求めた場合にだけ入力を依頼します。

対応する Apple のツールの askpass に `bestow` を指定します。呼び出し元や完全なコマンドを確認できない場合は拒否します。外部入力プログラムは `BESTOW_PROVIDER` またはユーザー設定で指定し、初回と変更時に Mac で確認します。

[Security](docs/security-model.md) · [Providers](docs/provider.md) · [Security reports](SECURITY.md)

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

## 関連プロジェクト

- [psst](https://github.com/Michaelliv/psst): エージェント向けのローカルなシークレット保管庫で、シークレットを環境変数として注入します。シークレットを保存し、使用ごとの承認はありません。bestow は毎回入力を求め、ファイル更新を指定した場合はそのファイルに保存します。

## コントリビュート

Issue と Pull Request を歓迎します。[CONTRIBUTING.md](CONTRIBUTING.md) を参照してください。

## ライセンス

[Apache-2.0](LICENSE) · [NOTICE](NOTICE)
