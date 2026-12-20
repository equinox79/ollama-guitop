# ollama-watchtower

![ollama-watchtower: 見張り台から双眼鏡で見張るラマ](assets/banner.png)

Ollama と CPU / GPU / メモリを見る常駐モニター (Rust + GPUI)。見張り番のラマ、Larry がマスコット。リポジトリ名の `ollama-guitop` は開発初期の名前で、アプリ名は `ollama-watchtower`。

**English:** ollama-watchtower is a small tray monitor for [Ollama](https://ollama.com), written in Rust with GPUI. It shows CPU, GPU, VRAM and system memory, plus the memory use and activity of each loaded model. The UI is currently in Japanese only. It has been run on Windows 11 with an NVIDIA GPU; macOS and Linux builds are provided but untested on real machines. Unofficial project, not affiliated with Ollama.

**[紹介ページ](https://equinox79.github.io/ollama-guitop/)** · **[ダウンロード](https://github.com/equinox79/ollama-guitop/releases/latest)**

## 必要なもの

- 起動中の [Ollama](https://ollama.com)
- ソースからビルドする場合は Rust ([rustup](https://rustup.rs))。バージョンは `rust-toolchain.toml` により自動で選ばれる。Linux では、[build.yml](.github/workflows/build.yml) の `Linux packages` にあるパッケージも必要

## ダウンロードと起動

[最新のリリース](https://github.com/equinox79/ollama-guitop/releases/latest) から、OS に合ったファイルをダウンロードして展開し、実行ファイルを起動する。

| OS | ファイル | 実行ファイル | 動作確認 |
|---|---|---|---|
| Windows (x64) | `ollama-watchtower-<版>-windows-x64.zip` | `ollama-watchtower.exe` | Windows 11 + NVIDIA の GPU で確認 |
| macOS (Apple Silicon) | `ollama-watchtower-<版>-macos-arm64.tar.gz` | `ollama-watchtower` | 実機では未確認 |
| Linux (x64) | `ollama-watchtower-<版>-linux-x64.tar.gz` | `ollama-watchtower` | 実機では未確認 |

実行ファイルにはコード署名がないため、初回に OS の警告が出ることがある。

- **Windows:** 「Windows によって PC が保護されました」と出たら、「詳細情報」→「実行」で起動する。
- **macOS:** 開けないと表示されたら、「システム設定」→「プライバシーとセキュリティ」の「このまま開く」を使う (実機では未確認)。
- **Linux:** GTK 3、libayatana-appindicator3、libxdo などの実行時ライブラリが必要 (実機では未確認)。

ファイルが配布元と同じことは、同じリリースの `SHA256SUMS.txt` と SHA-256 を比べて確かめられる。Windows では次のコマンドで値を表示する。

```powershell
Get-FileHash .\ollama-watchtower-*-windows-x64.zip -Algorithm SHA256
```

ソースから動かす場合は次のとおり。

```powershell
cargo run --release
```

| 引数 | 動作 |
|---|---|
| (なし) | ポップオーバーを開いて常駐する。他の窓に移ると閉じ、トレイから開き直す。常駐中にもう一度起動しても開く |
| `--hidden` | 開かずに常駐する |
| `--pinned` | 固定した状態で開く (画面の「固定」ボタンと同じ) |

## 画面

| 詳細 | 小型 |
|---|---|
| <img src="docs/img/detail.png" width="360" alt="詳細モード"> | <img src="docs/img/compact.png" width="300" alt="小型モード"> |

画面の「詳細」「小型」「ラリー」で表示を切り替える (小型の見出しでは、ラリーは Larry の絵のボタン)。小型は、ロード中のモデル数に合わせて高さが変わる。

バーの色は、紫が VRAM、水色が RAM (システムメモリのバーでは Ollama の分)、灰色がその他。緑と黄はモデルの状態 (生成中・待機中)。詳細モードのモデルの「合計」は、VRAM と RAM を足した値。

見出しの ☀ / ☾ で、ライトとダークを切り替える (一度も押さなければ OS の設定に合わせる)。

### ラリーモード

見出しの「ラリー」を選ぶと、見張り番の Larry が今の状態を絵で知らせる。

![ラリーモード](docs/img/larry-mode.png)

複数が当てはまるときは、上の行を優先する。

| 状態 | 条件 |
|---|---|
| 接続できない | Ollama に届かない |
| 熱い | GPU が 80°C 以上、または CPU が 90°C 以上 |
| メモリが残りわずか | VRAM 95% 以上、または RAM 90% 以上 |
| 読み込み中 | 実行プロセスがモデルを読み込んでいる (進み具合は分からない) |
| 生成中 | いずれかのモデルが処理中 |
| 取得中 | モデル置き場に書き込み中のファイルがある (同じマシンのみ。取得を始めた直後の数秒は出ない) |
| 解放した | モデルが一覧から消えた直後の数秒 |
| 監視中 | モデルがロードされて待機中 |
| ひと休み | ロード中のモデルがない |

## 設定

最後に使ったモード、配色、窓の位置は `settings.json` に保存し、次の起動でも使う。

| OS | 場所 |
|---|---|
| Windows | `%APPDATA%\ollama-watchtower\settings.json` |
| macOS | `~/Library/Application Support/ollama-watchtower/settings.json` |
| Linux | `$XDG_CONFIG_HOME/ollama-watchtower/settings.json` (未設定なら `~/.config/ollama-watchtower/settings.json`) |

- **自動起動:** トレイのメニューの「ログイン時に起動」で切り替える (起動時は `--hidden`)。登録するのはその時点の実行ファイルの場所なので、移動したら切り替え直す。
- **窓の位置:** 見出しをドラッグして動かせる。保存した位置のモニターが無いときは、主画面の隅に出す。トレイの「位置をリセット」で戻せる。Linux の Wayland では、アプリから窓の位置を指定できない。
- **接続先:** `OLLAMA_HOST` (既定は `127.0.0.1:11434`)。

## 表示する値の出どころ

| 値 | 取得元 |
|---|---|
| ロード中モデル、ctx、解放までの時間 | Ollama `/api/ps` |
| モデルごとの VRAM / RAM (実測) | `llama-server` プロセスの値。VRAM は Windows がパフォーマンスカウンター、Linux が NVML。測れないときは `/api/ps` の値 (Ollama の報告値。実際より小さいことがある) |
| 生成中 / 待機中、tok/s | モデルごとの `llama-server` の `/slots` (同じマシンのときだけ) |
| CPU、システムメモリ、Ollama の使用メモリ | `sysinfo` |
| GPU、VRAM、温度、電力 | NVML。Linux の AMD は sysfs、macOS は `ioreg` |

`/slots` は Ollama の公開 API ではないので、Ollama の更新で取れなくなることがある。その場合の表示は「ロード済」。

## 対応状況

動作を確認したのは Windows 11 + NVIDIA のみ。macOS と Linux は、CI でのビルドとテストは通っているが、実機では未確認。

- GitHub Actions ([build.yml](.github/workflows/build.yml)) が Windows / macOS / Linux でビルドとテストをする
- CPU 温度は、Windows では取得できないことが多い (取れないときは出さない)

## ライセンス

[MIT](LICENSE)
