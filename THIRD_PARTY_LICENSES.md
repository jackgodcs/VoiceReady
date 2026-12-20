# 来源与第三方许可核对清单

本清单用于定位依赖，不代替第三方许可证原文，也不是已完成的分发审计。上游基线与作者见 [NOTICE](NOTICE)。

| 范围 | 核对入口 | 发布前检查 |
|---|---|---|
| 桌面双路回声消除 | [aec3 0.5.0](https://crates.io/crates/aec3/0.5.0) | MIT 或 BSD-3-Clause，核对上游 WebRTC 声明并随包提供所需许可 |
| VoiceKey 继承实现与素材 | [上游基线](https://github.com/anyshu/voicekey/tree/55a023969d5184af94d31608595e5ff8dc3813df) | 书面许可或独立替换记录 |
| Rust、Tauri、SQLite、Opus、Symphonia、Earshot 等 | [锁文件](Cargo.lock)、[桌面依赖](app/src-tauri/Cargo.toml) | 实际启用特性、原生库、版权声明和源码提供要求 |
| Svelte、Vite、Tauri 前端等 | [前端依赖](app/package-lock.json) | 区分构建工具与交付内容，保留随附声明 |
| 移动端与字典资源 | [iOS 许可页](ios/App/Licenses.swift)、[Android](android/) | 按实际平台核对依赖、词库和素材 |
| 识别服务、模型及厂商标识 | [桌面端](app/src-tauri/src/)、[渠道图标](app/src/assets/logos/) | 服务条款、下载、再分发和品牌使用权 |

对外提供安装包前，按具体版本和平台核对完整依赖树，随包提供必要的许可证、通知和源码。未核实的内容不能推定可商用。
