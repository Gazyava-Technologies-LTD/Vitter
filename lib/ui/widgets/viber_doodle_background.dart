import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../theme.dart';

/// Subtle repeating monochrome vector doodle wallpaper matching Rakuten Viber Desktop.
class ViberDoodleBackground extends StatelessWidget {
  const ViberDoodleBackground({
    super.key,
    required this.enabled,
    required this.child,
  });

  final bool enabled;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final viber = ViberColors.of(context);
    return DecoratedBox(
      decoration: BoxDecoration(color: viber.chatCanvasBg),
      child: enabled
          ? CustomPaint(
              painter: _ViberDoodlePainter(color: viber.doodleColor),
              child: child,
            )
          : child,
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
    return Container(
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
              painter: _ViberDoodlePainter(
                color: viber.incomingMuted.withValues(alpha: 0.45),
                scale: 0.24,
              ),
            )
          : null,
    );
  }
}

class _ViberDoodlePainter extends CustomPainter {
  const _ViberDoodlePainter({
    required this.color,
    this.scale = 1.0,
  });

  final Color color;
  final double scale;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.15 * scale.clamp(0.6, 1.0)
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;

    final tile = 220.0 * scale;
    if (tile <= 4) return;
    final cols = (size.width / tile).ceil() + 1;
    final rows = (size.height / tile).ceil() + 1;

    for (var r = 0; r < rows; r++) {
      for (var c = 0; c < cols; c++) {
        final ox = c * tile + (r.isOdd ? tile * 0.5 : 0.0) - tile * 0.5;
        final oy = r * tile;
        canvas.save();
        canvas.translate(ox, oy);
        canvas.scale(scale);
        _drawTile(canvas, paint);
        canvas.restore();
      }
    }
  }

  void _drawTile(Canvas canvas, Paint p) {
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
    _drawRotated(canvas, 204, 112, 0.14, () {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          const Rect.fromLTWH(-13, -8, 26, 17),
          const Radius.circular(4),
        ),
        p,
      );
      canvas.drawCircle(const Offset(0, 1), 4.5, p);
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

    // 9. Phone handset / vibe arc (bottom-right)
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

    // 10. Small sparkles & pluses filling negative space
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

  @override
  bool shouldRepaint(covariant _ViberDoodlePainter oldDelegate) =>
      oldDelegate.color != color || oldDelegate.scale != scale;
}
