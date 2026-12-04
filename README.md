# QQMusicRust

用 Rust 重写的 QQ 音乐 Windows 桌面客户端，参考 [lyrune](https://github.com/amtoaer/lyrune) 的协议实现与产品思路，
但界面与播放层改写为 Windows 10/11 原生桌面方案，**不依赖 WebView**。

[![build-windows](https://github.com/190zhangda/qqmusic-rust/actions/workflows/build-windows.yml/badge.svg)](https://github.com/190zhangda/qqmusic-rust/actions/workflows/build-windows.yml)

## 功能

- **扫码登录**：手机 QQ / 微信扫码（MQTT over WebSocket 推送登录状态）
- **资料库**：我喜欢的音乐、自建歌单、收藏歌单、推荐歌单
- **搜索**：歌曲 / 歌手 / 专辑 / 歌单
- **播放**：标准、HQ、SQ 无损、Hi-Res、臻品音质、臻品母带，自动按可用音质回退
- **加密音频解密**：`.mflac` / `.mgg` 在播放时用 `ekey` 本地解密（QMC / TEA / RC4）
- **歌词**：QRC 逐字歌词 + 翻译，点击歌词行跳转
- **本地缓存**：按音质与歌曲缓存，可配置上限与一键清理
- **界面**：深色主题、中文界面、封面墙、播放栏、歌词侧栏

## 架构

```
crates/
├── qqmusic-api        协议层：签名、扫码登录、搜索、歌库、播放地址、歌词
├── qqmusic-decrypt    QMC 加密音频解密（ekey 推导 + TEA / RC4 / map）
└── qqmusic-app        Windows 桌面客户端（egui / eframe + rodio）
```

- **UI**：`eframe` 0.31（OpenGL 渲染）+ 系统自带中文字体
- **音频**：`rodio` 0.20（symphonia 解码 mp3 / flac / wav / ogg）
- **网络**：`reqwest`（native-tls，走系统证书库）+ `rumqttc`
- **异步**：`tokio`，UI 线程与后台任务通过回调队列解耦

## 构建

### 本地构建（需要 MSVC 工具链）

```powershell
cargo build --release -p qqmusic-app
# 产物：target\release\qqmusic.exe
```

### GitHub Actions

推送到 `main` / `master`，或手动触发 `build-windows` 工作流，即可在 Actions
的 Artifacts 中下载 `QQMusicRust-windows-x64`；打 `v*` 标签时会自动附加到 Release。

## 使用说明

1. 运行 `qqmusic.exe`，点击右上角「扫码登录」；
2. 用手机 QQ 音乐或微信扫码并确认；
3. 登录后左侧显示歌单，双击或点击歌曲行即可播放；
4. 首次播放会下载音频，之后走本地缓存；
5. 音质可在「设置」中切换，实际可用音质取决于账号权限。

登录凭据保存在 `%APPDATA%\QQMusicRust\credential.json`，缓存默认位于
`%LOCALAPPDATA%\QQMusicRust\cache`。

## 免责声明

本项目仅用于学习 Rust 与桌面客户端开发，QQ 音乐内容版权归腾讯公司所有。
请勿用于商业用途，使用风险自负。

## 许可

GPL-3.0-only
