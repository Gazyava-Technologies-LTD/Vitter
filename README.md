# Vitter

Cross-platform standalone desktop client for Rakuten Viber built with **Flutter** (`kequi` Material 3 Expressive UI) and an autonomous **Rust** protocol core (`native/vitter_core`, no `Viber.exe` required).

## Features

- **Autonomous Rust Core (`vitter_core`)**: Direct Viber SN protocol transport, QR secondary device login, SQLite storage with automatic migration/repair, history ZIP import, E2EE (`OP 305`/`306`/`312`, group keys `OP 114`, encrypted `OP 483` cross-device sync), media encryption/decryption, and full non-call opcode support.
- **Viber Desktop UI**: Chats, Groups, Communities, Business accounts, My Notes (with checkboxes), Contacts, Replies, Forwarding, Editing, Pinning, Reactions, Polls, Media lightbox, Voice recording, Drag-and-drop attachments, Global search, Native system tray & notifications.
- **Morphe Privacy & Viber Plus Patches Built-In**:
  - Delete without a trace (`OP 360 isSilent = 1`)
  - Keep deleted messages with a sender-deleted badge
  - Keep message edit history with version viewer
  - Hide typing status (`OP 42` / `OP 103`)
  - Disable read receipts / Ghost Read (`OP 163` / `OP 129`)
  - Save disappearing / secret media
  - Viber Plus app icon & accent presets (dynamic window + tray icon on Windows) and profile `PLUS` badge
- **Auto-Updates**: GitHub Releases updater with SHA-256 verification and in-app installer flow.

## Project Structure

- `lib/` — Flutter UI, controller (`VitterController`), FFI bindings (`VitterCoreFfi`), localization (RU/EN), and theme.
- `native/vitter_core/` — Standalone Rust crate compiled as a shared library (`vitter_core.dll` / `libvitter_core.so` / `libvitter_core.dylib`).
- `packaging/` — Release packaging scripts for Debian/Ubuntu (`build_linux_deb.sh`), Arch Linux (`PKGBUILD`), and macOS (`build_macos_dmg.sh`).
- `test/` — Flutter unit tests.

## Building from Source

### Prerequisites
- Flutter SDK (3.24+)
- Rust toolchain (`stable-x86_64-pc-windows-msvc` on Windows, `stable` on Linux/macOS)

### Windows
```powershell
cargo +stable-x86_64-pc-windows-msvc build --release --manifest-path native\Cargo.toml -p vitter_core
flutter build windows --release --no-tree-shake-icons
Copy-Item -Force native\target\release\vitter_core.dll build\windows\x64\runner\Release\vitter_core.dll
```

### Linux / macOS
See [packaging/build_linux_deb.sh](packaging/build_linux_deb.sh), [packaging/PKGBUILD](packaging/PKGBUILD), and [packaging/build_macos_dmg.sh](packaging/build_macos_dmg.sh).

## Running Tests

```powershell
cargo +stable-x86_64-pc-windows-msvc test --manifest-path native\Cargo.toml
flutter analyze
flutter test
```
