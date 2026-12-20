import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';

import 'kequi_platform.dart';
import 'shader_asset.dart';
import 'window_breakpoints.dart';

enum LiquidBarStyle {
  mainland,
  islands;

  static LiquidBarStyle fromId(String id) => tryParse(id) ?? mainland;

  // legacy Ð¸ Ð½ÐµÐ·Ð½Ð°ÐºÐ¾Ð¼Ð¾Ðµ: Ð¿Ñ€ÐµÐ¶Ð½ÑÑ Ð½Ð¸Ð¶Ð½ÑÑ Ð¿Ð°Ð½ÐµÐ»ÑŒ
  static LiquidBarStyle? tryParse(String id) {
    // Ð´Ð¾ 0.31 Ð±Ñ‹Ð»Ð¸ Ð»ÐµÐ½Ñ‚Ð° Ð¸ ÑÑ€ÐºÐ¸Ð¹ Ð¿Ð»ÑŽÑ, ÑÐ¾Ñ…Ñ€Ð°Ð½Ñ‘Ð½Ð½Ñ‹Ðµ Ð½Ð°ÑÑ‚Ñ€Ð¾Ð¹ÐºÐ¸ Ð²ÐµÐ´ÑƒÑ‚ Ð½Ð° Ð¼Ð°Ñ‚ÐµÑ€Ð¸Ðº
    if (id == 'strip' || id == 'brightPlus') return mainland;
    for (final style in values) {
      if (style.name == id) return style;
    }
    return null;
  }
}

// ÑÑ‚Ð¸Ð»ÑŒ Ð³Ð»Ð°Ð²Ð½Ð¾Ð³Ð¾ ÑÐºÑ€Ð°Ð½Ð° Ð´Ð»Ñ Ð²ÑÐµÐ³Ð¾ Ð¿Ð¾Ð´ Ð½Ð¸Ð¼; Ð±ÐµÐ· Ð½ÐµÐ³Ð¾ Ð¸ Ñ null Ð½Ð¸Ð¶Ð½ÑÑ Ð¿Ð°Ð½ÐµÐ»ÑŒ Ð¿Ñ€ÐµÐ¶Ð½ÑÑ
class FloatingBarScope extends InheritedWidget {
  const FloatingBarScope({
    super.key,
    required this.style,
    required super.child,
  });

  final LiquidBarStyle? style;

  @override
  bool updateShouldNotify(FloatingBarScope old) => old.style != style;
}

// Ñ‡Ñ‚Ð¾ ÑÑ‚Ð¾Ð¸Ñ‚ Ð² Ð¿Ð»Ð¸Ñ‚ÐºÐ°Ñ… Ð¿Ð¾ Ð±Ð¾ÐºÐ°Ð¼ Ð»ÐµÐ½Ñ‚Ñ‹ Ð½Ð° Ð²ÐºÐ»Ð°Ð´ÐºÐµ Ð½Ð°ÑÑ‚Ñ€Ð¾ÐµÐº
class FloatingSide {
  const FloatingSide({
    required this.owner,
    required this.start,
    required this.end,
    this.startColor,
    this.startTooltip,
    this.onStartTap,
  });

  final Object owner;
  final Widget start;
  final Widget end;

  // Ð¿Ð»Ð¸Ñ‚ÐºÐ° Ð²ÐµÑ€ÑÐ¸Ð¸ ÑÐ°Ð¼Ð° Ð¿Ð¾ÐºÐ°Ð·Ñ‹Ð²Ð°ÐµÑ‚ ÑÐ¾ÑÑ‚Ð¾ÑÐ½Ð¸Ðµ Ñ†Ð²ÐµÑ‚Ð¾Ð¼, Ð±ÐµÐ· Ð·Ð½Ð°Ñ‡ÐºÐ°
  final Color? startColor;
  final String? startTooltip;
  final VoidCallback? onStartTap;
}

class FloatingJump {
  const FloatingJump({required this.up, required this.onTap});

  final bool up;
  final VoidCallback onTap;
}

// Ð² ÐœÐ¾Ð´ÐµÑ€Ð½Ðµ Ð½Ð¸Ð¶Ð½ÑÑ Ð½Ð°Ð²Ð¸Ð³Ð°Ñ†Ð¸Ñ Ð²Ð¸ÑÐ¸Ñ‚ Ð»ÐµÐ½Ñ‚Ð¾Ð¹ Ð½Ð°Ð´ ÐºÑ€Ð°ÐµÐ¼ ÑÐºÑ€Ð°Ð½Ð°, ÐºÐ½Ð¾Ð¿ÐºÐ° Ð´ÐµÐ¹ÑÑ‚Ð²Ð¸Ñ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ ÑÑ‚Ð¾Ð¸Ñ‚ Ñ Ð½ÐµÐ¹ Ð² Ñ€ÑÐ´,
// Ð° ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸ Ñ Ð´Ñ€ÑƒÐ³Ð¾Ð¹ ÑÑ‚Ð¾Ñ€Ð¾Ð½Ñ‹; Ð±ÐµÐ· Ñ‚ÐµÐ½Ð¸
abstract final class FloatingBar {
  static const height = 64.0;
  static const margin = 16.0;
  static const bottomMargin = 24.0;

  static LiquidBarStyle? styleOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<FloatingBarScope>()?.style;

  static bool shown(BuildContext context) =>
      !KequiPlatform.isDesktop &&
      !WindowBreakpoints.isExpandedMobile(context) &&
      styleOf(context) != null;

  // Ð‘Ð¾ÐºÐ¾Ð¼ Ð»ÐµÐ½Ñ‚Ð° ÑÑ‚Ð¾Ð¸Ñ‚ Ñƒ ÐºÑ€Ð°Ñ: ÐºÐ½Ð¾Ð¿ÐºÑƒ Ð¸ ÑÑ‚Ñ€ÐµÐ»ÐºÑƒ Ð±ÐµÑ€Ñ‘Ñ‚ Ð¾Ð½Ð°, Ð½Ð¾ Ð¼ÐµÑÑ‚Ð° ÑÐ½Ð¸Ð·Ñƒ Ð½Ðµ Ð·Ð°Ð½Ð¸Ð¼Ð°ÐµÑ‚ Ð¸ Ð¾Ñ‚ Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸
  // Ð½Ðµ Ð¿Ñ€ÑÑ‡ÐµÑ‚ÑÑ. ÐÐ° Ñ‚ÐµÐ»ÐµÐ²Ð¸Ð·Ð¾Ñ€Ðµ Ð¿Ñ€ÐµÐ¶Ð½ÑÑ Ð¿Ð°Ð½ÐµÐ»ÑŒ, ÐµÑ‘ Ð²Ð¾Ð´ÑÑ‚ Ð¿ÑƒÐ»ÑŒÑ‚Ð¾Ð¼
  static bool onRail(BuildContext context) =>
      WindowBreakpoints.isExpandedMobile(context) &&
      !KequiPlatform.isTelevision &&
      styleOf(context) != null;

  // ÐºÐ½Ð¾Ð¿ÐºÐ° Ð´ÐµÐ¹ÑÑ‚Ð²Ð¸Ñ Ð¸ ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸ Ð¶Ð¸Ð²ÑƒÑ‚ Ð² Ð»ÐµÐ½Ñ‚Ðµ, ÑÐ½Ð¸Ð·Ñƒ Ð¸Ð»Ð¸ ÑÐ±Ð¾ÐºÑƒ
  static bool owns(BuildContext context) => shown(context) || onRail(context);

  // ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð² ÐºÐ¾Ð½ÐµÑ† Ð¸ Ð½Ð°Ð²ÐµÑ€Ñ…: ÑÐ¿Ð¸ÑÐ¾Ðº ÐºÐ»Ð°Ð´Ñ‘Ñ‚ ÑÑŽÐ´Ð°, Ð¿Ð°Ð½ÐµÐ»ÑŒ Ñ€Ð¸ÑÑƒÐµÑ‚ ÐµÑ‘ Ñƒ ÑÐµÐ±Ñ
  static final jump = ValueNotifier<FloatingJump?>(null);

  // Ð²ÐµÑ€ÑÐ¸Ñ Ð¸ ÐºÐ½Ð¾Ð¿ÐºÐ° Ð¿Ñ€Ð¾Ð²ÐµÑ€ÐºÐ¸: Ð½Ð°ÑÑ‚Ñ€Ð¾Ð¹ÐºÐ¸ ÐºÐ»Ð°Ð´ÑƒÑ‚ ÑÑŽÐ´Ð°, Ð¿Ð°Ð½ÐµÐ»ÑŒ Ð¿Ð¾Ð´Ð½Ð¸Ð¼Ð°ÐµÑ‚ Ð¸Ñ… Ð¸Ð· ÐºÑ€Ð°Ñ
  static final side = ValueNotifier<FloatingSide?>(null);

  static double clearance(BuildContext context) =>
      shown(context) ? bottomMargin + height + bottomInset.value : 0;

  // ÑÐ¸ÑÑ‚ÐµÐ¼Ð½Ñ‹Ð¹ Ð¾Ñ‚ÑÑ‚ÑƒÐ¿ ÑÐ½Ð¸Ð·Ñƒ Ð·Ð½Ð°ÐµÑ‚ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð°Ð½ÐµÐ»ÑŒ: Ð² Ñ‚ÐµÐ»Ðµ Scaffold Ð¾Ð½ ÑƒÐ¶Ðµ Ð¾Ð±Ð½ÑƒÐ»Ñ‘Ð½
  static final bottomInset = ValueNotifier<double>(0);

  // Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ° Ð²Ð½Ð¸Ð· Ð¿Ñ€ÑÑ‡ÐµÑ‚ Ð¿Ð°Ð½ÐµÐ»ÑŒ, Ð²Ð²ÐµÑ€Ñ… Ð¸ ÑÐ¼ÐµÐ½Ð° Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ð²Ð¾Ð·Ð²Ñ€Ð°Ñ‰Ð°ÑŽÑ‚
  static final hidden = ValueNotifier<bool>(false);

  // Ð´ÐµÐ¹ÑÑ‚Ð²Ð¸Ðµ ÐºÐ½Ð¾Ð¿ÐºÐ¸ Ð¿Ð¾ Ð²ÐºÐ»Ð°Ð´ÐºÐµ: ÑÑ‚Ñ€Ð°Ð½Ð¸Ñ†Ð° ÐºÐ»Ð°Ð´Ñ‘Ñ‚ ÑÑŽÐ´Ð° ÑÐ²Ð¾Ñ‘ Ð¿Ñ€Ð¸ ÑÐ±Ð¾Ñ€ÐºÐµ
  static final actions = <int, VoidCallback>{};

  static ui.FragmentProgram? _bar;
  static ui.FragmentProgram? _drop;
  static Future<void>? _loading;

  static Future<void> load() => _loading ??= _load();

  static Future<void> _load() async {
    try {
      _bar = await loadKequiShader('shaders/liquid_bar.frag');
      _drop = await loadKequiShader('shaders/liquid_drop.frag');
    } catch (e) {
      KequiLog.warn('Liquid bar shaders not loaded', error: e);
    }
  }

  static ui.FragmentShader? newBarShader() => _bar?.fragmentShader();

  static ui.FragmentShader? newDropShader() => _drop?.fragmentShader();

  // Ð»ÐµÐ½Ñ‚Ð° Ð½Ð° Ñ‚ÐµÐºÑƒÑ‰ÐµÐ¼ ÑÐºÑ€Ð°Ð½Ðµ, ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ñ Ð²ÑÑ‚Ð°ÑŽÑ‚ Ð½Ð°Ð´ Ð½ÐµÐ¹; Ð´ÐµÑ€Ð¶Ð¸Ñ‚ Ñ‚Ð° Ð¿Ð°Ð½ÐµÐ»ÑŒ, Ñ‡Ñ‚Ð¾ Ð¿Ð¾ÑÑ‚Ð°Ð²Ð¸Ð»Ð°
  static final barOnScreen = ValueNotifier<Object?>(null);

  // Ð¿Ð»Ð¸Ñ‚ÐºÐ¸ Ð»ÐµÐ½Ñ‚Ñ‹ ÑÑ€Ñ‡Ðµ ÐºÐ°Ñ€Ñ‚Ð¾Ñ‡ÐµÐº Ð¸ Ñ„Ð¾Ð½Ð°: Ð² Ñ‚Ñ‘Ð¼Ð½Ð¾Ð¹ Ñ‚ÐµÐ¼Ðµ Ð´Ð°Ð¶Ðµ Highest Ñ Ð½Ð¸Ð¼Ð¸ ÑÐ»Ð¸Ð²Ð°Ð»ÑÑ
  static Color tileColor(ColorScheme cs) => Color.alphaBlend(
    cs.onSurface.withValues(alpha: 0.06),
    cs.surfaceContainerHighest,
  );
}

// ÐºÐ°Ðº Ñƒ ÐºÐ½Ð¾Ð¿ÐºÐ¸ Ñ€Ð°Ð½ÑŒÑˆÐµ: Ð²Ð½Ð¸Ð· Ð¿Ñ€ÑÑ‡ÐµÑ‚, Ð²Ð²ÐµÑ€Ñ… Ð¸ Ñƒ ÑÐ°Ð¼Ð¾Ð³Ð¾ Ð²ÐµÑ€Ñ…Ð° Ð²Ð¾Ð·Ð²Ñ€Ð°Ñ‰Ð°ÐµÑ‚
class FloatingBarHideOnScroll extends StatefulWidget {
  const FloatingBarHideOnScroll({super.key, required this.child});

  final Widget child;

  @override
  State<FloatingBarHideOnScroll> createState() =>
      _FloatingBarHideOnScrollState();
}

class _FloatingBarHideOnScrollState extends State<FloatingBarHideOnScroll> {
  // Ð¿Ð¾ Ð½Ð°Ð¿Ñ€Ð°Ð²Ð»ÐµÐ½Ð¸ÑŽ Ð¿Ð°Ð»ÑŒÑ†Ð° Ð»ÐµÐ½Ñ‚Ð° Ð¿Ñ€Ñ‹Ð³Ð°Ð»Ð° Ð¾Ñ‚ ÐºÐ°Ð¶Ð´Ð¾Ð³Ð¾ ÑÐ´Ð²Ð¸Ð³Ð° Ð½Ð° Ð¿Ð¸ÐºÑÐµÐ»ÑŒ Ñ‚ÑƒÐ´Ð°-Ð¾Ð±Ñ€Ð°Ñ‚Ð½Ð¾:
  // ÑƒÐµÐ·Ð¶Ð°ÐµÑ‚ Ð¸ Ð²Ð¾Ð·Ð²Ñ€Ð°Ñ‰Ð°ÐµÑ‚ÑÑ, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÐºÐ¾Ð³Ð´Ð° Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ° Ð² Ð¾Ð´Ð½Ñƒ ÑÑ‚Ð¾Ñ€Ð¾Ð½Ñƒ Ð½Ð°Ð±Ñ€Ð°Ð»Ð° 40 dp
  static const _travel = 40.0;
  var _run = 0.0;
  // Ð¿Ñ€Ñ‹Ð¶Ð¾Ðº Ðº Ð°ÐºÑ‚Ð¸Ð²Ð½Ð¾Ð¼Ñƒ ÑÐµÑ€Ð²ÐµÑ€Ñƒ Ð² ÑÑ‡Ñ‘Ñ‚ Ð½Ðµ Ð¸Ð´Ñ‘Ñ‚, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð°Ð»ÐµÑ† Ð¸ ÐµÐ³Ð¾ Ð´Ð¾ÐºÐ°Ñ‚Ñ‹Ð²Ð°Ð½Ð¸Ðµ
  var _user = false;

  bool _onScroll(ScrollNotification n) {
    if (n.depth != 0 || n.metrics.axis != Axis.vertical) return false;
    if (!n.metrics.hasContentDimensions ||
        n.metrics.pixels <= n.metrics.minScrollExtent) {
      _run = 0;
      FloatingBar.hidden.value = false;
      return false;
    }
    if (n is UserScrollNotification) {
      _user = n.direction != ScrollDirection.idle;
      return false;
    }
    if (n is ScrollUpdateNotification && _user) {
      final delta = n.scrollDelta ?? 0;
      _run = (_run >= 0) == (delta >= 0) ? _run + delta : delta;
      if (_run > _travel) {
        FloatingBar.hidden.value = true;
      } else if (_run < -_travel) {
        FloatingBar.hidden.value = false;
      }
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    return NotificationListener<ScrollNotification>(
      onNotification: _onScroll,
      child: widget.child,
    );
  }
}
