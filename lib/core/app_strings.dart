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
      isRu ? 'Кроссплатформенный клиент Viber' : 'Cross-platform Viber client';

  // Navigation
  String get navChats => isRu ? 'Чаты' : 'Chats';
  String get navCalls => isRu ? 'Звонки' : 'Calls';
  String get navSettings => isRu ? 'Настройки' : 'Settings';

  // Login / Engine
  String get startingEngine =>
      isRu ? 'Запуск ядра Viber…' : 'Starting Viber engine…';
  String get downloadingEngine =>
      isRu ? 'Загрузка ядра Viber…' : 'Downloading Viber engine…';
  String get extractingEngine =>
      isRu ? 'Распаковка ядра Viber…' : 'Extracting Viber engine…';
  String get engineNotFoundTitle =>
      isRu ? 'Ядро Viber не найдено' : 'Viber engine not found';
  String get engineNotFoundDesc => isRu
      ? 'Vitter использует оригинальное ядро Viber в фоне без лишнего UI. Нажмите, чтобы скачать и распаковать его автоматически.'
      : 'Vitter runs the official Viber engine headlessly under the hood. Click below to download and unpack it automatically.';
  String get downloadEngineBtn =>
      isRu ? 'Скачать ядро Viber' : 'Download Viber engine';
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
      ? 'Подтвердите вход и синхронизацию истории на телефоне'
      : 'Confirm sign-in and history sync on your phone';

  // Chats & Messages
  String get searchChats => isRu ? 'Поиск чатов и сообщений…' : 'Search chats and messages…';
  String get noChatsYet => isRu ? 'Чаты пока не загружены' : 'No chats loaded yet';
  String get selectChatPrompt =>
      isRu ? 'Выберите чат слева, чтобы начать общение' : 'Select a chat on the left to start messaging';
  String get messageHint => isRu ? 'Написать сообщение…' : 'Write a message…';
  String get loadEarlier => isRu ? 'Загрузить ранние сообщения' : 'Load earlier messages';
  String get markAllRead => isRu ? 'Прочитать все' : 'Mark all read';
  String get muteChat => isRu ? 'Без звука' : 'Mute';
  String get unmuteChat => isRu ? 'Включить звук' : 'Unmute';
  String get leaveChat => isRu ? 'Покинуть чат' : 'Leave chat';
  String get audioCall => isRu ? 'Аудиозвонок' : 'Audio call';
  String get videoCall => isRu ? 'Видеозвонок' : 'Video call';
  String get endCall => isRu ? 'Завершить' : 'End call';
  String get attachFile => isRu ? 'Прикрепить файл' : 'Attach file';
  String get participants => isRu ? 'Участники' : 'Participants';
  String participantsCount(int n) =>
      isRu ? '$n участников' : '$n participants';
  String get adminBadge => isRu ? 'Админ' : 'Admin';
  String get noParticipants =>
      isRu ? 'Список участников пуст' : 'No participants found';

  // Settings
  String get settingsAccount => isRu ? 'Аккаунт Viber' : 'Viber Account';
  String get settingsMedia => isRu ? 'Медиа и устройства' : 'Media & Devices';
  String get settingsAutoDownload =>
      isRu ? 'Автозагрузка медиа' : 'Auto-download media';
  String get settingsAutoPlay =>
      isRu ? 'Автовоспроизведение видео' : 'Auto-play videos';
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
  String get settingsEngine => isRu ? 'Ядро и мост' : 'Engine & Bridge';
  String get deactivateViber =>
      isRu ? 'Деактивировать Viber на этом ПК' : 'Deactivate Viber on this PC';

  // History Sync (Viber.RestoreHistoryManager)
  String get syncHistoryTitle =>
      isRu ? 'Синхронизация истории чатов' : 'Sync chat history';
  String get syncHistoryDesc => isRu
      ? 'Перенести историю сообщений и чатов с вашего телефона в Vitter. Подтвердите запрос в Viber на телефоне.'
      : 'Transfer your messages and chats from your phone to Vitter. Approve the prompt in Viber on your phone.';
  String get syncHistoryStart =>
      isRu ? 'Синхронизировать с телефона' : 'Sync from phone';
  String get syncHistoryCancel => isRu ? 'Отменить' : 'Cancel';
  String get syncHistoryInProgress =>
      isRu ? 'Синхронизация истории…' : 'Syncing chat history…';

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
}
