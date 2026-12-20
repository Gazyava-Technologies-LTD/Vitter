import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'kequi_platform.dart';
import 'shader_asset.dart';

// ÐºÑ€Ð¸Ð²Ð°Ñ Ð¿Ñ€Ð¾Ð·Ñ€Ð°Ñ‡Ð½Ð¾ÑÑ‚Ð¸ Ð¸Ð· Ð´Ð²ÑƒÑ… Ð¾Ñ‚Ñ€ÐµÐ·ÐºÐ¾Ð² Ð­Ñ€Ð¼Ð¸Ñ‚Ð°: Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸Ñ Ð¸ Ð½Ð°ÐºÐ»Ð¾Ð½Ñ‹ Ð² Ñ‚Ð¾Ñ‡ÐºÐ°Ñ… 0, mid Ð¸ 1
class FadeCurve {
  FadeCurve._(this.alphas, this.mid, this.slopes);

  // Ñ€Ð¾Ð²Ð½Ð¾ ÑÑ‚Ð¾Ð¸Ñ‚ Ð´Ð¾ start, Ð¿Ð¾Ñ‚Ð¾Ð¼ Ð¼ÑÐ³ÐºÐ¾ Ð²Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¸ Ð¼ÑÐ³ÐºÐ¾ Ð²Ñ‹Ñ…Ð¾Ð´Ð¸Ñ‚
  factory FadeCurve.eased(double from, double to, {double start = 0}) =>
      FadeCurve._([from, from, to], start, const [0, 0, 0]);

  factory FadeCurve.linear(double from, double to) {
    final slope = to - from;
    return FadeCurve._([from, (from + to) / 2, to], 0.5, [slope, slope, slope]);
  }

  // Ð½Ð°Ñ‡Ð¸Ð½Ð°ÐµÑ‚ ÐºÐ°Ðº Ð¿Ñ€ÑÐ¼Ð°Ñ Ð¸ Ð³Ð°ÑÐ½ÐµÑ‚ Ðº ÐºÐ¾Ð½Ñ†Ñƒ Ð±ÐµÐ· Ð¸Ð·Ð»Ð¾Ð¼Ð°
  factory FadeCurve.settle(double from, double to) =>
      FadeCurve._([from, to, to], 1, [to - from, 0, 0]);

  // Ñ‡ÐµÑ€ÐµÐ· Ñ‚Ñ€Ð¸ Ñ‚Ð¾Ñ‡ÐºÐ¸, Ð² ÑÑ€ÐµÐ´Ð½ÐµÐ¹ Ð±ÐµÐ· Ð¸Ð·Ð»Ð¾Ð¼Ð°
  factory FadeCurve.through(List<double> alphas, double mid) {
    final left = (alphas[1] - alphas[0]) / mid;
    final right = (alphas[2] - alphas[1]) / (1 - mid);
    final middle = left.sign == right.sign ? (left + right) / 2 : 0.0;
    return FadeCurve._(alphas, mid, [left, middle, right]);
  }

  final List<double> alphas;
  final double mid;
  final List<double> slopes;

  double at(double t) {
    final s = slopes;
    if (t < mid) {
      return _hermite(t / mid, mid, alphas[0], alphas[1], s[0], s[1]);
    }
    final h = 1 - mid;
    if (h <= 0) return alphas[2];
    return _hermite((t - mid) / h, h, alphas[1], alphas[2], s[1], s[2]);
  }

  static double _hermite(
    double s,
    double h,
    double va,
    double vb,
    double ma,
    double mb,
  ) {
    final s2 = s * s;
    final s3 = s2 * s;
    return (2 * s3 - 3 * s2 + 1) * va +
        (s3 - 2 * s2 + s) * h * ma +
        (-2 * s3 + 3 * s2) * vb +
        (s3 - s2) * h * mb;
  }

  @override
  bool operator ==(Object other) =>
      other is FadeCurve &&
      other.mid == mid &&
      _listEquals(other.alphas, alphas) &&
      _listEquals(other.slopes, slopes);

  @override
  int get hashCode =>
      Object.hash(mid, Object.hashAll(alphas), Object.hashAll(slopes));

  static bool _listEquals(List<double> a, List<double> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }
}

// Ð·Ð°Ñ‚ÑƒÑ…Ð°Ð½Ð¸Ñ ÑÑ‡Ð¸Ñ‚Ð°ÑŽÑ‚ÑÑ Ð¿Ð¾ Ð¿Ð¸ÐºÑÐµÐ»ÑŽ Ñ ÑˆÑƒÐ¼Ð¾Ð¼ Ð² Ð¾Ð´Ð¸Ð½ Ð¿Ð¸ÐºÑÐµÐ»ÑŒ: LinearGradient Ð² 8 Ð±Ð¸Ñ‚Ð°Ñ…
// Ñ€Ð°ÑÐ¿Ð°Ð´Ð°ÐµÑ‚ÑÑ Ð½Ð° Ð¿Ð¾Ð»Ð¾ÑÑ‹ Ñ‚Ð¾Ð½Ð°, Ð° Ð½Ð° ÑÑ‚Ñ‹ÐºÐ°Ñ… Ð¾Ñ‚Ñ€ÐµÐ·ÐºÐ¾Ð² Ð³Ð»Ð°Ð· Ð²Ð¸Ð´Ð¸Ñ‚ ÑÑ‚ÑƒÐ¿ÐµÐ½ÑŒÐºÑƒ
abstract final class SmoothFade {
  static ui.FragmentProgram? _fade;
  static ui.FragmentProgram? _edge;
  static Future<void>? _loading;

  static Future<void> load() => _loading ??= _load();

  static Future<void> _load() async {
    try {
      _fade = await loadKequiShader('shaders/smooth_fade.frag');
      _edge = await loadKequiShader('shaders/edge_fade.frag');
    } catch (e) {
      KequiLog.warn('Fade shaders not loaded', error: e);
    }
  }

  static ui.FragmentShader? newFadeShader() => _fade?.fragmentShader();

  static Shader shader(
    ui.FragmentShader? program,
    Rect rect, {
    required Alignment begin,
    required Alignment end,
    required Color color,
    required FadeCurve curve,
    required double devicePixelRatio,
  }) {
    if (program == null) {
      const samples = 16;
      return LinearGradient(
        begin: begin,
        end: end,
        colors: [
          for (var i = 0; i <= samples; i++)
            color.withValues(alpha: curve.at(i / samples).clamp(0.0, 1.0)),
        ],
        stops: [for (var i = 0; i <= samples; i++) i / samples],
      ).createShader(rect);
    }
    final from = begin.withinRect(rect);
    final to = end.withinRect(rect);
    final slopes = curve.slopes;
    var i = 0;
    for (final v in [
      from.dx,
      from.dy,
      to.dx,
      to.dy,
      curve.mid,
      ...curve.alphas,
      ...slopes,
      color.r,
      color.g,
      color.b,
      devicePixelRatio,
    ]) {
      program.setFloat(i++, v);
    }
    return program;
  }
}

class SmoothFadeBox extends StatefulWidget {
  const SmoothFadeBox({
    super.key,
    required this.begin,
    required this.end,
    required this.color,
    required this.curve,
  });

  final AlignmentGeometry begin;
  final AlignmentGeometry end;
  final Color color;
  final FadeCurve curve;

  @override
  State<SmoothFadeBox> createState() => _SmoothFadeBoxState();
}

class _SmoothFadeBoxState extends State<SmoothFadeBox> {
  final ui.FragmentShader? _shader = SmoothFade.newFadeShader();

  @override
  void dispose() {
    _shader?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final direction = Directionality.maybeOf(context) ?? TextDirection.ltr;
    return CustomPaint(
      size: Size.infinite,
      painter: _SmoothFadePainter(
        shader: _shader,
        begin: widget.begin.resolve(direction),
        end: widget.end.resolve(direction),
        color: widget.color,
        curve: widget.curve,
        devicePixelRatio: MediaQuery.maybeDevicePixelRatioOf(context) ?? 1,
      ),
    );
  }
}

class _SmoothFadePainter extends CustomPainter {
  _SmoothFadePainter({
    required this.shader,
    required this.begin,
    required this.end,
    required this.color,
    required this.curve,
    required this.devicePixelRatio,
  });

  final ui.FragmentShader? shader;
  final Alignment begin;
  final Alignment end;
  final Color color;
  final FadeCurve curve;
  final double devicePixelRatio;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    canvas.drawRect(
      rect,
      Paint()
        ..shader = SmoothFade.shader(
          shader,
          rect,
          begin: begin,
          end: end,
          color: color,
          curve: curve,
          devicePixelRatio: devicePixelRatio,
        ),
    );
  }

  @override
  bool shouldRepaint(_SmoothFadePainter old) =>
      old.shader != shader ||
      old.begin != begin ||
      old.end != end ||
      old.color != color ||
      old.curve != curve ||
      old.devicePixelRatio != devicePixelRatio;
}

// ÐºÑ€Ð°Ñ ÑÐ¾Ð´ÐµÑ€Ð¶Ð¸Ð¼Ð¾Ð³Ð¾ ÑƒÑ…Ð¾Ð´ÑÑ‚ Ð² Ð¿Ñ€Ð¾Ð·Ñ€Ð°Ñ‡Ð½Ð¾ÑÑ‚ÑŒ: Ð¿Ð¾Ð»Ð¾ÑÐ° Ñ†Ð²ÐµÑ‚Ð° Ñ„Ð¾Ð½Ð° Ð¿Ð¾Ð²ÐµÑ€Ñ… Ñ‡Ð¸Ñ‚Ð°Ð»Ð°ÑÑŒ Ð¿Ñ€ÑÐ¼Ð¾ÑƒÐ³Ð¾Ð»ÑŒÐ½Ð¸ÐºÐ¾Ð¼
class EdgeFadeMask extends StatefulWidget {
  const EdgeFadeMask({
    super.key,
    this.top = 0,
    this.bottom = 0,
    this.bottomHidden = 0,
    this.side = 0,
    this.topOutline,
    required this.child,
  });

  final double top;
  final double bottom;

  // Ð¿Ð¾Ð»Ð½Ð¾ÑÑ‚ÑŒÑŽ ÑÐºÑ€Ñ‹Ñ‚Ð°Ñ Ð¿Ð¾Ð»Ð¾ÑÐ° Ð¿Ð¾Ð´ Ð½Ð¸Ð¶Ð½Ð¸Ð¼ Ð·Ð°Ñ‚ÑƒÑ…Ð°Ð½Ð¸ÐµÐ¼
  final double bottomHidden;
  final double side;

  // Ñ‡Ñ‚Ð¾ ÑÑ‚Ð¾Ð¸Ñ‚ Ð½Ð°Ð´ ÐºÑ€Ð°ÐµÐ¼: Ð·Ð°Ñ‚ÑƒÑ…Ð°Ð½Ð¸Ðµ Ð¸Ð´Ñ‘Ñ‚ Ð¿Ð¾ ÐµÐ³Ð¾ ÐºÐ¾Ð½Ñ‚ÑƒÑ€Ñƒ, Ð° Ð½Ðµ Ð¿Ñ€ÑÐ¼Ð¾Ð¹ Ð»Ð¸Ð½Ð¸ÐµÐ¹
  final EdgeFadeOutline? topOutline;
  final Widget child;

  @override
  State<EdgeFadeMask> createState() => _EdgeFadeMaskState();
}

class _EdgeFadeMaskState extends State<EdgeFadeMask> {
  final ui.FragmentShader? _shader = SmoothFade._edge?.fragmentShader();

  @override
  void dispose() {
    _shader?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final dpr = MediaQuery.maybeDevicePixelRatioOf(context) ?? 1;
    return ShaderMask(
      blendMode: BlendMode.dstIn,
      shaderCallback: (bounds) {
        final shader = _shader;
        if (shader != null) {
          var i = 0;
          for (final v in [
            widget.top,
            widget.bottom,
            widget.bottomHidden,
            widget.side,
            bounds.width,
            bounds.height,
            dpr,
            widget.topOutline?.inset ?? 0,
            widget.topOutline?.radius ?? 0,
            widget.topOutline?.gap ?? 0,
          ]) {
            shader.setFloat(i++, v);
          }
          return shader;
        }
        final h = bounds.height;
        return LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: const [
            Color(0x00000000),
            Color(0xFF000000),
            Color(0xFF000000),
            Color(0x00000000),
            Color(0x00000000),
          ],
          stops: h <= 0
              ? const [0.0, 0.0, 1.0, 1.0, 1.0]
              : [
                  0.0,
                  (widget.top / h).clamp(0.0, 1.0),
                  ((h - widget.bottomHidden - widget.bottom) / h).clamp(
                    0.0,
                    1.0,
                  ),
                  ((h - widget.bottomHidden) / h).clamp(0.0, 1.0),
                  1.0,
                ],
        ).createShader(bounds);
      },
      // ÐºÑ€Ð°Ð¹ Ð¼Ð°ÑÐºÐ¸ Ð½Ð° Ð´Ñ€Ð¾Ð±Ð½Ð¾Ð¼ Ð¿Ð¸ÐºÑÐµÐ»Ðµ Impeller ÑÐ³Ð»Ð°Ð¶Ð¸Ð²Ð°ÐµÑ‚, Ð¸ Ð² Ð¿Ð¾Ð»Ð¾Ð²Ð¸Ð½ÐºÐµ ÑÑ‚Ñ€Ð¾ÐºÐ¸ Ð¼Ð°ÑÐºÐ° Ð½Ðµ Ð´ÐµÐ¹ÑÑ‚Ð²ÑƒÐµÑ‚:
      // ÑÐ¾ ÑÑ‡Ñ‘Ñ‚Ñ‡Ð¸ÐºÐ°Ð¼Ð¸ Ð¿Ð¾Ð´ ÑˆÐ°Ð¿ÐºÐ¾Ð¹ Ð³Ð¾Ñ€ÐµÐ»Ð° ÑÑ‚Ñ€Ð¾ÐºÐ° ÐºÐ°Ñ€Ñ‚Ð¾Ñ‡ÐµÐº; ÑÑ€ÐµÐ· Ð½Ð° 1 dp Ð²Ð½ÑƒÑ‚Ñ€Ð¸
      child: ClipRect(
        clipper: EdgeFadeInset(
          EdgeInsets.fromLTRB(
            widget.side > 0 ? 1 : 0,
            widget.top > 0 ? 1 : 0,
            widget.side > 0 ? 1 : 0,
            widget.bottom > 0 || widget.bottomHidden > 0 ? 1 : 0,
          ),
        ),
        child: widget.child,
      ),
    );
  }
}

// ÐºÐ°Ñ€Ñ‚Ð¾Ñ‡ÐºÐ° Ð½Ð°Ð´ ÐºÑ€Ð°ÐµÐ¼: Ð¾Ñ‚ÑÑ‚ÑƒÐ¿ Ð¾Ñ‚ Ð±Ð¾ÐºÐ¾Ð², ÑÐºÑ€ÑƒÐ³Ð»ÐµÐ½Ð¸Ðµ Ð½Ð¸Ð¶Ð½Ð¸Ñ… ÑƒÐ³Ð»Ð¾Ð², Ð·Ð°Ð·Ð¾Ñ€ Ð´Ð¾ ÐºÑ€Ð°Ñ
class EdgeFadeOutline {
  const EdgeFadeOutline({
    required this.inset,
    required this.radius,
    required this.gap,
  });

  final double inset;
  final double radius;
  final double gap;
}

@visibleForTesting
class EdgeFadeInset extends CustomClipper<Rect> {
  const EdgeFadeInset(this.inset);

  final EdgeInsets inset;

  @override
  Rect getClip(Size size) => inset.deflateRect(Offset.zero & size);

  @override
  bool shouldReclip(EdgeFadeInset oldClipper) => oldClipper.inset != inset;
}

// Ð²ÐµÑ€Ñ… ÑÐ¿Ð¸ÑÐºÐ° Ð³Ð°ÑÐ½ÐµÑ‚, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÐºÐ¾Ð³Ð´Ð° Ð¿Ð¾Ð´ ÐºÑ€Ð°Ð¹ Ñ‡Ñ‚Ð¾-Ñ‚Ð¾ ÑƒÐµÑ…Ð°Ð»Ð¾: Ð² Ð¿Ð¾ÐºÐ¾Ðµ Ð¿ÐµÑ€Ð²Ð°Ñ ÑÑ‚Ñ€Ð¾ÐºÐ° Ð²Ð¸Ð´Ð½Ð° Ñ†ÐµÐ»Ð¸ÐºÐ¾Ð¼
class ScrollEdgeFade extends StatefulWidget {
  const ScrollEdgeFade({
    super.key,
    this.top = 32,
    this.bottom = 0,
    required this.child,
  });

  final double top;
  final double bottom;
  final Widget child;

  @override
  State<ScrollEdgeFade> createState() => _ScrollEdgeFadeState();
}

class _ScrollEdgeFadeState extends State<ScrollEdgeFade> {
  double _progress = 0;

  bool _onScroll(ScrollNotification n) {
    _follow(n.depth, n.metrics);
    return false;
  }

  // ÑÐ¾Ð´ÐµÑ€Ð¶Ð¸Ð¼Ð¾Ðµ ÑÑ‚Ð°Ð»Ð¾ ÐºÐ¾Ñ€Ð¾Ñ‡Ðµ Ð¾ÐºÐ½Ð° (ÑÐ²ÐµÑ€Ð½ÑƒÐ»Ð¸ ÐºÐ°Ñ€Ñ‚Ð¾Ñ‡ÐºÑƒ): Ð¿Ð¾Ð·Ð¸Ñ†Ð¸Ñ Ð²ÑÑ‚Ð°Ñ‘Ñ‚ Ð² 0 Ð±ÐµÐ· Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸, Ð¿Ñ€Ð¸Ñ…Ð¾Ð´Ð¸Ñ‚ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÑÑ‚Ð¾
  bool _onMetrics(ScrollMetricsNotification n) {
    _follow(n.depth, n.metrics);
    return false;
  }

  void _follow(int depth, ScrollMetrics metrics) {
    if (depth != 0 || metrics.axis != Axis.vertical) return;
    final next = (metrics.extentBefore / 32).clamp(0.0, 1.0);
    if ((next - _progress).abs() > 0.01 || (next == 0) != (_progress == 0)) {
      setState(() => _progress = next);
    }
  }

  @override
  Widget build(BuildContext context) {
    return NotificationListener<ScrollMetricsNotification>(
      onNotification: _onMetrics,
      child: NotificationListener<ScrollNotification>(
        onNotification: _onScroll,
        child: EdgeFadeMask(
          top: widget.top * _progress,
          bottom: widget.bottom,
          child: widget.child,
        ),
      ),
    );
  }
}
