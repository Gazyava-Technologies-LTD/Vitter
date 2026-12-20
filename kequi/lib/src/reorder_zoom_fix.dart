import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';

typedef ReorderProxyFix =
    Widget Function(Widget proxy, Animation<double> animation);

// ÐŸÐµÑ€ÐµÐ½Ð¾Ñ Ð² ReorderableList ÑÑ‚Ð°Ð²Ð¸Ñ‚ Ð¿Ð¾Ð´Ð½ÑÑ‚Ñ‹Ð¹ ÑÐ»ÐµÐ¼ÐµÐ½Ñ‚ Ð¿Ð¾ ÑÐºÑ€Ð°Ð½Ð½Ð¾Ð¹ Ñ‚Ð¾Ñ‡ÐºÐµ Ð¿Ð°Ð»ÑŒÑ†Ð° Ð¼Ð¸Ð½ÑƒÑ Ñ‚Ð¾Ñ‡ÐºÐµ Ð·Ð°Ñ…Ð²Ð°Ñ‚Ð° Ð²Ð½ÑƒÑ‚Ñ€Ð¸
// ÑÐ»ÐµÐ¼ÐµÐ½Ñ‚Ð°. ÐŸÐ¾Ð´ Ð¼Ð°ÑÑˆÑ‚Ð°Ð±Ð¾Ð¼ Ð¸Ð½Ñ‚ÐµÑ€Ñ„ÐµÐ¹ÑÐ° (_UiZoom Ð² app.dart) Ñƒ Ð½Ð¸Ñ… Ñ€Ð°Ð·Ð½Ñ‹Ðµ ÐµÐ´Ð¸Ð½Ð¸Ñ†Ñ‹, Ð¸ ÑÐ»ÐµÐ¼ÐµÐ½Ñ‚ ÑƒÐµÐ·Ð¶Ð°Ð» Ð²Ð±Ð¾Ðº.
// Ð›Ð¾Ð³Ð¸ÐºÑƒ Ð²Ñ‹Ð±Ð¾Ñ€Ð° Ð¼ÐµÑÑ‚Ð° Ð½Ðµ Ñ‚Ñ€Ð¾Ð³Ð°ÐµÐ¼, Ð¿Ð¾Ð¿Ñ€Ð°Ð²Ð»ÑÐµÐ¼ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ñ€Ð¸ÑÐ¾Ð²Ð°Ð½Ð¸Ðµ
class ReorderZoomFix extends StatefulWidget {
  const ReorderZoomFix({super.key, required this.builder});

  final Widget Function(BuildContext context, ReorderProxyFix fix) builder;

  @override
  State<ReorderZoomFix> createState() => _ReorderZoomFixState();
}

class _ReorderZoomFixState extends State<ReorderZoomFix> {
  final _pointer = _DragPointer();

  Widget _fix(Widget proxy, Animation<double> animation) =>
      _ZoomedDragProxy(pointer: _pointer, animation: animation, child: proxy);

  @override
  Widget build(BuildContext context) {
    return Listener(
      behavior: HitTestBehavior.translucent,
      onPointerDown: (e) => _pointer
        ..down = e.position
        ..current = e.position,
      onPointerMove: (e) => _pointer.current = e.position,
      child: widget.builder(context, _fix),
    );
  }
}

class _DragPointer {
  Offset? down;
  Offset? current;

  // ÑÐ¿Ð¸ÑÐ¾Ðº Ñ‚ÑÐ½ÐµÑ‚ÑÑ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ Ð²ÐµÑ€Ñ‚Ð¸ÐºÐ°Ð»Ð¸: Flutter Ð´ÐµÑ€Ð¶Ð¸Ñ‚ x Ñ‚Ð¾Ñ‡ÐºÐ¸ Ð·Ð°Ñ…Ð²Ð°Ñ‚Ð°
  Offset? get dragPosition {
    final d = down;
    final c = current;
    return d == null || c == null ? null : Offset(d.dx, c.dy);
  }
}

class _ZoomedDragProxy extends SingleChildRenderObjectWidget {
  const _ZoomedDragProxy({
    required this.pointer,
    required this.animation,
    required super.child,
  });

  final _DragPointer pointer;
  final Animation<double> animation;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderZoomedDragProxy(pointer, animation);

  @override
  void updateRenderObject(
    BuildContext context,
    _RenderZoomedDragProxy renderObject,
  ) {
    renderObject
      ..pointer = pointer
      ..animation = animation
      ..markNeedsPaint();
  }
}

class _RenderZoomedDragProxy extends RenderProxyBox {
  _RenderZoomedDragProxy(this.pointer, this.animation);

  _DragPointer pointer;
  Animation<double> animation;

  @override
  void paint(PaintingContext context, Offset offset) {
    final child = this.child;
    if (child == null) return;
    final origin = localToGlobal(Offset.zero);
    final scale = (localToGlobal(const Offset(1, 0)) - origin).dx;
    final drag = pointer.dragPosition;
    if (drag == null || scale <= 0 || (scale - 1).abs() < 0.001) {
      context.paintChild(child, offset);
      return;
    }
    final k = 1 / scale - 1;
    final lifted = drag * k;
    // Ð¿Ñ€Ð¸ Ð±Ñ€Ð¾ÑÐºÐµ Flutter Ð²ÐµÐ´Ñ‘Ñ‚ ÑÐ»ÐµÐ¼ÐµÐ½Ñ‚ Ðº Ð¼ÐµÑÑ‚Ñƒ Ð² Ñ‚ÐµÑ… Ð¶Ðµ ÑÐ¼ÐµÑˆÐ°Ð½Ð½Ñ‹Ñ… ÐµÐ´Ð¸Ð½Ð¸Ñ†Ð°Ñ…
    final shift = animation.status == AnimationStatus.reverse
        ? Offset.lerp(origin / scale * k, lifted, animation.value)!
        : lifted;
    context.paintChild(child, offset + shift);
  }
}
