#!/bin/bash
# bundle.sh で作った ollama-watchtower.app を、「アプリケーション」へのリンクと一緒に dmg に入れる
#   packaging/macos/dmg.sh [.app のあるフォルダー]   (既定: target/release)
# 出来上がるのは同じフォルダーの ollama-watchtower.dmg。使うのは macOS に入っている hdiutil だけ。
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${1:-$root/target/release}"
app="$out/ollama-watchtower.app"
dmg="$out/ollama-watchtower.dmg"

[[ -d "$app" ]] || { echo "$app がありません。先に packaging/macos/bundle.sh を実行してください" >&2; exit 1; }

stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/ollama-watchtower.app"
ln -s /Applications "$stage/Applications"

# CI の macOS では hdiutil がときどき「リソースが使用中」で失敗するので、何度か試す
for try in 1 2 3; do
    rm -f "$dmg"
    if hdiutil create -volname "Ollama Watchtower" -srcfolder "$stage" -fs HFS+ -format UDZO "$dmg" > /dev/null; then
        hdiutil verify "$dmg" > /dev/null
        echo "$dmg"
        exit 0
    fi
    echo "hdiutil create に失敗しました ($try 回目)" >&2
    sleep 5
done
exit 1
