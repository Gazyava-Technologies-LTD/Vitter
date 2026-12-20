# Сборка, тестирование и упаковка Vitter

## Требования

- **Flutter SDK**: 3.24 или новее (Dart SDK `^3.13.0`).
- **Rust**: `stable` (`cargo`, `rustc`). На Windows требуется тулчейн MSVC (`stable-x86_64-pc-windows-msvc`) и Visual Studio Build Tools с C++ (для раннера Windows и линковки Rust).
- **Linux**: `clang`, `cmake`, `ninja-build`, `pkg-config`, `libgtk-3-dev`, `liblzma-dev`, `dpkg-deb` (для `.deb`).
- **macOS**: Xcode Command Line Tools и `hdiutil` (для `.dmg`).

## Сборка из исходников

### Windows (PowerShell)

1. Соберите release-библиотеку Rust:

```powershell
cargo +stable-x86_64-pc-windows-msvc build --release --manifest-path native/Cargo.toml -p vitter_core
```

2. Соберите release-приложение Flutter:

```powershell
flutter build windows --release --no-tree-shake-icons
```

3. Скопируйте `vitter_core.dll` рядом с исполняемым файлом:

```powershell
Copy-Item -Force native/target/release/vitter_core.dll build/windows/x64/runner/Release/vitter_core.dll
```

Готовое приложение находится в `build/windows/x64/runner/Release/vitter.exe`.

### Debian / Ubuntu (`.deb`)

Скрипт `packaging/build_linux_deb.sh` собирает `libvitter_core.so`, Flutter release bundle и упаковывает `.deb` в `build/`:

```bash
chmod +x packaging/build_linux_deb.sh
./packaging/build_linux_deb.sh
```

### Arch Linux (`PKGBUILD`)

Пакет собирается из `packaging/PKGBUILD`:

```bash
cd packaging
makepkg -si
```

### macOS (`.dmg`)

Скрипт `packaging/build_macos_dmg.sh` собирает `libvitter_core.dylib`, `vitter.app` и создаёт `.dmg` в `build/`:

```bash
chmod +x packaging/build_macos_dmg.sh
./packaging/build_macos_dmg.sh
```

## Запуск тестов и статического анализа

### Rust (`vitter_core`)

```powershell
cargo +stable-x86_64-pc-windows-msvc test --manifest-path native/Cargo.toml
```

На Linux и macOS:

```bash
cargo test --manifest-path native/Cargo.toml
```

По умолчанию интеграционные `live_tests` помечены `#[ignore]`, чтобы не требовать активного сетевого аккаунта при обычном прогоне.

### Flutter

```bash
flutter analyze
flutter test
```

## Автообновления и формат релизов

Клиент проверяет последний релиз в репозитории `Gazyava-Technologies-LTD/Vitter` через GitHub Releases API (`lib/core/update_service.dart`).

Поддерживаемые релизные ассеты:
- Windows: установщик (`*setup*.exe` / `*installer*.exe`) или portable-архив (`.zip`).
- Linux: пакет `.deb` (Debian/Ubuntu) или `.pkg.tar.zst` (Arch Linux).
- macOS: образ `.dmg`.

При наличии в релизе файла `SHA256SUMS` (формат `<64-hex-sha256>  <filename>`) клиент проверяет контрольную сумму скачанного файла перед установкой.
