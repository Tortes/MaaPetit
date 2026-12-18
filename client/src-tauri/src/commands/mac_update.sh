#!/bin/bash
set -eu
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
app=$1 version=$2 digest=$3 parent=$4
stage=$(mktemp -d "$(dirname "$app")/.MaaPetit.XXXXXXXX")
mounted=no
cleanup() {
    if [[ $mounted == yes ]]; then hdiutil detach "$stage/image" || return; fi
    if [[ ! -e "$stage/previous.app" ]]; then rm -rf "$stage"; fi
}
trap cleanup EXIT
url="https://github.com/architect9331/MaaPetit/releases/download/v$version/MaaPetit-v$version-macos-aarch64.dmg"
curl -q -fsSL --proto '=https' --retry 2 --connect-timeout 15 --max-time 900 -o "$stage/update.dmg" "$url"
cd "$stage"
echo "$digest  update.dmg" | shasum -a 256 -c - >&2
mkdir image
hdiutil attach -readonly -nobrowse -mountpoint "$stage/image" update.dmg
mounted=yes
ditto image/MaaPetit.app next.app
hdiutil detach "$stage/image"
mounted=no
codesign --verify --deep --strict next.app
[[ $(plutil -extract CFBundleIdentifier raw next.app/Contents/Info.plist) == org.maapetit.desktop ]]
[[ $(plutil -extract version raw next.app/Contents/Resources/runtime/interface.json) == "$version" ]]
[[ -x next.app/Contents/MacOS/MaaPetit ]]
rm update.dmg
# Keep the backup until Launch Services accepts the replacement.
(
    trap '' HUP
    trap cleanup EXIT
    for ((i=0; i<300; i++)); do
        kill -0 "$parent" 2>/dev/null || break
        sleep 0.1
    done
    if kill -0 "$parent" 2>/dev/null; then exit 1; fi
    mv "$app" previous.app || { open "$app"; exit 1; }
    if mv next.app "$app"; then
        if open "$app"; then rm -rf previous.app; exit 0; fi
        mv "$app" next.app
    fi
    mv previous.app "$app"
    open "$app"
    osascript -e 'display alert "MaaPetit update failed" message "Previous version restored."'
) </dev/null >/dev/null 2>&1 &
trap - EXIT
