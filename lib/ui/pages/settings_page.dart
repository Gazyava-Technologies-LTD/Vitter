import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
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
    final st = ctrl.settings;

    return Scaffold(
      appBar: AppBar(
        title: Text(tr.navSettings),
      ),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: ListView(
            padding: const EdgeInsets.all(20),
            children: [
              // Account card
              if (acc.phone.isNotEmpty || acc.engineVersion.isNotEmpty) ...[
                _SectionTitle(tr.settingsAccount),
                Card(
                  elevation: 0,
                  color: cs.surfaceContainerLow,
                  child: Column(
                    children: [
                      ListTile(
                        leading: const Icon(Icons.person_rounded),
                        title: Text(acc.phone.isNotEmpty ? acc.phone : 'Viber'),
                        subtitle: Text(
                          [
                            if (acc.balanceString.isNotEmpty)
                              'Viber Out: ${acc.balanceString}',
                            if (acc.engineVersion.isNotEmpty)
                              'Engine ${acc.engineVersion}',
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
                        leading: Icon(Icons.logout_rounded, color: cs.error),
                        title: Text(
                          tr.deactivateViber,
                          style: TextStyle(color: cs.error),
                        ),
                        onTap: ctrl.deactivateViber,
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 20),
              ],

              // Viber Media Settings
              _SectionTitle(tr.settingsMedia),
              Card(
                elevation: 0,
                color: cs.surfaceContainerLow,
                child: Column(
                  children: [
                    SwitchListTile(
                      title: Text(tr.settingsAutoDownload),
                      value: st.autoDownloadMedia,
                      onChanged: ctrl.setAutoDownloadMedia,
                    ),
                    SwitchListTile(
                      title: Text(tr.settingsAutoPlay),
                      value: st.autoPlayVideos,
                      onChanged: ctrl.setAutoPlayVideos,
                    ),
                    if (st.activeAudioInput.isNotEmpty ||
                        st.activeAudioOutput.isNotEmpty)
                      ListTile(
                        leading: const Icon(Icons.headset_mic_rounded),
                        title: Text(
                          '${st.activeAudioInput} / ${st.activeAudioOutput}',
                        ),
                        subtitle: Text(
                          'Audio inputs: ${st.audioInputCount} · Cameras: ${st.videoInputCount}',
                        ),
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
                        onSelectionChanged: (s) => ctrl.setThemeMode(s.first),
                      ),
                    ),
                    SwitchListTile(
                      secondary: const Icon(Icons.color_lens_rounded),
                      title: Text(tr.settingsDynamicColor),
                      value: ctrl.useDynamicColor,
                      onChanged: ctrl.setUseDynamicColor,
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

              // Engine & Bridge
              _SectionTitle(tr.settingsEngine),
              Card(
                elevation: 0,
                color: cs.surfaceContainerLow,
                child: ListTile(
                  leading: Icon(
                    ctrl.bridgeConnected
                        ? Icons.link_rounded
                        : Icons.link_off_rounded,
                    color: ctrl.bridgeConnected ? cs.primary : cs.error,
                  ),
                  title: Text(
                    ctrl.bridgeConnected
                        ? 'vitter_bridge connected'
                        : 'vitter_bridge disconnected',
                  ),
                  subtitle: Text(ctrl.engineDir ?? '—'),
                ),
              ),
            ],
          ),
        ),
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
