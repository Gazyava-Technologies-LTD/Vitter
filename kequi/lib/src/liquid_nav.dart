import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'bottom_nav.dart';
import 'expressive.dart';
import 'floating_bar.dart';
import 'haptics.dart';

part 'liquid_rail.dart';

// Ð½Ð°Ð²Ð¸Ð³Ð°Ñ†Ð¸Ñ ÐœÐ¾Ð´ÐµÑ€Ð½Ð°: Ð»ÐµÐ½Ñ‚Ð° Ð²ÐºÐ»Ð°Ð´Ð¾Ðº, ÐºÐ½Ð¾Ð¿ÐºÐ° Ð´ÐµÐ¹ÑÑ‚Ð²Ð¸Ñ, ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸ Ð¸ Ð½Ð¸Ð¶Ð½Ð¸Ð¹ ÐºÑ€Ð°Ð¹ Ñ€Ð¸ÑÑƒÑŽÑ‚ÑÑ Ð¾Ð´Ð½Ð¾Ð¹ Ð¶Ð¸Ð´ÐºÐ¾ÑÑ‚ÑŒÑŽ;
// ÐºÐ½Ð¾Ð¿ÐºÐ° Ð¸ ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð¾Ñ‚Ð¿Ð¾Ñ‡ÐºÐ¾Ð²Ñ‹Ð²Ð°ÑŽÑ‚ÑÑ Ð¾Ñ‚ ÐºÐ¾Ð½Ñ†Ð¾Ð² Ð»ÐµÐ½Ñ‚Ñ‹, Ð¿Ñ€Ð¸ Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐµ Ð²Ð½Ð¸Ð· Ð»ÐµÐ½Ñ‚Ð° ÐºÐ°Ð¿Ð»ÐµÐ¹ ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð² ÐºÑ€Ð°Ð¹
class KequiLiquidBottomNav extends StatefulWidget {
  const KequiLiquidBottomNav({
    super.key,
    required this.index,
    required this.destinations,
    required this.onTap,
    required this.style,
    this.pages,
    this.jumpTabIndex = 0,
    this.noActionTabIndex,
    this.sideDockTabIndex,
  }) : assert(destinations.length >= 2);

  final int index;
  final List<KequiNavDestination> destinations;
  final void Function(int) onTap;
  final LiquidBarStyle style;

  // Ð¿Ð¾ Ð¿Ð¾Ð»Ð¾Ð¶ÐµÐ½Ð¸ÑŽ ÑÑ‚Ñ€Ð°Ð½Ð¸Ñ† ÐºÐ½Ð¾Ð¿ÐºÐ° Ð²Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð² Ð»ÐµÐ½Ñ‚Ñƒ Ð½Ð° Ð²ÐºÐ»Ð°Ð´ÐºÐµ Ð±ÐµÐ· Ð´ÐµÐ¹ÑÑ‚Ð²Ð¸Ñ
  final PageController? pages;
  final int? jumpTabIndex;
  final int? noActionTabIndex;
  final int? sideDockTabIndex;

  @override
  State<KequiLiquidBottomNav> createState() => _KequiLiquidBottomNavState();

  // ÑˆÐ¸Ñ€Ð¸Ð½Ð° Ð»ÐµÐ½Ñ‚Ñ‹ Ð² Ð¿Ð¾ÐºÐ¾Ðµ Ñ Ñ€Ð°ÑÐºÑ€Ñ‹Ñ‚Ñ‹Ð¼ Ð¿ÑƒÐ½ÐºÑ‚Ð¾Ð¼ label: Ð¿Ð¾ Ð½ÐµÐ¹ Ñ€Ð°ÑÐºÐ»Ð°Ð´Ñ‹Ð²Ð°ÐµÑ‚ÑÑ Ñ‚Ð¾, Ñ‡Ñ‚Ð¾ ÑÑ‚Ð¾Ð¸Ñ‚ Ñ€ÑÐ´Ð¾Ð¼
  static double restWidth(
    BuildContext context,
    String label, {
    int tabCount = 3,
  }) =>
      _tabWidth * tabCount +
      _grow +
      _labelWidth(context, label) +
      _seam * (tabCount - 1);

  static double sideGap(LiquidBarStyle style) => _Look.of(style).sideGap;
}

const double _tabWidth = 60;
const double _grow = 16;
const double _seam = 2;
const double _outer = FloatingBar.height / 2;
const double _inner = 8;

double _labelWidth(BuildContext context, String label) {
  final painter = TextPainter(
    text: TextSpan(
      text: label,
      style: DefaultTextStyle.of(
        context,
      ).style.merge(Theme.of(context).textTheme.labelLarge),
    ),
    textDirection: Directionality.of(context),
    textScaler: MediaQuery.textScalerOf(context),
    maxLines: 1,
  )..layout();
  final width = painter.width;
  painter.dispose();
  return width;
}

// Ð¼Ð°Ñ‚ÐµÑ€Ð¸Ðº: ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð¸ ÐºÐ½Ð¾Ð¿ÐºÐ° ÑÑ‚Ð¾ÑÑ‚ Ð²Ð¿Ð»Ð¾Ñ‚Ð½ÑƒÑŽ Ðº Ð²ÐºÐ»Ð°Ð´ÐºÐ°Ð¼ Ñ‡ÐµÑ€ÐµÐ· Ñ‚Ð¾Ð½ÐºÐ¸Ð¹ ÑˆÐ¾Ð²;
// Ð¾ÑÑ‚Ñ€Ð¾Ð²Ð°: ÑÑ‚Ñ€ÐµÐ»ÐºÐ°, Ð»ÐµÐ½Ñ‚Ð° Ð¸ ÐºÐ½Ð¾Ð¿ÐºÐ° Ð¾Ñ‚Ð´ÐµÐ»ÑŒÐ½Ð¾ Ñ Ð¾Ð´Ð¸Ð½Ð°ÐºÐ¾Ð²Ñ‹Ð¼Ð¸ Ð·Ð°Ð·Ð¾Ñ€Ð°Ð¼Ð¸
class _Look {
  const _Look({
    required this.strip,
    required this.sideGap,
    required this.jumpWidth,
    required this.plusWidth,
  });

  static const islandRadius = 22.0;

  static const _mainland = _Look(
    strip: true,
    sideGap: _seam,
    jumpWidth: 60,
    plusWidth: 72,
  );
  static const _islands = _Look(
    strip: false,
    sideGap: 10,
    jumpWidth: 64,
    plusWidth: 64,
  );

  static _Look of(LiquidBarStyle style) => switch (style) {
    LiquidBarStyle.mainland => _mainland,
    LiquidBarStyle.islands => _islands,
  };

  final bool strip;
  final double sideGap;
  final double jumpWidth;
  final double plusWidth;
}

double _lerp(double a, double b, double t) => a + (b - a) * t;

// Ð»ÑƒÐ¶Ð° Ñƒ ÐºÑ€Ð°Ñ ÑÐ»Ð¸Ð²Ð°ÐµÑ‚ÑÑ Ñ Ð»ÐµÐ½Ñ‚Ð¾Ð¹ Ð±Ð»Ð¸Ð¶Ðµ poolGoo, Ð° Ð² Ð¿Ð¾ÐºÐ¾Ðµ Ð»ÐµÐ½Ñ‚Ð° ÑÑ‚Ð¾Ð¸Ñ‚ Ð½Ð° restGap Ð¾Ñ‚ ÐºÑ€Ð°Ñ; Ð±ÐµÐ· ÑÐ¸ÑÑ‚ÐµÐ¼Ð½Ð¾Ð³Ð¾
// Ð¾Ñ‚ÑÑ‚ÑƒÐ¿Ð° (Ð¾ÐºÐ½Ð¾ ÐºÐ¾Ð½Ñ‡Ð°ÐµÑ‚ÑÑ Ð½Ð°Ð´ Ð¿Ð°Ð½ÐµÐ»ÑŒÑŽ Ð·Ð°Ð´Ð°Ñ‡ Ð¿Ð»Ð°Ð½ÑˆÐµÑ‚Ð°) ÐºÐ½Ð¾Ð¿ÐºÐ¸ ÑÑ‚ÐµÐºÐ°Ð»Ð¸ Ð² Ð»ÑƒÐ¶Ñƒ
@visibleForTesting
double liquidPoolGoo({required double restGap, required double sink}) => _lerp(
  math.min(_LiquidBarPainter.poolGoo, restGap),
  _LiquidBarPainter.poolGoo,
  sink,
);

double _pageOf(PageController? pages, int index) {
  if (pages != null &&
      pages.hasClients &&
      pages.position.hasContentDimensions) {
    return pages.page ?? index.toDouble();
  }
  return index.toDouble();
}

class _KequiLiquidBottomNavState extends State<KequiLiquidBottomNav>
    with TickerProviderStateMixin {
  int get _count => widget.destinations.length;
  // ÑÐ½Ð°Ñ‡Ð°Ð»Ð° ÐºÐ½Ð¾Ð¿ÐºÐ° Ð²Ñ‚ÑÐ³Ð¸Ð²Ð°ÐµÑ‚ÑÑ Ð² Ð»ÐµÐ½Ñ‚Ñƒ, Ð¿Ð¾Ñ‚Ð¾Ð¼ Ð»ÐµÐ½Ñ‚Ð° ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð² ÐºÑ€Ð°Ð¹
  static const double _absorbShare = 0.4;
  // Ð¼ÑÐ³Ñ‡Ðµ ÑÐ¸ÑÑ‚ÐµÐ¼Ð½Ñ‹Ñ…: Ð»ÐµÐ½Ñ‚Ð° Ð¿Ñ€Ð¾Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¾ÐºÐ¾Ð»Ð¾ 150 dp, Ð¸ Ð·Ð° spatialDefault (0,25 Ñ) Ð´Ð²Ð¸Ð¶ÐµÐ½Ð¸Ðµ Ð²Ñ‹Ñ…Ð¾Ð´Ð¸Ñ‚ Ñ€Ñ‹Ð²ÐºÐ¾Ð¼;
  // Ð±ÐµÐ· Ð¿ÐµÑ€ÐµÐ»Ñ‘Ñ‚Ð°, Ð¾ÑÐµÐ´Ð°ÐµÑ‚ Ð¿Ñ€Ð¸Ð¼ÐµÑ€Ð½Ð¾ Ð·Ð° 0,6 Ñ
  static const _sinkSpring = SpringDescription(
    mass: 1,
    stiffness: 60,
    damping: 2 * 7.75,
  );
  // Ð¾Ð±Ñ€Ð°Ñ‚Ð½Ð¾ Ñ‡ÑƒÑ‚ÑŒ Ð¼ÑÐ³Ñ‡Ðµ spatialSlow: Ð½Ð° Ð½Ñ‘Ð¼ Ð»ÐµÐ½Ñ‚Ð° Ð²Ñ‹Ð¿Ñ€Ñ‹Ð³Ð¸Ð²Ð°Ð»Ð° Ð¸Ð· ÐºÑ€Ð°Ñ Ñ€ÐµÐ·Ñ‡Ðµ, Ñ‡ÐµÐ¼ ÑƒÑ…Ð¾Ð´Ð¸Ð»Ð°
  static const _riseSpring = SpringDescription(
    mass: 1,
    stiffness: 100,
    damping: 0.85 * 2 * 10,
  );
  // Ð²Ñ‹Ð±Ð¾Ñ€ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ñ Ð·Ð°Ð¼ÐµÑ‚Ð½Ð¾Ð¹ Ð¾Ñ‚Ð´Ð°Ñ‡ÐµÐ¹: Ð½Ð° spatialFast Ð¿Ñ€Ð¸ Ð»Ð¸ÑÑ‚Ð°Ð½Ð¸Ð¸ ÑÐºÑ€Ð°Ð½Ð¾Ð² ÐºÐ°Ð·Ð°Ð»Ð¾ÑÑŒ,
  // Ñ‡Ñ‚Ð¾ Ð°Ð½Ð¸Ð¼Ð°Ñ†Ð¸Ð¸ Ð½ÐµÑ‚ Ð²Ð¾Ð²ÑÐµ
  static const _switchSpring = SpringDescription(
    mass: 1,
    stiffness: 500,
    damping: 0.6 * 2 * 22.36,
  );

  // unbounded: Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ð° Ð´Ð¾Ð»Ð¶Ð½Ð° Ð¿ÐµÑ€ÐµÐ»ÐµÑ‚Ð°Ñ‚ÑŒ Ð·Ð° Ñ†ÐµÐ»ÑŒ
  late List<AnimationController> _ctrls = _createCtrls(_count);

  List<AnimationController> _createCtrls(int count) => List.generate(
    count,
    (i) => AnimationController.unbounded(
      vsync: this,
      value: widget.index == i ? 1 : 0,
    ),
  );

  late final AnimationController _hide = AnimationController(
    vsync: this,
    value: FloatingBar.hidden.value ? 1 : 0,
  );

  late final AnimationController _jumpIn = AnimationController(
    vsync: this,
    value: FloatingBar.jump.value == null ? 0 : 1,
  );
  FloatingJump? _jump;

  late final AnimationController _sideIn = AnimationController(
    vsync: this,
    value: widget.sideDockTabIndex != null && widget.index == widget.sideDockTabIndex
        ? 1
        : 0,
  );

  final ui.FragmentShader? _shader = FloatingBar.newBarShader();

  // Ð¿Ð°Ð»ÐµÑ†, Ð·Ð°Ð´ÐµÑ€Ð¶Ð°Ð½Ð½Ñ‹Ð¹ Ð½Ð° Ð»ÐµÐ½Ñ‚Ðµ: Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ñ‚ÑÐ½ÑƒÑ‚ÑÑ Ðº Ð½ÐµÐ¼Ñƒ, Ð²Ñ‹Ð±Ð¸Ñ€Ð°ÐµÑ‚ÑÑ Ñ‚Ð°, Ð³Ð´Ðµ Ð¾Ñ‚Ð¿ÑƒÑÑ‚Ð¸Ð»Ð¸
  late final AnimationController _grab = AnimationController.unbounded(
    vsync: this,
  );
  final _finger = ValueNotifier<double>(0);
  int? _hover;
  var _grabbing = false;
  List<Rect> _tabRects = const [];

  // Ð¿Ð¾ Ð¾Ñ‚Ð¿ÑƒÑÐºÐ°Ð½Ð¸ÑŽ Ð¾Ñ‚ Ð¿Ð°Ð»ÑŒÑ†Ð° Ðº ÐºÑ€Ð°ÑÐ¼ Ð±ÐµÐ¶Ð¸Ñ‚ Ð²Ð¾Ð»Ð½Ð°
  late final AnimationController _wave = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1100),
  );
  double _waveX = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final current = ModalRoute.of(context)?.isCurrent ?? true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (current) {
        FloatingBar.barOnScreen.value = this;
      } else if (FloatingBar.barOnScreen.value == this) {
        FloatingBar.barOnScreen.value = null;
      }
    });
  }

  @override
  void initState() {
    super.initState();
    // Ð¿Ð¾ÑÐ»Ðµ Ð›ÐµÐ³Ð°ÑÐ¸ Ð¿Ð°Ð½ÐµÐ»ÑŒ Ð¿Ñ€Ð¸Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¿Ð¾ÐºÐ°Ð·Ð°Ð½Ð½Ð¾Ð¹ Ð¸ Ð±ÐµÐ· Ñ‡ÑƒÐ¶Ð¾Ð¹ ÑÑ‚Ñ€ÐµÐ»ÐºÐ¸
    FloatingBar.hidden.value = false;
    FloatingBar.jump.value = null;
    FloatingBar.hidden.addListener(_onHidden);
    FloatingBar.jump.addListener(_onJump);
  }

  void _onHidden() {
    final hidden = FloatingBar.hidden.value;
    ExpressiveMotion.springTo(
      _hide,
      hidden ? 1 : 0,
      spring: hidden ? _sinkSpring : _riseSpring,
    );
  }

  void _onJump() {
    final jump = FloatingBar.jump.value;
    if (jump != null) _jump = jump;
    ExpressiveMotion.springTo(
      _jumpIn,
      jump == null ? 0 : 1,
      spring: jump == null ? _sinkSpring : ExpressiveMotion.spatialSlow,
    );
  }

  @override
  void didUpdateWidget(KequiLiquidBottomNav old) {
    super.didUpdateWidget(old);
    if (old.destinations.length != widget.destinations.length) {
      for (final c in _ctrls) {
        c.dispose();
      }
      _ctrls = _createCtrls(_count);
      _tabs = List<_Tab?>.filled(_count, null);
    }
    if (old.index == widget.index &&
        old.destinations.length == widget.destinations.length) {
      return;
    }
    final docked =
        widget.sideDockTabIndex != null &&
        widget.index == widget.sideDockTabIndex;
    ExpressiveMotion.springTo(
      _sideIn,
      docked ? 1 : 0,
      spring: docked ? ExpressiveMotion.spatialSlow : _sinkSpring,
    );
    for (var i = 0; i < _count; i++) {
      ExpressiveMotion.springTo(
        _ctrls[i],
        widget.index == i ? 1 : 0,
        spring: _switchSpring,
      );
    }
  }

  @override
  void dispose() {
    FloatingBar.hidden.removeListener(_onHidden);
    FloatingBar.jump.removeListener(_onJump);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (FloatingBar.barOnScreen.value == this) {
        FloatingBar.barOnScreen.value = null;
      }
    });
    for (final c in _ctrls) {
      c.dispose();
    }
    _hide.dispose();
    _jumpIn.dispose();
    _sideIn.dispose();
    _grab.dispose();
    _wave.dispose();
    _finger.dispose();
    _shader?.dispose();
    super.dispose();
  }

  // Ð² ÐºÐ°Ð´Ñ€Ðµ Ð»Ð¸ÑÑ‚Ð°Ð½Ð¸Ñ Ð¸ Ð¿Ñ€ÑÑ‚Ð°Ð½ÑŒÑ Ñƒ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ð¼ÐµÐ½ÑÐµÑ‚ÑÑ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¼ÐµÑÑ‚Ð¾, Ð¸ Ñ‚Ð¾Ñ‚ Ð¶Ðµ Ð²Ð¸Ð´Ð¶ÐµÑ‚ Ð½Ðµ ÑÐ¾Ð±Ð¸Ñ€Ð°ÐµÑ‚ Ð·Ð°Ð½Ð¾Ð²Ð¾ ÐµÑ‘
  // ~30 ÑÐ»ÐµÐ¼ÐµÐ½Ñ‚Ð¾Ð²; Ð·Ð°Ð¿Ð°Ñ Ð¿Ð¾Ð´Ð¿Ð¸ÑÐ¸ Ñ€Ð¾Ð»Ð¸ Ð½Ðµ Ð¸Ð³Ñ€Ð°ÐµÑ‚, Ð¿Ð¾ÐºÐ° Ð¿Ð¾Ð´Ð¿Ð¸ÑÑŒ Ð² Ð½ÐµÐ³Ð¾ Ð²Ð»ÐµÐ·Ð°ÐµÑ‚
  late List<_Tab?> _tabs = List<_Tab?>.filled(_count, null);

  _Tab _tab(
    int i,
    KequiNavDestination item,
    double t,
    double hover,
    double labelMax,
    double labelWidth,
  ) {
    final old = _tabs[i];
    final selected = widget.index == i;
    bool fits(double max) => max >= labelWidth + 4;
    if (old != null &&
        old.icon == item.icon &&
        old.label == item.label &&
        old.badge == item.badge &&
        old.selected == selected &&
        old.t == t &&
        old.hover == hover &&
        (old.labelMax == labelMax || (fits(old.labelMax) && fits(labelMax)))) {
      return old;
    }
    return _tabs[i] = _Tab(
      icon: item.icon,
      label: item.label,
      badge: item.badge,
      selected: selected,
      t: t,
      hover: hover,
      labelMax: labelMax,
      onTap: () {
        if (i != widget.index) AppHaptics.selection();
        widget.onTap(i);
      },
    );
  }

  // ÐºÐ½Ð¾Ð¿ÐºÐ° Ð¸ ÑÑ‚Ñ€ÐµÐ»ÐºÐ°: ÐºÐ¾Ð»Ð±ÑÐºÐ¸ Ñ‡Ð¸Ñ‚Ð°ÑŽÑ‚ Ð²ÐºÐ»Ð°Ð´ÐºÑƒ Ð¸ ÑÑ‚Ñ€ÐµÐ»ÐºÑƒ Ð² Ð¼Ð¾Ð¼ÐµÐ½Ñ‚ Ð½Ð°Ð¶Ð°Ñ‚Ð¸Ñ, Ð¿Ñ€ÐµÐ¶Ð½Ð¸Ðµ Ð³Ð¾Ð´ÑÑ‚ÑÑ
  final _drops = List<({Object inputs, _Drop drop})?>.filled(2, null);

  _Drop _drop(
    int slot, {
    required IconData icon,
    required double size,
    required double opacity,
    required Color color,
    required double radius,
    required VoidCallback onTap,
    double turns = 0,
  }) {
    final inputs = (icon, size, opacity, color, radius, turns);
    final cached = _drops[slot];
    if (cached != null && cached.inputs == inputs) return cached.drop;
    final drop = _Drop(
      icon: icon,
      size: size,
      opacity: opacity,
      color: color,
      radius: radius,
      turns: turns,
      onTap: onTap,
    );
    _drops[slot] = (inputs: inputs, drop: drop);
    return drop;
  }

  late final Widget _grabArea = RawGestureDetector(
    behavior: HitTestBehavior.translucent,
    gestures: {
      LongPressGestureRecognizer:
          GestureRecognizerFactoryWithHandlers<LongPressGestureRecognizer>(
            () => LongPressGestureRecognizer(
              duration: const Duration(milliseconds: 300),
              debugOwner: this,
            ),
            (r) {
              r
                ..onLongPressStart = _grabStart
                ..onLongPressMoveUpdate = _grabMove
                ..onLongPressEnd = ((_) => _grabEnd())
                ..onLongPressCancel = _grabEnd;
            },
          ),
    },
    child: const SizedBox.expand(),
  );

  int? _tabAt(double x) {
    int? best;
    var bestGap = double.infinity;
    for (var i = 0; i < _tabRects.length; i++) {
      final r = _tabRects[i];
      final gap = x < r.left ? r.left - x : (x > r.right ? x - r.right : 0.0);
      if (gap < bestGap) {
        bestGap = gap;
        best = i;
      }
    }
    return best;
  }

  double _localX(Offset global) =>
      (context.findRenderObject()! as RenderBox).globalToLocal(global).dx;

  void _grabStart(LongPressStartDetails details) {
    _grabbing = true;
    _finger.value = _localX(details.globalPosition);
    _hover = _tabAt(_finger.value);
    AppHaptics.impact();
    ExpressiveMotion.springTo(_grab, 1);
  }

  void _grabMove(LongPressMoveUpdateDetails details) {
    _finger.value = _localX(details.globalPosition);
    final hover = _tabAt(_finger.value);
    if (hover == _hover) return;
    _hover = hover;
    AppHaptics.selection();
  }

  // Ð¾Ñ‚Ð¼ÐµÐ½Ð° Ð¿Ñ€Ð¸Ñ…Ð¾Ð´Ð¸Ñ‚ Ð¸ Ð½Ð° ÐºÐ°Ð¶Ð´Ð¾Ðµ ÐºÐ¾Ñ€Ð¾Ñ‚ÐºÐ¾Ðµ ÐºÐ°ÑÐ°Ð½Ð¸Ðµ: Ð²Ð¾Ð»Ð½Ð° Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ÑÐ»Ðµ ÑƒÐ´ÐµÑ€Ð¶Ð°Ð½Ð¸Ñ
  void _grabEnd() {
    if (!_grabbing) return;
    _grabbing = false;
    final hover = _hover;
    _hover = null;
    if (hover != null && hover != widget.index) widget.onTap(hover);
    _waveX = _finger.value;
    _wave.forward(from: 0);
    ExpressiveMotion.springTo(_grab, 0, spring: _sinkSpring);
  }

  static double _absorbedByPage(
    double page,
    int count,
    int? noActionTabIndex,
  ) {
    if (noActionTabIndex == null) return 0;
    double without(int i) => i == noActionTabIndex ? 1 : 0;
    final lo = page.floor().clamp(0, count - 1);
    final hi = page.ceil().clamp(0, count - 1);
    return without(lo) + (without(hi) - without(lo)) * (page - page.floor());
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final items = widget.destinations;

    final inset = MediaQuery.paddingOf(context).bottom;
    if (FloatingBar.bottomInset.value != inset) {
      WidgetsBinding.instance.addPostFrameCallback(
        (_) => FloatingBar.bottomInset.value = inset,
      );
    }
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final labels = [for (final item in items) _labelWidth(context, item.label)];
    final dpr = MediaQuery.devicePixelRatioOf(context);
    final look = _Look.of(widget.style);
    final pages = widget.pages;
    return SizedBox(
      height: FloatingBar.bottomMargin + inset + FloatingBar.height,
      child: LayoutBuilder(
        builder: (context, box) => AnimatedBuilder(
          animation: Listenable.merge([
            ..._ctrls,
            _hide,
            _jumpIn,
            _sideIn,
            FloatingBar.side,
            _grab,
            _wave,
            _finger,
            ?pages,
          ]),
          builder: (context, _) {
            final width = box.maxWidth;
            final ts = [for (final c in _ctrls) c.value.clamp(0.0, 1.0)];
            final hide = _hide.value;
            final page = _pageOf(widget.pages, widget.index);
            final absorbed = math.max(
              _absorbedByPage(page, _count, widget.noActionTabIndex),
              (hide / _absorbShare).clamp(0.0, 1.0),
            );
            final sink = ((hide - _absorbShare) / (1 - _absorbShare)).clamp(
              0.0,
              1.0,
            );
            final jumpT = _jumpIn.value.clamp(0.0, 1.0);

            // Ð¼ÐµÑÑ‚Ð¾ Ð¿Ð¾Ð´ ÑÑ‚Ñ€ÐµÐ»ÐºÑƒ Ð´ÐµÑ€Ð¶Ð¸Ð¼ Ð½Ð° Ð²ÑÐµÐ¹ Ð²ÐºÐ»Ð°Ð´ÐºÐµ ÑÐµÑ€Ð²ÐµÑ€Ð¾Ð², Ð° Ð½Ðµ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ÐºÐ° Ð¾Ð½Ð° Ð²Ð¸Ð´Ð½Ð°:
            // Ð¾Ð½Ð° Ð¿Ð¾ÑÐ²Ð»ÑÐµÑ‚ÑÑ Ð½Ð° Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐµ, Ð¸ Ð»ÐµÐ½Ñ‚Ð° Ð½Ðµ Ð´Ð¾Ð»Ð¶Ð½Ð° Ð¾Ñ‚ Ð½ÐµÑ‘ Ð´Ñ‘Ñ€Ð³Ð°Ñ‚ÑŒÑÑ
            final jumpShare = widget.jumpTabIndex == null
                ? 0.0
                : 1 - (page - widget.jumpTabIndex!).abs().clamp(0.0, 1.0);
            final leftSide = (look.jumpWidth + look.sideGap) * jumpShare;
            final rightSide = (look.plusWidth + look.sideGap) * (1 - absorbed);
            final budgets = _labelBudgets(
              ts,
              width -
                  2 * FloatingBar.margin -
                  leftSide -
                  rightSide -
                  _seam * (_count - 1),
            );
            // ÑˆÐ¸Ñ€Ð¸Ð½Ð° Ð±ÐµÑ€Ñ‘Ñ‚ Ð¸ Ð¿ÐµÑ€ÐµÐ»Ñ‘Ñ‚ Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ñ‹: Ð²Ñ‹Ð±Ñ€Ð°Ð½Ð½Ð°Ñ Ñ‡ÑƒÑ‚ÑŒ ÑˆÐ¸Ñ€Ðµ Ð½ÑƒÐ¶Ð½Ð¾Ð³Ð¾, Ð±Ñ‹Ð²ÑˆÐ°Ñ Ñ‡ÑƒÑ‚ÑŒ ÑƒÐ¶Ðµ
            final widths = [
              for (var i = 0; i < _count; i++)
                _tabWidth +
                    _ctrls[i].value.clamp(-0.25, 1.25) *
                        (_grow + math.min(labels[i], budgets[i])),
            ];
            final stripWidth =
                widths.fold(0.0, (a, b) => a + b) + _seam * (_count - 1);

            final restY =
                box.maxHeight -
                FloatingBar.bottomMargin -
                inset -
                FloatingBar.height / 2;
            // Ð·Ð° ÐºÑ€Ð°ÐµÐ¼ Ð½Ð° Ð¿Ð¾Ð»ÑÐºÐ»ÐµÐ¹ÐºÐ¸: ÐºÑ€Ð°Ð¹ ÐµÑ‰Ñ‘ Ñ‚ÑÐ½ÐµÑ‚ÑÑ Ðº Ð»ÐµÐ½Ñ‚Ðµ, Ð¸ Ð¾Ñ‚ ÑÐ¿Ñ€ÑÑ‚Ð°Ð½Ð½Ð¾Ð¹ Ð¿Ð°Ð½ÐµÐ»Ð¸ Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ Ð±ÑƒÐ³Ð¾Ñ€Ð¾Ðº Ð² 1-2 dp;
            // Ñ‚Ð°Ðº Ð·Ð°Ð´ÑƒÐ¼Ð°Ð½Ð¾, Ð½Ð° Ð²ÑÑŽ ÑÐºÐ»ÐµÐ¹ÐºÑƒ Ð¾Ð½ Ð¿Ñ€Ð¾Ð¿Ð°Ð´Ð°ÐµÑ‚
            final centerY =
                restY +
                sink *
                    (FloatingBar.bottomMargin +
                        inset +
                        FloatingBar.height +
                        _LiquidBarPainter.poolGoo / 2 +
                        8);
            final top = centerY - FloatingBar.height / 2;

            // Ñ€Ð°ÑÐºÐ»Ð°Ð´ÐºÐ° ÑÐ»ÐµÐ²Ð° Ð½Ð°Ð¿Ñ€Ð°Ð²Ð¾, Ð² RTL Ð·ÐµÑ€ÐºÐ°Ð»Ð¸Ð¼ Ñ†ÐµÐ»Ð¸ÐºÐ¾Ð¼
            final centered = (width - stripWidth) / 2;
            final left = math.min(
              math.max(centered, FloatingBar.margin + leftSide),
              width - FloatingBar.margin - rightSide - stripWidth,
            );
            Rect place(double x, double y, double w, double h) =>
                Rect.fromLTWH(rtl ? width - x - w : x, y, w, h);

            // Ð² Ð½Ð°ÑÑ‚Ñ€Ð¾Ð¹ÐºÐ°Ñ… Ðº ÐºÐ¾Ð½Ñ†Ð°Ð¼ Ð»ÐµÐ½Ñ‚Ñ‹ Ð¿Ñ€Ð¸ÑÑ‚Ñ‹ÐºÐ¾Ð²Ð°Ð½Ð° Ð²ÐµÑ€ÑÐ¸Ñ, Ð¸ ÐºÐ¾Ð½Ñ†Ñ‹ Ñ‚Ð°Ð¼ Ð²Ð½ÑƒÑ‚Ñ€ÐµÐ½Ð½Ð¸Ðµ
            final version = widget.sideDockTabIndex == null
                ? 0.0
                : (1 - (page - widget.sideDockTabIndex!).abs()).clamp(0.0, 1.0);
            final tabs = <Rect>[];
            final radii = <(double, double)>[];
            var x = left;
            for (var i = 0; i < _count; i++) {
              tabs.add(place(x, top, widths[i], FloatingBar.height));
              var l = _inner;
              var r = _inner;
              if (i == 0) {
                l = look.strip
                    ? _lerp(_outer, _inner, math.max(jumpT, version))
                    : _outer;
              }
              if (i == _count - 1) {
                r = look.strip
                    ? _lerp(_inner, _outer, absorbed * (1 - version))
                    : _outer;
              }
              // Ð²Ñ‹Ð±Ñ€Ð°Ð½Ð½Ð°Ñ Ð²ÐºÐ»Ð°Ð´ÐºÐ° Ñ†ÐµÐ»Ð¸ÐºÐ¾Ð¼ Ð¿Ð¸Ð»ÑŽÐ»ÐµÐ¹, Ð±ÐµÐ· ÑƒÐ³Ð»Ð¾Ð² Ð¸Ð·-Ð¿Ð¾Ð´ Ð½ÐµÑ‘
              radii.add((_lerp(l, _outer, ts[i]), _lerp(r, _outer, ts[i])));
              x += widths[i] + _seam;
            }
            final stripRight = left + stripWidth;
            _tabRects = List.of(tabs);
            final strip = tabs.reduce((a, b) => a.expandToInclude(b));

            final grab = _grab.value.clamp(0.0, 1.0);
            final finger = _finger.value.clamp(
              strip.left + 24,
              strip.right - 24,
            );
            // ÑƒÐ²ÐµÐ»Ð¸Ñ‡ÐµÐ½Ð¸Ðµ Ð½Ðµ ÑÐºÐ°Ñ‡ÐºÐ¾Ð¼ Ð¿Ð¾ Ð³Ñ€Ð°Ð½Ð¸Ñ†Ðµ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸: Ð·Ð° ÐµÑ‘ ÐºÑ€Ð°ÐµÐ¼ Ð³Ð°ÑÐ½ÐµÑ‚ Ð½Ð° ~30 dp
            final hovers = [
              for (final r in tabs)
                grab *
                    math.exp(
                      -math.pow(
                            math.max(
                              0,
                              math.max(r.left - finger, finger - r.right),
                            ),
                            2,
                          ) /
                          (2 * 18 * 18),
                    ),
            ];
            for (var i = 0; i < _count; i++) {
              final c = tabs[i].center.dx;
              var dx = 0.0;
              var dy = 0.0;
              if (grab > 0) {
                // Ð±Ð»Ð¸Ð¶Ð½Ð¸Ðµ Ðº Ð¿Ð°Ð»ÑŒÑ†Ñƒ ÑÐ¸Ð»ÑŒÐ½ÐµÐµ: ÑÐ´Ð²Ð¸Ð³ Ðº Ð½ÐµÐ¼Ñƒ Ð¸ Ñ‡ÑƒÑ‚ÑŒ Ð²Ð²ÐµÑ€Ñ…
                final d = finger - c;
                final pull = math.exp(-(d * d) / (2 * 70 * 70));
                dx += grab * pull * d * 0.12;
                dy -= grab * pull * 5;
              }
              if (_wave.isAnimating) {
                final tau = _wave.value * 1.1 - (c - _waveX).abs() / 700;
                if (tau > 0) dy -= 7 * math.exp(-tau * 6) * math.sin(tau * 18);
              }
              tabs[i] = tabs[i].translate(dx, dy);
            }
            // Ð½Ð¸Ð· Ð±ÑƒÐ³Ð¾Ñ€ÐºÐ° Ð½Ð° ÑÐµÑ€ÐµÐ´Ð¸Ð½Ðµ Ð»ÐµÐ½Ñ‚Ñ‹: Ñƒ ÐºÑ€Ð°Ñ Ð»ÐµÐ½Ñ‚Ñ‹ ÑÐ»Ð¸ÑÐ½Ð¸Ðµ Ñ€Ð°Ð·Ð´ÑƒÐ»Ð¾ Ð±Ñ‹ ÐµÐ³Ð¾ ÐºÐ½Ð¸Ð·Ñƒ
            final bump = grab > 0.01
                ? Rect.fromLTRB(
                    finger - 32 * grab,
                    top - 14 * grab,
                    finger + 32 * grab,
                    centerY,
                  )
                : Rect.zero;

            final out = Rect.fromLTWH(
              stripRight + look.sideGap,
              top,
              look.plusWidth,
              FloatingBar.height,
            );
            // Ð²Ñ‚ÐµÐºÐ°Ñ, ÐºÐ°Ð¿Ð»Ñ ÑÐ¶Ð¸Ð¼Ð°ÐµÑ‚ÑÑ Ð² Ñ‚Ð¾Ñ‡ÐºÑƒ Ð²Ð½ÑƒÑ‚Ñ€Ð¸ ÐºÑ€Ð°Ð¹Ð½ÐµÐ¹ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸: Ð¾ÑÑ‚Ð°Ñ‚Ð¾Ðº 24 Ð½Ð° 40
            // Ð¿Ð¾Ð´ ÐºÐ¾Ð½ÐµÑ† Ð¿Ñ€Ð¾ÑÑ‚ÑƒÐ¿Ð°Ð» ÑÐºÐ²Ð¾Ð·ÑŒ Ð¿Ð¾Ð´Ð»Ð¾Ð¶ÐºÑƒ Ð²Ñ‹Ð±Ñ€Ð°Ð½Ð½Ð¾Ð¹ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ð¸ Ð¿Ñ€Ð¾Ð¿Ð°Ð´Ð°Ð» Ñ€Ñ‹Ð²ÐºÐ¾Ð¼
            final inside = Rect.fromCenter(
              center: Offset(stripRight - 20, centerY),
              width: 0,
              height: 0,
            );
            final budLtr = Rect.lerp(out, inside, absorbed)!;
            final bud = place(
              budLtr.left,
              budLtr.top,
              budLtr.width,
              budLtr.height,
            );
            final budScale = budLtr.height / FloatingBar.height;
            final budRadii = look.strip
                ? (_inner * budScale, _outer * budScale)
                : (
                    _Look.islandRadius * budScale,
                    _Look.islandRadius * budScale,
                  );

            // ÑÑ‚Ñ€ÐµÐ»ÐºÐ° Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð¸Ð· Ð½Ð°Ñ‡Ð°Ð»Ð° Ð»ÐµÐ½Ñ‚Ñ‹ Ñ‚Ð°Ðº Ð¶Ðµ, ÐºÐ°Ðº ÐºÐ½Ð¾Ð¿ÐºÐ° Ð¸Ð· ÐµÑ‘ ÐºÐ¾Ð½Ñ†Ð°
            final jumpOut = Rect.fromLTWH(
              left - look.sideGap - look.jumpWidth,
              restY - FloatingBar.height / 2,
              look.jumpWidth,
              FloatingBar.height,
            );
            // ÑÑ‚Ñ€ÐµÐ»ÐºÑƒ Ð² ÐºÐ¾Ð½Ñ†Ðµ ÑƒÐ±Ð¸Ñ€Ð°ÐµÐ¼ ÑÐ¾Ð²ÑÐµÐ¼, Ð¿Ð¾ÑÑ‚Ð¾Ð¼Ñƒ Ð¾Ð½Ð° ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð·Ð° Ð²ÑÑŽ ÑÐºÐ»ÐµÐ¹ÐºÑƒ:
            // Ð±ÑƒÐ³Ð¾Ñ€Ð¾Ðº Ð¾Ñ‚ Ð½ÐµÑ‘ Ñ‚Ð°ÐµÑ‚ Ð¿Ð¾ Ð¿ÑƒÑ‚Ð¸, Ð° Ð½Ðµ Ð¾Ð±Ñ€Ñ‹Ð²Ð°ÐµÑ‚ÑÑ Ð² Ð¿Ð¾ÑÐ»ÐµÐ´Ð½Ð¸Ð¹ ÐºÐ°Ð´Ñ€
            final gone =
                box.maxHeight +
                FloatingBar.height / 2 +
                _LiquidBarPainter.poolGoo +
                8;
            // ÐºÐ¾Ð³Ð´Ð° Ð»ÐµÐ½Ñ‚Ð° ÑƒÑˆÐ»Ð° Ð² ÐºÑ€Ð°Ð¹, Ð²Ñ‚ÐµÐºÐ°Ñ‚ÑŒ Ð½ÐµÐºÑƒÐ´Ð°: ÑÑ‚Ñ€ÐµÐ»ÐºÐ° ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð² ÐºÑ€Ð°Ð¹ Ð²ÑÐ»ÐµÐ´ Ð·Ð° Ð½ÐµÐ¹
            final intoStrip = Rect.fromCenter(
              center: Offset(left + 20, restY),
              width: 0,
              height: 0,
            );
            final intoEdge = jumpOut.translate(0, gone - restY);
            final jumpIn = Rect.lerp(intoStrip, intoEdge, sink)!;
            final jumpLtr = Rect.lerp(jumpIn, jumpOut, jumpT)!;
            final jump = place(
              jumpLtr.left,
              jumpLtr.top,
              jumpLtr.width,
              jumpLtr.height,
            );
            final jumpScale = jumpLtr.height / FloatingBar.height;
            // Ð¾Ð´Ð½Ð° ÑÑ‚Ñ€ÐµÐ»ÐºÐ°, ÐºÐ¾Ð³Ð´Ð° Ð»ÐµÐ½Ñ‚Ð° ÑƒÑˆÐ»Ð° Ð² ÐºÑ€Ð°Ð¹, ÐºÑ€ÑƒÐ³Ð»Ð°Ñ Ñ Ð¾Ð±ÐµÐ¸Ñ… ÑÑ‚Ð¾Ñ€Ð¾Ð½
            final jumpRadii = look.strip
                ? (_outer * jumpScale, _lerp(_inner, _outer, sink) * jumpScale)
                : (
                    _Look.islandRadius * jumpScale,
                    _Look.islandRadius * jumpScale,
                  );

            final sideContent = FloatingBar.side.value;
            // Ð¿Ð»Ð¸Ñ‚ÐºÐ° Ð¿Ñ€Ð¾Ð²ÐµÑ€ÐºÐ¸ Ð²ÑÑ‚Ð°Ñ‘Ñ‚ Ð½Ð° Ð¼ÐµÑÑ‚Ð¾ ÐºÐ½Ð¾Ð¿ÐºÐ¸: ÑÐ½Ð°Ñ‡Ð°Ð»Ð° ÐºÐ½Ð¾Ð¿ÐºÐ° Ð²Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð² Ð»ÐµÐ½Ñ‚Ñƒ, Ð¿Ð¾Ñ‚Ð¾Ð¼
            // Ð²Ñ‹Ð½Ñ‹Ñ€Ð¸Ð²Ð°ÑŽÑ‚ Ð¿Ð»Ð¸Ñ‚ÐºÐ¸, Ð¸Ð½Ð°Ñ‡Ðµ Ð¾Ð½Ð¸ Ð½Ð°ÐµÐ·Ð¶Ð°ÑŽÑ‚ Ð´Ñ€ÑƒÐ³ Ð½Ð° Ð´Ñ€ÑƒÐ³Ð°
            final sideT = sideContent == null
                ? 0.0
                : math.min(
                    _sideIn.value.clamp(0.0, 1.0),
                    ((absorbed - 0.7) / 0.3).clamp(0.0, 1.0),
                  );
            // Ð²ÐµÑ€ÑÐ¸Ñ Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð¸Ð· ÐºÐ½Ð¾Ð¿ÐºÐ¸ ÑÐµÑ€Ð²ÐµÑ€Ð¾Ð², ÐºÐ°Ðº ÑÑ‚Ñ€ÐµÐ»ÐºÐ°, Ð¿Ñ€Ð¾Ð²ÐµÑ€ÐºÐ° Ð¸Ð· ÐºÐ¾Ð½Ñ†Ð° Ð»ÐµÐ½Ñ‚Ñ‹,
            // ÐºÑƒÐ´Ð° Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ñ‡Ñ‚Ð¾ Ð²Ñ‚ÐµÐºÐ»Ð° ÐºÐ½Ð¾Ð¿ÐºÐ° Ð´ÐµÐ¹ÑÑ‚Ð²Ð¸Ñ
            final sideTop = restY - FloatingBar.height / 2;
            final sideLOut = Rect.fromLTWH(
              FloatingBar.margin,
              sideTop,
              math.max(0, left - look.sideGap - FloatingBar.margin),
              FloatingBar.height,
            );
            final sideROut = Rect.fromLTWH(
              stripRight + look.sideGap,
              sideTop,
              math.max(
                0,
                width - FloatingBar.margin - stripRight - look.sideGap,
              ),
              FloatingBar.height,
            );
            final sideLIn = intoStrip;
            final sideRIn = inside.translate(0, restY - centerY);
            final sideLLtr = Rect.lerp(sideLIn, sideLOut, sideT)!;
            final sideRLtr = Rect.lerp(sideRIn, sideROut, sideT)!;
            final sideL = place(
              sideLLtr.left,
              sideLLtr.top,
              sideLLtr.width,
              sideLLtr.height,
            );
            final sideR = place(
              sideRLtr.left,
              sideRLtr.top,
              sideRLtr.width,
              sideRLtr.height,
            );
            final sideScale = sideLLtr.height / FloatingBar.height;
            final sideLRadii = look.strip
                ? (_outer * sideScale, _inner * sideScale)
                : (
                    _Look.islandRadius * sideScale,
                    _Look.islandRadius * sideScale,
                  );
            final sideRRadii = (sideLRadii.$2, sideLRadii.$1);
            final sideOpacity = ((sideT - 0.4) / 0.6).clamp(0.0, 1.0);

            (double, double) side((double, double) r) => rtl ? (r.$2, r.$1) : r;
            return Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned.fill(
                  child: CustomPaint(
                    painter: _LiquidBarPainter(
                      shader: _shader,
                      tabs: tabs,
                      tabRadii: [for (final r in radii) side(r)],
                      bud: absorbed < 1 ? bud : Rect.zero,
                      budRadii: side(budRadii),
                      jump: jumpT > 0.01 ? jump : Rect.zero,
                      jumpRadii: side(jumpRadii),
                      absorbed: absorbed,
                      jumpT: jumpT,
                      baseColor: FloatingBar.tileColor(cs),
                      budColor: cs.tertiary,
                      jumpColor: cs.secondaryContainer,
                      sideL: sideT > 0.01 ? sideL : Rect.zero,
                      sideLRadii: side(sideLRadii),
                      sideR: sideT > 0.01 ? sideR : Rect.zero,
                      sideRRadii: side(sideRRadii),
                      sideT: sideT,
                      sideLColor:
                          sideContent?.startColor ?? FloatingBar.tileColor(cs),
                      finger: bump,
                      fingerGoo: 24 * grab,
                      dpr: dpr,
                      poolK: liquidPoolGoo(
                        restGap: FloatingBar.bottomMargin + inset,
                        sink: sink,
                      ),
                    ),
                  ),
                ),
                for (var i = 0; i < _count; i++)
                  Positioned.fromRect(
                    rect: tabs[i],
                    child: IgnorePointer(
                      ignoring: sink > 0,
                      child: _tab(
                        i,
                        items[i],
                        ts[i],
                        hovers[i],
                        budgets[i],
                        labels[i],
                      ),
                    ),
                  ),
                if (absorbed < 1)
                  Positioned.fromRect(
                    rect: bud,
                    child: IgnorePointer(
                      ignoring: absorbed > 0.5,
                      child: _drop(
                        0,
                        icon: Icons.add_rounded,
                        size: 28 * budScale,
                        opacity: (1 - 2 * absorbed).clamp(0.0, 1.0),
                        color: cs.onTertiary,
                        radius: budRadii.$2,
                        onTap: () => FloatingBar.actions[widget.index]?.call(),
                      ),
                    ),
                  ),
                if (sideContent != null && sideT > 0.01) ...[
                  Positioned.fromRect(
                    rect: sideL,
                    child: IgnorePointer(
                      ignoring: sideT < 0.5,
                      child: _SideTap(
                        radii: side(sideLRadii),
                        tooltip: sideContent.startTooltip,
                        onTap: sideContent.onStartTap,
                        child: ClipRect(
                          child: Opacity(
                            opacity: sideOpacity,
                            child: Padding(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 12,
                              ),
                              child: Center(
                                child: FittedBox(
                                  fit: BoxFit.scaleDown,
                                  child: sideContent.start,
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  Positioned.fromRect(
                    rect: sideR,
                    child: ClipRect(
                      child: Opacity(
                        opacity: sideOpacity,
                        child: Center(child: sideContent.end),
                      ),
                    ),
                  ),
                ],
                // Ð¿Ð¾Ð²ÐµÑ€Ñ… Ð²ÐºÐ»Ð°Ð´Ð¾Ðº, Ð½Ð¾ Ð¿Ñ€Ð¾Ð·Ñ€Ð°Ñ‡Ð½Ñ‹Ð¹: ÐºÐ¾Ñ€Ð¾Ñ‚ÐºÐ¾Ðµ ÐºÐ°ÑÐ°Ð½Ð¸Ðµ Ð¿Ð¾-Ð¿Ñ€ÐµÐ¶Ð½ÐµÐ¼Ñƒ Ð´Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ Ð¸Ð¼
                Positioned.fromRect(
                  rect: strip,
                  child: IgnorePointer(ignoring: sink > 0, child: _grabArea),
                ),
                if (jumpT > 0.01)
                  Positioned.fromRect(
                    rect: jump,
                    child: IgnorePointer(
                      ignoring: jumpT < 0.5,
                      child: _drop(
                        1,
                        icon: Icons.arrow_downward_rounded,
                        turns: (_jump?.up ?? false) ? 0.5 : 0,
                        size: 26 * jumpScale,
                        // Ð·Ð½Ð°Ñ‡Ð¾Ðº Ð³Ð°ÑÐ½ÐµÑ‚ Ñ€Ð°Ð½ÑŒÑˆÐµ Ð¿Ð»Ð¸Ñ‚ÐºÐ¸, Ð¾Ð´Ð¸Ð½Ð¾ÐºÐ¾Ð¹ ÑÑ‚Ñ€ÐµÐ»ÐºÐ¸ Ð½Ðµ Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ
                        opacity: ((jumpT - 0.4) / 0.6).clamp(0.0, 1.0),
                        color: cs.onSecondaryContainer,
                        radius: jumpRadii.$1,
                        onTap: () => _jump?.onTap(),
                      ),
                    ),
                  ),
              ],
            );
          },
        ),
      ),
    );
  }

  // ÑÐ²Ð½Ð¾, Ð° Ð½Ðµ Flexible: Ð´Ð¾Ð»Ñ Flex Ð½Ðµ Ð·Ð½Ð°ÐµÑ‚ Ð¼Ð¸Ð½Ð¸Ð¼ÑƒÐ¼Ð° Ð¿ÑƒÐ½ÐºÑ‚Ð°, Ð¸ ÑƒÐ·ÐºÐ¸Ð¹ Ñ€ÑÐ´ Ð¿ÐµÑ€ÐµÐ¿Ð¾Ð»Ð½ÑÐ»ÑÑ
  static List<double> _labelBudgets(List<double> ts, double maxWidth) {
    var fixed = 0.0;
    var openSum = 0.0;
    for (final t in ts) {
      fixed += _tabWidth + _grow * t;
      openSum += t;
    }
    if (!maxWidth.isFinite || openSum <= 0) {
      return List.filled(ts.length, double.infinity);
    }
    final budget = (maxWidth - fixed).clamp(0.0, double.infinity);
    return [for (final t in ts) budget * t / openSum];
  }
}

class _Tab extends StatelessWidget {
  const _Tab({
    required this.icon,
    required this.label,
    required this.badge,
    required this.selected,
    required this.t,
    required this.labelMax,
    required this.onTap,
    this.hover = 0,
  });

  final IconData icon;
  final String label;
  final bool badge;
  final bool selected;
  final double t;
  final double labelMax;
  final VoidCallback onTap;

  // Ð¿Ð¾Ð´ Ð·Ð°Ð´ÐµÑ€Ð¶Ð°Ð½Ð½Ñ‹Ð¼ Ð¿Ð°Ð»ÑŒÑ†ÐµÐ¼ Ð·Ð½Ð°Ñ‡Ð¾Ðº ÐºÑ€ÑƒÐ¿Ð½ÐµÐµ, Ð²Ñ‹Ð±Ð¾Ñ€ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ Ð¾Ñ‚Ð¿ÑƒÑÐºÐ°Ð½Ð¸ÑŽ
  final double hover;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    const shape = StadiumBorder();
    // Ð½Ð° Ð¾Ñ‚Ð´Ð°Ñ‡Ðµ Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ñ‹ t Ð¿Ñ€Ð¾ÑÐµÐ´Ð°ÐµÑ‚ Ð½Ð° Ð¿Ð°Ñ€Ñƒ Ð¿Ñ€Ð¾Ñ†ÐµÐ½Ñ‚Ð¾Ð², Ð¸ Ð±ÐµÐ· Ð·Ð°Ð¿Ð°ÑÐ° Ð¿Ð¾Ð´Ñ€ÐµÐ·Ð°Ð»Ð°ÑÑŒ Ð¿Ð¾ÑÐ»ÐµÐ´Ð½ÑÑ Ð±ÑƒÐºÐ²Ð°
    final reveal = (t / 0.9).clamp(0.0, 1.0);
    return Semantics(
      selected: selected,
      button: true,
      label: label,
      child: Material(
        color: Color.lerp(Colors.transparent, cs.primary, t),
        shape: shape,
        clipBehavior: Clip.antiAlias,
        // Ñ†Ð²ÐµÑ‚ Ð²ÐµÐ´Ñ‘Ð¼ Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ð¾Ð¹ Ð¿Ð¾ÐºÐ°Ð´Ñ€Ð¾Ð²Ð¾, Ð½ÐµÑÐ²Ð½Ð°Ñ Ð°Ð½Ð¸Ð¼Ð°Ñ†Ð¸Ñ Material Ð¾Ñ‚ÑÑ‚Ð°Ð²Ð°Ð»Ð° Ð±Ñ‹
        animationDuration: Duration.zero,
        child: InkWell(
          onTap: onTap,
          customBorder: shape,
          child: Center(
            child: Transform.scale(
              scale: 1 + 0.12 * hover,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  NavIcon(
                    icon: icon,
                    badge: badge,
                    color: Color.lerp(cs.onSurface, cs.onPrimary, t)!,
                  ),
                  ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: labelMax + 8),
                    child: ClipRect(
                      child: Align(
                        alignment: AlignmentDirectional.centerStart,
                        widthFactor: reveal,
                        // Ð±ÐµÐ· heightFactor Align Ñ€Ð°ÑÑ‚Ñ‘Ñ‚ Ð´Ð¾ Ð²Ñ‹ÑÐ¾Ñ‚Ñ‹ ÑÐºÑ€Ð°Ð½Ð°
                        heightFactor: 1,
                        child: Opacity(
                          opacity: t,
                          child: Padding(
                            padding: const EdgeInsetsDirectional.only(start: 8),
                            child: Text(
                              label,
                              style: theme.textTheme.labelLarge?.copyWith(
                                color: cs.onPrimary,
                              ),
                              maxLines: 1,
                              softWrap: false,
                              overflow: TextOverflow.fade,
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _SideTap extends StatelessWidget {
  const _SideTap({
    required this.radii,
    required this.tooltip,
    required this.onTap,
    required this.child,
  });

  final (double, double) radii;
  final String? tooltip;
  final VoidCallback? onTap;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final l = Radius.circular(radii.$1);
    final r = Radius.circular(radii.$2);
    Widget tile = Material(
      type: MaterialType.transparency,
      child: InkWell(
        customBorder: RoundedRectangleBorder(
          borderRadius: BorderRadius.only(
            topLeft: l,
            bottomLeft: l,
            topRight: r,
            bottomRight: r,
          ),
        ),
        onTap: onTap,
        child: child,
      ),
    );
    final tooltip = this.tooltip;
    if (tooltip != null) tile = Tooltip(message: tooltip, child: tile);
    return tile;
  }
}

class _Drop extends StatelessWidget {
  const _Drop({
    required this.icon,
    required this.size,
    required this.opacity,
    required this.color,
    required this.radius,
    required this.onTap,
    this.turns = 0,
  });

  final IconData icon;
  final double size;
  final double opacity;
  final Color color;
  final double radius;
  final double turns;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      type: MaterialType.transparency,
      child: InkWell(
        customBorder: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(radius),
        ),
        onTap: onTap,
        // Ð·Ð½Ð°Ñ‡Ð¾Ðº Ð½Ðµ Ð²Ñ‹Ð»ÐµÐ·Ð°ÐµÑ‚ Ð·Ð° ÑÑƒÐ¶Ð°ÑŽÑ‰ÑƒÑŽÑÑ Ð¿Ð»Ð¸Ñ‚ÐºÑƒ
        child: ClipRect(
          child: Center(
            child: Opacity(
              opacity: opacity,
              child: AnimatedRotation(
                turns: turns,
                duration: ExpressiveMotion.durationFast,
                curve: ExpressiveMotion.emphasized,
                child: Icon(icon, size: size, color: color),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _LiquidBarPainter extends CustomPainter {
  _LiquidBarPainter({
    required this.shader,
    required this.tabs,
    required this.tabRadii,
    required this.bud,
    required this.budRadii,
    required this.jump,
    required this.jumpRadii,
    required this.absorbed,
    required this.jumpT,
    required this.baseColor,
    required this.budColor,
    required this.jumpColor,
    required this.sideL,
    required this.sideLRadii,
    required this.sideR,
    required this.sideRRadii,
    required this.sideT,
    required this.sideLColor,
    required this.finger,
    required this.fingerGoo,
    required this.dpr,
    this.vertical = false,
    this.poolK = poolGoo,
  });

  static const _goo = 40.0;
  static const poolGoo = 48.0;

  final double poolK;

  final ui.FragmentShader? shader;
  final List<Rect> tabs;
  final List<(double, double)> tabRadii;
  final Rect bud;
  final (double, double) budRadii;
  final Rect jump;
  final (double, double) jumpRadii;
  final double absorbed;
  final double jumpT;
  final Color baseColor;
  final Color budColor;
  final Color jumpColor;
  final Rect sideL;
  final (double, double) sideLRadii;
  final Rect sideR;
  final (double, double) sideRRadii;
  final double sideT;
  final Color sideLColor;
  final Rect finger;
  final double fingerGoo;
  final double dpr;
  // Ð±Ð¾ÐºÐ¾Ð²Ð°Ñ Ð»ÐµÐ½Ñ‚Ð°: Ñ€Ð°Ð´Ð¸ÑƒÑÑ‹ ÐºÐ¾Ð½Ñ†Ð¾Ð² ÑÐ²ÐµÑ€Ñ…Ñƒ Ð¸ ÑÐ½Ð¸Ð·Ñƒ, ÐºÑ€Ð°Ñ ÑÐºÑ€Ð°Ð½Ð° Ð¿Ð¾Ð´ Ð½ÐµÐ¹ Ð½ÐµÑ‚
  final bool vertical;

  // Ð¿ÐµÑ€ÐµÐ¼Ñ‹Ñ‡ÐºÐ° ÐµÑÑ‚ÑŒ, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾ÐºÐ° ÐºÐ°Ð¿Ð»Ñ Ð²Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð¸Ð»Ð¸ Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚: Ð² Ð¿Ð¾ÐºÐ¾Ðµ ÑˆÐ¾Ð² Ð²Ð¸Ð´ÐµÐ½,
  // Ð° Ð²Ñ‚Ñ‘ÐºÑˆÐ°Ñ Ð½Ðµ Ð´Ð¾Ð»Ð¶Ð½Ð° Ð²Ñ‹Ð¿Ð¸Ñ€Ð°Ñ‚ÑŒ Ð¸Ð· ÐºÐ¾Ð½Ñ†Ð° Ð»ÐµÐ½Ñ‚Ñ‹
  static double _gooFor(double t) =>
      _goo * (t / 0.25).clamp(0.0, 1.0) * ((1 - t) / 0.15).clamp(0.0, 1.0);

  RRect _rrect(Rect r, (double, double) radii) {
    final h = (vertical ? r.width : r.height) / 2;
    final a = Radius.circular(math.min(radii.$1, h));
    final b = Radius.circular(math.min(radii.$2, h));
    return vertical
        ? RRect.fromRectAndCorners(
            r,
            topLeft: a,
            topRight: a,
            bottomLeft: b,
            bottomRight: b,
          )
        : RRect.fromRectAndCorners(
            r,
            topLeft: a,
            bottomLeft: a,
            topRight: b,
            bottomRight: b,
          );
  }

  @override
  void paint(Canvas canvas, Size size) {
    // Ð²Ñ‚ÐµÐºÐ°Ñ, ÐºÐ°Ð¿Ð»Ñ Ð¿ÐµÑ€ÐµÐºÑ€Ð°ÑˆÐ¸Ð²Ð°ÐµÑ‚ÑÑ Ð² Ñ†Ð²ÐµÑ‚ Ð»ÐµÐ½Ñ‚Ñ‹
    final budColor = Color.lerp(
      this.budColor,
      baseColor,
      ((absorbed - 0.4) / 0.4).clamp(0.0, 1.0),
    )!;
    final jumpColor = Color.lerp(
      this.jumpColor,
      baseColor,
      ((0.6 - jumpT) / 0.4).clamp(0.0, 1.0),
    )!;
    final shader = tabs.length <= 3 ? this.shader : null;
    if (shader == null) {
      final base = Paint()..color = baseColor;
      for (var i = 0; i < tabs.length; i++) {
        canvas.drawRRect(_rrect(tabs[i], tabRadii[i]), base);
      }
      if (!bud.isEmpty) {
        canvas.drawRRect(_rrect(bud, budRadii), Paint()..color = budColor);
      }
      if (!jump.isEmpty) {
        canvas.drawRRect(_rrect(jump, jumpRadii), Paint()..color = jumpColor);
      }
      if (!sideL.isEmpty) {
        canvas.drawRRect(
          _rrect(sideL, sideLRadii),
          Paint()..color = sideLColor,
        );
      }
      if (!sideR.isEmpty) canvas.drawRRect(_rrect(sideR, sideRRadii), base);
      return;
    }
    List<double> r(Rect rect) => rect.isEmpty
        ? const [0, 0, 0, 0]
        : [rect.left, rect.top, rect.right, rect.bottom];
    var i = 0;
    for (final v in [
      size.width,
      size.height,
      dpr,
      ...r(jump),
      jumpRadii.$1,
      jumpRadii.$2,
      for (var t = 0; t < 3; t++) ...[
        ...r(t < tabs.length ? tabs[t] : Rect.zero),
        t < tabRadii.length ? tabRadii[t].$1 : 0.0,
        t < tabRadii.length ? tabRadii[t].$2 : 0.0,
      ],
      ...r(bud),
      budRadii.$1,
      budRadii.$2,
      ...r(sideL),
      sideLRadii.$1,
      sideLRadii.$2,
      ...r(sideR),
      sideRRadii.$1,
      sideRRadii.$2,
      _gooFor(absorbed),
      _gooFor(1 - jumpT),
      _gooFor(1 - sideT),
      vertical ? 1e5 : size.height,
      poolK,
      baseColor.r,
      baseColor.g,
      baseColor.b,
      baseColor.a,
      budColor.r,
      budColor.g,
      budColor.b,
      budColor.a,
      jumpColor.r,
      jumpColor.g,
      jumpColor.b,
      jumpColor.a,
      sideLColor.r,
      sideLColor.g,
      sideLColor.b,
      sideLColor.a,
      ...r(finger),
      22.0,
      22.0,
      fingerGoo,
      vertical ? 1.0 : 0.0,
    ]) {
      shader.setFloat(i++, v);
    }
    // Ñ…Ð¾Ð»ÑÑ‚ Ð½Ð°Ñ‡Ð¸Ð½Ð°ÐµÑ‚ÑÑ Ð¿Ð¾ Ð²ÐµÑ€Ñ…Ñƒ Ð»ÐµÐ½Ñ‚Ñ‹, Ð° Ð±ÑƒÐ³Ð¾Ñ€Ð¾Ðº Ð¿Ð¾Ð´ Ð¿Ð°Ð»ÑŒÑ†ÐµÐ¼ Ð¸ Ð¿Ñ€Ð¸Ð¿Ð¾Ð´Ð½ÑÑ‚Ñ‹Ðµ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ð²Ñ‹ÑˆÐµ Ð½ÐµÐ³Ð¾
    canvas.drawRect(
      vertical
          ? (Offset.zero & size).inflate(40)
          : Rect.fromLTRB(0, -40, size.width, size.height),
      Paint()..shader = shader,
    );
  }

  @override
  bool shouldRepaint(_LiquidBarPainter old) => true;
}
