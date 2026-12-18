import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../theme.dart';

/// Pre-renders the 220x220 monochrome Viber doodle tile once per color into a GPU-backed
/// `ui.Image`, then tiles it with a single `ImageShader` drawRect inside a clipped `RepaintBoundary`.
/// Eliminates per-frame vector tessellation AND prevents doodles from bleeding outside the chat pane.
class ViberDoodleBackground extends StatefulWidget {
  const ViberDoodleBackground({
    super.key,
    required this.enabled,
    required this.child,
  });

  final bool enabled;
  final Widget child;

  @override
  State<ViberDoodleBackground> createState() => _ViberDoodleBackgroundState();
}

class _ViberDoodleBackgroundState extends State<ViberDoodleBackground> {
  static final Map<int, ui.Image> _tileCache = {};
  static final Set<int> _rendering = {};

  void _ensureTile(Color color) {
    final key = color.toARGB32();
    if (_tileCache.containsKey(key) || _rendering.contains(key)) return;
    _rendering.add(key);
    _renderDoodleTile(color, 220).then((img) {
      _tileCache[key] = img;
      _rendering.remove(key);
      if (mounted) setState(() {});
    });
  }

  @override
  Widget build(BuildContext context) {
    final viber = ViberColors.of(context);
    if (widget.enabled) {
      _ensureTile(viber.doodleColor);
    }
    final cachedTile = widget.enabled
        ? _tileCache[viber.doodleColor.toARGB32()]
        : null;

    return ClipRect(
      child: Stack(
        fit: StackFit.expand,
        children: [
          RepaintBoundary(
            child: DecoratedBox(
              decoration: BoxDecoration(color: viber.chatCanvasBg),
              child: cachedTile != null
                  ? CustomPaint(
                      isComplex: false,
                      willChange: false,
                      painter: _TiledImagePainter(image: cachedTile),
                    )
                  : const SizedBox.expand(),
            ),
          ),
          widget.child,
        ],
      ),
    );
  }
}

/// Compact square doodle preview thumbnail used in the "Set background" row.
class ViberDoodleThumbnail extends StatelessWidget {
  const ViberDoodleThumbnail({
    super.key,
    required this.enabled,
    this.size = 28,
  });

  final bool enabled;
  final double size;

  @override
  Widget build(BuildContext context) {
    final viber = ViberColors.of(context);
    return RepaintBoundary(
      child: Container(
        width: size,
        height: size,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: viber.chatCanvasBg,
          borderRadius: BorderRadius.circular(6),
          border: Border.all(
            color: enabled ? viber.viberPurple : viber.hairline,
            width: enabled ? 1.4 : 1.0,
          ),
        ),
        child: enabled
            ? CustomPaint(
                painter: _MiniDoodlePainter(
                  color: viber.incomingMuted.withValues(alpha: 0.45),
                ),
              )
            : null,
      ),
    );
  }
}

class _TiledImagePainter extends CustomPainter {
  const _TiledImagePainter({required this.image});

  final ui.Image image;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..shader = ui.ImageShader(
        image,
        TileMode.repeated,
        TileMode.repeated,
        Float64List.fromList(<double>[
          1, 0, 0, 0,
          0, 1, 0, 0,
          0, 0, 1, 0,
          0, 0, 0, 1,
        ]),
      );
    canvas.drawRect(Offset.zero & size, paint);
  }

  @override
  bool shouldRepaint(covariant _TiledImagePainter oldDelegate) =>
      !identical(oldDelegate.image, image);
}

class _MiniDoodlePainter extends CustomPainter {
  const _MiniDoodlePainter({required this.color});
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.0
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    canvas.save();
    canvas.scale(size.width / 110.0, size.height / 110.0);
    _drawDoodleTile(canvas, p);
    canvas.restore();
  }

  @override
  bool shouldRepaint(covariant _MiniDoodlePainter oldDelegate) =>
      oldDelegate.color != color;
}

Future<ui.Image> _renderDoodleTile(Color color, int size) {
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder);
  final paint = Paint()
    ..color = color
    ..style = PaintingStyle.stroke
    ..strokeWidth = 1.15
    ..strokeCap = StrokeCap.round
    ..strokeJoin = StrokeJoin.round;
  _drawDoodleTile(canvas, paint);
  final picture = recorder.endRecording();
  return picture.toImage(size, size);
}

void _drawDoodleTile(Canvas canvas, Paint p) {
  // 1. Speech bubble (top-left)
  _drawRotated(canvas, 30, 32, -0.18, () {
    final rrect = RRect.fromRectAndRadius(
      const Rect.fromLTWH(-14, -10, 28, 19),
      const Radius.circular(6),
    );
    canvas.drawRRect(rrect, p);
    canvas.drawLine(const Offset(-7, -3), const Offset(7, -3), p);
    canvas.drawLine(const Offset(-7, 2), const Offset(3, 2), p);
  });

  // 2. Heart (top-center)
  _drawRotated(canvas, 108, 28, 0.22, () {
    final path = Path()
      ..moveTo(0, 9)
      ..cubicTo(-14, 1, -13, -11, -5, -11)
      ..cubicTo(-1, -11, 0, -7, 0, -7)
      ..cubicTo(0, -7, 1, -11, 5, -11)
      ..cubicTo(13, -11, 14, 1, 0, 9);
    canvas.drawPath(path, p);
  });

  // 3. Music note (top-right)
  _drawRotated(canvas, 182, 38, -0.12, () {
    canvas.drawCircle(const Offset(-7, 8), 4, p);
    canvas.drawCircle(const Offset(7, 5), 4, p);
    canvas.drawLine(const Offset(-3, 8), const Offset(-3, -10), p);
    canvas.drawLine(const Offset(11, 5), const Offset(11, -13), p);
    canvas.drawLine(const Offset(-3, -10), const Offset(11, -13), p);
  });

  // 4. Five-point star (mid-left)
  _drawRotated(canvas, 62, 92, 0.25, () {
    final path = Path();
    for (var i = 0; i < 10; i++) {
      final rad = i.isEven ? 11.0 : 4.8;
      final ang = -math.pi / 2 + i * math.pi / 5;
      final pt = Offset(math.cos(ang) * rad, math.sin(ang) * rad);
      if (i == 0) {
        path.moveTo(pt.dx, pt.dy);
      } else {
        path.lineTo(pt.dx, pt.dy);
      }
    }
    path.close();
    canvas.drawPath(path, p);
  });

  // 5. Paper plane (center)
  _drawRotated(canvas, 138, 96, -0.24, () {
    final path = Path()
      ..moveTo(-13, -2)
      ..lineTo(13, -10)
      ..lineTo(3, 12)
      ..lineTo(-2, 3)
      ..close();
    canvas.drawPath(path, p);
    canvas.drawLine(const Offset(-2, 3), const Offset(13, -10), p);
  });

  // 6. Camera (mid-right)
  _drawRotated(canvas, 200, 112, 0.14, () {
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        const Rect.fromLTWH(-12, -8, 24, 16),
        const Radius.circular(4),
      ),
      p,
    );
    canvas.drawCircle(const Offset(0, 1), 4.2, p);
    canvas.drawLine(const Offset(-5, -8), const Offset(-3, -12), p);
    canvas.drawLine(const Offset(-3, -12), const Offset(3, -12), p);
    canvas.drawLine(const Offset(3, -12), const Offset(5, -8), p);
  });

  // 7. Coffee cup (bottom-left)
  _drawRotated(canvas, 28, 158, 0.16, () {
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        const Rect.fromLTWH(-9, -6, 16, 15),
        const Radius.circular(3),
      ),
      p,
    );
    canvas.drawArc(
      const Rect.fromLTWH(5, -3, 7, 8),
      -math.pi / 2,
      math.pi,
      false,
      p,
    );
    canvas.drawLine(const Offset(-11, 11), const Offset(9, 11), p);
  });

  // 8. Smiley face (bottom-center)
  _drawRotated(canvas, 102, 166, -0.15, () {
    canvas.drawCircle(Offset.zero, 11, p);
    canvas.drawCircle(const Offset(-3.5, -2.5), 1.2, p);
    canvas.drawCircle(const Offset(3.5, -2.5), 1.2, p);
    canvas.drawArc(
      Rect.fromCircle(center: Offset.zero, radius: 6),
      0.25,
      math.pi - 0.5,
      false,
      p,
    );
  });

  // 9. Phone handset (bottom-right)
  _drawRotated(canvas, 174, 180, -0.35, () {
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        const Rect.fromLTWH(-7, -12, 14, 24),
        const Radius.circular(4),
      ),
      p,
    );
    canvas.drawLine(const Offset(-2, 8), const Offset(2, 8), p);
  });

  // 10. Small sparkles & pluses
  _drawPlus(canvas, const Offset(152, 48), 4.5, p);
  _drawPlus(canvas, const Offset(22, 102), 4.0, p);
  _drawPlus(canvas, const Offset(66, 198), 4.5, p);
  canvas.drawCircle(const Offset(138, 144), 3.0, p);
  canvas.drawCircle(const Offset(80, 56), 2.5, p);
  canvas.drawCircle(const Offset(196, 156), 2.8, p);
}

void _drawPlus(Canvas canvas, Offset c, double r, Paint p) {
  canvas.drawLine(Offset(c.dx - r, c.dy), Offset(c.dx + r, c.dy), p);
  canvas.drawLine(Offset(c.dx, c.dy - r), Offset(c.dx, c.dy + r), p);
}

void _drawRotated(
  Canvas canvas,
  double x,
  double y,
  double radians,
  VoidCallback draw,
) {
  canvas.save();
  canvas.translate(x, y);
  canvas.rotate(radians);
  draw();
  canvas.restore();
}
