import 'package:flutter/widgets.dart';

import 'desktop_shell.dart' as shell;

class AppStrings {
  const AppStrings(this.isRu);

  final bool isRu;

  static AppStrings of(BuildContext context) {
    final locale = Localizations.maybeLocaleOf(context);
    return AppStrings(locale?.languageCode == 'ru');
  }

  String formatBytes(int bytes) => shell.formatBytes(bytes);

  String get appName => 'Vitter';
  String get appSubtitle =>
      isRu ? 'Автономный кроссплатформенный клиент Viber' : 'Autonomous cross-platform Viber client';

  // Navigation
  String get navChats => isRu ? 'Чаты' : 'Chats';
  String get navBusiness => isRu ? 'Бизнес' : 'Business';
  String get navContacts => isRu ? 'Контакты' : 'Contacts';
  String get navSettings => isRu ? 'Настройки' : 'Settings';
  String get myNotesTitle => isRu ? 'Мои заметки' : 'My Notes';
  String get myNotesSubtitle =>
      isRu ? 'Личные заметки и сохранённые сообщения' : 'Personal notes & saved messages';
  String get businessChatSubtitle =>
      isRu ? 'Бизнес-чат' : 'Business chat';
  String get directChatSubtitle =>
      isRu ? 'Личный чат' : 'Direct chat';
  String get noBusinessChats =>
      isRu ? 'Бизнес-чаты пока не найдены' : 'No business chats yet';
  String get todayLabel => isRu ? 'Сегодня' : 'Today';
  String get yesterdayLabel => isRu ? 'Вчера' : 'Yesterday';
  String get openMediaLabel => isRu ? 'Открыть' : 'Open';
  String get downloadMediaLabel => isRu ? 'Скачать' : 'Download';
  String get downloadingMediaLabel => isRu ? 'Загрузка…' : 'Downloading…';
  String get videoLabel => isRu ? 'Видео' : 'Video';
  String get videoNoteLabel => isRu ? 'Видеосообщение' : 'Video note';
  String get voiceLabel => isRu ? 'Голосовое сообщение' : 'Voice message';
  String get fileLabel => isRu ? 'Файл' : 'File';
  String get stickerLabel => isRu ? 'Стикер' : 'Sticker';
  String get locationLabel => isRu ? 'Геолокация' : 'Location';
  String get openMapLabel => isRu ? 'Открыть на карте' : 'Open on map';
  String get openLinkLabel => isRu ? 'Открыть ссылку' : 'Open link';
  String get contactCardLabel => isRu ? 'Контакт' : 'Contact';
  String get pollLabel => isRu ? 'Опрос' : 'Poll';
  String get gifLabel => 'GIF';
  String get secretMediaLabel => isRu ? 'Секретное медиа' : 'Secret media';
  String get walletLabel => 'Viber Pay';

  // Profile & Chat Info Panel (1:1 Viber Desktop)
  String get chatInfoTitle => isRu ? 'Информация о чате' : 'Chat info';
  String get profileTitle => isRu ? 'Профиль' : 'Profile';
  String get myProfileTitle => isRu ? 'Мой профиль' : 'My profile';
  String get muteNotifications => isRu ? 'Без звука' : 'Mute';
  String get unmuteNotifications => isRu ? 'Вкл. звук' : 'Unmute';
  String get pinChat => isRu ? 'Закрепить' : 'Pin';
  String get unpinChat => isRu ? 'Открепить' : 'Unpin';
  String get searchInChat => isRu ? 'Поиск' : 'Search';
  String get searchInChatHint => isRu ? 'Поиск в этом чате…' : 'Search in this chat…';
  String get writeMessage => isRu ? 'Написать' : 'Message';
  String get copyPhone => isRu ? 'Скопировать' : 'Copy';
  String get copiedToast => isRu ? 'Скопировано' : 'Copied';
  String get sharedMediaTab => isRu ? 'Медиа' : 'Media';
  String get sharedFilesTab => isRu ? 'Файлы' : 'Files';
  String get sharedLinksTab => isRu ? 'Ссылки' : 'Links';
  String get noSharedMedia => isRu ? 'Общих фото и видео нет' : 'No shared media yet';
  String get noSharedFiles => isRu ? 'Общих файлов нет' : 'No shared files yet';
  String get noSharedLinks => isRu ? 'Общих ссылок нет' : 'No shared links yet';
  String get phoneNumberLabel => isRu ? 'Телефон' : 'Phone number';
  String get openMyNotes => isRu ? 'Открыть «Мои заметки»' : 'Open My Notes';
  String get noSearchMatches => isRu ? 'Ничего не найдено' : 'No matches found';

  // Login / Core
  String get startingEngine =>
      isRu ? 'Подключение к серверам Viber…' : 'Connecting to Viber servers…';
  String get retryConnect => isRu ? 'Повторить подключение' : 'Retry connection';
  String get loginTitle => isRu ? 'Вход в Viber' : 'Sign in to Viber';
  String get loginSubtitle => isRu
      ? 'Откройте Viber на телефоне → Ещё → QR-сканер и наведите камеру на код'
      : 'Open Viber on your phone → More → QR scanner and scan this code';
  String get qrExpired =>
      isRu ? 'QR-код устарел — обновите его' : 'QR code expired — refresh it';
  String get refreshQr => isRu ? 'Обновить QR' : 'Refresh QR';
  String get connectedToViber =>
      isRu ? 'Подключено к серверам Viber' : 'Connected to Viber servers';
  String get connectingToViber =>
      isRu ? 'Подключение к серверам Viber…' : 'Connecting to Viber servers…';
  String get activatingTitle =>
      isRu ? 'Активация устройства…' : 'Activating device…';
  String get activatingSubtitle => isRu
      ? 'Подтвердите вход и синхронизацию на телефоне'
      : 'Confirm sign-in and sync on your phone';

  // Chats & Messages
  String get searchChats => isRu ? 'Поиск чатов и контактов…' : 'Search chats and contacts…';
  String get noChatsYet => isRu ? 'Чаты пока не загружены' : 'No chats loaded yet';
  String get selectChatPrompt =>
      isRu ? 'Выберите чат слева, чтобы начать общение' : 'Select a chat on the left to start messaging';
  String get messageHint => isRu ? 'Написать сообщение…' : 'Write a message…';
  String get loadEarlier => isRu ? 'Загрузить ранние сообщения' : 'Load earlier messages';
  String get markAllRead => isRu ? 'Прочитать все' : 'Mark all read';
  String get syncNow => isRu ? 'Синхронизировать' : 'Sync now';
  String get participants => isRu ? 'Участники' : 'Participants';
  String participantsCount(int n) =>
      isRu ? '$n участников' : '$n participants';
  String get adminBadge => isRu ? 'Админ' : 'Admin';
  String get noParticipants =>
      isRu ? 'Список участников пуст' : 'No participants found';
  String typingLabel(String sender) =>
      isRu ? '$sender печатает…' : '$sender is typing…';
  String get noMessagesYet =>
      isRu ? 'Сообщений пока нет' : 'No messages yet';

  // Settings
  String get settingsAccount => isRu ? 'Аккаунт Viber' : 'Viber Account';
  String get settingsPrivacy => isRu ? 'Приватность' : 'Privacy';
  String get hideOwnPhoneTitle =>
      isRu ? 'Скрывать свой номер телефона' : 'Hide my phone number';
  String get hideOwnPhoneDesc => isRu
      ? 'Локально скрывает ваш номер в профиле и настройках'
      : 'Locally hides your phone number in profile and settings';
  String get hideOthersPhonesTitle =>
      isRu ? 'Скрывать чужие номера телефонов' : 'Hide others\' phone numbers';
  String get hideOthersPhonesDesc => isRu
      ? 'Скрывает номера собеседников в чатах, контактах и профилях'
      : 'Hides contact phone numbers in chats, contacts, and profiles';
  String get deleteWithoutTraceTitle =>
      isRu ? 'Удалять без следа' : 'Delete without a trace';
  String get deleteWithoutTraceDesc => isRu
      ? 'При удалении для всех не оставляет уведомление «Сообщение удалено» (как в патче Morphe)'
      : 'Deletes messages for everyone silently with no deleted-message notice';
  String get phoneHiddenLabel => isRu ? 'Номер скрыт' : 'Phone hidden';
  String get showPhoneTooltip => isRu ? 'Показать номер' : 'Show phone number';
  String get hidePhoneTooltip => isRu ? 'Скрыть номер' : 'Hide phone number';
  String get settingsLanguage => isRu ? 'Язык' : 'Language';
  String get langSystem => isRu ? 'Системный' : 'System';
  String get langRu => 'Русский';
  String get langEn => 'English';
  String get settingsNotifications =>
      isRu ? 'Уведомления и трей' : 'Notifications & Tray';
  String get enableNotificationsTitle =>
      isRu ? 'Показывать уведомления' : 'Show desktop notifications';
  String get notificationSoundTitle =>
      isRu ? 'Звук уведомлений' : 'Notification sound';
  String get minimizeToTrayTitle =>
      isRu ? 'Сворачивать в трей при закрытии' : 'Minimize to tray on close';
  String get settingsMediaCache => isRu ? 'Медиа и кэш' : 'Media & Cache';
  String get autoDownloadPhotosTitle =>
      isRu ? 'Автозагрузка фото' : 'Auto-download photos';
  String get autoDownloadVideosTitle =>
      isRu ? 'Автозагрузка видео' : 'Auto-download videos';
  String get mediaCacheSizeTitle =>
      isRu ? 'Размер кэша медиа' : 'Media cache size';
  String get clearCacheBtn => isRu ? 'Очистить' : 'Clear';
  String get cacheClearedToast => isRu ? 'Кэш очищен' : 'Cache cleared';
  String get openFolderBtn => isRu ? 'Открыть папку' : 'Open folder';
  String get unreadFilterTooltip =>
      isRu ? 'Только непрочитанные' : 'Unread only';
  String get draftPrefix => isRu ? 'Черновик: ' : 'Draft: ';
  String get settingsAppearance => isRu ? 'Оформление' : 'Appearance';
  String get settingsTheme => isRu ? 'Тема' : 'Theme';
  String get themeSystem => isRu ? 'Системная' : 'System';
  String get themeLight => isRu ? 'Светлая' : 'Light';
  String get themeDark => isRu ? 'Тёмная' : 'Dark';
  String get settingsDynamicColor =>
      isRu ? 'Динамические цвета системы' : 'System dynamic color';
  String get settingsUpdates => isRu ? 'Обновления' : 'Updates';
  String get checkUpdates =>
      isRu ? 'Проверить обновления' : 'Check for updates';
  String get upToDate =>
      isRu ? 'Установлена последняя версия' : 'You are up to date';
  String get settingsEngine => isRu ? 'Автономное ядро' : 'Autonomous Core';
  String get coreStatusReady =>
      isRu ? 'vitter_core (Rust) работает автономно без Viber.exe' : 'vitter_core (Rust) running standalone without Viber.exe';
  String get deactivateViber =>
      isRu ? 'Выйти из аккаунта на этом ПК' : 'Sign out on this PC';

  // History Sync
  String get syncHistoryTitle =>
      isRu ? 'Синхронизация чатов и групп' : 'Sync chats & groups';
  String get syncHistoryDesc => isRu
      ? 'Загрузить актуальный список групп, участников и контактов напрямую с серверов Viber.'
      : 'Fetch your latest groups, participants, and contacts directly from Viber servers.';
  String get syncHistoryStart =>
      isRu ? 'Синхронизировать сейчас' : 'Sync now';
  String get syncHistoryInProgress =>
      isRu ? 'Синхронизация…' : 'Syncing…';
  String get resyncMetadataBanner => isRu
      ? 'Обновите синхронизацию, чтобы загрузить ссылки, координаты и имена файлов'
      : 'Re-sync once to load links, locations, and file names';
  String get mediaExpiredLabel => isRu
      ? 'Медиа устарело на сервере Viber'
      : 'Media expired on Viber server';
  String get syncToLoadDetails =>
      isRu ? 'Нажмите для синхронизации' : 'Tap to sync details';
  String get linkLabel => isRu ? 'Ссылка' : 'Link';

  // Updates (1:1 with Material Share)
  String get updateAvailableTitle =>
      isRu ? 'Доступно обновление' : 'Update available';
  String get updateDownloading => isRu ? 'Загрузка…' : 'Downloading…';
  String get updateInstalling => isRu ? 'Установка…' : 'Installing…';
  String get updateSkip => isRu ? 'Пропустить' : 'Skip';
  String get updateLater => isRu ? 'Позже' : 'Later';
  String get updateNow => isRu ? 'Обновить' : 'Update';
  String get updateOpenRelease => isRu ? 'Открыть релиз' : 'Open release';
  String updateErrorMsg(Object err) =>
      isRu ? 'Ошибка обновления: $err' : 'Update failed: $err';

  // Message actions & context menu
  String get actionReply => isRu ? 'Ответить' : 'Reply';
  String get actionForward => isRu ? 'Переслать' : 'Forward';
  String get actionEdit => isRu ? 'Изменить' : 'Edit';
  String get actionDelete => isRu ? 'Удалить' : 'Delete';
  String get actionDeleteForMe => isRu ? 'Удалить для меня' : 'Delete for me';
  String get actionDeleteForAll =>
      isRu ? 'Удалить для всех' : 'Delete for everyone';
  String get actionPin => isRu ? 'Закрепить' : 'Pin';
  String get actionUnpin => isRu ? 'Открепить' : 'Unpin';
  String get actionCopy => isRu ? 'Копировать текст' : 'Copy text';
  String get actionSaveAs => isRu ? 'Сохранить как…' : 'Save as…';
  String get editedLabel => isRu ? 'ред.' : 'edited';
  String get pinnedMessageLabel =>
      isRu ? 'Закреплённое сообщение' : 'Pinned message';
  String get replyingToLabel => isRu ? 'Ответ на сообщение' : 'Replying to';
  String get editingMessageLabel =>
      isRu ? 'Редактирование сообщения' : 'Editing message';
  String get savedToast => isRu ? 'Файл сохранён' : 'File saved';
  String get forwardToTitle => isRu ? 'Переслать в чат' : 'Forward to chat';
  String get deleteMessageTitle =>
      isRu ? 'Удалить сообщение?' : 'Delete message?';

  // Attachments, pickers & voice recording
  String get attachTooltip => isRu ? 'Прикрепить' : 'Attach';
  String get attachPhotoVideo => isRu ? 'Фото или видео' : 'Photo or video';
  String get attachFile => isRu ? 'Файл' : 'File';
  String get attachLocation => isRu ? 'Геопозиция' : 'Location';
  String get attachContact => isRu ? 'Контакт' : 'Contact';
  String get attachPoll => isRu ? 'Опрос' : 'Poll';
  String get attachAudio => isRu ? 'Аудиофайл' : 'Audio file';
  String get recordVoiceTooltip =>
      isRu ? 'Записать голосовое' : 'Record voice message';
  String get stopRecordingTooltip =>
      isRu ? 'Остановить и отправить' : 'Stop and send';
  String get cancelRecordingTooltip => isRu ? 'Отменить запись' : 'Cancel';
  String get recordingVoiceLabel => isRu ? 'Запись…' : 'Recording…';
  String get emojiPickerTooltip =>
      isRu ? 'Эмодзи, стикеры и GIF' : 'Emoji, stickers & GIF';
  String get tabEmoji => isRu ? 'Эмодзи' : 'Emoji';
  String get tabStickers => isRu ? 'Стикеры' : 'Stickers';
  String get tabGif => 'GIF';
  String get chooseGifFile => isRu ? 'Выбрать GIF-файл' : 'Choose GIF file';
  String get sendGifUrlHint =>
      isRu ? 'Вставьте URL GIF или выберите файл…' : 'Paste GIF URL or pick file…';
  String get sendLabel => isRu ? 'Отправить' : 'Send';
  String get cancelLabel => isRu ? 'Отмена' : 'Cancel';
  String get createPollTitle => isRu ? 'Новый опрос' : 'Create poll';
  String get pollQuestionHint => isRu ? 'Вопрос опроса' : 'Poll question';
  String get pollOptionHint => isRu ? 'Вариант ответа' : 'Option';
  String get addOptionLabel => isRu ? 'Добавить вариант' : 'Add option';
  String pollVotesCount(int count) => isRu ? '$count гол.' : '$count votes';
  String get sendLocationTitle =>
      isRu ? 'Отправить геопозицию' : 'Send location';
  String get latitudeLabel => isRu ? 'Широта (lat)' : 'Latitude';
  String get longitudeLabel => isRu ? 'Долгота (lon)' : 'Longitude';
  String get addressOptionalLabel =>
      isRu ? 'Название места (необязательно)' : 'Place name (optional)';
  String get sendContactTitle => isRu ? 'Отправить контакт' : 'Send contact';
  String get pasteImagePrompt =>
      isRu ? 'Изображение из буфера обмена отправлено' : 'Clipboard image sent';
  String get dropFilesHint =>
      isRu ? 'Отпустите файлы для отправки в чат' : 'Drop files to send to chat';

  // Global search, online status, groups, contacts & chat management
  String get globalSearchMode => isRu ? 'Сообщения' : 'Messages';
  String get globalSearchEmpty =>
      isRu ? 'Введите запрос для поиска по всем чатам' : 'Type to search across all chats';
  String get onlineNowLabel => isRu ? 'в сети' : 'online';
  String get offlineLabel => isRu ? 'не в сети' : 'offline';
  String lastSeenLabel(String time) =>
      isRu ? 'был(а) в сети $time' : 'last seen $time';
  String get archivedChatsLabel => isRu ? 'Архив' : 'Archived';
  String get backToChatsLabel => isRu ? 'Назад к чатам' : 'Back to chats';
  String get actionArchive => isRu ? 'В архив' : 'Archive';
  String get actionUnarchive => isRu ? 'Из архива' : 'Unarchive';
  String get actionClearHistory => isRu ? 'Очистить историю' : 'Clear history';
  String get actionDeleteChat => isRu ? 'Удалить чат' : 'Delete chat';
  String get newGroupTitle => isRu ? 'Новая группа' : 'New group';
  String get groupNameHint => isRu ? 'Название группы' : 'Group name';
  String get selectMembersLabel =>
      isRu ? 'Выберите участников' : 'Select members';
  String get createLabel => isRu ? 'Создать' : 'Create';
  String get addContactTitle => isRu ? 'Новый контакт' : 'New contact';
  String get phoneNumberHint =>
      isRu ? 'Номер телефона (+375…)' : 'Phone number (+…)';
  String get contactNameHint => isRu ? 'Имя контакта' : 'Contact name';
  String get renameGroupTitle =>
      isRu ? 'Переименовать группу' : 'Rename group';
  String get renameContactTitle =>
      isRu ? 'Переименовать контакт' : 'Rename contact';
  String get addMembersTitle =>
      isRu ? 'Добавить участников' : 'Add members';
  String get removeMemberTooltip => isRu ? 'Исключить' : 'Remove';
  String get leaveGroupAction => isRu ? 'Покинуть группу' : 'Leave group';
  String get leaveGroupConfirm => isRu
      ? 'Выйти из этой группы и удалить чат?'
      : 'Leave this group and remove the chat?';
  String get blockContactAction => isRu ? 'Заблокировать' : 'Block contact';
  String get unblockContactAction =>
      isRu ? 'Разблокировать' : 'Unblock contact';
  String get blockedBadge => isRu ? 'Заблокирован' : 'Blocked';
  String get joinByLinkTitle =>
      isRu ? 'Войти по ссылке-приглашению' : 'Join via invite link';
  String get inviteLinkHint =>
      isRu ? 'Вставьте ссылку invite.viber.com/…' : 'Paste invite.viber.com/… link';
  String get openLabel => isRu ? 'Открыть' : 'Open';
  String get saveLabel => isRu ? 'Сохранить' : 'Save';
  String get notSentLabel => isRu ? 'Не отправлено' : 'Not sent';
  String get sendingLabel => isRu ? 'Отправка…' : 'Sending…';

  // Viber Desktop 1:1 sidebar & profile panel labels
  String get allFilterLabel => isRu ? 'Все' : 'All';
  String get unreadFilterLabel => isRu ? 'Непрочитанные' : 'Unread';
  String get showAllLabel => isRu ? 'Показать все' : 'Show all';
  String get hideAllLabel => isRu ? 'Свернуть' : 'Hide';
  String get gifsLabel => 'GIFs';
  String get encryptedLabel => isRu ? 'Зашифровано' : 'Encrypted';
  String get encryptedInfoDesc => isRu
      ? 'Сообщения защищены сквозным шифрованием Viber (E2EE).'
      : 'Messages are protected with Viber end-to-end encryption (E2EE).';
  String get hideCompletedNotesLabel =>
      isRu ? 'Скрыть выполненные заметки' : 'Hide completed notes';
  String get setBackgroundLabel => isRu ? 'Фон чата' : 'Set background';
  String get addShortLabel => isRu ? 'Добавить' : 'Add';
  String get photoMessagePreview => isRu ? 'Фотография' : 'Photo message';
  String get videoMessagePreview => isRu ? 'Видеосообщение' : 'Video message';
  String get fileMessagePreview => isRu ? 'Файл' : 'File message';
  String get voiceMessagePreview =>
      isRu ? 'Голосовое сообщение' : 'Voice message';
  String get stickerMessagePreview => isRu ? 'Стикер' : 'Sticker';
  String get gifMessagePreview => 'GIF';
  String get locationMessagePreview => isRu ? 'Геопозиция' : 'Location';
  String get contactMessagePreview => isRu ? 'Контакт' : 'Contact';
  String get linkMessagePreview => isRu ? 'Ссылка' : 'Link';
  String get businessMessagePreview =>
      isRu ? 'Бизнес-сообщение' : 'Business message';
  String get noUnreadChats =>
      isRu ? 'Нет непрочитанных чатов' : 'No unread chats';
  String get noArchivedChats =>
      isRu ? 'В архиве пока нет чатов' : 'No archived chats';
  String get qrScanHint => isRu
      ? 'Откройте Viber на телефоне → Ещё → значок QR в правом верхнем углу'
      : 'Open Viber on your phone → More → QR icon in the top-right corner';

  // Morphe privacy patches
  String get keepDeletedMessagesTitle => isRu
      ? 'Сохранять удалённые сообщения'
      : 'Keep deleted messages';
  String get keepDeletedMessagesDesc => isRu
      ? 'Не удалять сообщения, которые стёр собеседник, а помечать их бейджем'
      : 'Keep messages deleted by peers and mark them with a badge';
  String get keepEditHistoryTitle => isRu
      ? 'Сохранять историю изменений'
      : 'Keep edit history';
  String get keepEditHistoryDesc => isRu
      ? 'Записывать предыдущие версии отредактированных сообщений'
      : 'Store previous versions of edited messages';
  String get hideTypingStatusTitle => isRu
      ? 'Скрывать статус набора текста'
      : 'Hide typing status';
  String get hideTypingStatusDesc => isRu
      ? 'Не отправлять собеседникам индикатор «печатает…»'
      : 'Never send typing indicators to chats or groups';
  String get hideReadReceiptsTitle => isRu
      ? 'Скрывать отметки о прочтении'
      : 'Disable read receipts';
  String get hideReadReceiptsDesc => isRu
      ? 'Не отправлять синие галочки прочтения собеседникам (режим невидимки)'
      : 'Clear unread count locally without sending read receipts to peers';
  String get deletedBySenderBadge => isRu
      ? 'Удалено собеседником'
      : 'Deleted by sender';
  String get actionEditHistory => isRu
      ? 'История изменений'
      : 'Edit history';
  String get editHistoryTitle => isRu
      ? 'История изменений'
      : 'Edit history';
  String get editHistoryCurrent => isRu
      ? 'Текущая версия'
      : 'Current version';
  String get editHistoryPrevious => isRu
      ? 'Предыдущая версия'
      : 'Previous version';
  String get closeLabel => isRu ? 'Закрыть' : 'Close';

  // Viber Plus (Morphe UnlockViberPlusPatch)
  String get settingsViberPlus => 'Viber Plus';
  String get viberPlusAppIconTitle =>
      isRu ? 'Иконка приложения и акцент' : 'App icon & accent';
  String get viberPlusAppIconDesc => isRu
      ? 'Меняет иконку окна, трея и акцентную палитру Vitter'
      : 'Changes window icon, system tray icon, and Vitter accent palette';
  String get viberPlusBadgeTitle =>
      isRu ? 'Значок PLUS в профиле' : 'Show PLUS badge in profile';
  String get viberPlusBadgeDesc => isRu
      ? 'Отображать значок Viber Plus рядом с именем в вашем профиле'
      : 'Display the Viber Plus badge next to your name in profile and settings';
  String viberPlusPresetName(String id) => switch (id) {
        'classic' => isRu ? 'Классика' : 'Classic',
        'midnight' => isRu ? 'Полночь' : 'Midnight',
        'gold' => isRu ? 'Золото' : 'Gold',
        'neon' => isRu ? 'Неон' : 'Neon',
        'emerald' => isRu ? 'Изумруд' : 'Emerald',
        'rose' => isRu ? 'Роза' : 'Rose',
        'ocean' => isRu ? 'Океан' : 'Ocean',
        _ => id,
      };
}
