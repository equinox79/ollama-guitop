# ollama-watchtower

**日本語** | [English](README.en.md)

![ollama-watchtower: 見張り台から双眼鏡で見張るラマ](assets/banner.png)

**そのモデル、GPU に載っていますか？** Ollama のモデルごとの VRAM と RAM の使用量、生成の速さ、CPU / GPU / メモリを、トレイからすぐ確認できる無料の常駐モニター。見張り番のラマ、Larry がマスコット。

Rust と GPUI で作っている。

**[紹介ページ](https://equinox79.github.io/ollama-watchtower/)** · **[ダウンロード](https://github.com/equinox79/ollama-watchtower/releases/latest)** · **[変更履歴](https://github.com/equinox79/ollama-watchtower/releases)**

## 画面

| 詳細 | 小型 |
|---|---|
| <img src="docs/img/detail.png" width="360" alt="詳細モード"> | <img src="docs/img/compact.png" width="300" alt="小型モード"> |

## 動作する環境

| OS | GPU の表示 | 動作確認 |
|---|---|---|
| Windows (x64) | NVIDIA のみ | Windows 11 + NVIDIA の GPU で確認 |
| macOS (Apple Silicon) | 内蔵 GPU | ビルドとテストのみ。実機では未確認 |
| Linux (x64) | NVIDIA、AMD | ビルドとテストのみ。実機では未確認 |

- 起動中の [Ollama](https://ollama.com/download) が必要。
- Windows の AMD や Intel の GPU では、GPU の使用率、温度、VRAM の合計は表示されない。CPU、システムメモリ、ロード中のモデルは表示する。

## 導入と起動

[最新のリリース](https://github.com/equinox79/ollama-watchtower/releases/latest) から、OS に合ったファイルをダウンロードして展開し、起動する (macOS は dmg を開いて入れる)。

| OS | ファイル | 起動するもの |
|---|---|---|
| Windows | `ollama-watchtower-<版>-windows-x64.zip` | `ollama-watchtower.exe` |
| macOS | `ollama-watchtower-<版>-macos-arm64.dmg` | `ollama-watchtower.app` (dmg を開き、「アプリケーション」フォルダーへドラッグしてから開く) |
| Linux | `ollama-watchtower-<版>-linux-x64.tar.gz` | `ollama-watchtower` |

macOS の `ollama-watchtower-<版>-macos-arm64.tar.gz` は、アプリ内の更新に使うファイル。手で入れるときは dmg を使う。

起動すると、画面の隅に窓が開き、トレイ (macOS はメニューバー) に常駐する。Windows では、アイコンがタスクバーの `^` の中に隠れていることがある。

OS の認めたコード署名がないため、初回に OS の警告が出ることがある。

- **Windows:** 「Windows によって PC が保護されました」と出たら、「詳細情報」→「実行」で起動する。
- **macOS:** 「"ollama-watchtower"は開いていません」と出る。下の「macOS で開く」の手順で起動する。
- **Linux:** GTK 3、libayatana-appindicator3、libxdo などの実行時ライブラリが必要 (実機では未確認)。

### macOS で開く

署名と公証をしていないため、初回は macOS が起動を止める。表示の「ゴミ箱に入れる」は押さない。

1. 「完了」を押す。
2. 「システム設定」→「プライバシーとセキュリティ」を開き、下の方にある「このまま開く」を押す。

右クリックの「開く」では開けない (macOS 15 以降)。

ターミナルを使う場合は、`ollama-watchtower.app` を「アプリケーション」フォルダーにドラッグしてから、次を順に実行する。1 つ目は、ダウンロードしたファイルに付く印 (quarantine) を外すコマンド。

```bash
xattr -dr com.apple.quarantine /Applications/ollama-watchtower.app
```

```bash
open /Applications/ollama-watchtower.app
```

`.app` の起動とメニューバーへの常駐は Apple Silicon の実機で確認した。上の 2 つの方法そのものは、実機では確認していない。

ダウンロードしたファイルが壊れていないかは、同じリリースの `SHA256SUMS.txt` と SHA-256 を比べて確かめる。分かるのは、リリースに載っている値と一致するかどうかまで。Windows では次のコマンドで値を表示する。

```powershell
Get-FileHash .\ollama-watchtower-*-windows-x64.zip -Algorithm SHA256
```

macOS と Linux では `shasum -a 256 <ファイル>` を使う。

## 使い方

- **開閉:** トレイのアイコンをクリックするか、右クリックのメニューの「表示 / 非表示」を選ぶ (Linux ではクリックが効かないことが多いので、メニューを使う)。窓は、他の窓に移ると閉じる。「固定」を押すと開いたままになり、次の起動でも固定のまま。常駐中にもう一度起動しても開く。
- **終了:** トレイのメニューの「終了」。
- **読み込み中:** モデルをメモリに読み込んでいる間は、モデル名と経過時間を表示する。何パーセントまで進んだかは分からないので出さない (同じ PC の Ollama のみ)。
- **モデルを降ろす (unload):** モデルの「解放」を押すと、メモリから降ろす。ダウンロードしたファイルは残り、次に使うときに読み込み直される。生成中のモデルは、その生成が終わってから降りる。他のアプリが使っているモデルも対象になる。
- **表示の切り替え:** 画面の「詳細」「小型」「ラリー」(小型の見出しでは、ラリーは Larry の絵のボタン)。小型は、ロード中のモデル数に合わせて高さが変わる。
- **バーの色:** 紫が VRAM、水色が RAM (システムメモリのバーでは Ollama の分)、灰色がその他。緑と黄はモデルの状態 (生成中・待機中)。詳細モードのモデルの「合計」は、VRAM と RAM を足した値。
- **更新:** 新しい版があると、見出しに「v<版> に更新」が出る。押すとダウンロードして `SHA256SUMS.txt` と照合し、実行ファイルを入れ替えて起動し直す (macOS は `.app` を丸ごと入れ替える)。実行ファイルのあるフォルダーに書き込めないと失敗する。照合で分かるのは壊れていないことまでで、署名の確認ではない (v0.1.3 から。macOS と Linux は実機で未確認。Intel の Mac は対象外)。
- **表示の言語:** 日本語の OS では日本語、それ以外では英語になる。`--lang=ja` / `--lang=en` か、環境変数 `OLLAMA_WATCHTOWER_LANG` で指定できる (v0.1.3 から)。
- **ライトとダーク:** 見出しの ☀ / ☾ で切り替える (一度も押さなければ OS の設定に合わせる)。
- **自動起動:** トレイのメニューの「ログイン時に起動」で切り替える。登録するのはその時点の実行ファイルの場所なので、移動したら切り替え直す。
- **窓の位置:** 見出しをドラッグして動かせる。保存した位置のモニターが無いときは、主画面の隅に出す。トレイの「位置をリセット」で戻せる。Linux の Wayland では、アプリから窓の位置を指定できない。

### ラリーモード

見張り番の Larry が、今の状態を絵で知らせる。複数が当てはまるときは、上の行を優先する。

![ラリーモード](docs/img/larry-mode.png)

| 絵 | 状態 | 条件 |
|:---:|---|---|
| <img src="docs/img/larry/offline.png" width="110" alt=""> | 接続できない | Ollama に届かない |
| <img src="docs/img/larry/hot.png" width="110" alt=""> | 熱い | GPU が 80°C 以上、または CPU が 90°C 以上 |
| <img src="docs/img/larry/memory.png" width="110" alt=""> | メモリが残りわずか | VRAM 95% 以上、または RAM 90% 以上 |
| <img src="docs/img/larry/loading.png" width="110" alt=""> | 読み込み中 | 実行プロセスがモデルを読み込んでいる (進み具合は分からない) |
| <img src="docs/img/larry/generating.png" width="110" alt=""> | 生成中 | いずれかのモデルが処理中 |
| <img src="docs/img/larry/pulling.png" width="110" alt=""> | 取得中 | モデル置き場に書き込み中のファイルがある (同じマシンのみ。取得を始めた直後の数秒は出ない) |
| <img src="docs/img/larry/unloading.png" width="110" alt=""> | 解放した | モデルが一覧から消えた直後の数秒 |
| <img src="docs/img/larry/watching.png" width="110" alt=""> | 監視中 | モデルがロードされて待機中 |
| <img src="docs/img/larry/idle.png" width="110" alt=""> | ひと休み | ロード中のモデルがない |

### 起動時の引数

| 引数 | 動作 |
|---|---|
| (なし) | 窓を開いて常駐する |
| `--hidden` | 開かずに常駐する (自動起動はこれを使う) |
| `--pinned` | 固定した状態で開く |

### 接続先と設定ファイル

接続先は `OLLAMA_HOST` (既定は `127.0.0.1:11434`)。別のマシンを指定しても、**CPU、GPU、システムメモリは、このアプリを動かしている PC の値**になる。

最後に使ったモード、配色、固定、窓の位置は `settings.json` に保存し、次の起動でも使う。

| OS | 場所 |
|---|---|
| Windows | `%APPDATA%\ollama-watchtower\settings.json` |
| macOS | `~/Library/Application Support/ollama-watchtower/settings.json` |
| Linux | `$XDG_CONFIG_HOME/ollama-watchtower/settings.json` (未設定なら `~/.config/ollama-watchtower/settings.json`) |

### 削除

1. トレイのメニューで「ログイン時に起動」をオフにして、「終了」する。
2. 展開したファイルを削除する。
3. 上の表の `ollama-watchtower` フォルダーを削除する。

## 通信

アプリが接続するのは、指定した Ollama と、更新の確認とダウンロードに使う GitHub だけ。更新の確認は起動時と 1 日 1 回で、送るのはアプリ名と版だけ (接続元の IP アドレスは GitHub に伝わる)。トレイの「更新を自動で確認」を外すと接続しない。ほかに、二重起動を防ぐために `127.0.0.1:47611` で待ち受ける (手元の PC の中だけ)。

## 表示する値の出どころ

| 値 | 取得元 |
|---|---|
| ロード中モデル、ctx、解放までの時間 | Ollama `/api/ps` |
| モデルごとの VRAM / RAM (実測) | `llama-server` プロセスの値。VRAM は Windows がパフォーマンスカウンター、Linux が NVML。測れないときは `/api/ps` の値 (Ollama の報告値。実際より小さいことがある) |
| 生成中 / 待機中、tok/s | モデルごとの `llama-server` の `/slots` (同じマシンのときだけ) |
| CPU、システムメモリ、Ollama の使用メモリ | `sysinfo` |
| GPU、VRAM、温度、電力 | NVML。Linux の AMD は sysfs、macOS は `ioreg` |

`/slots` は Ollama の公開 API ではないので、Ollama の更新で取れなくなることがある。その場合の表示は「ロード済」。CPU 温度は、Windows では取得できないことが多い (取れないときは出さない)。

## 開発

[rustup](https://rustup.rs) を入れる。Rust のバージョンは `rust-toolchain.toml` により自動で選ばれる。Linux では、[build.yml](.github/workflows/build.yml) の `Linux packages` にあるパッケージも必要。

```powershell
git clone https://github.com/equinox79/ollama-watchtower.git
```

```powershell
cd ollama-watchtower
```

```powershell
cargo run --release
```

テストは次のコマンドで実行する。

```powershell
cargo test --release --locked
```

| 場所 | 内容 |
|---|---|
| `src/main.rs`、`src/window.rs`、`src/tray.rs` | 起動、窓の配置、トレイ |
| `src/ui.rs`、`src/theme.rs`、`src/larry.rs` | 画面、配色、ラリーの状態の選び方 |
| `src/sampler.rs`、`src/ollama.rs`、`src/gpu.rs`、`src/gpu_procs.rs` | 値の取得 |
| `src/settings.rs`、`src/autostart.rs`、`src/update.rs`、`src/i18n.rs` | 設定の保存、自動起動、更新、表示の言語 |
| `assets/`、`docs/` | 画像、紹介ページ |

GitHub Actions ([build.yml](.github/workflows/build.yml)) が Windows / macOS / Linux でビルドとテストをする。macOS では [packaging/macos/bundle.sh](packaging/macos/bundle.sh) が実行ファイルを `ollama-watchtower.app` に包み、[packaging/macos/dmg.sh](packaging/macos/dmg.sh) が配布用の dmg を作る (手元でも `cargo build --release` の後に順に実行すれば、`target/release` に `ollama-watchtower.app` と `ollama-watchtower.dmg` ができる)。アプリのアイコン `assets/icon-mac.png` は `swift assets/make-mac-icon.swift` で作る。`Cargo.toml` の版と同じ名前のタグ (`v0.1.1` など) を push すると、リリースを作る。

## ライセンス

[MIT](LICENSE)。配布ファイルには、依存ライブラリのライセンスを集めた `THIRD-PARTY-LICENSES.txt` も入れている。
