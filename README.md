<p align="center"><img src="docs/icon.png" width="128" alt="VoiceReady"></p>

<h1 align="center">VoiceReady</h1>

<p align="center">macOS / Windows 语音输入：在任意输入框里按住或点按快捷键说话，识别结果直接打到光标处。</p>

<p align="center">
  <img src="docs/screenshots/pick-live.png" width="420" alt="候选框：说话时各渠道实时出字">
  <img src="docs/screenshots/pick-done.png" width="420" alt="候选框：定稿后选一条上屏">
</p>
<p align="center"><sub>多渠道候选框：说话时各渠道实时出字（左），松开后逐条定稿并显示耗时，数字键或回车选一条上屏（右）</sub></p>

桌面版 **1.0.0** · [社区许可](LICENSE) · [商业授权](COMMERCIAL.md) · [项目来源与使用声明](#声明) · [隐私说明](PRIVACY.md)

## 功能

- **多个识别渠道**：豆包、微信、千问、百度、搜狗、讯飞输入法云端识别，以及完全本地运行的离线识别：微信离线（macOS / Windows）、豆包离线（仅 Apple 芯片 Mac）
- **多渠道候选**：勾选 2 个以上渠道同时识别，光标旁弹出候选框实时显示各渠道结果，按数字键或 ↑↓ + 回车选一条上屏；默认选中上次用的渠道
- **渠道对比**：在设置里录一段话，并排比较各渠道的结果和速度
- **连续转写与悬浮字幕**：逐段显示和保存结果，Windows 可采集电脑播放的声音，也可同时转写麦克风和电脑声音
- **文件与历史记录**：导入音视频、搜索和编辑文字、可选分轨录音与回放，支持 TXT、Markdown、JSON、SRT 和 WebVTT 导出
- **长按说话**：按住快捷键开始，松开结束
- **点按说话**：自定义快捷键，点一下开始，停顿 1–5 秒自动结束，再点一下可提前结束
- **边说边上屏**：识别中的文字实时打到光标处，结束后按定稿修正；关闭后改为结束时一次性粘贴
- **麦克风选择**、开机启动、浅色 / 深色主题、应用内自动更新

## 截图

| 识别渠道 | 渠道对比 |
|---|---|
| <img src="docs/screenshots/settings.png" alt="识别渠道设置"> | <img src="docs/screenshots/compare.png" alt="渠道对比"> |

单渠道模式下，屏幕底部显示声波浮层和实时文字：

<p align="center"><img src="docs/screenshots/hud.png" width="420" alt="声波浮层"></p>

## 安装

发布后可从 [Releases](https://github.com/jackgodcs/VoiceReady/releases) 下载。独立仓库从 1.0.0 重新编号，旧版用户请先备份配置和记录，不要依赖自动降级。

| 系统 | 文件 |
|---|---|
| macOS 13+（Apple 芯片与 Intel 通用） | `VoiceReady-x.y.z.dmg`，打开后拖到「应用程序」 |
| Windows 10/11 x64 | `VoiceReady-x.y.z-x64-setup.exe` 或 `VoiceReady-x.y.z-x64.msi` |

macOS 发布包未经 Apple 公证，首次运行前需解除隔离：

```bash
xattr -dr com.apple.quarantine /Applications/VoiceReady.app
```

应用内更新地址指向本仓库。未配置更新签名时，请从 Releases 手动下载新版本。

旧版原生 Swift 实现（仅 macOS 15+）保留在 [`legacy`](https://github.com/J3n5en/voicekey/tree/legacy) 分支。

## 使用

1. 首次启动会打开引导：授予 **辅助功能**（仅 macOS，用于监听快捷键和上屏）和 **麦克风** 权限，并试说一句
2. 之后常驻菜单栏 / 系统托盘，可在托盘菜单切换渠道、暂停监听、打开设置。「暂停监听」仅暂停语音输入快捷键，语音输入页和底部状态栏会同步提示；取消勾选即可恢复，不影响实时转写。
3. 在任意输入框中说话

| 设置项 | macOS 默认 | Windows 默认 |
|---|---|---|
| 识别渠道 | 豆包输入法 | 豆包输入法 |
| 长按快捷键 | 右 ⌥ | 右 Alt |
| 点按快捷键 | 右 ⌘ | 右 Ctrl |
| 静音自动结束 | 1.5 秒 | 1.5 秒 |
| 边说边上屏 | 开 | 开 |

单个修饰键可同时作为长按键和点按键：快速点一下为点按，按住超过 0.3 秒为长按。设为组合键的点按快捷键会被拦截，不再传给前台应用。

**离线识别**：首次选择离线渠道时下载模型，之后断网也能用。

- **微信离线**：下载微信输入法官方离线语音包（约 100MB，来自腾讯 CDN），解出模型保存在数据目录的 `wtoffline/` 下；由本项目自己实现的 int8 推理运行，不依赖官方程序，macOS 和 Windows 都可用。
- **豆包离线**（仅 Apple 芯片 Mac）：下载引擎库（约 8MB，来自上游 [offline-libs](https://github.com/J3n5en/voicekey/releases/tag/offline-libs) Release）和模型（约 177MB，来自字节 CDN），保存在数据目录的 `offline/` 下；只在用到时启动后台进程，空闲 5 分钟后自动释放。

### 统一工作台

从托盘打开主窗口，或在 Windows 双击托盘图标。普通打开恢复上次页面，`Ctrl+Alt+T` 直达实时转写。关闭主窗口只隐藏至托盘。侧栏可以折叠，底部可以暂停、结束或返回正在运行的任务。实时和文件转写仍互斥，切换页面不结束任务。

「语音输入」沿用长按和点按快捷键。默认只在内存保留最近一次定稿；在「快捷设置 → 保存语音输入历史」开启后，页面显示今天保存的输入，关闭不会删除已有记录。渠道对比不写入历史，多渠道候选只记选中的结果。全局默认渠道和麦克风分别在「设置 → 识别与模型」「设置 → 音频设备」中指定；各模块可以跟随全局或单独选择。设备断开时请重新选择。

实时转写按本地开始日期汇总，每次启动形成一个分段，跨午夜不拆分。点击会话标题展开，点击「···」可独立归档、归回当天、重命名、编辑或删除。文件转写逐次独立保存。侧栏只显示最近转写，完整历史支持分类和搜索。默认复制或导出最新一次；用「多选」选择会话，或「选择段落」勾选原始定稿。需要更早内容时先加载更早的段落。多会话字幕导出按各会话时长拼接，不保留两场之间的空档。

语音输入、实时转写、文件转写和设置页顶部显示全局云端上传授权状态，点击可授权或撤销。查看状态不录音、不消耗单次授权。确认后再次按快捷键：在「语音输入」页前台启动时仅在页面查看结果，不向控件模拟打字；要直接上屏，请先切到目标输入框。

要给正在播放的视频加字幕：

1. Windows 在「实时转写」选择「系统声音」，选中视频实际使用的播放设备。只想听一个程序时，选择「指定应用」及对应进程（包含子进程，要求 Windows 内部版本号 ≥ 20348）。应用退出后需要重新选择，不会自动改录整个系统。macOS 当前仅支持麦克风实时转写。
2. 选择识别渠道。使用微信离线需先下载模型；所有模块（含渠道对比）共用云端音频上传授权，切换渠道和音源无需重复确认。默认仅本次运行有效，也可选下一次云端任务或长期。授权后重新触发原操作，在「设置 → 云端授权」撤销。离线识别不消耗授权。旧版局部授权不会自动升级。请先取得录制和转写许可。
3. 点击开始，按 `Ctrl+Alt+L` 显示或隐藏悬浮字幕。`Ctrl+Alt+R` 开始实时转写或结束当前任务，`Ctrl+Alt+S` 暂停或继续。以上为默认快捷键，已保存的自定义设置优先。在「设置 → 快捷键」调整组合键，在「实时转写 → 快捷设置」调整字幕和分段规则。

**移动字幕**：按住鼠标左键拖动字幕文字或背景即可移动窗口。没有字幕或已开启鼠标穿透时，点击工作台顶部的「调整字幕位置」，拖到合适的位置后点击「完成调整」。位置自动保存，调整结束后恢复原来的字幕开关和鼠标穿透设置。

**字幕外观与自动隐藏**：在「设置 → 转写 → 字幕和显示」中可预览并调整背景颜色、背景不透明度、字体颜色和字号。无新文字时默认 2 秒后自动隐藏，可在 0.5–30 秒之间调整，设置自动保存在本机。自动隐藏不停止转写，新文字出现时字幕会重新显示；手动关闭后则需重新开启。

工作台在检测到说话后开始识别，支持流式结果的渠道会先显示草稿。默认停顿 700 毫秒后定稿，遇到句末标点或达到 80 字时会尝试在短暂停顿处分段，连续讲话最长每 20 秒切一段。每段定稿后立即写入本地历史，不用等到整场结束。

**Windows 光标输入**：建议先开始转写，再点击「锁定光标窗口」，10 秒内直接点击目标程序的文本输入框，让插入光标闪烁。锁定后只有新定稿的段落会粘贴，不会补发历史文字。锁定的是窗口，不是鼠标位置；请保持输入框聚焦，切换到其他窗口时该段仅保存在工作台。也可以先锁定，再按 `Ctrl+Alt+R` 开始转写。

同时记录双方时选「麦克风 + 系统声音」或「麦克风 + 指定应用」。两路按开始时间排列，「我」和「电脑声音」代表音源，不区分同一音源里的不同说话人。双路模式自动用所选电脑音频作为参考，在本地抑制麦克风收到的外放回声。麦克风转写及可选分轨录音使用处理后的声音，不会因为电脑正在播放就关闭麦克风。若仍有重复，请确认麦克风不是「立体声混音」或虚拟回放设备，并尝试佩戴耳机。只需记录对方时，可直接选择「系统声音」。

原有语音输入快捷键仍可用。「设置 → 音频设备」提供智能暂停、始终暂停转写麦克风、保持转写及原有的暂停全部实时转写。新配置默认智能暂停，按解析后的麦克风设备名判断是否共用，不能区分同名设备。旧配置保留已保存的策略。

在「文件转写」中选择或拖入音视频文件，实际可读性取决于封装和音轨编码。历史文字默认永久保存在本地 SQLite 中，默认不保存音频。开启分轨录音后可在历史中定位回放。切换保存目录不会迁移旧数据；选择 7、30 或 90 天保留期后，下次开始任务会删除当前目录中过期的记录及关联录音。

## 从源码构建

维护项目时请先阅读[版本与发布约定](AGENTS.md)和[桌面端设计决策](docs/decisions.md)。

需要 Rust（stable）、Node 22+ 和 CMake；Windows 另需 MSVC 生成工具。

```bash
cd app
npm ci
npm run icons                    # 修改产品 SVG 后重新生成桌面和 README 图标
npx tauri dev                    # 开发运行
npx tauri build --bundles app    # macOS：target/release/bundle/macos/VoiceReady.app
npx tauri build                  # Windows：nsis / msi 安装包
```

- Opus 由 `audiopus_sys` 从源码静态编译，相关环境变量见 `.cargo/config.toml`
- 打包 DMG：`Scripts/dmg.sh out.dmg path/to/VoiceReady.app app/src-tauri/icons/icon.icns`
- 命令行测试识别：`cargo run -p voiceready-core --bin vk-test -- doubao|wetype|qwen|baidu|sogou|iflytek file.wav`（WAV 需 16kHz 单声道）

## 发布

推送 `v*` 标签后，GitHub Actions 构建 macOS 通用 DMG 和 Windows x64 EXE、MSI，全部成功后创建 Release。在 Actions → Release 中手动选择分支运行时，仅生成 Artifacts，不发布 Release。

```bash
git tag v1.0.1 && git push origin v1.0.1
```

以下两组 Secrets 独立可选：

- `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：配置更新签名密钥后额外生成更新包和 `latest.json`。启用本仓库的应用内更新还需在 `app/src-tauri/tauri.conf.json` 中设置对应公钥。
- `MACOS_CERTIFICATE` / `MACOS_CERTIFICATE_PASSWORD`：使用 `Scripts/gen-cert.sh` 生成的固定自签名证书（base64 编码的 p12）。未配置证书时使用临时签名。

## 结构

| 路径 | 内容 |
|---|---|
| `crates/core` | 识别引擎：豆包（protobuf + WebSocket）、微信（secp128r1 ECDH、AES-256-ECB、snappy）、千问（HMAC-SHA1、AES-128-CBC）；音频采集与重采样、Opus 编码 |
| `crates/platform` | 平台层：全局快捷键（CGEventTap / WH_KEYBOARD_LL）、上屏、光标位置、权限 |
| `crates/hanbao` | 离线引擎：编译 `Sources/CHanbao`，在 macOS 进程内加载安卓 ELF 引擎库 |
| `crates/wtlocal` | 微信离线引擎：解析官方 xnet 模型，FBank 特征、int8 矩阵乘（NEON / AVX2）、40 层 Transformer 推理与流式解码 |
| `app/src-tauri` | Tauri 应用：设置、快捷键状态机、会话调度、浮层窗口、托盘、离线资源下载 |
| `app/src` | Svelte 界面：设置、引导、声波浮层、候选框、渠道对比 |
| `design/` | 交互原型与渠道图标 |

音频以 16kHz 单声道、20ms 一帧采集。识别设备身份在本机运行时生成。默认记录与录音目录为 Windows `%APPDATA%\VoiceReady\Records`、macOS `~/Library/Application Support/VoiceReady/Records`。

升级前请退出旧版。新数据目录不存在时，桌面版首次启动会从同级旧目录 `VoiceKey` 复制设置、快捷键、识别设备信息、离线模型和默认记录（包括录音），不删除原件。请预留相应磁盘空间。自定义记录目录仍使用原位置。已有 `VoiceReady` 目录时不合并、不覆盖。云端上传需重新授权。应用标识已更换，系统权限和保存在 WebView 中的偏好可能需要重新设置。

## 声明

VoiceReady 基于 [VoiceKey](https://github.com/anyshu/voicekey) 修改，沿用语音识别、跨平台实现及部分界面素材。感谢 J3n5en、MrDgbot 和其他贡献者。历史项目地址为 [J3n5en/voicekey](https://github.com/J3n5en/voicekey)。本仓库由 jackgodcs 独立维护，不是 VoiceKey 官方发行版。部分截图保留原名称。详见 [NOTICE](NOTICE) 和 [第三方清单](THIRD_PARTY_LICENSES.md)。

源码公开不等于整仓采用开源许可证。仅对维护者有权授权的原创部分，个人使用（含个人办公）免费，非商业公开衍生版须提供对应源码、保留署名并沿用社区许可。企业统一部署与商业集成须另获书面授权。上游继承代码的再分发授权尚未确认，来源声明不能替代授权。

一般咨询请使用 [Issues](https://github.com/jackgodcs/VoiceReady/issues)，商业合作、版权问题和安全报告请联系 [cshuan100@gmail.com](mailto:cshuan100@gmail.com)。提交代码前请阅读[贡献指南](CONTRIBUTING.md)。

本项目通过分析输入法客户端协议实现，仅供学习与个人使用，与字节跳动、腾讯、阿里巴巴无关。接口可能随时变更或失效；语音会发送到对应厂商的服务器。
