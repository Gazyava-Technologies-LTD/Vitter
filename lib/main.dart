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

  @override
  void initState() {
    super.initState();
    _controller.addListener(_syncDesktopPrefs);
    _controller.onIncomingNotification = (chatId, sender, preview) {
      unawaited(
        DesktopShell.showNotification(
          title: sender,
          body: preview,
          playSound: _controller.notificationSound,
        ),
      );
    };
    unawaited(_controller.initialize());
  }

  void _syncDesktopPrefs() {
    final next = _controller.minimizeToTray;
    if (_lastMinimizeToTray != next) {
      _lastMinimizeToTray = next;
      unawaited(DesktopShell.setMinimizeToTray(next));
    }
  }

  @override
  void dispose() {
    _controller.removeListener(_syncDesktopPrefs);
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: _controller,
      builder: (context, _) {
        return DynamicColorBuilder(
          builder: (lightDynamic, darkDynamic) {
            final useDyn = _controller.useDynamicColor;
            return MaterialApp(
              title: 'Vitter',
              debugShowCheckedModeBanner: false,
              themeMode: _controller.themeMode,
              locale: _controller.localeOverride,
              theme: buildVitterTheme(
                brightness: Brightness.light,
                dynamicScheme: useDyn ? lightDynamic : null,
              ),
              darkTheme: buildVitterTheme(
                brightness: Brightness.dark,
                dynamicScheme: useDyn ? darkDynamic : null,
              ),
              home: _VitterShell(controller: _controller),
            );
          },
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
