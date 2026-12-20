# Vitter

Кроссплатформенный десктопный клиент для Rakuten Viber на Flutter (UI-библиотека `kequi`, Material 3 Expressive) с автономным ядром протокола на Rust (`native/vitter_core`). Приложение работает напрямую с серверами Viber и не требует установленного или запущенного `Viber.exe`.

## Возможности

- **Автономное ядро на Rust (`vitter_core`)**: транспорт Viber SN (Fake-TLS + `SecureChannel`), вторичная авторизация по QR-коду, локальная база SQLite с автомиграциями, импорт истории из ZIP-архива, сквозное шифрование (E2EE: `OP 305`/`306`/`312`, групповые ключи `OP 114`, шифрованная синхронизация `OP 483`), загрузка и расшифровка медиафайлов, поддержка не-звонковых опкодов.
- **Функции мессенджера**: личные чаты, группы, сообщества, бизнес-аккаунты, «Мои заметки» с чекбоксами, контакты, ответы, пересылка, редактирование, закрепление, реакции, опросы, просмотр фото, запись голосовых сообщений, перетаскивание файлов (drag-and-drop), глобальный поиск по сообщениям, системный трей и уведомления.
- **Встроенные функции приватности (Morphe и Viber Plus)**:
  - удаление сообщений без следа (`OP 360`, флаг `isSilent = 1`);
  - сохранение удалённых собеседником сообщений с бейджем «Удалено собеседником»;
  - сохранение истории изменений сообщений с просмотром предыдущих версий;
  - скрытие статуса набора текста (`OP 42` / `OP 103`);
  - скрытие отметок о прочтении (`OP 163` / `OP 129`);
  - сохранение исчезающих и секретных медиафайлов;
  - 7 пресетов иконки и акцентной темы Viber Plus (на Windows иконка окна и трея перерисовывается динамически) и значок `PLUS` в профиле.
- **Автообновления**: проверка GitHub Releases (`Gazyava-Technologies-LTD/Vitter`), сверка SHA-256 и запуск установки.

## Структура репозитория

| Путь | Назначение |
| :--- | :--- |
| `lib/` | Интерфейс Flutter, контроллер (`VitterController`), FFI-обвязка (`VitterCoreFfi`), локализация (RU/EN), темы |
| `native/vitter_core/` | Автономное ядро на Rust, собираемое в динамическую библиотеку (`vitter_core.dll` / `libvitter_core.so` / `libvitter_core.dylib`) |
| `kequi/` | Встроенная библиотека UI-компонентов и шейдеров Material 3 Expressive |
| `windows/`, `linux/`, `macos/` | Нативные раннеры Flutter (включая системный трей, уведомления и динамическую иконку на Windows) |
| `packaging/` | Скрипты сборки релизных пакетов для Debian/Ubuntu (`.deb`), Arch Linux (`PKGBUILD`) и macOS (`.dmg`) |
| `test/` | Модульные тесты Flutter |
| `docs/` | Техническая документация проекта |

## Документация

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — архитектура Flutter + FFI + Rust, слои ядра, схема БД и синхронизация.
- [docs/BUILDING.md](docs/BUILDING.md) — сборка из исходников, тестирование, упаковка пакетов и релизы.
- [docs/PROTOCOL.md](docs/PROTOCOL.md) — спецификация бинарного протокола Viber Desktop (Fake-TLS, KDF, QR-авторизация, `SimpleRTTI`, опкоды).

## Быстрый старт (Windows)

```powershell
cargo +stable-x86_64-pc-windows-msvc build --release --manifest-path native/Cargo.toml -p vitter_core
flutter build windows --release --no-tree-shake-icons
Copy-Item -Force native/target/release/vitter_core.dll build/windows/x64/runner/Release/vitter_core.dll
```

Инструкции для Linux, macOS и запуска тестов приведены в [docs/BUILDING.md](docs/BUILDING.md).
