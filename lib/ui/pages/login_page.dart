import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../../core/app_strings.dart';
import '../../core/viber_models.dart';
import '../../core/vitter_controller.dart';

class LoginPage extends StatelessWidget {
  const LoginPage({
    super.key,
    required this.controller,
    required this.onOpenSettings,
  });

  final VitterController controller;
  final VoidCallback onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);

    return Scaffold(
      appBar: AppBar(
        title: Row(
          children: [
            Container(
              width: 32,
              height: 32,
              decoration: BoxDecoration(
                color: cs.primaryContainer,
                borderRadius: BorderRadius.circular(10),
              ),
              child: Icon(
                Icons.forum_rounded,
                size: 18,
                color: cs.onPrimaryContainer,
              ),
            ),
            const SizedBox(width: 10),
            Text(tr.appName),
          ],
        ),
        actions: [
          IconButton(
            tooltip: tr.navSettings,
            onPressed: onOpenSettings,
            icon: const Icon(Icons.settings_rounded),
          ),
          const SizedBox(width: 8),
        ],
      ),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 460),
          child: Card(
            elevation: 0,
            color: cs.surfaceContainerLow,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(ExpressiveShape.extraLarge),
              side: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.4)),
            ),
            child: Padding(
              padding: const EdgeInsets.all(28),
              child: _buildBody(context, theme, cs, tr),
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildBody(
    BuildContext context,
    ThemeData theme,
    ColorScheme cs,
    AppStrings tr,
  ) {
    switch (controller.phase) {
      case ViberSessionPhase.idle:
      case ViberSessionPhase.startingEngine:
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const SizedBox(height: 12),
            const CircularProgressIndicator(),
            const SizedBox(height: 20),
            Text(tr.startingEngine, style: theme.textTheme.titleMedium),
            const SizedBox(height: 12),
          ],
        );

      case ViberSessionPhase.loginActivating:
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const CircularProgressIndicator(),
            const SizedBox(height: 20),
            Text(tr.activatingTitle, style: theme.textTheme.titleLarge),
            const SizedBox(height: 8),
            Text(
              tr.activatingSubtitle,
              style: theme.textTheme.bodyMedium?.copyWith(
                color: cs.onSurfaceVariant,
              ),
              textAlign: TextAlign.center,
            ),
          ],
        );

      case ViberSessionPhase.loginError:
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.error_outline_rounded, size: 48, color: cs.error),
            const SizedBox(height: 14),
            Text(
              controller.qrState.errorTitle.isNotEmpty
                  ? controller.qrState.errorTitle
                  : 'Viber Error',
              style: theme.textTheme.titleLarge,
            ),
            if (controller.qrState.errorMessage.isNotEmpty) ...[
              const SizedBox(height: 8),
              Text(
                controller.qrState.errorMessage,
                style: theme.textTheme.bodyMedium?.copyWith(
                  color: cs.onSurfaceVariant,
                ),
                textAlign: TextAlign.center,
              ),
            ],
            const SizedBox(height: 20),
            FilledButton(
              onPressed: controller.coreLoaded
                  ? controller.dismissLoginError
                  : controller.initialize,
              child: Text(tr.retryConnect),
            ),
          ],
        );

      case ViberSessionPhase.loginQr:
      case ViberSessionPhase.authenticated:
        final qr = controller.qrState;
        return Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(tr.loginTitle, style: theme.textTheme.headlineSmall),
            const SizedBox(height: 8),
            Text(
              tr.loginSubtitle,
              style: theme.textTheme.bodyMedium?.copyWith(
                color: cs.onSurfaceVariant,
              ),
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 20),
            Container(
              padding: const EdgeInsets.all(24),
              decoration: BoxDecoration(
                color: Colors.white,
                borderRadius: BorderRadius.circular(22),
                border: Border.all(
                  color: Colors.white.withValues(alpha: 0.9),
                  width: 2,
                ),
                boxShadow: [
                  BoxShadow(
                    color: Colors.black.withValues(alpha: 0.25),
                    blurRadius: 20,
                    offset: const Offset(0, 8),
                  ),
                ],
              ),
              child: qr.qrCodeUrl.isNotEmpty
                  ? QrImageView(
                      data: qr.qrCodeUrl,
                      version: QrVersions.auto,
                      errorCorrectionLevel: QrErrorCorrectLevel.M,
                      size: 276,
                      padding: const EdgeInsets.all(8),
                      gapless: true,
                      backgroundColor: Colors.white,
                      eyeStyle: const QrEyeStyle(
                        eyeShape: QrEyeShape.square,
                        color: Colors.black,
                      ),
                      dataModuleStyle: const QrDataModuleStyle(
                        dataModuleShape: QrDataModuleShape.square,
                        color: Colors.black,
                      ),
                    )
                  : const SizedBox(
                      width: 276,
                      height: 276,
                      child: Center(child: CircularProgressIndicator()),
                    ),
            ),
            const SizedBox(height: 14),
            Text(
              tr.qrScanHint,
              style: theme.textTheme.bodySmall?.copyWith(
                color: cs.onSurfaceVariant,
              ),
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 12),
            Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Icon(
                  qr.connectedToSn
                      ? Icons.check_circle_rounded
                      : Icons.sync_rounded,
                  size: 16,
                  color: qr.connectedToSn ? cs.primary : cs.onSurfaceVariant,
                ),
                const SizedBox(width: 6),
                Text(
                  qr.expired
                      ? tr.qrExpired
                      : (qr.connectedToSn
                          ? tr.connectedToViber
                          : tr.connectingToViber),
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: qr.expired ? cs.error : cs.onSurfaceVariant,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 14),
            OutlinedButton.icon(
              onPressed: controller.refreshQr,
              icon: const Icon(Icons.refresh_rounded, size: 18),
              label: Text(tr.refreshQr),
            ),
          ],
        );
    }
  }
}
