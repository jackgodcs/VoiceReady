#!/bin/bash
# 打包 DMG：VoiceReady.app + 指向「应用程序」的快捷方式，用户拖拽安装。用法：Scripts/dmg.sh <out.dmg> [VoiceReady.app] [icon.icns]
set -euo pipefail
cd "$(dirname "$0")/.."
OUT="$1"
APP="${2:-build/VoiceReady.app}"
ICNS="${3:-build/AppIcon.icns}"
STAGE=build/dmg
rm -rf "$STAGE" "$OUT" && mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/VoiceReady.app"
ln -s /Applications "$STAGE/Applications"
cp "$ICNS" "$STAGE/.VolumeIcon.icns"
TMP=build/tmp.dmg
rm -f "$TMP"
hdiutil create -quiet -volname VoiceReady -srcfolder "$STAGE" -fs HFS+ -format UDRW -ov "$TMP"
MNT=$(hdiutil attach -nobrowse -noautoopen "$TMP" 2>/dev/null | awk -F'\t' '/Volumes/{print $NF}')
SetFile -a C "$MNT"
hdiutil detach -quiet "$MNT"
hdiutil convert -quiet "$TMP" -format UDZO -imagekey zlib-level=9 -o "$OUT"
rm -rf "$STAGE" "$TMP"
