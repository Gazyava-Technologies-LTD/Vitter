import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart' show CarouselController;
import 'package:flutter/widgets.dart';

// ÐºÐ¾Ð»ÐµÑÐ¾ ÑˆÐ»Ñ‘Ñ‚ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ dy, Ð° Ð³Ð¾Ñ€Ð¸Ð·Ð¾Ð½Ñ‚Ð°Ð»ÑŒÐ½Ñ‹Ð¹ Scrollable Ð±ÐµÑ€Ñ‘Ñ‚ dx, Ð¸ Ð¼Ñ‹ÑˆÐ¸ Ð½ÐµÑ‚ Ð² dragDevices
class HorizontalMouseScroll extends StatefulWidget {
  const HorizontalMouseScroll({
    super.key,
    required this.controller,
    required this.child,
  });

  final ScrollController controller;

  final Widget child;

  @override
  State<HorizontalMouseScroll> createState() => _HorizontalMouseScrollState();
}

class _HorizontalMouseScrollState extends State<HorizontalMouseScroll> {
  double _wheel = 0;
  int? _target;
  Timer? _idle;

  @override
  void dispose() {
    _idle?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ScrollConfiguration(
      behavior: ScrollConfiguration.of(context).copyWith(
        dragDevices: const {
          PointerDeviceKind.touch,
          PointerDeviceKind.stylus,
          PointerDeviceKind.invertedStylus,
          PointerDeviceKind.trackpad,
          PointerDeviceKind.mouse,
        },
      ),
      child: Listener(onPointerSignal: _onPointerSignal, child: widget.child),
    );
  }

  void _onPointerSignal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent) return;
    // Ñ‚Ð¾Ð»ÑŒÐºÐ¾ dy: Ð³Ð¾Ñ€Ð¸Ð·Ð¾Ð½Ñ‚Ð°Ð»ÑŒÐ½ÑƒÑŽ Ð´ÐµÐ»ÑŒÑ‚Ñƒ Scrollable Ñ€Ð°Ð·Ð±Ð¸Ñ€Ð°ÐµÑ‚ ÑÐ°Ð¼
    final delta = event.scrollDelta.dy;
    final controller = widget.controller;
    if (delta == 0 || !controller.hasClients) return;
    final position = controller.position;
    // Ñƒ ÐºÑ€Ð°Ñ ÐºÐ¾Ð»ÐµÑÐ¾ Ð¾Ñ‚Ð´Ð°Ñ‘Ð¼ ÑÑ‚Ñ€Ð°Ð½Ð¸Ñ†Ðµ Ð²Ð¾ÐºÑ€ÑƒÐ³
    final atStart =
        position.pixels <= position.minScrollExtent &&
        (controller is! CarouselController || (_target ?? 0) <= 0);
    if (delta > 0 ? position.pixels >= position.maxScrollExtent : atStart) {
      return;
    }
    // Ð·Ð°Ð±Ð¸Ñ€Ð°ÐµÐ¼ Ñ‰ÐµÐ»Ñ‡Ð¾Ðº ÑÐµÐ±Ðµ, Ð¸Ð½Ð°Ñ‡Ðµ ÐµÐ³Ð¾ Ð¶Ðµ Ñ€Ð°Ð·Ð±Ð¸Ñ€Ð°Ð»Ð° ÑÑ‚Ñ€Ð°Ð½Ð¸Ñ†Ð° Ð²Ð¾ÐºÑ€ÑƒÐ³
    GestureBinding.instance.pointerSignalResolver.register(event, (_) {
      if (controller is CarouselController) {
        _step(controller, delta);
      } else {
        // pointerScroll, Ð° Ð½Ðµ jumpTo: Ñ‚Ð¾Ñ‚ Ð¶Ðµ Ð²Ñ…Ð¾Ð´, Ñ‡Ñ‚Ð¾ Ñƒ Scrollable, ÑÐ³Ð»Ð°Ð¶Ð¸Ð²Ð°Ð½Ð¸Ðµ Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ
        position.pointerScroll(delta);
      }
    });
  }

  // ÐºÐ°Ñ€ÑƒÑÐµÐ»ÑŒ Ñ Ð¿Ñ€Ð¸Ð²ÑÐ·ÐºÐ¾Ð¹ Ð¿Ð¾ÑÐ»Ðµ pointerScroll Ð´Ð¾Ð²Ð¾Ð´Ð¸Ð»Ð°ÑÑŒ Ð¾Ð±Ñ€Ð°Ñ‚Ð½Ð¾ Ðº Ñ‚Ð¾Ð¹ Ð¶Ðµ ÐºÐ°Ñ€Ñ‚Ð¸Ð½ÐºÐµ; ÑˆÐ°Ð³Ð°ÐµÐ¼ Ð¿Ð¾ ÐºÐ°Ñ€Ñ‚Ð¸Ð½ÐºÐµ
  // Ð½Ð° Ñ‰ÐµÐ»Ñ‡Ð¾Ðº ÑÑ€Ð°Ð·Ñƒ, Ð¾Ñ‚ Ñ†ÐµÐ»Ð¸, Ð° Ð½Ðµ Ð¾Ñ‚ Ñ‚Ð¾Ð³Ð¾ Ð¼ÐµÑÑ‚Ð°, ÐºÑƒÐ´Ð° ÑƒÑÐ¿ÐµÐ»Ð° Ð´Ð¾ÐµÑ…Ð°Ñ‚ÑŒ Ð°Ð½Ð¸Ð¼Ð°Ñ†Ð¸Ñ
  void _step(CarouselController controller, double delta) {
    if (_wheel.sign != delta.sign) _wheel = 0;
    _wheel += delta;
    if (_wheel.abs() < 40) return;
    _wheel = 0;
    final next = math.max(
      0,
      (_target ?? controller.leadingItem) + (delta > 0 ? 1 : -1),
    );
    _target = next;
    controller.animateToItem(
      next,
      duration: const Duration(milliseconds: 260),
      curve: Curves.easeOutCubic,
    );
    _idle?.cancel();
    _idle = Timer(const Duration(milliseconds: 400), () => _target = null);
  }
}
