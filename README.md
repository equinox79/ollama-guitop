# ollama-watchtower

![ollama-watchtower: 見張り台から双眼鏡で見張るラマ](assets/banner.png)

Ollama と CPU / GPU / メモリを見る常駐モニター (Rust + GPUI)。見張り番のラマ、Larry がマスコット。

**[紹介ページ](https://equinox79.github.io/ollama-guitop/)** · **[ダウンロード](https://github.com/equinox79/ollama-guitop/releases/latest)**

| 詳細 | 小型 |
|---|---|
| <img src="docs/img/detail.png" width="360" alt="詳細モード"> | <img src="docs/img/compact.png" width="300" alt="小型モード"> |

![ラリーモード](docs/img/larry-mode.png)

[最新のリリース](https://github.com/equinox79/ollama-guitop/releases/latest) から、OS に合ったファイルをダウンロードして展開する。ソースから動かす場合は次のとおり。

```powershell
cargo run --release
```

| 引数 | 動作 |
|---|---|
| (なし) | ポップオーバーを開いて常駐する。他の窓に移ると閉じ、トレイから開き直す。常駐中にもう一度起動しても開く |
| `--hidden` | 開かずに常駐する |
| `--pinned` | 固定した状態で開く (画面の「固定」ボタンと同じ) |

見出しの ☀ / ☾ で、ライトとダークを切り替える (一度も押さなければ OS の設定に合わせる)。詳細モードのモデルの「合計」は、VRAM と RAM を足した値。

### ラリーモード

見出しの「ラリー」を選ぶと、見張り番の Larry が今の状態を絵で知らせる。複数が当てはまるときは、上の行を優先する。

| 状態 | 条件 |
|---|---|
| 接続できない | Ollama に届かない |
| 熱い | GPU が 80°C 以上、または CPU が 90°C 以上 |
| メモリが残りわずか | VRAM 95% 以上、または RAM 90% 以上 |
| 読み込み中 | 実行プロセスがモデルを読み込んでいる (進み具合は分からない) |
| 生成中 | いずれかのモデルが処理中 |
| 取得中 | モデル置き場に書き込み中のファイルがある (同じマシンのみ。実際の pull では未確認) |
| 解放した | モデルが一覧から消えた直後の数秒 |
| 監視中 | モデルがロードされて待機中 |
| ひと休み | ロード中のモデルがない |

バーの色は、紫が VRAM、水色が RAM (システムメモリのバーでは Ollama の分)、灰色がその他。緑と黄はモデルの状態 (生成中・待機中)。

画面の「詳細」「小型」「ラリー」で表示を切り替える (小型の見出しでは、ラリーは Larry の絵のボタン)。最後に使ったモードは OS の設定フォルダーの `ollama-watchtower/settings.json` (Windows は `%APPDATA%`) に保存し、次の起動でも使う。小型は、ロード中のモデル数に合わせて高さが変わる。

トレイのメニューの「ログイン時に起動」で、自動起動を切り替える (起動時は `--hidden`)。登録するのはその時点の実行ファイルの場所なので、移動したら切り替え直す。

窓は見出しをドラッグして動かせる。位置は `settings.json` に保存し、次に開くときも使う。その位置のモニターが無いときは、主画面の隅に出す。トレイの「位置をリセット」で戻せる。Linux の Wayland では、アプリから窓の位置を指定できない。

接続先は `OLLAMA_HOST` (既定は `127.0.0.1:11434`)。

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
- Linux のビルドに必要なパッケージは、build.yml の `Linux packages` を参照
- CPU 温度は、Windows では取得できないことが多い (取れないときは出さない)

## ライセンス

[MIT](LICENSE)
