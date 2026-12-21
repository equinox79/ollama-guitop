#!/bin/bash
# cargo build --release で作った実行ファイルを、macOS のアプリ (ollama-watchtower.app) に包む
#   packaging/macos/bundle.sh [出力先のフォルダー]   (既定: target/release)
# 使うのは macOS に入っている sips / iconutil / codesign だけ。
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:-$root/target/release}"
exe="$root/target/release/ollama-watchtower"
app="$out/ollama-watchtower.app"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)"

[[ -x "$exe" ]] || { echo "$exe がありません。先に cargo build --release を実行してください" >&2; exit 1; }
[[ -n "$version" ]] || { echo "Cargo.toml から版を読めません" >&2; exit 1; }

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$exe" "$app/Contents/MacOS/ollama-watchtower"
sed "s/@VERSION@/$version/g" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
printf 'APPL????' > "$app/Contents/PkgInfo"
# ライセンスの文書は .app の中に入れる (THIRD-PARTY-LICENSES.txt は CI で作ったときだけある)
for f in LICENSE THIRD-PARTY-LICENSES.txt; do
    if [[ -f "$root/$f" ]]; then cp "$root/$f" "$app/Contents/Resources/"; fi
done

# アイコン: icon-mac.png (1024 px) から .icns を作る
iconset="$(mktemp -d)/AppIcon.iconset"
mkdir -p "$iconset"
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" "$root/assets/icon-mac.png" --out "$iconset/icon_${n}x${n}.png" > /dev/null
    sips -z $((n * 2)) $((n * 2)) "$root/assets/icon-mac.png" --out "$iconset/icon_${n}x${n}@2x.png" > /dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$(dirname "$iconset")"

# Info.plist を含めたバンドル全体に ad-hoc 署名をし直す (Apple Silicon では署名のない実行ファイルは動かない)。
# Developer ID の署名ではないので、ダウンロードしたものは Gatekeeper の確認が出る
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
echo "$app ($version)"
