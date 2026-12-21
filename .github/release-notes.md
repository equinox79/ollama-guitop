Ollama のモデルと CPU / GPU / VRAM / メモリを見る常駐モニターです。詳細・小型・ラリーの 3 つの画面があります。

## 0.1.4 の変更

- macOS 版を `.app` にして、dmg で配るようにしました。dmg を開き、`ollama-watchtower.app` を「アプリケーション」フォルダーにドラッグしてから開いてください。
- macOS で常駐中にアプリをもう一度開くと、窓が出るようにしました。
- macOS のアプリ内の更新は、`.app` を丸ごと入れ替えるようにしました。

v0.1.3 の macOS 版 (実行ファイルだけのもの) もアプリ内でこの版に更新できますが、`.app` にはなりません。`.app` にするには dmg から入れ直してください。

**English:** The macOS build now ships as an app in a dmg. Open the dmg and drag `ollama-watchtower.app` to Applications. In-app updates on macOS replace the whole app.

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
