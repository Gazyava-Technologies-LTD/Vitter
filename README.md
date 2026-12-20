<div align="center">

<img src="docs/images/vitter.svg" width="88" alt="Vitter">

# Vitter

**A standalone cross-platform desktop client for Viber on Windows, Linux and macOS.**

Connect directly to Viber Service Nodes through an autonomous Rust protocol core with a Material 3 Expressive interface, built-in privacy controls and zero dependency on `Viber.exe`.

[![Flutter](https://img.shields.io/badge/Flutter-3.24+-02569B?logo=flutter&logoColor=white)](pubspec.yaml)
[![Dart](https://img.shields.io/badge/Dart-3.13+-0175C2?logo=dart&logoColor=white)](pubspec.yaml)
[![Rust](https://img.shields.io/badge/Rust-stable-b65c30?logo=rust&logoColor=white)](native/Cargo.toml)
[![UI](https://img.shields.io/badge/Material_3-Expressive-65558F)](kequi)
[![Protocol](https://img.shields.io/badge/Viber_SN-E2EE-7360F2)](docs/PROTOCOL.md)

[Releases](https://github.com/Gazyava-Technologies-LTD/Vitter/releases/latest) · [Quick start](#quick-start) · [First launch](#first-launch) · [Features](#features) · [Privacy & Plus](#privacy-and-viber-plus) · [Shortcuts](#shortcuts) · [Architecture](#architecture) · [Development](#development) · [Docs](#documentation)

</div>

## Quick start

Vitter implements the Viber Desktop secondary-device protocol directly in `vitter_core`. You do not need the official Rakuten Viber client installed or running in the background.

### Download a release

Download the [latest release](https://github.com/Gazyava-Technologies-LTD/Vitter/releases/latest) for your platform.

| Platform | Package / Archive | Start |
| --- | --- | --- |
| Windows x64 | Installer (`*setup*.exe`) or portable `.zip` | `vitter.exe` |
| Debian / Ubuntu | `vitter_<version>_amd64.deb` | `vitter` |
| Arch Linux | `vitter-*.pkg.tar.zst` (`packaging/PKGBUILD`) | `vitter` |
| macOS | `Vitter-<version>-<arch>.dmg` | `Vitter.app` |

Each release includes `SHA256SUMS`. Verify the downloaded file with `Get-FileHash` in PowerShell or `sha256sum --check --ignore-missing SHA256SUMS` on Linux and macOS.

### Build on Windows

Install [Git](https://git-scm.com/downloads), [Flutter](https://docs.flutter.dev/platform-integration/windows/setup), [Rust](https://rustup.rs/) (`stable-x86_64-pc-windows-msvc`) and Visual Studio with the **Desktop development with C++** workload.

```powershell
git clone https://github.com/Gazyava-Technologies-LTD/Vitter.git
cd Vitter
cargo +stable-x86_64-pc-windows-msvc build --release --manifest-path native/Cargo.toml -p vitter_core
flutter pub get
flutter build windows --release --no-tree-shake-icons
Copy-Item -Force native/target/release/vitter_core.dll build/windows/x64/runner/Release/vitter_core.dll
.\build\windows\x64\runner\Release\vitter.exe
```

### Build on Linux and macOS

Packaging scripts are located in [packaging/](packaging):

```sh
# Debian / Ubuntu (.deb)
./packaging/build_linux_deb.sh

# Arch Linux
(cd packaging && makepkg -si)

# macOS (.dmg)
./packaging/build_macos_dmg.sh
```

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) for required system libraries and development-mode runs.

## First launch

1. Start Vitter. The login screen generates a secondary-device QR code (`viber://auth?...`).
2. On your phone, open Viber, go to **More**, tap the QR scanner icon in the top-right corner and scan the code.
3. Approve the desktop sync prompt on your phone to import chats, groups, business threads, My Notes and media metadata into the local SQLite database.
4. You can re-trigger full chat and group recovery at any time from **Settings → Account → Sync now**.

## Features

| Task | How |
| --- | --- |
| Navigate chats | Switch between **All**, **Unread**, **Business**, **Contacts** and **Archived** tabs in the sidebar. |
| Organize personal notes | Open **My Notes** from the chat list or profile panel, check off tasks and toggle **Hide completed notes**. |
| Send rich media | Attach photos, videos, files, audio, voice recordings, locations, contacts, polls, stickers or GIFs, or drag and drop files directly onto the window. |
| Manage messages | Right-click any bubble to reply, forward, edit, pin, react, copy, save media, inspect edit history or delete (for me or for everyone). |
| Search everything | Use the sidebar search bar to filter chats and contacts or switch to **Messages** for full-text search across all chats. |
| Manage groups and contacts | Create groups, add or remove members, rename groups and contacts, block users or clear/archive/delete conversations. |
| Stay updated | Vitter checks GitHub Releases (`Gazyava-Technologies-LTD/Vitter`), verifies `SHA256SUMS` and installs updates in-app. |

## Privacy and Viber Plus

Vitter ships with built-in client-side privacy controls and Viber Plus customization options under **Settings → Privacy** and **Settings → Viber Plus**:

| Option | Default | Behavior |
| --- | --- | --- |
| Delete without a trace | On | Sends `OP 360` with `isSilent = 1` so deleted messages leave no placeholder notice. |
| Keep deleted messages | On | Preserves messages deleted by peers (`OP 362` / `OP 137`) and marks them with a badge. |
| Keep edit history | On | Records previous versions of edited messages (up to 25 entries), accessible from the `edited` label or context menu. |
| Hide typing status | Off | Blocks outgoing typing indicators (`OP 42` / `OP 103`). |
| Disable read receipts | Off | Clears local unread counts without sending read receipts (`OP 163` / `OP 129`). |
| Hide own / others' phone numbers | Off | Masks phone numbers locally in the UI and profile panels. |
| Save disappearing media | Always on | Allows saving downloaded media from the message context menu across all media types. |
| Viber Plus app icons & accents | Classic | 7 presets (Classic, Midnight, Gold, Neon, Emerald, Rose, Ocean) that restyle the accent palette and dynamically update the window and system tray icon on Windows. |
| Profile `PLUS` badge | On | Shows the `PLUS` pill next to your display name in the profile panel and account settings. |

## Shortcuts

| Shortcut | Action |
| --- | --- |
| `Enter` / `Shift+Enter` | Send message / insert a new line |
| `Ctrl+V` | Paste text or clipboard image directly into the active chat |
| `Ctrl+F` | Focus message search in the active chat |
| `Esc` | Cancel active reply, edit, search or close dialogs |

## Architecture

```text
Flutter desktop UI (lib/ui/, kequi)
        │  dart:ffi (JSON + event polling)
        ▼
vitter_core · Rust / Tokio (native/vitter_core/src/)
        │  Fake-TLS + SecureChannel (AES-256-CTR / HMAC-SHA256)
        ▼
Viber Service Node (aloha46.viber.com:5242) & Media CDN
```

[Flutter](lib/ui) renders chats, media lightboxes, profile panels and settings using `kequi`. The [Dart controller](lib/core/vitter_controller.dart) manages UI state, local preferences and notifications. The [Rust core](native/vitter_core/src) owns the SN transport, E2EE Double Ratchet and group chains, authenticated at-rest key storage (`keystore.rs`: AES-256-GCM `VIT1` envelopes with KEK sealed in Windows DPAPI, macOS Keychain or Linux Secret Service for `e2ee_state.json` and `account.device_key_hex`), local SQLite history (`vitter.db`, unencrypted messages table) and CDN media encryption.

## Development

Run the full test suite and static analysis from the repository root:

```powershell
cargo +stable-x86_64-pc-windows-msvc test --manifest-path native/Cargo.toml
flutter analyze
flutter test
```

## Documentation

The following guides are in Russian.

| Guide | Contents |
| --- | --- |
| [Development](docs/DEVELOPMENT.md) | Toolchains, builds, packaging and quality checks |
| [Architecture](docs/ARCHITECTURE.md) | FFI, Rust core modules, E2EE, SQLite schema and Windows shell |
| [Protocol](docs/PROTOCOL.md) | Viber Desktop wire protocol, Fake-TLS, KDF, QR login and opcodes |
| [Contributing](CONTRIBUTING.md) | Project conventions and the pull request checklist |

<div align="center">
<sub>Vitter and its bundled <a href="kequi">kequi</a> package are licensed under <a href="LICENSE">AGPL-3.0</a>. Built with <a href="https://flutter.dev/">Flutter</a> and <a href="https://www.rust-lang.org/">Rust</a>.</sub>
</div>
