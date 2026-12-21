// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "VoiceReadyCore",
    platforms: [.iOS(.v17)],
    products: [.library(name: "VoiceReadyCore", targets: ["VoiceReadyCore"])],
    targets: [
        // 由 build-xcframework.sh 生成
        .binaryTarget(name: "VoiceReadyCoreFFI", path: "VoiceReadyCoreFFI.xcframework"),
        .target(
            name: "VoiceReadyCore",
            dependencies: ["VoiceReadyCoreFFI"],
            linkerSettings: [
                .linkedFramework("AudioToolbox"),
                .linkedFramework("CoreAudio"),
                .linkedLibrary("iconv"),
            ]
        ),
        .testTarget(name: "VoiceReadyCoreTests", dependencies: ["VoiceReadyCore"]),
    ]
)
