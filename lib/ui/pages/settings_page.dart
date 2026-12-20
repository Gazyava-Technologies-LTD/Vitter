import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

import '../../core/app_strings.dart';
import '../../core/desktop_shell.dart';
import '../../core/file_cache.dart';
import '../../core/update_service.dart';
import '../../core/vitter_controller.dart';
import '../widgets/update_dialog.dart';

class SettingsPage extends StatefulWidget {
  const SettingsPage({super.key, required this.controller});

  final VitterController controller;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  bool _checkingUpdate = false;
  int _mediaCacheBytes = 0;

  @override
  void initState() {
    super.initState();
    _refreshCacheSize();
  }

  Future<void> _refreshCacheSize() async {
    final sz = await widget.controller.getMediaCacheSizeBytes();
    if (mounted) {
      setState(() => _mediaCacheBytes = sz);
    }
  }

  Future<void> _checkForUpdates() async {
    setState(() => _checkingUpdate = true);
    try {
      final info = await UpdateService.checkForUpdate(force: true);
      if (!mounted) return;
      final tr = AppStrings.of(context);
      if (info != null && info.hasNewVersion) {
        await showUpdateDialog(context, info, controller: widget.controller);
      } else {
        LiquidToast.show(
          LiquidToast(
            icon: Icons.check_circle_outline_rounded,
            color: Theme.of(context).colorScheme.primaryContainer,
            ink: Theme.of(context).colorScheme.onPrimaryContainer,
            message: Text(tr.upToDate),
          ),
        );
      }
    } catch (e) {
      if (!mounted) return;
      final tr = AppStrings.of(context);
      LiquidToast.show(
        LiquidToast(
          icon: Icons.error_outline_rounded,
          color: Theme.of(context).colorScheme.error,
          ink: Theme.of(context).colorScheme.onError,
          message: Text(tr.updateErrorMsg(e)),
        ),
      );
    } finally {
      if (mounted) setState(() => _checkingUpdate = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);
    final ctrl = widget.controller;
    final acc = ctrl.account;

    return Scaffold(
      appBar: AppBar(
        title: Text(tr.navSettings),
      ),
      body: ListenableBuilder(
        listenable: ctrl,
        builder: (context, _) {
          return Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 680),
              child: ListView(
                padding: const EdgeInsets.all(20),
                children: [
                  // Account card
                  if (acc.phone.isNotEmpty || acc.contactId.isNotEmpty) ...[
                    _SectionTitle(tr.settingsAccount),
                    Card(
                      elevation: 0,
                      color: cs.surfaceContainerLow,
                      child: Column(
                        children: [
                          ListTile(
                            leading: FileMediaCache.exists(acc.avatarPath)
                                ? CircleAvatar(
                                    radius: 20,
                                    backgroundImage:
                                        FileMediaCache.resizedFileImage(
                                      acc.avatarPath,
                                      cacheWidth: 96,
                                    ),
                                  )
                                : const CircleAvatar(
                                    radius: 20,
                                    child: Icon(Icons.person_rounded),
                                  ),
                            title: Text(
                              acc.displayName.isNotEmpty &&
                                      !(ctrl.hideOwnPhone &&
                                          acc.displayName == acc.phone)
                                  ? acc.displayName
                                  : (!ctrl.hideOwnPhone && acc.phone.isNotEmpty
                                      ? acc.phone
                                      : 'Viber'),
                            ),
                            subtitle: Text(
                              [
                                if (acc.phone.isNotEmpty)
                                  (ctrl.hideOwnPhone
                                      ? tr.phoneHiddenLabel
                                      : acc.phone),
                                acc.engineVersion,
                              ].join(' · '),
                            ),
                          ),
                          ListTile(
                            leading: const Icon(Icons.sync_rounded),
                            title: Text(tr.syncHistoryTitle),
                            subtitle: Text(tr.syncHistoryDesc),
                            trailing: FilledButton.tonal(
                              onPressed: ctrl.startHistorySync,
                              child: Text(tr.syncHistoryStart),
                            ),
                          ),
                          ListTile(
                            leading: Icon(
                              Icons.logout_rounded,
                              color: cs.error,
                            ),
                            title: Text(
                              tr.deactivateViber,
                              style: TextStyle(color: cs.error),
                            ),
                            onTap: () {
                              ctrl.deactivateViber();
                              Navigator.of(context).pop();
                            },
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(height: 20),
                  ],

                  // Privacy
                  _SectionTitle(tr.settingsPrivacy),
                  Card(
                    elevation: 0,
                    color: cs.surfaceContainerLow,
                    child: Column(
                      children: [
                        SwitchListTile(
                          secondary: const Icon(Icons.visibility_off_rounded),
                          title: Text(tr.hideOwnPhoneTitle),
                          subtitle: Text(tr.hideOwnPhoneDesc),
                          value: ctrl.hideOwnPhone,
                          onChanged: ctrl.setHideOwnPhone,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.phone_disabled_rounded),
                          title: Text(tr.hideOthersPhonesTitle),
                          subtitle: Text(tr.hideOthersPhonesDesc),
                          value: ctrl.hideOthersPhones,
                          onChanged: ctrl.setHideOthersPhones,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.auto_delete_rounded),
                          title: Text(tr.deleteWithoutTraceTitle),
                          subtitle: Text(tr.deleteWithoutTraceDesc),
                          value: ctrl.deleteWithoutTrace,
                          onChanged: ctrl.setDeleteWithoutTrace,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.restore_from_trash_rounded),
                          title: Text(tr.keepDeletedMessagesTitle),
                          subtitle: Text(tr.keepDeletedMessagesDesc),
                          value: ctrl.keepDeletedMessages,
                          onChanged: ctrl.setKeepDeletedMessages,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.history_rounded),
                          title: Text(tr.keepEditHistoryTitle),
                          subtitle: Text(tr.keepEditHistoryDesc),
                          value: ctrl.keepEditHistory,
                          onChanged: ctrl.setKeepEditHistory,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.keyboard_hide_rounded),
                          title: Text(tr.hideTypingStatusTitle),
                          subtitle: Text(tr.hideTypingStatusDesc),
                          value: ctrl.hideTypingStatus,
                          onChanged: ctrl.setHideTypingStatus,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.mark_chat_unread_rounded),
                          title: Text(tr.hideReadReceiptsTitle),
                          subtitle: Text(tr.hideReadReceiptsDesc),
                          value: ctrl.hideReadReceipts,
                          onChanged: ctrl.setHideReadReceipts,
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 20),

                  // Appearance
                  _SectionTitle(tr.settingsAppearance),
                  Card(
                    elevation: 0,
                    color: cs.surfaceContainerLow,
                    child: Column(
                      children: [
                        ListTile(
                          leading: const Icon(Icons.palette_rounded),
                          title: Text(tr.settingsTheme),
                          trailing: SegmentedButton<ThemeMode>(
                            segments: [
                              ButtonSegment(
                                value: ThemeMode.system,
                                label: Text(tr.themeSystem),
                              ),
                              ButtonSegment(
                                value: ThemeMode.light,
                                label: Text(tr.themeLight),
                              ),
                              ButtonSegment(
                                value: ThemeMode.dark,
                                label: Text(tr.themeDark),
                              ),
                            ],
                            selected: {ctrl.themeMode},
                            onSelectionChanged: (s) =>
                                ctrl.setThemeMode(s.first),
                          ),
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.color_lens_rounded),
                          title: Text(tr.settingsDynamicColor),
                          value: ctrl.useDynamicColor,
                          onChanged: ctrl.setUseDynamicColor,
                        ),
                        ListTile(
                          leading: const Icon(Icons.language_rounded),
                          title: Text(tr.settingsLanguage),
                          trailing: SegmentedButton<String>(
                            segments: [
                              ButtonSegment(
                                value: '',
                                label: Text(tr.langSystem),
                              ),
                              ButtonSegment(
                                value: 'ru',
                                label: Text(tr.langRu),
                              ),
                              ButtonSegment(
                                value: 'en',
                                label: Text(tr.langEn),
                              ),
                            ],
                            selected: {ctrl.localeOverride?.languageCode ?? ''},
                            onSelectionChanged: (s) {
                              final code = s.first;
                              ctrl.setLocaleOverride(
                                code.isEmpty ? null : Locale(code),
                              );
                            },
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 20),

                  // Notifications & Tray
                  _SectionTitle(tr.settingsNotifications),
                  Card(
                    elevation: 0,
                    color: cs.surfaceContainerLow,
                    child: Column(
                      children: [
                        SwitchListTile(
                          secondary: const Icon(Icons.notifications_rounded),
                          title: Text(tr.enableNotificationsTitle),
                          value: ctrl.notificationsEnabled,
                          onChanged: ctrl.setNotificationsEnabled,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.volume_up_rounded),
                          title: Text(tr.notificationSoundTitle),
                          value: ctrl.notificationSound,
                          onChanged: ctrl.setNotificationSound,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.picture_in_picture_alt_rounded),
                          title: Text(tr.minimizeToTrayTitle),
                          value: ctrl.minimizeToTray,
                          onChanged: ctrl.setMinimizeToTray,
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 20),

                  // Media & Cache
                  _SectionTitle(tr.settingsMediaCache),
                  Card(
                    elevation: 0,
                    color: cs.surfaceContainerLow,
                    child: Column(
                      children: [
                        SwitchListTile(
                          secondary: const Icon(Icons.photo_rounded),
                          title: Text(tr.autoDownloadPhotosTitle),
                          value: ctrl.autoDownloadPhotos,
                          onChanged: ctrl.setAutoDownloadPhotos,
                        ),
                        SwitchListTile(
                          secondary: const Icon(Icons.videocam_rounded),
                          title: Text(tr.autoDownloadVideosTitle),
                          value: ctrl.autoDownloadVideos,
                          onChanged: ctrl.setAutoDownloadVideos,
                        ),
                        ListTile(
                          leading: const Icon(Icons.cleaning_services_rounded),
                          title: Text(tr.mediaCacheSizeTitle),
                          subtitle: Text(formatBytes(_mediaCacheBytes)),
                          trailing: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              if (ctrl.dataDirPath != null)
                                IconButton(
                                  tooltip: tr.openFolderBtn,
                                  onPressed: () => DesktopShell.openPathInFileManager(
                                    p.join(ctrl.dataDirPath!, 'media'),
                                  ),
                                  icon: const Icon(Icons.folder_open_rounded),
                                ),
                              const SizedBox(width: 4),
                              FilledButton.tonal(
                                onPressed: _mediaCacheBytes > 0
                                    ? () async {
                                        await ctrl.clearMediaCache();
                                        await _refreshCacheSize();
                                        if (!context.mounted) return;
                                        LiquidToast.show(
                                          LiquidToast(
                                            icon: Icons.check_circle_outline_rounded,
                                            color: cs.primaryContainer,
                                            ink: cs.onPrimaryContainer,
                                            message: Text(tr.cacheClearedToast),
                                          ),
                                        );
                                      }
                                    : null,
                                child: Text(tr.clearCacheBtn),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 20),

                  // Updates (Material Share style)
                  _SectionTitle(tr.settingsUpdates),
                  Card(
                    elevation: 0,
                    color: cs.surfaceContainerLow,
                    child: ListTile(
                      leading: const Icon(Icons.system_update_alt_rounded),
                      title: Text('Vitter v$currentAppVersion'),
                      subtitle: Text(
                        'GitHub Releases · Ed25519 SHA256SUMS (${UpdateService.owner}/${UpdateService.repo})',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: cs.onSurfaceVariant,
                        ),
                      ),
                      trailing: _checkingUpdate
                          ? const SizedBox(
                              width: 22,
                              height: 22,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : FilledButton.tonal(
                              onPressed: _checkForUpdates,
                              child: Text(tr.checkUpdates),
                            ),
                    ),
                  ),
                  const SizedBox(height: 20),

                  // Autonomous Core
                  _SectionTitle(tr.settingsEngine),
                  Card(
                    elevation: 0,
                    color: cs.surfaceContainerLow,
                    child: ListTile(
                      leading: Icon(
                        ctrl.coreLoaded
                            ? Icons.memory_rounded
                            : Icons.error_outline_rounded,
                        color: ctrl.coreLoaded ? cs.primary : cs.error,
                      ),
                      title: Text(
                        ctrl.coreLoaded
                            ? tr.coreStatusReady
                            : 'vitter_core not loaded',
                      ),
                      subtitle: Text(
                        [
                          if (ctrl.coreLibraryPath != null)
                            ctrl.coreLibraryPath!,
                          if (ctrl.dataDirPath != null) ctrl.dataDirPath!,
                        ].join('\n'),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }
}

class _SectionTitle extends StatelessWidget {
  const _SectionTitle(this.text);
  final String text;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 0, 8, 8),
      child: Text(
        text,
        style: theme.textTheme.titleSmall?.copyWith(
          color: theme.colorScheme.primary,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }
}
