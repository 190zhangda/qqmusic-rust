# QQMusicRust

用 Rust 重写的 QQ 音乐 Windows 桌面客户端。协议层参考 [lyrune](https://github.com/amtoaer/lyrune)，
功能与产品形态参考 [RustMusic](https://github.com/LingyunStudio/RustMusic)，
界面与播放引擎为 Windows 原生实现，**不依赖 WebView 与 Electron**。

[![build-windows](https://github.com/190zhangda/qqmusic-rust/actions/workflows/build-windows.yml/badge.svg)](https://github.com/190zhangda/qqmusic-rust/actions/workflows/build-windows.yml)

## 功能

**账号与曲库**

- 扫码登录（手机 QQ 音乐 / 微信），MQTT over WebSocket 实时推送登录状态
- 我喜欢的音乐、自建歌单、收藏歌单、推荐歌单、专属雷达
- 搜索：单曲 / 歌手 / 专辑 / 歌单，支持分页与分类切换
- 歌手页、专辑页、排行榜

**播放**

- 标准、HQ、SQ 无损、Hi-Res、臻品音质、臻品全景声、臻品母带，按账号权限自动回退
- QMC 加密音频（`.mflac` / `.mgg`）本地实时解密：ekey 推导 + TEA + RC4 / map 两种策略
- 播放队列：顺序 / 列表循环 / 单曲循环 / 随机播放
- 10 段图示均衡器（RBJ biquad peaking EQ）+ 8 组预设 + 前级增益
- 音量记忆、静音切换、自动播放下一首

**歌词**

- QRC 逐字歌词 + 翻译，自动定位当前行与平滑滚动
- 歌词时间偏移微调（±0.5s）
- 全屏歌词页，点击歌词跳转

**其他**

- 本地缓存（可配置上限、一键清理），封面磁盘缓存
- 歌曲下载到本地
- 右键菜单：下一首播放 / 加入队列 / 喜欢 / 下载 / 查看专辑与歌手
- 键盘快捷键：空格、Ctrl+←/→、Ctrl+↑/↓、Ctrl+L
- 深色主题、中文界面、骨架屏与 Toast 提示

## 架构

```
crates/
├── qqmusic-api        QQ 音乐协议：签名、扫码登录、搜索、歌库、播放地址、歌词
├── qqmusic-decrypt    QMC 加密音频解密（ekey / TEA / RC4 / map）
└── qqmusic-app        Windows 桌面客户端
    ├── app.rs         应用状态与业务编排
    ├── queue.rs       播放队列与播放模式
    ├── player.rs      音频引擎（rodio + 均衡器 + 缓存）
    ├── equalizer.rs   10 段 biquad EQ（Rodio Source 适配器）
    ├── covers.rs      封面加载器（内存 + 磁盘缓存）
    ├── lyrics.rs      LRC / QRC 歌词解析
    └── ui/            界面（主题、侧栏、播放栏、歌词、队列、设置）
```

- **UI**：`eframe` 0.31 + glow（OpenGL）渲染，加载系统自带中文字体
- **音频**：`rodio` 0.20（symphonia 解码 mp3 / flac / wav / ogg）
- **网络**：`reqwest`（native-tls）+ `rumqttc`（MQTT v5 over WebSocket）
- **异步**：`tokio`，UI 与后台通过回调队列解耦，播放线程独立

## 构建

### 本地（需要 MSVC 工具链与 Windows SDK）

```powershell
cargo build --release -p qqmusic-app
# 产物：target\release\qqmusic.exe
```

### GitHub Actions

推送到 `main` 或手动触发 `build-windows` 工作流，在 Actions 的 Artifacts 中下载
`QQMusicRust-windows-x64`；打 `v*` 标签会附加到 Release。

## 使用

1. 运行 `qqmusic.exe`，点击右上角「扫码登录」；
2. 用手机 QQ 音乐或微信扫码并确认；
3. 左侧进入歌单，点击任意歌曲开始播放；
4. 首次播放会下载到本地缓存，之后直接读缓存；
5. 「设置」里可切换音质、调均衡器、清理缓存。

数据位置：

- 配置与登录态：`%APPDATA%\QQMusicRust\`
- 音频缓存：`%LOCALAPPDATA%\QQMusicRust\cache\`
- 下载目录：`%LOCALAPPDATA%\QQMusicRust\cache\downloads\`

## 免责声明

本项目仅用于学习 Rust 与桌面客户端开发，QQ 音乐内容版权归腾讯公司所有。
请勿用于商业用途，使用风险自负。

## 许可

GPL-3.0-only
