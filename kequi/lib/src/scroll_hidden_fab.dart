import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';

import 'expressive.dart';

class ScrollHiddenFab extends StatefulWidget {
  final Widget child;

  final Widget fab;

  final double right;
  final double bottom;

  const ScrollHiddenFab({
    super.key,
    required this.child,
    required this.fab,
    this.right = 16,
    this.bottom = 16,
  });

  @override
  State<ScrollHiddenFab> createState() => _ScrollHiddenFabState();
}

class _ScrollHiddenFabState extends State<ScrollHiddenFab> {
  bool _visible = true;

  void _show() {
    if (!_visible) setState(() => _visible = true);
  }

  void _hide() {
    if (_visible) setState(() => _visible = false);
  }

  bool _onScroll(ScrollNotification notification) {
    if (notification.depth != 0) return false;

    if (notification is UserScrollNotification) {
      switch (notification.direction) {
        case ScrollDirection.reverse:
          _hide();
        case ScrollDirection.forward:
          _show();
        // idle Ð¿Ñ€Ð¸Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¸ Ð½Ð° Ð¾Ñ‚Ð¿ÑƒÑÐºÐ°Ð½Ð¸Ð¸ Ð¿Ð°Ð»ÑŒÑ†Ð°, Ð¿Ð¾ Ð½ÐµÐ¼Ñƒ ÐºÐ½Ð¾Ð¿ÐºÐ° Ð²ÐµÑ€Ð½ÑƒÐ»Ð°ÑÑŒ Ð±Ñ‹ ÑÑ€Ð°Ð·Ñƒ
        case ScrollDirection.idle:
          break;
      }
      return false;
    }

    // Ñƒ ÑÐ°Ð¼Ð¾Ð³Ð¾ Ð²ÐµÑ€Ñ…Ð° Ð¿Ð¾ÐºÐ°Ð·Ñ‹Ð²Ð°ÐµÐ¼ Ð²ÑÐµÐ³Ð´Ð°: Ð¿Ð¾ÑÐ»Ðµ Ð¿Ñ€Ñ‹Ð¶ÐºÐ° Ð¸Ð»Ð¸ Ñ„Ð¸Ð»ÑŒÑ‚Ñ€Ð° Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸ Ð²Ð²ÐµÑ€Ñ… ÑƒÐ¶Ðµ Ð½Ðµ Ð±ÑƒÐ´ÐµÑ‚
    if (notification is ScrollUpdateNotification ||
        notification is ScrollEndNotification) {
      final metrics = notification.metrics;
      if (!metrics.hasContentDimensions ||
          metrics.pixels <= metrics.minScrollExtent) {
        _show();
      }
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    return NotificationListener<ScrollNotification>(
      onNotification: _onScroll,
      child: Stack(
        fit: StackFit.expand,
        children: [
          widget.child,
          Positioned(
            right: widget.right,
            bottom: widget.bottom,
            child: IgnorePointer(
              ignoring: !_visible,
              child: AnimatedScale(
                scale: _visible ? 1 : 0.7,
                duration: const Duration(milliseconds: 180),
                curve: ExpressiveMotion.emphasized,
                child: AnimatedOpacity(
                  opacity: _visible ? 1 : 0,
                  duration: const Duration(milliseconds: 180),
                  child: widget.fab,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
