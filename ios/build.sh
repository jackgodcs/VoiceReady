#!/bin/bash
# 一条命令出真机包：ios/build.sh [设备 UDID]  → ios/build/VoiceReady.ipa，给了 UDID 则顺带安装
# 不签名包：ios/build.sh --unsigned  → ios/build/VoiceReady-unsigned.ipa（供自行重签，不安装）
set -euo pipefail
cd "$(dirname "$0")"
bash VoiceReadyCore/build-xcframework.sh
Pinyin/build-xcframework.sh
Pinyin/build-data.sh
xcodegen generate --quiet
if [ "${1:-}" = "--unsigned" ]; then
    U=build/unsigned
    rm -rf $U/VoiceReady.xcarchive $U/Payload build/VoiceReady-unsigned.ipa
    xcodebuild -project VoiceReadyIOS.xcodeproj -scheme VoiceReady -configuration Release \
        -destination generic/platform=iOS -derivedDataPath $U/DerivedData \
        -archivePath $U/VoiceReady.xcarchive -quiet archive \
        CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""
    mkdir -p $U/Payload
    cp -R $U/VoiceReady.xcarchive/Products/Applications/VoiceReady.app $U/Payload/
    (cd $U && zip -qry ../VoiceReady-unsigned.ipa Payload)
    echo "ios/build/VoiceReady-unsigned.ipa"
    exit 0
fi
rm -rf build/VoiceReady.xcarchive build/export
xcodebuild -project VoiceReadyIOS.xcodeproj -scheme VoiceReady -configuration Release \
    -destination generic/platform=iOS -derivedDataPath DerivedData \
    -archivePath build/VoiceReady.xcarchive -allowProvisioningUpdates -quiet archive
xcodebuild -exportArchive -archivePath build/VoiceReady.xcarchive -exportPath build/export \
    -exportOptionsPlist ExportOptions.plist -allowProvisioningUpdates -quiet
mv -f build/export/VoiceReady.ipa build/VoiceReady.ipa
echo "ios/build/VoiceReady.ipa"
if [ -n "${1:-}" ]; then
    xcrun devicectl device install app --device "$1" build/VoiceReady.ipa
fi
