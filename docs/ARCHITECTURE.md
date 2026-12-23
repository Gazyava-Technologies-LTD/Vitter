# Архитектура Vitter

## Общая схема

Vitter состоит из двух слоёв, соединённых через C-ABI FFI:

```text
Flutter UI (Dart, Material Design 3 Expressive / kequi)
    │
    │  dart:ffi (vitter_core) + опрос очереди событий / JSON-команды
    ▼
Rust Core (native/vitter_core/src/engine.rs, transport.rs, e2ee.rs, storage.rs)
    │
    │  Fake-TLS + SecureChannel (AES-256-CTR + HMAC-SHA256) / HTTPS CDN
    ▼
Viber Service Node (aloha46.viber.com:5242) & Viber WebAPI / CDN
```

## 1. Rust-ядро (`native/vitter_core/src/`)

Ядро компилируется как динамическая библиотека (`vitter_core.dll`, `libvitter_core.so`, `libvitter_core.dylib`) и работает в собственном многопоточном рантайме `tokio`.

- **`ffi.rs`**: экспорт C-ABI (`vitter_init`, `vitter_poll_event`, `vitter_get_chats`, `vitter_get_messages`, `vitter_command`, `vitter_query`, `vitter_free_string` и др.). Каждый вызов защищён `catch_unwind`, глобальный слот использует `RwLock<Option<Arc<VitterEngine>>>` с восстановлением после poison, выделенные C-строки учитываются в реестре (защита от double-free), а `vitter_command` валидирует обязательные поля JSON.
- **`keystore.rs`**: аутентифицированное шифрование ключей на диске (`VIT1` конверт на AES-256-GCM со случайным 96-битным nonce и атомарной записью `tmp` → `sync_all()` → `rename()` → `fsync` родительского каталога на Unix). 256-битный KEK хранится в нативном Win32 DPAPI (`vitter.key.dpapi`) на Windows, в macOS Keychain (`security`) на macOS и в Freedesktop Secret Service (`secret-tool` / GNOME Keyring / KWallet) на Linux (с фолбэком на `0600` keyfile только в headless-окружении без системного хранилища).
- **`engine.rs`**: основной событийный цикл, управление SN-подключением с автопереподключением, отдельная очередь `events` и независимый `trace_log` (без блокировки `SharedState`), подавление уведомлений о стартовом бэклоге, обработка `OP_DISCONNECT_NOTIFICATION` (5) и полного сброса сессии при `OP_SECONDARY_UNREGISTERED_NOTIFY` (191), явный переход в `logged_out` с диагностикой при нечитаемом keystore, а также применение флагов приватности (`morphe_keep_deleted`, `morphe_keep_edit_history`, `morphe_hide_typing`, `morphe_hide_read_receipts`).
- **`transport.rs`**: TCP-клиент до Service Node, обёртка Fake-TLS и `SecureChannel` (`AES-256-CTR` + `HMAC-SHA256`) со строгой защитой от повтора кадров (`rx_counter`).
- **`codec.rs` и `messages.rs`**: позиционный бинарный `Reader` / `Writer` для `SimpleRTTI` с проверкой длины и route-magic заголовка (`MAX_PACKET_LEN`), кодеки и декодеры поддерживаемых не-звонковых пакетов Viber SN.
- **`crypto.rs`**: KDF для сеансовых ключей SN и расшифровка кода активации при вторичном QR-логине (X25519 + Salsa20).
- **`e2ee.rs`**: Double Ratchet для сессий с собеседниками и собственными устройствами с атомарной фиксацией состояния только после проверки MAC (`decrypt_peer_306`, `decrypt_group_312_with_thumb`, `decrypt_sync_data`, `decrypt_group_key_114`) и лимитом `MAX_MSG_SKIP`, цепочки симметричных ключей групп (`OP 114` / `OP 312`), аутентифицированная расшифровка медиафайлов (`decrypt_viber_file`). Состояние сохраняется зашифрованным в `e2ee_state.json` (при повреждении создаётся бэкап `.corrupt.<ts>` и возвращается ошибка).
- **`storage.rs`**: хранилище SQLite (`vitter.db`) с неразрушающими миграциями и авторемонтом дублирующихся контактов и имён чатов (`repair_contacts_and_chat_names`). Чувствительные поля (`messages.body`, `msg_info`, `enc_params_hex`, `reactions`, `edit_history`, `chats.last_message_text` и поля аккаунта `udid_hex`, `device_key_hex`, `phone_number`, `display_name`) шифруются на диске через `keystore.rs` (`enc:v1:...`, AES-256-GCM с прозрачной одноразовой миграцией `history_encryption_v1` и `VACUUM`). Поиск по сообщениям выполняется по расшифрованному тексту с поддержкой регистронезависимого Unicode.
- **`history_import.rs`**: разбор и импорт ZIP-архива истории чатов с телефона (личные диалоги, группы, «Мои заметки», миниатюры и `enc_params`).
- **`web_api.rs`**: XML-клиент активации (`SecondaryPreRegister`, `RegisterUser`, `ActivateUser`) и HTTP-клиент для скачивания и загрузки медиа через CDN Viber.

## 2. Состояние и модели (`lib/core/`)

- **`viber_models.dart`**: неизменяемые модели данных (`ViberAccount`, `ViberChat`, `ViberMessage`, `ViberEditHistoryEntry`, `ViberContact`, `ViberMember`, `ViberOnlineStatus`, `ViberSyncState`).
- **`vitter_core_ffi.dart`**: загрузка нативной библиотеки `vitter_core` под Windows/Linux/macOS и обёртки над C-функциями с автоматическим освобождением строк через `vitter_free_string`.
- **`vitter_controller.dart`**: единый `ChangeNotifier`-контроллер. Управляет инициализацией ядра, циклом опроса событий `CoreEvent`, кэшированием чатов, сообщений и контактов, черновиками (`drafts.json`), настройками интерфейса и приватности (`ui_prefs.json`), синхронизацией флагов приватности с ядром (`set_privacy_prefs`) и системными уведомлениями.
- **`desktop_shell.dart`**: обёртка над `MethodChannel('vitter/desktop')` (системный трей, сворачивание в трей, уведомления с аватарками, drag-and-drop файлов и динамическая смена иконки Viber Plus на Windows, Linux и macOS) и кроссплатформенный запуск URL / файлового менеджера.
- **`update_service.dart`**: проверка релизов в `Gazyava-Technologies-LTD/Vitter`, подбор ассета под ОС и режим установки, проверка контрольных сумм `SHA256SUMS`.
- **`app_strings.dart`**: локализация интерфейса (русский и английский языки).

## 3. Интерфейс (`lib/ui/`) и нативный раннер

- **`theme.dart` и `main.dart`**: токены `ViberColors` (Dark и Light) поверх `kequi`, 7 пресетов `ViberPlusIconPreset` и кэширование `ThemeData` в `_VitterAppState`, чтобы переключение чатов и приход сообщений не перестраивали `MaterialApp`.
- **`pages/login_page.dart`**: экран QR-авторизации с отображением статуса подключения и синхронизации.
- **`pages/messenger_page.dart`**: основной экран мессенджера с боковой панелью, фильтрами чатов, виртуализированной лентой сообщений, контекстным меню, диалогом истории изменений, бейджем удалённых сообщений, записью голосовых, пикером эмодзи/стикеров/GIF и глобальным поиском.
- **`pages/settings_page.dart`**: настройки аккаунта, секция **Viber Plus** (выбор пресета иконки и значка `PLUS`), **Приватность** (все переключатели Morphe), оформление, уведомления, кэш медиа и проверка обновлений.
- **`widgets/profile_panel.dart` и `widgets/viber_message_content.dart`**: боковая панель информации о профиле/чате/группе с медиагалереей и рендер всех типов контента (текст, фото, видео, голосовые, файлы, ссылки, геопозиции, контакты, опросы, стикеры).
- **Нативные раннеры (`windows/runner/flutter_window.cpp`, `linux/runner/my_application.cc`, `macos/Runner/MainFlutterWindow.swift`, `macos/Runner/AppDelegate.swift`)**: реализация `MethodChannel('vitter/desktop')` — системный трей (`Shell_NotifyIconW` на Windows; D-Bus `org.kde.StatusNotifierItem` + `com.canonical.dbusmenu` для KDE Plasma Wayland/X11, GNOME AppIndicator и Waybar с фолбэком на `GtkStatusIcon` для чистого X11; `NSStatusItem` на macOS), сворачивание в трей, нативная рамка KWin (SSD) в KDE, drag-and-drop файлов (`WM_DROPFILES` / `text/uri-list` / `NSDraggingDestination`), нативные уведомления (`org.freedesktop.Notifications` с `image-data` и фокусом окна по клику на Linux, `UNUserNotificationCenter` на macOS, Win32 balloon на Windows) и процедурная генерация иконок Viber Plus.
