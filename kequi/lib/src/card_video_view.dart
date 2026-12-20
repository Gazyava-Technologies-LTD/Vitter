import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import 'package:video_player/video_player.dart';

import 'cover_image.dart';
import 'on_screen.dart';

// Ñ„Ð¾Ð½ ÑˆÐ°Ð¿ÐºÐ¸ Ð¿Ð¾Ð´Ð¿Ð¸ÑÐºÐ¸ Ð¸Ð· Ð²Ð¸Ð´ÐµÐ¾. ÐŸÐ»ÐµÐµÑ€ Ð¶Ð¸Ð²Ñ‘Ñ‚, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ÐºÐ° Ð²Ð¸Ð´ÐµÐ¾ Ð½Ð° ÑÐºÑ€Ð°Ð½Ðµ: Ð½Ð° Ñ‡ÑƒÐ¶Ð¾Ð¹ Ð²ÐºÐ»Ð°Ð´ÐºÐµ
// (TickerMode), Ð² ÑÐ²Ñ‘Ñ€Ð½ÑƒÑ‚Ð¾Ð¼ Ð¿Ñ€Ð¸Ð»Ð¾Ð¶ÐµÐ½Ð¸Ð¸ Ð¸ Ð·Ð° ÐºÑ€Ð°ÐµÐ¼ ÑÐ¿Ð¸ÑÐºÐ° ÐµÐ³Ð¾ Ð½ÐµÑ‚. Ð¨Ð°Ð¿ÐºÐ¸ Ð³Ñ€ÑƒÐ¿Ð¿ ÑÐµÑ€Ð²ÐµÑ€Ð¾Ð² ÑÑ‚Ñ€Ð¾ÑÑ‚ÑÑ Ð¸ Ð·Ð° ÑÐºÑ€Ð°Ð½Ð¾Ð¼: Ð´ÐµÑÑÑ‚ÑŒ
// Ð¿Ð»ÐµÐµÑ€Ð¾Ð² Ñ€Ð°Ð·Ð¾Ð¼ Ð´ÐµÑ€Ð¶Ð°Ð»Ð¸ Ð¿Ð¾ ~37 ÐœÐ‘ Ð±ÑƒÑ„ÐµÑ€Ð¾Ð² Ð´ÐµÐºÐ¾Ð´ÐµÑ€Ð° Ð¸ Ð³Ñ€ÑƒÐ·Ð¸Ð»Ð¸ ÑÐµÑ€Ð²Ð¸Ñ ÐºÐ¾Ð´ÐµÐºÐ¾Ð² Ð½Ð° ~47% ÑÐ´Ñ€Ð°
// Pixel 6a (26.10.2026). Ð‘ÐµÐ· Ð·Ð²ÑƒÐºÐ° Ð¸ Ð½Ðµ Ð·Ð°Ð±Ð¸Ñ€Ð°ÐµÑ‚ ÐµÐ³Ð¾ Ñƒ Ð´Ñ€ÑƒÐ³Ð¸Ñ… Ð¿Ñ€Ð¸Ð»Ð¾Ð¶ÐµÐ½Ð¸Ð¹
class CardVideoView extends StatefulWidget {
  const CardVideoView({
    super.key,
    required this.path,
    required this.poster,
    this.posterImage,
    this.overlay,
  });

  final String path;

  // Ð¿ÐµÑ€Ð²Ñ‹Ð¹ ÐºÐ°Ð´Ñ€: Ð²Ð¸Ð´ÐµÐ½, Ð¿Ð¾ÐºÐ° Ð¿Ð»ÐµÐµÑ€ Ð³Ð¾Ñ‚Ð¾Ð²Ð¸Ñ‚ÑÑ, Ð¸ Ð½Ð° ÐŸÐš Ð²Ð¼ÐµÑÑ‚Ð¾ Ð²Ð¸Ð´ÐµÐ¾
  final String poster;

  final ImageProvider? posterImage;

  final Widget? overlay;

  @visibleForTesting
  static VideoPlayerController Function(String path)? debugCreateController;

  @visibleForTesting
  static int get debugRecheckTimers => _CardVideoViewState._rechecks;

  @override
  State<CardVideoView> createState() => _CardVideoViewState();
}

class _CardVideoViewState extends State<CardVideoView> {
  static var _rechecks = 0;

  VideoPlayerController? _controller;
  ValueListenable<TickerModeData>? _ticking;
  late final AppLifecycleListener _lifecycle;
  var _ready = false;
  var _shown = false;
  ScrollableState? _scrollable;
  // Ð´Ð¾ Ð¿ÐµÑ€Ð²Ð¾Ð¹ Ð¿Ñ€Ð¾Ð²ÐµÑ€ÐºÐ¸ Ð¼ÐµÑÑ‚Ð° Ð½Ðµ Ð·Ð½Ð°ÐµÐ¼: Ð¿Ð»ÐµÐµÑ€ Ð½Ðµ Ð¾Ñ‚ÐºÑ€Ñ‹Ð²Ð°ÐµÐ¼
  var _inView = false;
  Timer? _recheck;
  Timer? _closeLater;

  bool get _plays =>
      CardVideoView.debugCreateController != null || Platform.isAndroid;

  @override
  void initState() {
    super.initState();
    _lifecycle = AppLifecycleListener(onStateChange: (_) => _sync());
  }

  @override
  void didUpdateWidget(CardVideoView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.path == widget.path) return;
    _close();
    _sync();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _ticking?.removeListener(_sync);
    _ticking = TickerMode.getValuesNotifier(context)..addListener(_sync);
    final scrollable = Scrollable.maybeOf(context);
    if (scrollable != _scrollable) {
      _scrollable?.position.removeListener(_checkView);
      _scrollable = scrollable?..position.addListener(_checkView);
    }
    WidgetsBinding.instance.addPostFrameCallback((_) => _checkView());
    _sync();
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    _keepChecking(false);
    _ticking?.removeListener(_sync);
    _scrollable?.position.removeListener(_checkView);
    _close();
    super.dispose();
  }

  void _checkView() {
    if (!mounted) return;
    final box = context.findRenderObject();
    final viewport = _scrollable?.context.findRenderObject();
    var inView = true;
    if (box is RenderBox &&
        viewport is RenderBox &&
        box.attached &&
        box.hasSize &&
        viewport.hasSize) {
      final rect = MatrixUtils.transformRect(
        box.getTransformTo(viewport),
        Offset.zero & box.size,
      );
      inView = rect.overlaps(Offset.zero & viewport.size);
    }
    if (inView != _inView) {
      _inView = inView;
      _sync();
    }
  }

  // ÑÐ²Ð¾Ñ€Ð°Ñ‡Ð¸Ð²Ð°Ð½Ð¸Ðµ Ð³Ñ€ÑƒÐ¿Ð¿Ñ‹ Ð´Ð²Ð¸Ð³Ð°ÐµÑ‚ ÑˆÐ°Ð¿ÐºÐ¸ Ð±ÐµÐ· Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸, Ð¿Ð¾ÑÑ‚Ð¾Ð¼Ñƒ Ð¼ÐµÑÑ‚Ð¾ Ð¿Ñ€Ð¾Ð²ÐµÑ€ÑÐµÑ‚ÑÑ Ñ€Ð°Ð· Ð² ÑÐµÐºÑƒÐ½Ð´Ñƒ, Ð¸ Ñ‚Ð¾Ð»ÑŒÐºÐ¾
  // Ð¿Ð¾ÐºÐ° ÑˆÐ°Ð¿ÐºÑƒ Ð²Ð¸Ð´Ð½Ð¾: Ð² ÑÐ²Ñ‘Ñ€Ð½ÑƒÑ‚Ð¾Ð¼ Ð¿Ñ€Ð¸Ð»Ð¾Ð¶ÐµÐ½Ð¸Ð¸ Ð¿ÑÑ‚ÑŒ Ñ‚Ð°ÐºÐ¸Ñ… Ñ‚Ð°Ð¹Ð¼ÐµÑ€Ð¾Ð² Ð±ÑƒÐ´Ð¸Ð»Ð¸ Ð¿Ñ€Ð¾Ñ†ÐµÑÑ Ð²Ð¿ÑƒÑÑ‚ÑƒÑŽ
  void _keepChecking(bool on) {
    if (on && _plays && _recheck == null) {
      _rechecks++;
      _recheck = Timer.periodic(
        const Duration(seconds: 1),
        (_) => _checkView(),
      );
      WidgetsBinding.instance.addPostFrameCallback((_) => _checkView());
    } else if (!on && _recheck != null) {
      _rechecks--;
      _recheck!.cancel();
      _recheck = null;
    }
  }

  void _open() {
    if (!_plays) return;
    final controller =
        CardVideoView.debugCreateController?.call(widget.path) ??
        VideoPlayerController.file(
          File(widget.path),
          videoPlayerOptions: VideoPlayerOptions(mixWithOthers: true),
        );
    _controller = controller;
    controller.addListener(_onValue);
    controller
        .initialize()
        .then((_) async {
          if (!mounted || _controller != controller) return;
          await controller.setLooping(true);
          await controller.setVolume(0);
          if (!mounted || _controller != controller) return;
          _ready = true;
          _sync();
        })
        .catchError((_) {});
  }

  // Ð¿Ð¾Ð²ÐµÑ€Ñ…Ð½Ð¾ÑÑ‚ÑŒ Ð¿Ð»ÐµÐµÑ€Ð° Ñ‡Ñ‘Ñ€Ð½Ð°Ñ Ð´Ð¾ Ð¿ÐµÑ€Ð²Ð¾Ð³Ð¾ ÐºÐ°Ð´Ñ€Ð°: Ð´Ð¾ Ñ‚ÐµÑ… Ð¿Ð¾Ñ€ Ð²Ð¸Ð´ÐµÐ½ Ð¿Ð¾ÑÑ‚ÐµÑ€, Ñ‚Ð¾Ñ‚ Ð¶Ðµ Ð¿ÐµÑ€Ð²Ñ‹Ð¹ ÐºÐ°Ð´Ñ€
  void _onValue() {
    final controller = _controller;
    if (_shown || controller == null) return;
    if (controller.value.position > Duration.zero) {
      setState(() => _shown = true);
    }
  }

  void _close() {
    _closeLater?.cancel();
    _closeLater = null;
    _ready = false;
    _shown = false;
    final controller = _controller;
    _controller = null;
    controller?.removeListener(_onValue);
    controller?.dispose();
  }

  void _sync() {
    final shown = onScreen(_ticking);
    final wanted = shown && _inView;
    _keepChecking(shown);
    final controller = _controller;
    if (wanted) {
      _closeLater?.cancel();
      _closeLater = null;
    } else if (controller != null) {
      // Ð¿Ñ€Ð¸ Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐµ Ñ‚ÑƒÐ´Ð°-Ð¾Ð±Ñ€Ð°Ñ‚Ð½Ð¾ Ñƒ ÐºÑ€Ð°Ñ Ð¿Ð»ÐµÐµÑ€ Ð½Ðµ Ð¿ÐµÑ€ÐµÑÐ¾Ð·Ð´Ð°Ñ‘Ñ‚ÑÑ ÐºÐ°Ð¶Ð´Ñ‹Ð¹ Ñ€Ð°Ð·
      _closeLater ??= Timer(const Duration(seconds: 2), () {
        if (mounted) setState(_close);
      });
    }
    if (controller == null) {
      if (wanted) _open();
      return;
    }
    if (!_ready) return;
    if (wanted) {
      controller.play();
    } else {
      controller.pause();
    }
  }

  @override
  Widget build(BuildContext context) {
    final controller = _controller;
    return Stack(
      fit: StackFit.expand,
      children: [
        Image(
          image: widget.posterImage ?? KequiCoverImage.file(widget.poster),
          fit: BoxFit.cover,
          gaplessPlayback: true,
          errorBuilder: (_, _, _) => const SizedBox.shrink(),
        ),
        if (_shown && controller != null)
          // Ñƒ ÐºÑ€Ð°Ñ Ð´ÐµÐºÐ¾Ð´ÐµÑ€ Ð¿Ð¾Ð´Ð¼ÐµÑˆÐ¸Ð²Ð°ÐµÑ‚ ÑÐ»ÑƒÐ¶ÐµÐ±Ð½Ñ‹Ðµ ÑÑ‚Ñ€Ð¾ÐºÐ¸ ÐºÐ°Ð´Ñ€Ð°: Ð¿Ñ€Ð¸ Ñ€Ð°ÑÑ‚ÑÐ³Ð¸Ð²Ð°Ð½Ð¸Ð¸ ÑÐ¿Ð¸ÑÐºÐ° Ð¾Ð½Ð¸
          // ÑÐ²ÐµÑ‚Ð¸Ð»Ð¸ÑÑŒ Ð¿Ð¾Ð»Ð¾ÑÐºÐ¾Ð¹ Ð¼ÐµÐ¶Ð´Ñƒ ÑˆÐ°Ð¿ÐºÐ¾Ð¹ Ð¸ Ð¿Ð»Ð¸Ñ‚ÐºÐ°Ð¼Ð¸. ÐšÑ€Ð°Ð¹ Ð² 1 dp Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ Ð·Ð° Ð¿Ð¾ÑÑ‚ÐµÑ€Ð¾Ð¼
          ClipRect(
            clipper: const _Inset(1),
            child: FittedBox(
              fit: BoxFit.cover,
              child: SizedBox(
                width: controller.value.size.width,
                height: controller.value.size.height,
                child: VideoPlayer(controller),
              ),
            ),
          ),
        ?widget.overlay,
      ],
    );
  }
}

class _Inset extends CustomClipper<Rect> {
  const _Inset(this.by);

  final double by;

  @override
  Rect getClip(Size size) => (Offset.zero & size).deflate(by);

  @override
  bool shouldReclip(_Inset oldClipper) => oldClipper.by != by;
}
