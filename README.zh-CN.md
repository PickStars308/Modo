<div align="center">

<img src="src/assets/logo.png" alt="MODO" width="132" />

# MODO 音乐播放器

[English](README.md) | [简体中文](README.zh-CN.md)

</div>

## 项目简介

MODO 是一款**本地音乐播放器**，将你自己的账号有权访问的音乐内容汇集到简洁、快速的本地界面中。你可以扫码登录、浏览歌单和推荐、搜索音乐，并在同一个窗口中使用歌词和可用音质选项。

### 主要功能

| 模块 | 说明 |
| --- | --- |
| 四平台接入 | 网易云音乐、QQ 音乐、酷狗音乐、汽水音乐；支持扫码登录、退出和查看账号信息 |
| 内容浏览 | 歌单、每日推荐、排行榜、歌手与专辑、专辑曲目 |
| 搜索 | 搜索歌曲、专辑、歌手和歌单，支持热搜与搜索联想 |
| 播放 | 播放队列、进度与音量控制、播放状态上报、失败后自动跳过 |
| 音质 | 根据平台和账号权益选择可用音质 |
| 歌词 | 多种歌词主题，包括时钟、动态、流光、几何、夜市、涟漪、飞行和频谱等 |
| 桌面模式 | Windows 下可将播放画面设为动态壁纸，并支持桌面图标动画 |
| 快捷键 | 全局快捷键，可在设置中录制或恢复默认 |
| 实验功能 | 在「设置 → 实验」中使用帧率显示、彩蛋等功能 |
| Android | Tauri 2 移动端构建，支持系统媒体通知和蓝牙/耳机按键 |

## 快速开始

### 1. 准备环境

安装 Node.js、pnpm、Rust 工具链，以及桌面端所需的系统 WebView。然后克隆仓库并安装依赖：

```bash
git clone <仓库地址>
cd Modo-Tauri2
pnpm install
```

### 2. Windows 桌面端

```bash
pnpm pc:dev
pnpm pc:build
```

### 3. Android

首次构建前初始化 Android 项目，然后构建 APK 或 Android App Bundle：

```bash
pnpm android:init
pnpm android:build
pnpm android:build:universal
pnpm android:aab
```

### 4. 安装包

Windows 使用生成的 `.msi` 或 `.exe` 安装包。Android 请根据设备架构选择 APK（`arm64-v8a` 或 `armeabi-v7a`）；不确定时可选择 universal APK。

## 贡献者

感谢每一位让 MODO 变得更好的人：

| 贡献者 | 角色 |
| --- | --- |
| PickStars | 项目发起与维护、代码贡献 |

欢迎参与开发，推荐流程：

1. Fork 本仓库，并从 `main` 分支创建特性分支。
2. 完成修改后，提交 Pull Request。
3. 提交信息建议使用 `feat:`、`fix:`、`style:` 或 `chore:` 等前缀，并简要说明改动目的。

## 法律与免责声明

- MODO 是独立的本地播放器，与网易云音乐、QQ 音乐、酷狗音乐、汽水音乐、腾讯音乐娱乐集团、字节跳动及其相关公司**均无隶属、合作或授权关系**。
- 平台接入仅用于在本地播放**你自己的账号有权访问**的内容。本项目**不提供**绕过付费或会员限制、解锁受限音质或下载版权内容的功能。
- 各音乐平台的用户协议、版权规则与会员规则**依然完全适用**，本项目的许可证不对其作任何增减。音乐、歌词与封面的版权归各自权利人所有。
- 登录凭证、Cookie 等敏感数据仅保存在本机，请勿分享、提交或公开这些数据。
- 本项目在 AI 的协助下开发，因此仍可能存在问题，敬请理解。

## 第三方组件

以下组件随本项目分发，并根据其许可证要求保留署名：

- [rusty-desktop-icons](https://github.com/s0d3s/rusty-desktop-icons)（Apache-2.0）—— 桌面图标动画实现
- [oxideav-ape](https://github.com/OxideAV/oxideav-ape)（MIT）—— Monkey's Audio（APE）解码

## API 参考

各平台接入均由本项目自行实现，以下项目仅供了解对应平台 API 时参考：

| 平台 | 参考项目 |
| --- | --- |
| 网易云音乐 | [NeteaseCloudMusicApiEnhanced/api-enhanced](https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced) |
| QQ 音乐 | [yakult-green-tea/qq-music-api](https://github.com/yakult-green-tea/qq-music-api) |
| 酷狗音乐 | [MakcRe/KuGouMusicApi](https://github.com/MakcRe/KuGouMusicApi) |
| 汽水音乐 | [lover520f/qishui-api-2026](https://github.com/lover520f/qishui-api-2026) |

## 许可证

**[GNU AGPL-3.0-only](LICENSE)**
