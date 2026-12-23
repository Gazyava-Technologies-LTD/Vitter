# Разработка и сборка

## Необходимые инструменты

### Общие
- [Flutter SDK](https://docs.flutter.dev/get-started/install) (3.24 или новее, Dart SDK `^3.13.0`)
- [Rust](https://rustup.rs/) (`rustup` + `cargo`)
- Git

### Windows
- Visual Studio 2022 или Build Tools for Visual Studio с рабочей нагрузкой **Desktop development with C++** (включая MSVC и CMake).
- Для сборки Rust-ядра используется toolchain `stable-x86_64-pc-windows-msvc`:
  ```powershell
  rustup toolchain install stable-x86_64-pc-windows-msvc
  ```

### Linux / macOS
- На Debian и Ubuntu установите `clang cmake ninja-build pkg-config libgtk-3-dev liblzma-dev dpkg-deb libsecret-tools` (`secret-tool` используется для хранения мастер-ключа в GNOME Keyring / KWallet).
- На Arch Linux установите `base-devel clang cmake ninja gtk3 libsecret`.
- На macOS установите Xcode Command Line Tools (для хранения мастер-ключа используется системный macOS Keychain).

## Сборка и запуск в режиме разработки

### Windows (PowerShell)

1. Соберите нативную библиотеку Rust:
   ```powershell
   cargo +stable-x86_64-pc-windows-msvc build --release --manifest-path native/Cargo.toml -p vitter_core
   ```
2. Установите зависимости Flutter и соберите приложение:
   ```powershell
   flutter pub get
   flutter build windows --release --no-tree-shake-icons
   Copy-Item -Force native/target/release/vitter_core.dll build/windows/x64/runner/Release/vitter_core.dll
   ```
3. Запустите клиент:
   ```powershell
   .\build\windows\x64\runner\Release\vitter.exe
   ```

Для отладочного запуска через `flutter run -d windows` убедитесь, что `vitter_core.dll` собрана в `native/target/release/` или `native/target/debug/`.

## Упаковка релизных пакетов

Готовые скрипты сборки находятся в каталоге `packaging/`:

- **Debian / Ubuntu (`.deb`)**:
  ```bash
  chmod +x packaging/build_linux_deb.sh
  ./packaging/build_linux_deb.sh
  ```
- **Arch Linux (`PKGBUILD`)**:
  ```bash
  cd packaging
  makepkg -si
  ```
- **macOS (`.dmg`)**:
  ```bash
  chmod +x packaging/build_macos_dmg.sh
  ./packaging/build_macos_dmg.sh
  ```

Релизные артефакты для автообновления (`lib/core/update_service.dart`) собираются и публикуются workflow `.github/workflows/release.yml` в GitHub Releases репозитория `Gazyava-Technologies-LTD/Vitter` вместе с `SHA256SUMS` и подписью `SHA256SUMS.sig` (при наличии секрета `VITTER_RELEASE_SIGNING_KEY`). Автоматические проверки Rust, Flutter и кроссплатформенных сборок выполняются в `.github/workflows/ci.yml`.

## Рабочие файлы приложения

Данные аккаунта, база сообщений `vitter.db` (с AES-256-GCM шифрованием переписки, метаданных и секретов аккаунта через `keystore.rs`), зашифрованный `e2ee_state.json`, настройки `ui_prefs.json`, черновики `drafts.json` и кэш медиафайлов хранятся в пользовательском каталоге `ApplicationSupport/vitter` (через `path_provider`), отдельно от репозитория. Мастер-ключ защищён Win32 DPAPI (`vitter.key.dpapi`) на Windows, macOS Keychain на macOS и Freedesktop Secret Service на Linux.

## Проверки качества

Перед отправкой изменений выполните из корня репозитория:

```powershell
# Rust (Windows MSVC)
cargo +stable-x86_64-pc-windows-msvc test --manifest-path native/Cargo.toml

# Flutter / Dart
flutter analyze
flutter test
```

На Linux и macOS:

```bash
cargo test --manifest-path native/Cargo.toml
flutter analyze
flutter test
```

Интеграционные `live_tests` в `native/vitter_core` помечены `#[ignore]` и не запускаются при обычном `cargo test`.
