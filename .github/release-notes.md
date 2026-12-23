Ollama のモデルと CPU / GPU / VRAM / メモリを見る常駐モニターです。詳細・小型・ラリーの 3 つの画面があります。

## 0.1.5 の変更

- モデルを読み込んでいる間、モデル名と経過時間を「読み込み中」のカードに表示するようにしました。大きいモデルは、読み込みが終わるまで Ollama のモデル一覧に出てきません。
- 読み込み中に Ollama の応答が遅くなっても、「接続できません」にしないようにしました。
- 「固定」の状態を覚えて、次の起動でも固定で開くようにしました。

**English:** A "Loading" card now shows the model name and elapsed time while a model is being loaded, and the pin state is remembered across launches.

## ダウンロード

| OS | ファイル | 動作確認 |
|---|---|---|
| Windows (x64) | `...-windows-x64.zip` | Windows 11 + NVIDIA の GPU で確認 |
| macOS (Apple Silicon) | `...-macos-arm64.dmg` | Apple Silicon の実機で起動を確認。初回に開く手順は未確認 |
| Linux (x64) | `...-linux-x64.tar.gz` | ビルドとテストのみ。実機では未確認 |

展開して起動してください (macOS は dmg を開き、`ollama-watchtower.app` を「アプリケーション」フォルダーにドラッグしてから開きます)。起動中の Ollama が必要です。macOS の `...-macos-arm64.tar.gz` はアプリ内の更新に使うファイルです。

- 署名はしていません。Windows で「Windows によって PC が保護されました」と出たら、「詳細情報」→「実行」で起動できます。macOS で「開いていません」と出たら、「システム設定」→「プライバシーとセキュリティ」の「このまま開く」で起動できます。
- Linux では GTK 3、libayatana-appindicator3、libxdo などの実行時ライブラリが必要です。

`SHA256SUMS.txt` でファイルを確認できます。

非公式のツールです。Ollama の開発元とは関係ありません。
