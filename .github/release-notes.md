Ollama のモデルと CPU / GPU / VRAM / メモリを見る常駐モニターです。詳細・小型・ラリーの 3 つの画面があります。

## 0.1.1 の変更

- ラリーモードの「取得中」が、取得の途中でちらつかないようにしました。
- アーカイブに `LICENSE` (MIT) と `THIRD-PARTY-LICENSES.txt` (依存ライブラリのライセンス) を同梱しました。

## ダウンロード

| OS | ファイル | 動作確認 |
|---|---|---|
| Windows (x64) | `...-windows-x64.zip` | Windows 11 + NVIDIA の GPU で確認 |
| macOS (Apple Silicon) | `...-macos-arm64.tar.gz` | ビルドとテストのみ。実機では未確認 |
| Linux (x64) | `...-linux-x64.tar.gz` | ビルドとテストのみ。実機では未確認 |

展開して、実行ファイルを起動してください。起動中の Ollama が必要です。

- 署名はしていません。Windows で「Windows によって PC が保護されました」と出たら、「詳細情報」→「実行」で起動できます。macOS の Gatekeeper も警告を出すことがあります。
- Linux では GTK 3、libayatana-appindicator3、libxdo などの実行時ライブラリが必要です。

`SHA256SUMS.txt` でファイルを確認できます。

非公式のツールです。Ollama の開発元とは関係ありません。
