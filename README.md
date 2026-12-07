<div align="center">

<img src="src/assets/logo.png" alt="MODO" width="132" />

# MODO Music Player

</div>

## 项目简介

MODO 是一个**本地音乐播放器**。它把你自己账号在各大平台上**有权访问**的内容，集中到一个安静、快速的本地界面里播放：扫码登录、歌单、每日推荐、排行榜、搜索、歌词与音质选择都在同一个窗口内完成。

### 主要功能

| 模块 | 说明 |
| --- | --- |
| 四平台接入 | 网易云音乐、QQ 音乐、酷狗音乐、汽水音乐，扫码登录 / 退出 / 账号信息 |
| 内容浏览 | 歌单、每日推荐、排行榜、歌手与专辑、专辑曲目 |
| 搜索 | 歌曲 / 专辑 / 歌手 / 歌单，热搜与搜索联想 |
| 播放 | 播放队列、进度与音量控制、播放状态上报、失败自动跳过 |
| 音质 | 按平台与账号权益选择可用音质 |
| 歌词 | 多种歌词主题：时钟、动态、流光、几何、夜市、涟漪、飞行、频谱等 |
| 桌面模式 | Windows 下把播放画面作为动态壁纸，并支持桌面图标动画 |
| 快捷键 | 全局快捷键，可在设置中录制与恢复默认 |
| 实验功能 | 帧率显示、彩蛋等，见「设置 → 实验」 |
| 移动端 | Android 构建（Tauri 2 mobile），含系统媒体通知与蓝牙/耳机按键 |

## 快速开始

### 1. 准备环境

需要 Node.js、pnpm、Rust 工具链，以及桌面端所需的系统 WebView：

```bash
git clone <仓库地址>
cd Modo
pnpm install
```

### 2. 桌面端（Windows）

```bash
pnpm pc:dev
pnpm pc:build
```

### 3. Android

```bash
pnpm android:init
pnpm android:build
pnpm android:build:universal
pnpm android:aab
```

### 4. 发布包

Windows 选择 `.msi` / `.exe`；Android 选择与手机架构匹配的 `arm64-v8a` / `armeabi-v7a` APK，不确定时选 `universal`。

## 贡献者

感谢每一位让 MODO 变得更好的人：

| 贡献者 | 角色 |
| --- | --- |
| PickStars | 项目发起与维护代码贡献 |

欢迎任何人参与开发。推荐流程：

1. Fork 本仓库并从 `main` 拉出特性分支
3. 提交信息建议使用 `feat:` / `fix:` / `style:` / `chore:` 前缀，一句话说明改动目的。

## 法律与免责声明

- MODO 是本地播放器，与网易云音乐、QQ 音乐、酷狗音乐、汽水音乐及腾讯音乐娱乐集团、字节跳动等相关公司**均无隶属、合作或授权关系**。
- 平台接入仅用于在本地播放**你自己账号有权访问**的内容。本项目**不提供**绕过付费、绕过会员限制、破解音质或下载版权内容的功能。
- 你与各音乐平台之间的用户协议、版权规则与会员规则**依然完全适用**，本项目的许可证不对其作任何增减；音乐、歌词与封面的版权归各自权利人所有。
- 登录凭证、Cookie 等敏感数据仅保存在本机，请勿分享、提交或公开这些数据。
- 本项目在 AI 的协助下开发，因此仍可能存在问题。若给你带来不便，敬请理解。

## 第三方组件

以下组件随本项目分发，依其许可证要求保留署名：

- [rusty-desktop-icons](https://github.com/s0d3s/rusty-desktop-icons)（Apache-2.0）—— 桌面图标动画实现
- [oxideav-ape](https://github.com/OxideAV/oxideav-ape)（MIT）—— Monkey's Audio（APE）解码

## 协议参考

各平台接入均为本项目自行实现，以下项目仅供了解对应平台接口时参考

| 平台 | 项目 |
| --- | --- |
| 网易云音乐 | [NeteaseCloudMusicApiEnhanced/api-enhanced](https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced) |
| QQ 音乐 | [yakult-green-tea/qq-music-api](https://github.com/yakult-green-tea/qq-music-api) |
| 酷狗音乐 | [MakcRe/KuGouMusicApi](https://github.com/MakcRe/KuGouMusicApi) |
| 汽水音乐 | [lover520f/qishui-api-2026](https://github.com/lover520f/qishui-api-2026) |

## 许可证

**[GNU AGPL-3.0-only](LICENSE)**
