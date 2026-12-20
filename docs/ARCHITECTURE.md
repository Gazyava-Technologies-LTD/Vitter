# Архитектура Vitter

Vitter разделён на два независимых слоя: кроссплатформенный интерфейс на Flutter и автономное ядро протокола на Rust (`native/vitter_core`), связанные через C ABI (`dart:ffi`).

## Общая схема

```text
Flutter UI (lib/ui/, kequi)
        |
VitterController (lib/core/vitter_controller.dart)
        |  JSON over C ABI (dart:ffi)
vitter_core FFI (native/vitter_core/src/ffi.rs)
        |  mpsc commands + event queue
VitterEngine (native/vitter_core/src/engine.rs)
   |             |              |               |
transport.rs  e2ee.rs      storage.rs      web_api.rs
(Fake-TLS,    (Double      (SQLite:        (Activation,
 SecureCh)     Ratchet,     chats, msgs,    CDN media
               group keys)  contacts, meta) up/download)
```

## Слой Rust (`native/vitter_core`)

Ядро компилируется как `cdylib` (`vitter_core.dll`, `libvitter_core.so`, `libvitter_core.dylib`) и запускает собственный `tokio` runtime в фоновом потоке.

### Модули ядра

| Файл | Ответственность |
| :--- | :--- |
| `src/ffi.rs` | Экспорт C ABI (`vitter_init`, `vitter_poll_event`, `vitter_get_chats`, `vitter_get_messages`, `vitter_command`, `vitter_query`, `vitter_free_string`) |
| `src/engine.rs` | Основной цикл подключения к SN, обработка команд от UI, диспетчеризация входящих опкодов, автопереподключение, дедупликация бэклога |
| `src/transport.rs` | TCP-соединение с Service Node (`aloha46.viber.com:5242`), обёртка Fake-TLS и `SecureChannel` (AES-256-CTR + HMAC-SHA256) |
| `src/codec.rs` | Бинарный `Reader` / `Writer` для сериализации `SimpleRTTI` (LE-числа, строки, массивы, `Extended`-поля) |
| `src/messages.rs` | Кодеки и декодеры пакетов Viber SN, таблица не-звонковых опкодов |
| `src/crypto.rs` | KDF для SN-сессии, QR-активация (X25519 + Salsa20) |
| `src/e2ee.rs` | Double Ratchet для 1:1 и своих устройств, симметричные цепочки ключей групп (`OP 114` / `OP 312`), шифрование медиафайлов и `OP 483` |
| `src/storage.rs` | SQLite-хранилище (`vitter.db`): аккаунт, чаты, сообщения, контакты, участники групп, настройки `meta`, авторемонт имён и дублей |
| `src/history_import.rs` | Разбор и импорт ZIP-архива истории чатов с основного устройства |
| `src/web_api.rs` | XML API активации (`SecondaryPreRegister`, `RegisterUser`, `ActivateUser`) и HTTP-клиент CDN для загрузки/скачивания медиа |

### Поток событий и команд

1. UI вызывает `VitterCoreFfi` (например, `sendMessage`, `command('delete_message', ...)`, `command('set_privacy_prefs', ...)`).
2. `ffi.rs` передаёт команду в `VitterEngine` через `mpsc::UnboundedSender<Command>`.
3. `engine.rs` обновляет SQLite, отправляет пакет в SN (если есть соединение) и кладёт событие (`CoreEvent`) в очередь.
4. `VitterController` опрашивает `vitter_poll_event` и обновляет состояние виджетов.

### Хранение данных

Рабочая директория приложения создаётся через `path_provider` (`getApplicationSupportDirectory()/vitter`):

- `vitter.db` — основная база SQLite (чаты, сообщения, контакты, `is_deleted_remotely`, `edit_history`, таблица `meta` с флагами приватности).
- `e2ee.json` — ключи и состояние сессий Double Ratchet / групповых цепочек.
- `ui_prefs.json` и `drafts.json` — настройки интерфейса (тема, язык, пресет Viber Plus, приватность) и черновики сообщений.
- `media/` — локальный кэш скачанных и расшифрованных фото, видео, файлов и аватаров.

## Слой Flutter (`lib/`)

| Файл / директория | Ответственность |
| :--- | :--- |
| `lib/main.dart` | Инициализация приложения, кэширование `ThemeData` (без лишних перерисовок при смене чатов), синхронизация иконки и трея |
| `lib/core/vitter_controller.dart` | Единый `ChangeNotifier`-контроллер: жизненный цикл ядра, список чатов и сообщений, настройки приватности и Viber Plus, уведомления |
| `lib/core/vitter_core_ffi.dart` | Загрузка динамической библиотеки `vitter_core` и привязки `dart:ffi` |
| `lib/core/viber_models.dart` | Неизменяемые модели `ViberAccount`, `ViberChat`, `ViberMessage`, `ViberEditHistoryEntry`, `ViberContact`, `ViberMember` |
| `lib/core/desktop_shell.dart` | `MethodChannel('vitter/desktop')`: трей, уведомления, drag-and-drop, смена цвета иконки окна/трея на Windows |
| `lib/core/update_service.dart` | Проверка обновлений на GitHub Releases, выбор ассета под платформу, проверка SHA-256 |
| `lib/ui/theme.dart` | Токены `ViberColors` (Dark/Light), пресеты `ViberPlusIconPreset` и сборка `ThemeData` поверх `kequi` |
| `lib/ui/pages/` | Экраны `login_page.dart`, `messenger_page.dart`, `settings_page.dart` |
| `lib/ui/widgets/` | Панель профиля (`profile_panel.dart`), рендер контента сообщений (`viber_message_content.dart`), фон чата, диалоги |

## Нативный раннер Windows (`windows/runner/`)

`windows/runner/flutter_window.cpp` реализует:
- иконку в системном трее (`Shell_NotifyIconW`) и контекстное меню;
- сворачивание в трей при закрытии окна (`setMinimizeToTray`);
- системные уведомления;
- приём перетаскиваемых файлов (`WM_DROPFILES`);
- динамическую генерацию 32-битных `HICON` (64x64 и 32x32) с антиалиасингом по SDF при выборе пресета иконки Viber Plus (`setAppIconColor`).
