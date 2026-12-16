import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

import '../../core/app_strings.dart';
import '../../core/update_service.dart';
import '../../core/vitter_controller.dart';

/// Prompts once per session & cooldown interval when a new Vitter release is available.
Future<void> autoPromptForUpdate(
  BuildContext context,
  UpdateInfo info, {
  required VitterController controller,
  int cooldownDays = 1,
}) async {
  if (UpdateService.promptedVersionThisSession == info.latestVersion) return;
  if (await UpdateService.isSkipped(info.latestVersion)) return;
  if (!await UpdateService.autoPromptDue(days: cooldownDays)) return;
  if (!context.mounted) return;
  UpdateService.promptedVersionThisSession = info.latestVersion;
  await UpdateService.markAutoPrompted();
  if (!context.mounted) return;
  await showUpdateDialog(context, info, controller: controller);
}

Future<void> showUpdateDialog(
  BuildContext context,
  UpdateInfo info, {
  required VitterController controller,
}) async {
  UpdateService.promptedVersionThisSession = info.latestVersion;
  await showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (_) => UpdateDialog(info: info, controller: controller),
  );
}

/// Expressive update dialog ported 1:1 from Material Share.
class UpdateDialog extends StatefulWidget {
  const UpdateDialog({
    super.key,
    required this.info,
    required this.controller,
  });

  final UpdateInfo info;
  final VitterController controller;

  @override
  State<UpdateDialog> createState() => _UpdateDialogState();
}

class _UpdateDialogState extends State<UpdateDialog> {
  bool _downloading = false;
  bool _applying = false;
  int _received = 0;
  int _total = 0;

  double get _progress => _total > 0 ? (_received / _total).clamp(0.0, 1.0) : 0;

  String _statusLabel(AppStrings tr) {
    if (_applying) return tr.updateInstalling;
    if (_total > 0) {
      final pct = (_progress * 100).toInt();
      return '$pct% · ${tr.formatBytes(_received)} / ${tr.formatBytes(_total)}';
    }
    if (_received > 0) {
      return '${tr.updateDownloading} · ${tr.formatBytes(_received)}';
    }
    return tr.updateDownloading;
  }

  Future<void> _downloadAndInstall() async {
    setState(() {
      _downloading = true;
      _applying = false;
      _received = 0;
      _total = widget.info.assetSize;
    });

    try {
      final restarting = await UpdateService.downloadAndInstall(
        widget.info,
        onProgress: (received, total) {
          if (!mounted) return;
          setState(() {
            _received = received;
            if (total > 0) _total = total;
          });
        },
        onApplying: () {
          if (mounted) setState(() => _applying = true);
        },
        beforeRestart: () async {
          widget.controller.dispose();
        },
      );
      if (restarting) return;
      if (mounted) {
        setState(() => _downloading = false);
        Navigator.of(context).pop();
      }
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _downloading = false;
        _applying = false;
      });
      final tr = AppStrings.of(context);
      LiquidToast.show(
        LiquidToast(
          icon: Icons.error_outline_rounded,
          color: Theme.of(context).colorScheme.error,
          ink: Theme.of(context).colorScheme.onError,
          message: Text(tr.updateErrorMsg(e)),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final tr = AppStrings.of(context);
    final notes = widget.info.releaseNotes != null
        ? sanitizeReleaseNotes(widget.info.releaseNotes!)
        : '';

    return PopScope(
      canPop: !_downloading,
      child: AlertDialog(
        titlePadding: const EdgeInsets.fromLTRB(24, 22, 24, 12),
        contentPadding: const EdgeInsets.fromLTRB(24, 0, 24, 16),
        actionsPadding: const EdgeInsets.fromLTRB(20, 0, 20, 18),
        title: Row(
          children: [
            Container(
              width: 42,
              height: 42,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: cs.primaryContainer,
              ),
              child: Icon(
                Icons.system_update_alt_rounded,
                size: 22,
                color: cs.onPrimaryContainer,
              ),
            ),
            const SizedBox(width: 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    tr.updateAvailableTitle,
                    style: theme.textTheme.titleLarge?.copyWith(
                      fontWeight: FontWeight.w600,
                      fontSize: 19,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    [
                      '${widget.info.displayCurrentVersion} → ${widget.info.displayLatestVersion}',
                      if (widget.info.formattedSize.isNotEmpty)
                        widget.info.formattedSize,
                    ].join(' · '),
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: cs.onSurfaceVariant,
                      fontFeatures: const [FontFeature.tabularFigures()],
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
        content: SizedBox(
          width: 460,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (notes.isNotEmpty)
                ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 260),
                  child: Container(
                    padding: const EdgeInsets.all(14),
                    decoration: BoxDecoration(
                      color: cs.surfaceContainerHigh,
                      borderRadius: BorderRadius.circular(14),
                    ),
                    child: SingleChildScrollView(
                      child: SelectableText(
                        notes,
                        style: theme.textTheme.bodyMedium?.copyWith(
                          height: 1.45,
                          color: cs.onSurface,
                        ),
                      ),
                    ),
                  ),
                )
              else
                Text(
                  tr.isRu
                      ? 'Вышла новая версия Vitter (${widget.info.displayLatestVersion}).'
                      : 'A new version of Vitter (${widget.info.displayLatestVersion}) is available.',
                  style: theme.textTheme.bodyMedium?.copyWith(
                    color: cs.onSurfaceVariant,
                  ),
                ),
              if (_downloading) ...[
                const SizedBox(height: 16),
                ClipRRect(
                  borderRadius: BorderRadius.circular(ExpressiveShape.extraSmall),
                  child: LinearProgressIndicator(
                    minHeight: 6,
                    value: _applying || _progress <= 0 ? null : _progress,
                  ),
                ),
                const SizedBox(height: 8),
                Text(
                  _statusLabel(tr),
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: cs.onSurfaceVariant,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: _downloading
                ? null
                : () async {
                    await UpdateService.skipVersion(widget.info.latestVersion);
                    if (context.mounted) Navigator.of(context).pop();
                  },
            child: Text(
              tr.updateSkip,
              style: TextStyle(color: cs.onSurfaceVariant),
            ),
          ),
          TextButton(
            onPressed: _downloading ? null : () => Navigator.of(context).pop(),
            child: Text(tr.updateLater),
          ),
          FilledButton(
            onPressed: _downloading ? null : _downloadAndInstall,
            child: Text(
              widget.info.openInBrowser ? tr.updateOpenRelease : tr.updateNow,
            ),
          ),
        ],
      ),
    );
  }
}
