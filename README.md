# ollama-guitop

Ollama と CPU / GPU / メモリを見る常駐モニター (Rust + GPUI)。

```powershell
cargo run --release
```

| 引数 | 動作 |
|---|---|
| (なし) | ポップオーバーを開いて常駐する。他の窓に移ると閉じ、トレイから開き直す |
| `--hidden` | 開かずに常駐する |
| `--pinned` | 固定した状態で開く (画面の「固定」ボタンと同じ) |

接続先は `OLLAMA_HOST` (既定は `127.0.0.1:11434`)。

## 表示する値の出どころ

| 値 | 取得元 |
|---|---|
| ロード中モデル、VRAM / RAM の内訳、ctx、解放までの時間 | Ollama `/api/ps` |
| 生成中 / 待機中、tok/s | モデルごとの `llama-server` の `/slots` (同じマシンのときだけ) |
| CPU、システムメモリ、Ollama の使用メモリ | `sysinfo` |
| GPU、VRAM、温度、電力 | NVML。Linux の AMD は sysfs、macOS は `ioreg` |

`/slots` は Ollama の公開 API ではないので、Ollama の更新で取れなくなることがある。その場合の表示は「ロード済」。

## 対応状況

動作を確認したのは Windows 11 + NVIDIA のみ。macOS と Linux のコードはビルドも未確認。

- GitHub Actions ([build.yml](.github/workflows/build.yml)) が Windows / macOS / Linux でビルドとテストをする
- Linux のビルドに必要なパッケージは、build.yml の `Linux packages` を参照
- CPU 温度は、Windows では取得できないことが多い (取れないときは出さない)
