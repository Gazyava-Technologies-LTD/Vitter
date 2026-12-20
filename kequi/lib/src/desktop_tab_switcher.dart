import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/scheduler.dart';

import 'expressive.dart';

// ÐºÐ°Ðº IndexedStack: Ð¶Ð¸Ð²ÑƒÑ‚ Ð²ÑÐµ Ñ‚Ñ€Ð¸, ÑÐºÑ€Ñ‹Ñ‚Ñ‹Ðµ Ð½Ðµ Ñ€Ð¸ÑÑƒÑŽÑ‚ÑÑ Ð¸ Ð½Ðµ Ð»Ð¾Ð²ÑÑ‚ Ð½Ð°Ð¶Ð°Ñ‚Ð¸Ñ Ð¸ Ñ„Ð¾ÐºÑƒÑ;
// Ñ‚Ð¸ÐºÐµÑ€Ñ‹ Ñƒ ÑÐºÑ€Ñ‹Ñ‚Ñ‹Ñ… ÑÑ‚Ð¾ÑÑ‚, Ð¸Ð½Ð°Ñ‡Ðµ Ð³Ð¸Ñ„ÐºÐ¸ Ð¿Ð¾Ð´Ð¿Ð¸ÑÐ¾Ðº ÐºÑ€ÑƒÑ‚ÑÑ‚ÑÑ Ð¸ Ð½Ð° Ñ‡ÑƒÐ¶Ð¾Ð¹ Ð²ÐºÐ»Ð°Ð´ÐºÐµ
class KequiDesktopTabSwitcher extends StatefulWidget {
  const KequiDesktopTabSwitcher({
    super.key,
    required this.index,
    required this.children,
    this.warmUpAfter,
    this.windowHidden,
    this.shouldRebuildOnWarmUp,
  });

  final int index;
  final List<Widget> children;

  // Skia Ð½Ð° Windows ÑÐ¾Ð±Ð¸Ñ€Ð°ÐµÑ‚ ÑˆÐµÐ¹Ð´ÐµÑ€Ñ‹ Ð¿Ñ€Ð¸ Ð¿ÐµÑ€Ð²Ð¾Ð¼ Ð¿Ð¾ÐºÐ°Ð·Ðµ Ð¸ Ð½Ðµ Ñ…Ñ€Ð°Ð½Ð¸Ñ‚ Ð¸Ñ… Ð¼ÐµÐ¶Ð´Ñƒ Ð·Ð°Ð¿ÑƒÑÐºÐ°Ð¼Ð¸: Ð¿ÐµÑ€Ð²Ñ‹Ð¹ Ð·Ð°Ñ…Ð¾Ð´ Ð½Ð° Ð¿Ð¾Ð´Ð¿Ð¸ÑÐºÐ¸
  // ÑÑ‚Ð¾Ð¸Ð» 75 Ð¼Ñ Ñ€Ð°ÑÑ‚Ñ€Ð° Ð¿Ð¾ÑÑ€ÐµÐ´Ð¸ Ð¿ÐµÑ€ÐµÑ…Ð¾Ð´Ð°, Ð¿Ð¾ÑÑ‚Ð¾Ð¼Ñƒ ÑÐºÑ€Ñ‹Ñ‚Ñ‹Ðµ Ð²ÐºÐ»Ð°Ð´ÐºÐ¸ Ð·Ð°Ñ€Ð°Ð½ÐµÐµ Ñ€Ð¸ÑÑƒÑŽÑ‚ÑÑ Ð¿Ð¾Ð´ Ñ‚ÐµÐºÑƒÑ‰ÐµÐ¹
  final Duration? warmUpAfter;

  // Ð² Ñ‚Ñ€ÐµÐµ Ð¾ÐºÐ½Ð° Ð½Ðµ Ð²Ð¸Ð´Ð½Ð¾, Ð¸ Ñ‚Ð¾Ð³Ð´Ð° Ð¿Ñ€Ð¾Ð³Ð¾Ð½ÑÑŽÑ‚ÑÑ ÐµÑ‰Ñ‘ Ð¸ Ð¿Ð¾Ð·Ñ‹ ÑÐ°Ð¼Ð¾Ð³Ð¾ Ð¿ÐµÑ€ÐµÑ…Ð¾Ð´Ð°
  final bool Function()? windowHidden;

  final bool Function(Element)? shouldRebuildOnWarmUp;

  static const double shift = 56;

  @override
  State<KequiDesktopTabSwitcher> createState() =>
      _KequiDesktopTabSwitcherState();
}

typedef _Under = ({int index, double opacity, double dy});

class _KequiDesktopTabSwitcherState extends State<KequiDesktopTabSwitcher>
    with SingleTickerProviderStateMixin {
  late int _to = widget.index;
  var _under = <_Under>[];
  int _dir = 1;
  late final _t = AnimationController.unbounded(vsync: this, value: 1);

  static const _idle = Duration(milliseconds: 1500);

  Timer? _warmTimer;
  Timer? _input;
  bool _pointerListening = false;
  // ÑÑ‚Ð¾Ð¿ÐºÐ° Ð¾Ð´Ð½Ð¾Ð³Ð¾ ÐºÐ°Ð´Ñ€Ð° Ð¿Ñ€Ð¾Ð³Ñ€ÐµÐ²Ð° ÑÐ½Ð¸Ð·Ñƒ Ð²Ð²ÐµÑ€Ñ…, null ÐºÐ¾Ð³Ð´Ð° Ð¿Ñ€Ð¾Ð³Ñ€ÐµÐ²Ð° Ð½ÐµÑ‚
  List<_Under>? _scene;

  @override
  void initState() {
    super.initState();
    final after = widget.warmUpAfter;
    if (after != null) {
      _pointerListening = true;
      GestureBinding.instance.pointerRouter.addGlobalRoute(_onPointer);
      _warmTimer = Timer(after, _warmUp);
    }
  }

  void _onPointer(PointerEvent event) {
    _input?.cancel();
    _input = Timer(_idle, () => _input = null);
  }

  void _stopPointerListen() {
    if (!_pointerListening) return;
    _pointerListening = false;
    _input?.cancel();
    _input = null;
    GestureBinding.instance.pointerRouter.removeGlobalRoute(_onPointer);
  }

  void _warmUp() {
    _warmTimer = null;
    if (!mounted) return;
    if (_under.isNotEmpty ||
        _input != null ||
        !SchedulerBinding.instance.framesEnabled) {
      _warmTimer = Timer(const Duration(seconds: 1), _warmUp);
      return;
    }
    _stopPointerListen();
    final current = _to;
    final hidden = [
      for (var i = 0; i < widget.children.length; i++)
        if (i != current) i,
    ];
    // Ð¿Ð¾Ð´ Ð²Ñ‹ÐºÐ»ÑŽÑ‡ÐµÐ½Ð½Ñ‹Ð¼ TickerMode Riverpod 3 Ð´ÐµÑ€Ð¶Ð¸Ñ‚ Ð¿Ð¾Ð´Ð¿Ð¸ÑÐºÐ¸ Ð²Ð¸Ð´Ð¶ÐµÑ‚Ð° Ð½Ð° Ð¿Ð°ÑƒÐ·Ðµ, Ð¸ ÑÐºÑ€Ñ‹Ñ‚Ð°Ñ Ð²ÐºÐ»Ð°Ð´ÐºÐ° Ñ Ð·Ð°Ð¿ÑƒÑÐºÐ°
    // Ð¿Ð¾ÐºÐ°Ð·Ñ‹Ð²Ð°ÐµÑ‚ Ð·Ð°Ð³Ñ€ÑƒÐ·ÐºÑƒ; Ð¿ÐµÑ€ÐµÑÑ‚Ñ€Ð¾Ð¹ÐºÐ° Ñ‡Ð¸Ñ‚Ð°ÐµÑ‚ ÑÐ²ÐµÐ¶Ð¸Ðµ Ð´Ð°Ð½Ð½Ñ‹Ðµ, Ð¿Ð°ÑƒÐ·Ð° Ð¿Ñ€Ð¸ ÑÑ‚Ð¾Ð¼ Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ
    if (widget.shouldRebuildOnWarmUp != null) _rebuildConsumers(hidden.toSet());
    final scenes = <List<_Under>>[
      for (final opacity in const [1.0, 0.5])
        [
          for (final i in hidden) (index: i, opacity: opacity, dy: 0.0),
          (index: current, opacity: 1.0, dy: 0.0),
        ],
      if (widget.windowHidden?.call() ?? false)
        for (final i in hidden)
          for (final (from, to) in [(current, i), (i, current)])
            for (final t in const [0.2, 0.65])
              [
                (
                  index: from,
                  opacity: _fade(t),
                  dy: -_sign(from, to) * KequiDesktopTabSwitcher.shift * t,
                ),
                (
                  index: to,
                  opacity: _inOpacity(t),
                  dy: _sign(from, to) * KequiDesktopTabSwitcher.shift * (1 - t),
                ),
              ],
    ];
    _play(scenes, 0, current);
  }

  void _play(List<List<_Under>> scenes, int k, int current) {
    if (!mounted || _to != current) return;
    setState(() => _scene = k < scenes.length ? scenes[k] : null);
    if (_scene == null) return;
    SchedulerBinding.instance.addPostFrameCallback(
      (_) => _play(scenes, k + 1, current),
    );
  }

  void _rebuildConsumers(Set<int> tabs) {
    final shouldRebuild = widget.shouldRebuildOnWarmUp;
    if (shouldRebuild == null) return;
    void mark(Element e) {
      if (shouldRebuild(e)) e.markNeedsBuild();
      e.visitChildren(mark);
    }

    void find(Element e) {
      final key = e.widget.key;
      if (e.widget is KeyedSubtree &&
          key is ValueKey<int> &&
          tabs.contains(key.value)) {
        e.visitChildren(mark);
        return;
      }
      e.visitChildren(find);
    }

    context.visitChildElements(find);
  }

  int _sign(int from, int to) => to > from ? 1 : -1;

  // Ð½Ð¾Ð²Ð°Ñ Ð¿Ñ€Ð¾ÑÐ²Ð»ÑÐµÑ‚ÑÑ Ð¿Ð¾Ð²ÐµÑ€Ñ… ÑƒÑ…Ð¾Ð´ÑÑ‰ÐµÐ¹, Ð° Ñ‚Ð° Ð³Ð°ÑÐ½ÐµÑ‚, Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÐºÐ¾Ð³Ð´Ð° ÐµÑ‘ ÑƒÐ¶Ðµ Ð½Ð°ÐºÑ€Ñ‹Ð»Ð¸;
  // Ñ‡ÐµÑ€ÐµÐ· Ð½Ð¾Ð»ÑŒ, ÐºÐ°Ðº Ð² ÑÐ¿ÐµÑ†Ð¸Ñ„Ð¸ÐºÐ°Ñ†Ð¸Ð¸ M3, ÑÐºÑ€Ð°Ð½ 75 Ð¼Ñ Ð¿Ñ€Ð¾Ð²Ð°Ð»Ð¸Ð²Ð°Ð»ÑÑ Ð² Ñ„Ð¾Ð½ Ð¸ Ð¼Ð¾Ñ€Ð³Ð°Ð»
  double _inOpacity(double t) => (t / 0.5).clamp(0.0, 1.0);
  double _fade(double t) => 1 - ((t - 0.5) / 0.3).clamp(0.0, 1.0);
  double _inOffset(double t) => _dir * KequiDesktopTabSwitcher.shift * (1 - t);
  double _underOpacity(_Under l, double t) => l.opacity * _fade(t);
  double _underOffset(_Under l, double t) =>
      l.dy - _dir * KequiDesktopTabSwitcher.shift * t;

  @override
  void didUpdateWidget(KequiDesktopTabSwitcher old) {
    super.didUpdateWidget(old);
    if (widget.index == _to) return;
    _scene = null;
    if (MediaQuery.disableAnimationsOf(context)) {
      _t.value = 1;
      _under = [];
      _to = widget.index;
      return;
    }
    // Ð¿ÐµÑ€ÐµÐ±Ð¸Ð»Ð¸ Ð½Ð° Ñ…Ð¾Ð´Ñƒ: Ð²ÑÑ‘, Ñ‡Ñ‚Ð¾ Ð±Ñ‹Ð»Ð¾ Ð²Ð¸Ð´Ð½Ð¾, Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ Ð¿Ð¾Ð´ Ð½Ð¾Ð²Ð¾Ð¹ ÐºÐ°Ðº Ð±Ñ‹Ð»Ð¾, Ð¸Ð½Ð°Ñ‡Ðµ Ð²ÑÐ¿Ñ‹ÑˆÐºÐ°
    final t = _t.value;
    final moving = _under.isNotEmpty;
    _under = [
      for (final l in _under)
        if (l.index != widget.index && _underOpacity(l, t) > 0)
          (
            index: l.index,
            opacity: _underOpacity(l, t),
            dy: _underOffset(l, t),
          ),
      (
        index: _to,
        opacity: moving ? _inOpacity(t) : 1,
        dy: moving ? _inOffset(t) : 0,
      ),
    ];
    _dir = widget.index > _to ? 1 : -1;
    _to = widget.index;
    _t.value = 0;
    ExpressiveMotion.springTo(
      _t,
      1,
      spring: ExpressiveMotion.spatialSlow,
      snapToEnd: true,
    ).whenComplete(() {
      if (mounted) setState(() => _under = []);
    });
  }

  @override
  void dispose() {
    _warmTimer?.cancel();
    _stopPointerListen();
    _t.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _t,
      builder: (context, _) {
        final scene = _scene;
        if (scene != null) {
          final inScene = {for (final l in scene) l.index};
          return Stack(
            fit: StackFit.expand,
            children: [
              for (var i = 0; i < widget.children.length; i++)
                if (!inScene.contains(i)) _layer(i, shown: false),
              for (final l in scene)
                _layer(
                  l.index,
                  shown: l.index == _to,
                  warm: true,
                  opacity: l.opacity,
                  dy: l.dy,
                ),
            ],
          );
        }
        final t = _t.value;
        final under = {for (final l in _under) l.index};
        return Stack(
          fit: StackFit.expand,
          children: [
            for (var i = 0; i < widget.children.length; i++)
              if (i != _to && !under.contains(i)) _layer(i, shown: false),
            for (final l in _under)
              _layer(
                l.index,
                opacity: _underOpacity(l, t),
                dy: _underOffset(l, t),
              ),
            if (_under.isEmpty)
              _layer(_to)
            else
              _layer(_to, opacity: _inOpacity(t), dy: _inOffset(t)),
          ],
        );
      },
    );
  }

  Widget _layer(
    int i, {
    bool shown = true,
    bool warm = false,
    double opacity = 1,
    double dy = 0,
  }) {
    final current = i == _to;
    return KeyedSubtree(
      key: ValueKey(i),
      child: Offstage(
        offstage: !shown && !warm,
        child: TickerMode(
          enabled: shown,
          child: ExcludeFocus(
            excluding: !current,
            child: ExcludeSemantics(
              excluding: !current,
              child: IgnorePointer(
                ignoring: !current,
                child: Opacity(
                  opacity: opacity,
                  child: Transform.translate(
                    offset: Offset(0, dy),
                    child: widget.children[i],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
