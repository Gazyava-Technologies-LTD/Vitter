import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'expressive.dart';
import 'floating_bar.dart';

// Ð£Ð²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ðµ ÐœÐ¾Ð´ÐµÑ€Ð½Ð°: ÐºÐ°Ð¿Ð»Ñ Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð¸Ð· Ð»ÐµÐ²Ð¾Ð³Ð¾ ÐºÑ€Ð°Ñ ÑÐºÑ€Ð°Ð½Ð°, Ñ€Ð°ÑÑ‚ÐµÐºÐ°ÐµÑ‚ÑÑ Ð² Ð¿Ð»Ð¸Ñ‚ÐºÑƒ Ð½Ð°Ð´ Ð»ÐµÐ½Ñ‚Ð¾Ð¹ Ð¸ ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð¾Ð±Ñ€Ð°Ñ‚Ð½Ð¾
// Ð² ÐºÑ€Ð°Ð¹. Ð’ Ð¿Ð¸ÑÑŒÐ¼Ðµ ÑÐ¿Ñ€Ð°Ð²Ð° Ð½Ð°Ð»ÐµÐ²Ð¾ ÐºÐ°Ð¿Ð»Ñ Ð¸Ð´Ñ‘Ñ‚ Ð¸Ð· Ð¿Ñ€Ð°Ð²Ð¾Ð³Ð¾ ÐºÑ€Ð°Ñ, ÑÐ¼Ð°Ñ…Ð¸Ð²Ð°ÐµÑ‚ÑÑ Ð² Ñ‚Ð¾Ñ‚ Ð¶Ðµ ÐºÑ€Ð°Ð¹
class LiquidToast {
  const LiquidToast({
    required this.message,
    this.icon,
    this.color,
    this.ink,
    this.duration = const Duration(seconds: 4),
    this.actionLabel,
    this.onAction,
    this.inPlace = false,
  });

  final Widget message;
  final IconData? icon;
  final Color? color;
  final Color? ink;
  final Duration duration;
  final String? actionLabel;
  final VoidCallback? onAction;

  // ÑÐ¼ÐµÐ½Ð¸Ñ‚ÑŒ Ñ‚ÐµÐºÑÑ‚ ÑÑ‚Ð¾ÑÑ‰ÐµÐ¹ ÐºÐ°Ð¿Ð»Ð¸, Ð° Ð½Ðµ ÑƒÐ²Ð¾Ð´Ð¸Ñ‚ÑŒ ÐµÑ‘ Ð² ÐºÑ€Ð°Ð¹ Ð¸ Ð²Ñ‹Ð¿ÑƒÑÐºÐ°Ñ‚ÑŒ Ð·Ð°Ð½Ð¾Ð²Ð¾
  final bool inPlace;

  static final current = ValueNotifier<LiquidToast?>(null);

  // Ð²ÐºÐ»ÑŽÑ‡Ð°ÐµÑ‚ Ð³Ð»Ð°Ð²Ð½Ñ‹Ð¹ ÑÐºÑ€Ð°Ð½, ÐºÐ¾Ð³Ð´Ð° Ð½Ð¸Ð¶Ð½ÑÑ Ð¿Ð°Ð½ÐµÐ»ÑŒ Ð² ÐœÐ¾Ð´ÐµÑ€Ð½Ðµ, Ð¸ Ð²ÑÐµÐ³Ð´Ð° Ð½Ð° ÐŸÐš
  static bool enabled = false;

  // Ð½Ð° ÐŸÐš Ð¾Ñ‚ÑÑ‚ÑƒÐ¿ ÐºÑ€Ð¾Ð¼ÐºÐ¸, Ð¸Ð· ÐºÐ¾Ñ‚Ð¾Ñ€Ð¾Ð¹ Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ ÐºÐ°Ð¿Ð»Ñ, Ð¾Ñ‚ ÐºÑ€Ð°Ñ Ð¾ÐºÐ½Ð°; Ð½Ð° Ñ‚ÐµÐ»ÐµÑ„Ð¾Ð½Ðµ null
  static final source = ValueNotifier<double?>(null);

  static void show(LiquidToast toast) => current.value = toast;

  static void hide() => current.value = null;
}

// ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ñ Ð¿Ñ€Ð¸Ð»Ð¾Ð¶ÐµÐ½Ð¸Ñ: Ð² ÐœÐ¾Ð´ÐµÑ€Ð½Ðµ ÐºÐ°Ð¿Ð»Ñ Ð¸Ð· ÐºÑ€Ð°Ñ, Ð¸Ð½Ð°Ñ‡Ðµ Ð¿Ñ€ÐµÐ¶Ð½Ð¸Ð¹ SnackBar; Ð±ÐµÑ€Ñ‘Ñ‚ÑÑ Ð´Ð¾ await,
// ÐºÐ°Ðº ScaffoldMessenger.of, Ð¿Ð¾ÑÐ»Ðµ Ð½ÐµÐ³Ð¾ context Ð¼Ð¾Ð¶ÐµÑ‚ Ð±Ñ‹Ñ‚ÑŒ ÑƒÐ¶Ðµ Ð½Ðµ Ñ‚Ð¾Ñ‚
class AppSnack {
  AppSnack._(this._messenger, this._theme);

  factory AppSnack.of(BuildContext context) =>
      AppSnack._(ScaffoldMessenger.of(context), Theme.of(context));

  final ScaffoldMessengerState _messenger;
  final ThemeData _theme;

  // replace: Ð¸Ñ‚Ð¾Ð³ ÑÐ¼ÐµÐ½ÑÐµÑ‚ ÑÑ‚Ð¾ÑÑ‰ÐµÐµ ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ðµ (Ð·Ð°Ð³Ñ€ÑƒÐ·ÐºÑƒ). SnackBar Ð¸Ð½Ð°Ñ‡Ðµ Ð²ÑÑ‚Ð°Ð» Ð±Ñ‹ Ð² Ð¾Ñ‡ÐµÑ€ÐµÐ´ÑŒ Ð·Ð° Ð½Ð¸Ð¼
  void showSnackBar(SnackBar bar, {bool replace = false}) {
    if (!LiquidToast.enabled) {
      if (replace) _messenger.hideCurrentSnackBar();
      _messenger.showSnackBar(bar);
      return;
    }
    final color = bar.backgroundColor;
    final action = bar.action;
    LiquidToast.show(
      LiquidToast(
        message: bar.content,
        color: color,
        // Ð·Ð½Ð°Ñ‡ÐºÐ¸ Ð² Ñ†Ð²ÐµÑ‚Ð½Ñ‹Ñ… ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸ÑÑ… Ð¿Ð¾ÐºÑ€Ð°ÑˆÐµÐ½Ñ‹ Ð¿Ð¾Ð´ ÑÑ€ÐºÐ¸Ð¹ Ñ„Ð¾Ð½, Ñ‚ÐµÐºÑÑ‚ Ð¿Ð¾Ð´ÑÑ‚Ñ€Ð°Ð¸Ð²Ð°ÐµÐ¼ Ñ‚Ð°Ðº Ð¶Ðµ
        ink: color == null
            ? null
            : ThemeData.estimateBrightnessForColor(color) == Brightness.dark
            ? Colors.white
            : _theme.colorScheme.surface,
        duration: bar.duration,
        actionLabel: action?.label,
        onAction: action?.onPressed,
        inPlace: replace,
      ),
    );
  }

  void hideCurrent() {
    if (LiquidToast.enabled) {
      LiquidToast.hide();
    } else {
      _messenger.hideCurrentSnackBar();
    }
  }
}

class LiquidToastHost extends StatefulWidget {
  const LiquidToastHost({super.key, required this.child});

  final Widget child;

  @override
  State<LiquidToastHost> createState() => _LiquidToastHostState();
}

class _LiquidToastHostState extends State<LiquidToastHost>
    with TickerProviderStateMixin {
  // Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ Ñ‡ÑƒÑ‚ÑŒ Ð¼ÐµÐ´Ð»ÐµÐ½Ð½ÐµÐµ spatialSlow: 0,35 Ñ Ð±Ñ‹Ð»Ð¸ Ñ€ÐµÐ·ÐºÐ¾Ð²Ð°Ñ‚Ñ‹, Ñ‚ÐµÐ¿ÐµÑ€ÑŒ Ð¾ÐºÐ¾Ð»Ð¾ 0,5 Ñ;
  // ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð¼ÑÐ³ÐºÐ¾, Ð±ÐµÐ· Ð¿ÐµÑ€ÐµÐ»Ñ‘Ñ‚Ð°, ÐºÐ°Ðº Ð»ÐµÐ½Ñ‚Ð°
  static const _riseSpring = SpringDescription(
    mass: 1,
    stiffness: 100,
    damping: 2 * 0.85 * 10,
  );
  static const _sinkSpring = SpringDescription(
    mass: 1,
    stiffness: 60,
    damping: 2 * 7.75,
  );
  static const _radius = 22.0;
  static const _goo = 40.0;
  static const _drop = Size(44, 36);

  late final AnimationController _t;
  // Ð½Ð°ÑÐºÐ¾Ð»ÑŒÐºÐ¾ Ð¿Ð»Ð¸Ñ‚ÐºÑƒ ÑƒÑ‚ÑÐ½ÑƒÐ»Ð¸ Ð¿Ð°Ð»ÑŒÑ†ÐµÐ¼ Ðº ÐµÑ‘ ÐºÑ€Ð°ÑŽ, Ð² Ð¿Ð¸ÐºÑÐµÐ»ÑÑ…
  late final AnimationController _pull;
  late final Listenable _motion;
  final ui.FragmentShader? _shader = FloatingBar.newDropShader();
  LiquidToast? _shown;
  // Ð»ÐµÐ½Ñ‚Ð° Ð½Ð° Ð¼Ð¾Ð¼ÐµÐ½Ñ‚ Ð¿Ð¾ÐºÐ°Ð·Ð°: ÑÐ¿Ñ€ÑÑ‡ÐµÑ‚ ÐµÑ‘ Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ°, ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ðµ Ð½Ðµ Ð¿Ñ€Ñ‹Ð³Ð°ÐµÑ‚
  bool _bar = false;
  double _height = FloatingBar.height;
  Timer? _timer;
  int _generation = 0;
  // Ñ€Ð°ÑÑ‚Ñ‘Ñ‚, ÐºÐ¾Ð³Ð´Ð° ÐºÐ°Ð¿Ð»Ñ Ð²Ñ‹Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¸Ð· ÐºÑ€Ð°Ñ Ð·Ð°Ð½Ð¾Ð²Ð¾: Ñ‚ÐµÐºÑÑ‚ Ð¿Ñ€Ð¾ÑˆÐ»Ð¾Ð¹ Ð½Ðµ Ð¿Ñ€Ð¾ÑÑ‚ÑƒÐ¿Ð°ÐµÑ‚ ÑÐºÐ²Ð¾Ð·ÑŒ Ð½Ð¾Ð²ÑƒÑŽ
  int _appearance = 0;

  @override
  void initState() {
    super.initState();
    _t = AnimationController(vsync: this);
    _pull = AnimationController.unbounded(vsync: this);
    _motion = Listenable.merge([_t, _pull, LiquidToast.source]);
    LiquidToast.current.addListener(_onToast);
  }

  @override
  void dispose() {
    LiquidToast.current.removeListener(_onToast);
    _timer?.cancel();
    _t.dispose();
    _pull.dispose();
    _shader?.dispose();
    super.dispose();
  }

  Future<void> _onToast() async {
    final next = LiquidToast.current.value;
    final generation = ++_generation;
    _timer?.cancel();
    final inPlace =
        next != null && next.inPlace && _shown != null && _t.value > 0;
    if (!inPlace && _shown != null && _t.value > 0) {
      await _sink();
      if (!mounted || generation != _generation) return;
    }
    setState(() {
      _shown = next;
      if (inPlace) return;
      _appearance++;
      _bar = FloatingBar.barOnScreen.value != null && !FloatingBar.hidden.value;
    });
    if (!inPlace) _pull.value = 0;
    if (next == null) return;
    await ExpressiveMotion.springTo(
      _t,
      1,
      spring: _riseSpring,
    ).orCancel.catchError((_) {});
    if (!mounted || generation != _generation) return;
    _arm(next);
  }

  void _arm(LiquidToast toast) {
    _timer?.cancel();
    _timer = Timer(toast.duration, () {
      if (LiquidToast.current.value == toast) LiquidToast.hide();
    });
  }

  Future<void> _sink() => ExpressiveMotion.springTo(
    _t,
    0,
    spring: _sinkSpring,
  ).orCancel.catchError((_) {});

  static double _width(Size screen, double edge) => math.max(
    0.0,
    math.min(screen.width - edge - 2 * FloatingBar.margin, 560.0),
  );

  void _onDragUpdate(DragUpdateDetails d, bool rtl) {
    if (LiquidToast.current.value == null) return;
    _timer?.cancel();
    _pull.value = math.max(0, _pull.value + (rtl ? d.delta.dx : -d.delta.dx));
  }

  void _onDragEnd(DragEndDetails d, bool rtl) {
    final toast = LiquidToast.current.value;
    if (toast == null) return;
    final toEdge = (rtl ? 1 : -1) * (d.primaryVelocity ?? 0);
    // Ð¿Ð¾Ñ€Ð¾Ð³Ð¸ ÐºÐ°Ðº Ñƒ Dismissible: Ð±Ñ€Ð¾ÑÐ¾Ðº Ð¾Ñ‚ 700 px/Ñ Ð¸Ð»Ð¸ ÑÐ´Ð²Ð¸Ð³ Ð½Ð° 0,4 ÑˆÐ¸Ñ€Ð¸Ð½Ñ‹
    final width = _width(
      MediaQuery.sizeOf(context),
      LiquidToast.source.value ?? 0,
    );
    if (toEdge >= 700 || (width > 0 && _pull.value >= 0.4 * width)) {
      LiquidToast.hide();
      return;
    }
    ExpressiveMotion.springTo(
      _pull,
      0,
      spring: _riseSpring,
    ).orCancel.catchError((_) {});
    _arm(toast);
  }

  void _onSize(Size size) {
    if ((size.height - _height).abs() < 0.5) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) setState(() => _height = size.height);
    });
  }

  @override
  Widget build(BuildContext context) {
    final toast = _shown;
    return Stack(
      children: [
        widget.child,
        if (toast != null)
          AnimatedBuilder(
            animation: _motion,
            builder: (context, _) => _layout(context, toast),
          ),
      ],
    );
  }

  Widget _layout(BuildContext context, LiquidToast toast) {
    final mq = MediaQuery.of(context);
    final cs = Theme.of(context).colorScheme;
    final color = toast.color ?? FloatingBar.tileColor(cs);
    final ink = toast.ink ?? cs.onSurface;
    final source = LiquidToast.source.value;
    final edgeAt = source ?? 0;
    final width = _width(mq.size, edgeAt);
    if (width <= 0) return const SizedBox.shrink();
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final restBottom =
        mq.padding.bottom +
        FloatingBar.bottomMargin +
        (_bar ? FloatingBar.height + 12 : 0);
    final centerY = mq.size.height - restBottom - _height / 2;
    final t = _t.value.clamp(0.0, 1.0);
    // ÐºÐ°Ð¿Ð»Ñ Ð²Ñ‹Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¸Ð·-Ð·Ð° ÐºÑ€Ð°Ñ, Ð° Ñ€Ð°ÑÑ‚ÐµÐºÐ°ÐµÑ‚ÑÑ Ð² Ð¿Ð»Ð¸Ñ‚ÐºÑƒ ÑƒÐ¶Ðµ Ð½Ð° Ð»ÐµÑ‚Ñƒ
    final grow = ((t - 0.2) / 0.8).clamp(0.0, 1.0);
    final size = Size.lerp(
      _drop,
      Size(width, _height),
      Curves.easeOut.transform(grow),
    )!;
    // Ð½Ð° ÐŸÐš Ð¿Ð»Ð¸Ñ‚ÐºÐ° ÑÑ‚Ð¾Ð¸Ñ‚ Ñƒ ÑÐ²Ð¾ÐµÐ¹ ÐºÑ€Ð¾Ð¼ÐºÐ¸, Ð½Ð° Ñ‚ÐµÐ»ÐµÑ„Ð¾Ð½Ðµ Ð¿Ð¾ÑÐµÑ€ÐµÐ´Ð¸Ð½Ðµ
    final restStart = source == null
        ? (mq.size.width - width) / 2
        : FloatingBar.margin;
    // Ð½Ð°Ñ‡Ð°Ð»Ð¾ Ð·Ð° ÐºÑ€Ð°ÐµÐ¼ Ð½Ð° Ð²ÑÑŽ ÑÐºÐ»ÐµÐ¹ÐºÑƒ: Ð±ÑƒÐ³Ð¾Ñ€Ð¾Ðº Ñƒ ÐºÑ€Ð°Ñ Ñ‚Ð°ÐµÑ‚, Ð° Ð½Ðµ Ð¾Ð±Ñ€Ñ‹Ð²Ð°ÐµÑ‚ÑÑ
    final start =
        edgeAt -
        _drop.width -
        _goo +
        (restStart + _drop.width + _goo) * t -
        _pull.value;
    final rect = Rect.fromLTWH(
      rtl ? mq.size.width - start - size.width : start,
      centerY - size.height / 2,
      size.width,
      size.height,
    );
    // ÑÐºÐ»ÐµÐ¹ÐºÐ° Ñ ÐºÑ€Ð°ÐµÐ¼ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð² Ð¿ÑƒÑ‚Ð¸: Ð² Ð¿Ð¾ÐºÐ¾Ðµ Ð¿Ð»Ð¸Ñ‚ÐºÐ° ÑÑ‚Ð¾Ð¸Ñ‚ Ð¾Ñ‚Ð´ÐµÐ»ÑŒÐ½Ð¾, Ð° ÑƒÑ‚ÑÐ½ÑƒÑ‚ÑƒÑŽ ÐºÑ€Ð°Ð¹ Ð»Ð¾Ð²Ð¸Ñ‚
    final goo = math.max(
      _goo * (t / 0.2).clamp(0.0, 1.0) * ((1 - t) / 0.25).clamp(0.0, 1.0),
      _pull.value.clamp(0.0, _goo),
    );
    final radius = math.min(_radius, size.height / 2);
    final edge = rtl ? (-1.0, 0.0, edgeAt - mq.size.width) : (1.0, 0.0, edgeAt);
    final drop = Stack(
      children: [
        Positioned.fill(
          child: IgnorePointer(
            child: CustomPaint(
              painter: _DropPainter(
                shader: _shader,
                rect: rect,
                color: color,
                radius: radius,
                goo: goo,
                edge: edge,
                dpr: mq.devicePixelRatio,
              ),
            ),
          ),
        ),
        Positioned.fromRect(
          rect: rect,
          child: GestureDetector(
            onHorizontalDragUpdate: (d) => _onDragUpdate(d, rtl),
            onHorizontalDragEnd: (d) => _onDragEnd(d, rtl),
            onHorizontalDragCancel: () => _onDragEnd(DragEndDetails(), rtl),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(radius),
              child: OverflowBox(
                alignment: AlignmentDirectional.centerStart,
                minWidth: width,
                maxWidth: width,
                minHeight: 0,
                maxHeight: double.infinity,
                child: _SizeReporter(
                  onSize: _onSize,
                  child: Material(
                    type: MaterialType.transparency,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(
                        minHeight: FloatingBar.height,
                      ),
                      child: Opacity(
                        opacity: ((grow - 0.6) / 0.4).clamp(0.0, 1.0),
                        child: AnimatedSwitcher(
                          key: ValueKey(_appearance),
                          duration: ExpressiveMotion.durationDefault,
                          // ÑÑ‚Ð°Ñ€Ñ‹Ð¹ Ñ‚ÐµÐºÑÑ‚ Ð³Ð°ÑÐ½ÐµÑ‚ Ð´Ð¾ Ñ‚Ð¾Ð³Ð¾, ÐºÐ°Ðº Ð¿Ñ€Ð¾ÑÐ²Ð¸Ñ‚ÑÑ Ð½Ð¾Ð²Ñ‹Ð¹: Ð²Ð½Ð°Ñ…Ð»Ñ‘ÑÑ‚ ÑÑ‚Ñ€Ð¾ÐºÐ¸ Ñ‡Ð¸Ñ‚Ð°Ð»Ð¸ÑÑŒ ÐºÐ°ÑˆÐµÐ¹
                          transitionBuilder: (child, animation) =>
                              FadeTransition(
                                opacity: CurvedAnimation(
                                  parent: animation,
                                  curve: const Interval(0.5, 1),
                                ),
                                child: child,
                              ),
                          layoutBuilder: (current, previous) => Stack(
                            alignment: AlignmentDirectional.centerStart,
                            children: [...previous, ?current],
                          ),
                          child: KeyedSubtree(
                            key: ObjectKey(toast),
                            child: _content(context, toast, ink),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
    );
    if (edgeAt <= 0) return drop;
    // Ð¿Ð°Ð½ÐµÐ»ÑŒ Ñ€Ð¸ÑÑƒÐµÑ‚ ÑÐµÐ±Ñ ÑÐ°Ð¼Ð°: ÐºÐ°Ð¿Ð»Ñ Ð¸ Ñ‚ÐµÐºÑÑ‚ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÑÐ½Ð°Ñ€ÑƒÐ¶Ð¸ ÐµÑ‘ ÐºÑ€Ð¾Ð¼ÐºÐ¸
    return ClipRect(clipper: _BeyondEdge(edgeAt, rtl), child: drop);
  }

  Widget _content(BuildContext context, LiquidToast toast, Color ink) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
      child: Row(
        children: [
          if (toast.icon != null) ...[
            Icon(toast.icon, size: 22, color: ink),
            const SizedBox(width: 12),
          ],
          Expanded(
            child: DefaultTextStyle.merge(
              style: Theme.of(
                context,
              ).textTheme.bodyMedium?.copyWith(color: ink),
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
              child: IconTheme.merge(
                data: IconThemeData(color: ink),
                child: toast.message,
              ),
            ),
          ),
          if (toast.actionLabel != null)
            TextButton(
              onPressed: () {
                toast.onAction?.call();
                LiquidToast.hide();
              },
              style: TextButton.styleFrom(foregroundColor: ink),
              child: Text(toast.actionLabel!),
            ),
        ],
      ),
    );
  }
}

class _BeyondEdge extends CustomClipper<Rect> {
  const _BeyondEdge(this.edge, this.rtl);

  final double edge;
  final bool rtl;

  @override
  Rect getClip(Size size) => rtl
      ? Rect.fromLTRB(0, 0, size.width - edge, size.height)
      : Rect.fromLTRB(edge, 0, size.width, size.height);

  @override
  bool shouldReclip(_BeyondEdge old) => old.edge != edge || old.rtl != rtl;
}

// ÐšÑ€Ð¾Ð¼ÐºÐ°, Ð¸Ð· ÐºÐ¾Ñ‚Ð¾Ñ€Ð¾Ð¹ ÐºÐ°Ð¿Ð»Ñ Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð½Ð° ÐŸÐš, ÑÑ‚Ð¾ Ð±Ð¾ÐºÐ¾Ð²Ð°Ñ Ð¿Ð°Ð½ÐµÐ»ÑŒ. Ð¡Ñ‚Ñ€Ð°Ð½Ð¸Ñ†Ð° Ð¿Ð¾Ð²ÐµÑ€Ñ… Ð·Ð°ÐºÑ€Ñ‹Ð²Ð°ÐµÑ‚ Ð¿Ð°Ð½ÐµÐ»ÑŒ,
// Ð¸ Ñ‚Ð¾Ð³Ð´Ð° ÐºÐ°Ð¿Ð»Ñ Ð¸Ð´Ñ‘Ñ‚ Ð¸Ð· ÐºÑ€Ð°Ñ Ð¾ÐºÐ½Ð°. secondaryAnimation Ð´Ð²Ð¸Ð³Ð°ÑŽÑ‚ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÑÑ‚Ñ€Ð°Ð½Ð¸Ñ†Ñ‹, Ð´Ð¸Ð°Ð»Ð¾Ð³Ð¸ Ð½ÐµÑ‚
class LiquidToastSource extends StatefulWidget {
  const LiquidToastSource({super.key, required this.child});

  final Widget child;

  @override
  State<LiquidToastSource> createState() => _LiquidToastSourceState();
}

class _LiquidToastSourceState extends State<LiquidToastSource> {
  Animation<double>? _cover;
  double _width = 0;
  bool _scheduled = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final cover = ModalRoute.of(context)?.secondaryAnimation;
    if (cover == _cover) return;
    _cover?.removeListener(_publish);
    _cover = cover?..addListener(_publish);
    _publish();
  }

  @override
  void dispose() {
    _cover?.removeListener(_publish);
    WidgetsBinding.instance.addPostFrameCallback(
      (_) => LiquidToast.source.value = null,
    );
    super.dispose();
  }

  // Ð¸Ð· Ñ€Ð°ÑÐºÐ»Ð°Ð´ÐºÐ¸ Ð¸ ÑÐ±Ð¾Ñ€ÐºÐ¸ ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ðµ Ñ‚Ñ€Ð¾Ð³Ð°Ñ‚ÑŒ Ð½ÐµÐ»ÑŒÐ·Ñ, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ÑÐ»Ðµ ÐºÐ°Ð´Ñ€Ð°
  void _publish() {
    if (_scheduled) return;
    _scheduled = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _scheduled = false;
      if (!mounted) return;
      LiquidToast.source.value = (_cover?.value ?? 0) > 0 ? 0 : _width;
    });
  }

  @override
  Widget build(BuildContext context) => _SizeReporter(
    onSize: (size) {
      if (size.width == _width) return;
      _width = size.width;
      _publish();
    },
    child: widget.child,
  );
}

class _SizeReporter extends SingleChildRenderObjectWidget {
  const _SizeReporter({required this.onSize, required super.child});

  final ValueChanged<Size> onSize;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderSizeReporter(onSize);

  @override
  void updateRenderObject(
    BuildContext context,
    _RenderSizeReporter renderObject,
  ) {
    renderObject.onSize = onSize;
  }
}

class _RenderSizeReporter extends RenderProxyBox {
  _RenderSizeReporter(this.onSize);

  ValueChanged<Size> onSize;

  @override
  void performLayout() {
    super.performLayout();
    onSize(size);
  }
}

class _DropPainter extends CustomPainter {
  _DropPainter({
    required this.shader,
    required this.rect,
    required this.color,
    required this.radius,
    required this.goo,
    required this.edge,
    required this.dpr,
  });

  final ui.FragmentShader? shader;
  final Rect rect;
  final Color color;
  final double radius;
  final double goo;
  final (double, double, double) edge;
  final double dpr;

  @override
  void paint(Canvas canvas, Size size) {
    final shader = this.shader;
    if (shader == null) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(rect, Radius.circular(radius)),
        Paint()..color = color,
      );
      return;
    }
    var i = 0;
    for (final v in [
      size.width,
      size.height,
      dpr,
      rect.left,
      rect.top,
      rect.right,
      rect.bottom,
      radius,
      edge.$1,
      edge.$2,
      edge.$3,
      goo,
      color.r,
      color.g,
      color.b,
      color.a,
    ]) {
      shader.setFloat(i++, v);
    }
    canvas.drawRect(Offset.zero & size, Paint()..shader = shader);
  }

  @override
  bool shouldRepaint(_DropPainter old) =>
      old.rect != rect ||
      old.color != color ||
      old.radius != radius ||
      old.goo != goo ||
      old.edge != edge ||
      old.dpr != dpr ||
      old.shader != shader;
}
