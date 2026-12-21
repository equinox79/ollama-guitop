Ollama のモデルと CPU / GPU / VRAM / メモリを見る常駐モニターです。詳細・小型・ラリーの 3 つの画面があります。

## 0.1.3 の変更

- 画面を英語でも表示できるようになりました。日本語の OS では日本語、それ以外では英語になります (`--lang=ja` / `--lang=en` で指定できます)。
- アプリ内の更新を加えました。新しい版があると見出しにボタンが出ます。起動時と 1 日 1 回 GitHub に確認します (トレイのメニューで止められます)。
- ラリーモードの見出しを、アプリ名の表示にしました。

v0.1.2 までの版には更新の機能がないので、この版は手でダウンロードしてください。

**English:** The interface is now available in English, and the app can update itself from GitHub releases starting with this version.

## ダウンロード

| OS | ファイル | 動作確認 |
|---|---|---|
| Windows (x64) | `...-windows-x64.zip` | Windows 11 + NVIDIA の GPU で確認 |
| macOS (Apple Silicon) | `...-macos-arm64.dmg` | ビルドとテストのみ。実機では未確認 |
| Linux (x64) | `...-linux-x64.tar.gz` | ビルドとテストのみ。実機では未確認 |

展開して起動してください (macOS は dmg を開き、`ollama-watchtower.app` を「アプリケーション」フォルダーにドラッグしてから開きます)。起動中の Ollama が必要です。macOS の `...-macos-arm64.tar.gz` はアプリ内の更新に使うファイルです。

- 署名はしていません。Windows で「Windows によって PC が保護されました」と出たら、「詳細情報」→「実行」で起動できます。macOS で「開いていません」と出たら、「システム設定」→「プライバシーとセキュリティ」の「このまま開く」で起動できます。
- Linux では GTK 3、libayatana-appindicator3、libxdo などの実行時ライブラリが必要です。

`SHA256SUMS.txt` でファイルを確認できます。

非公式のツールです。Ollama の開発元とは関係ありません。
