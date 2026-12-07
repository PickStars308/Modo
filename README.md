<div align="center">

<img src="src/assets/logo.png" alt="MODO" width="132" />

# MODO Music Player

[English](README.md) | [简体中文](README.zh-CN.md)

</div>

## About

MODO is a **local music player** that brings content you are authorized to access through your own accounts on supported platforms into one clean, fast interface. Sign in by scanning a QR code, browse playlists and recommendations, search for music, and enjoy synchronized lyrics and available audio quality options in one window.

### Features

| Category | Description |
| --- | --- |
| Four music platforms | NetEase Cloud Music, QQ Music, Kugou Music, and Qishui Music; QR-code sign-in, sign-out, and account information |
| Browse | Playlists, daily recommendations, charts, artists, albums, and album tracks |
| Search | Search songs, albums, artists, and playlists, with trending searches and suggestions |
| Playback | Queue, seek and volume controls, playback status reporting, and automatic skip on failure |
| Audio quality | Select available audio quality based on the platform and your account entitlements |
| Lyrics | Multiple lyric themes, including clock, kinetic, flowing light, geometric, night market, ripple, flight, and spectrum |
| Desktop mode | On Windows, use the playback scene as a live wallpaper, with animated desktop icons |
| Shortcuts | Global keyboard shortcuts that can be configured or reset in settings |
| Experimental features | FPS display and easter eggs under **Settings → Experimental** |
| Android | Tauri 2 mobile build, with system media notifications and Bluetooth/headset button support |

## Getting Started

### 1. Prerequisites

Install Node.js, pnpm, the Rust toolchain, and the system WebView required by the desktop platform. Then clone the repository and install dependencies:

```bash
git clone <repository-url>
cd Modo-Tauri2
pnpm install
```

### 2. Windows desktop

```bash
pnpm pc:dev
pnpm pc:build
```

### 3. Android

Initialize the Android project once, then build an APK or Android App Bundle:

```bash
pnpm android:init
pnpm android:build
pnpm android:build:universal
pnpm android:aab
```

### 4. Installers

For Windows, use the generated `.msi` or `.exe` installer. For Android, choose an APK that matches your device architecture (`arm64-v8a` or `armeabi-v7a`); choose the universal APK if you are unsure.

## Contributing

Thanks to everyone who helps make MODO better:

| Contributor | Role |
| --- | --- |
| PickStars | Project initiator and maintainer; code contributions |

Contributions are welcome. A suggested workflow:

1. Fork this repository and create a feature branch from `main`.
2. Make your changes and open a pull request.
3. Use a concise commit message with a prefix such as `feat:`, `fix:`, `style:`, or `chore:`.

## Legal Notice and Disclaimer

- MODO is an independent local player and is **not affiliated with, partnered with, or endorsed by** NetEase Cloud Music, QQ Music, Kugou Music, Qishui Music, Tencent Music Entertainment Group, ByteDance, or their related companies.
- Platform integrations are intended only for local playback of content that **your own account is authorized to access**. This project does **not** provide features to bypass payment or membership restrictions, unlock restricted audio quality, or download copyrighted content.
- The terms of service, copyright rules, and membership rules of each music platform continue to apply in full. This project's license does not modify them. Music, lyrics, and cover art remain the property of their respective rights holders.
- Sensitive data such as sign-in credentials and cookies is stored locally. Do not share, commit, or publish it.
- This project was developed with AI assistance and may still contain issues. Thank you for your understanding.

## Third-Party Components

The following components are distributed with this project; their attribution is retained in accordance with their licenses:

- [rusty-desktop-icons](https://github.com/s0d3s/rusty-desktop-icons) (Apache-2.0) — desktop icon animation
- [oxideav-ape](https://github.com/OxideAV/oxideav-ape) (MIT) — Monkey's Audio (APE) decoding

## API References

Platform integrations are implemented by this project. The following projects are references for learning about the corresponding platform APIs:

| Platform | Reference |
| --- | --- |
| NetEase Cloud Music | [NeteaseCloudMusicApiEnhanced/api-enhanced](https://github.com/NeteaseCloudMusicApiEnhanced/api-enhanced) |
| QQ Music | [yakult-green-tea/qq-music-api](https://github.com/yakult-green-tea/qq-music-api) |
| Kugou Music | [MakcRe/KuGouMusicApi](https://github.com/MakcRe/KuGouMusicApi) |
| Qishui Music | [lover520f/qishui-api-2026](https://github.com/lover520f/qishui-api-2026) |

## License

**[GNU AGPL-3.0-only](LICENSE)**
