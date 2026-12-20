import 'dart:async';

import 'package:dynamic_color/dynamic_color.dart';
import 'package:material_ui/material_ui.dart';

import 'core/desktop_shell.dart';
import 'core/update_service.dart';
import 'core/viber_models.dart';
import 'core/vitter_controller.dart';
import 'ui/pages/login_page.dart';
import 'ui/pages/messenger_page.dart';
import 'ui/pages/settings_page.dart';
import 'ui/theme.dart';
import 'ui/widgets/update_dialog.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const VitterApp());
}

class VitterApp extends StatefulWidget {
  const VitterApp({super.key});

  @override
  State<VitterApp> createState() => _VitterAppState();
}

class _VitterAppState extends State<VitterApp> {
  final VitterController _controller = VitterController();
  bool? _lastMinimizeToTray;
  String? _lastAppliedIconId;
  late ThemeMode _themeMode;
  late bool _useDynamicColor;
  late String _viberPlusIconId;
  Locale? _localeOverride;

  // Cached ThemeData instances so switching chats or receiving messages NEVER
  // rebuilds MaterialApp or triggers AnimatedTheme lerp across the widget tree.
  ThemeData? _cachedLight;
  ThemeData? _cachedDark;
  ColorScheme? _lastLightDyn;
  ColorScheme? _lastDarkDyn;
  bool? _lastUseDyn;
  String? _lastThemeIconId;

  @override
  void initState() {
    super.initState();
    _themeMode = _controller.themeMode;
    _useDynamicColor = _controller.useDynamicColor;
    _viberPlusIconId = _controller.viberPlusIconId;
    _localeOverride = _controller.localeOverride;
    _controller.addListener(_onControllerPrefsChanged);
    _controller.onIncomingNotification =
        (chatId, sender, preview, avatarPath) {
      unawaited(
        DesktopShell.showNotification(
          title: sender,
          body: preview,
          avatarPath: avatarPath,
          playSound: _controller.notificationSound,
        ),
      );
    };
    unawaited(_controller.initialize());
  }

  void _onControllerPrefsChanged() {
    final nextTray = _controller.minimizeToTray;
    if (_lastMinimizeToTray != nextTray) {
      _lastMinimizeToTray = nextTray;
      unawaited(DesktopShell.setMinimizeToTray(nextTray));
    }
    final nextIconId = _controller.viberPlusIconId;
    if (_lastAppliedIconId != nextIconId) {
      _lastAppliedIconId = nextIconId;
      final preset = ViberPlusIconPreset.byId(nextIconId);
      unawaited(
        DesktopShell.setAppIconColor(preset.iconBgArgb, preset.iconFgArgb),
      );
    }
    final nextMode = _controller.themeMode;
    final nextDyn = _controller.useDynamicColor;
    final nextLocale = _controller.localeOverride;
    if (nextMode != _themeMode ||
        nextDyn != _useDynamicColor ||
        nextIconId != _viberPlusIconId ||
        nextLocale?.languageCode != _localeOverride?.languageCode) {
      setState(() {
        _themeMode = nextMode;
        _useDynamicColor = nextDyn;
        _viberPlusIconId = nextIconId;
        _localeOverride = nextLocale;
      });
    }
  }

  @override
  void dispose() {
    _controller.removeListener(_onControllerPrefsChanged);
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return DynamicColorBuilder(
      builder: (lightDynamic, darkDynamic) {
        if (_cachedLight == null ||
            _cachedDark == null ||
            _lastUseDyn != _useDynamicColor ||
            _lastThemeIconId != _viberPlusIconId ||
            (_useDynamicColor &&
                (!identical(_lastLightDyn, lightDynamic) ||
                    !identical(_lastDarkDyn, darkDynamic)))) {
          _lastUseDyn = _useDynamicColor;
          _lastThemeIconId = _viberPlusIconId;
          _lastLightDyn = lightDynamic;
          _lastDarkDyn = darkDynamic;
          final plusPreset = ViberPlusIconPreset.byId(_viberPlusIconId);
          _cachedLight = buildVitterTheme(
            brightness: Brightness.light,
            dynamicScheme: _useDynamicColor ? lightDynamic : null,
            plusPreset: plusPreset,
          );
          _cachedDark = buildVitterTheme(
            brightness: Brightness.dark,
            dynamicScheme: _useDynamicColor ? darkDynamic : null,
            plusPreset: plusPreset,
          );
        }
        return MaterialApp(
          title: 'Vitter',
          debugShowCheckedModeBanner: false,
          themeMode: _themeMode,
          locale: _localeOverride,
          theme: _cachedLight,
          darkTheme: _cachedDark,
          home: _VitterShell(controller: _controller),
        );
      },
    );
  }
}

class _VitterShell extends StatefulWidget {
  const _VitterShell({required this.controller});
  final VitterController controller;

  @override
  State<_VitterShell> createState() => _VitterShellState();
}

class _VitterShellState extends State<_VitterShell> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      unawaited(_runAutoUpdateCheck());
    });
  }

  Future<void> _runAutoUpdateCheck() async {
    final info = await UpdateService.checkForUpdate(force: false);
    if (!mounted || info == null || !info.hasNewVersion) return;
    await autoPromptForUpdate(
      context,
      info,
      controller: widget.controller,
    );
  }

  void _openSettings() {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        builder: (_) => SettingsPage(controller: widget.controller),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: widget.controller,
      builder: (context, _) {
        if (widget.controller.phase == ViberSessionPhase.authenticated) {
          return MessengerPage(
            controller: widget.controller,
            onOpenSettings: _openSettings,
          );
        }
        return LoginPage(
          controller: widget.controller,
          onOpenSettings: _openSettings,
        );
      },
    );
  }
}
