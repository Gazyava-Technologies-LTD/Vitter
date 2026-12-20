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

- **`ffi.rs`**: экспорт C-ABI (`vitter_init`, `vitter_start_qr_login`, `vitter_poll_event`, `vitter_get_status`, `vitter_get_chats`, `vitter_get_messages`, `vitter_get_participants`, `vitter_get_contacts`, `vitter_send_message`, `vitter_send_typing`, `vitter_mark_chat_read`, `vitter_download_media`, `vitter_command`, `vitter_query`, `vitter_free_string`).
- **`engine.rs`**: основной событийный цикл, управление SN-подключением с автопереподключением, диспетчеризация команд `Command` и входящих опкодов, подавление уведомлений о стартовом бэклоге, обработка `OP_DISCONNECT_NOTIFICATION` (5) и полного сброса сессии при `OP_SECONDARY_UNREGISTERED_NOTIFY` (191), а также применение флагов приватности (`morphe_keep_deleted`, `morphe_keep_edit_history`, `morphe_hide_typing`, `morphe_hide_read_receipts`).
- **`transport.rs`**: TCP-клиент до Service Node, обёртка Fake-TLS (ClientHello / ChangeCipherSpec / ApplicationData) и `SecureChannel` с шифрованием `AES-256-CTR` и контролем целостности `HMAC-SHA256`.
- **`codec.rs` и `messages.rs`**: позиционный бинарный `Reader` / `Writer` для `SimpleRTTI`, кодеки и декодеры всех поддерживаемых не-звонковых пакетов Viber SN (включая `OP 335`/`337`, `OP 360`/`362`, `OP 483`/`485`, `OP 129`/`163`, `OP 305`/`306`/`312`).
- **`crypto.rs`**: KDF для сеансовых ключей SN и расшифровка кода активации при вторичном QR-логине (X25519 + Salsa20).
- **`e2ee.rs`**: Double Ratchet для сессий с собеседниками и собственными устройствами, цепочки симметричных ключей групп (`OP 114` / `OP 312`), шифрование и расшифровка медиафайлов (`encrypt_viber_file` / `decrypt_viber_file`) и кросс-девайсной синхронизации (`encrypt_sync_data` / `decrypt_sync_data`). Состояние сохраняется в `e2ee.json`.
- **`storage.rs`**: хранилище SQLite (`vitter.db`) с неразрушающими миграциями и авторемонтом дублирующихся контактов и имён чатов (`repair_contacts_and_chat_names`). Хранит аккаунт, чаты, сообщения (включая `is_deleted_remotely` и JSON-массив `edit_history`), контакты, участников групп и таблицу `meta`.
- **`history_import.rs`**: разбор и импорт ZIP-архива истории чатов с телефона (личные диалоги, группы, «Мои заметки», миниатюры и `enc_params`).
- **`web_api.rs`**: XML-клиент активации (`SecondaryPreRegister`, `RegisterUser`, `ActivateUser`) и HTTP-клиент для скачивания и загрузки медиа через CDN Viber.

## 2. Состояние и модели (`lib/core/`)

- **`viber_models.dart`**: неизменяемые модели данных (`ViberAccount`, `ViberChat`, `ViberMessage`, `ViberEditHistoryEntry`, `ViberContact`, `ViberMember`, `ViberOnlineStatus`, `ViberSyncState`).
- **`vitter_core_ffi.dart`**: загрузка нативной библиотеки `vitter_core` под Windows/Linux/macOS и обёртки над C-функциями с автоматическим освобождением строк через `vitter_free_string`.
- **`vitter_controller.dart`**: единый `ChangeNotifier`-контроллер. Управляет инициализацией ядра, циклом опроса событий `CoreEvent`, кэшированием чатов, сообщений и контактов, черновиками (`drafts.json`), настройками интерфейса и приватности (`ui_prefs.json`), синхронизацией флагов приватности с ядром (`set_privacy_prefs`) и системными уведомлениями.
- **`desktop_shell.dart`**: обёртка над `MethodChannel('vitter/desktop')` (системный трей, сворачивание в трей, уведомления, drag-and-drop, динамическая иконка приложения на Windows) и кроссплатформенный запуск URL / файлового менеджера.
- **`update_service.dart`**: проверка релизов в `Gazyava-Technologies-LTD/Vitter`, подбор ассета под ОС и режим установки, проверка контрольных сумм `SHA256SUMS`.
- **`app_strings.dart`**: локализация интерфейса (русский и английский языки).

## 3. Интерфейс (`lib/ui/`) и нативный раннер

- **`theme.dart` и `main.dart`**: токены `ViberColors` (Dark и Light) поверх `kequi`, 7 пресетов `ViberPlusIconPreset` и кэширование `ThemeData` в `_VitterAppState`, чтобы переключение чатов и приход сообщений не перестраивали `MaterialApp`.
- **`pages/login_page.dart`**: экран QR-авторизации с отображением статуса подключения и синхронизации.
- **`pages/messenger_page.dart`**: основной экран мессенджера с боковой панелью, фильтрами чатов, виртуализированной лентой сообщений, контекстным меню, диалогом истории изменений, бейджем удалённых сообщений, записью голосовых, пикером эмодзи/стикеров/GIF и глобальным поиском.
- **`pages/settings_page.dart`**: настройки аккаунта, секция **Viber Plus** (выбор пресета иконки и значка `PLUS`), **Приватность** (все переключатели Morphe), оформление, уведомления, кэш медиа и проверка обновлений.
- **`widgets/profile_panel.dart` и `widgets/viber_message_content.dart`**: боковая панель информации о профиле/чате/группе с медиагалереей и рендер всех типов контента (текст, фото, видео, голосовые, файлы, ссылки, геопозиции, контакты, опросы, стикеры).
- **`windows/runner/flutter_window.cpp`**: Win32-интеграция системного трея (`Shell_NotifyIconW`), `WM_DROPFILES`, уведомлений и процедурная генерация 32-битных `HICON` (64×64 и 32×32) по SDF при переключении пресета Viber Plus.
