import 'dart:async';
import 'dart:math';
import 'dart:ui' as ui;

import 'package:material_3p/material_shapes.dart';
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart' hide MaterialShapes, RoundedPolygon;

import 'kequi_platform.dart';
import 'paced_clock.dart';
import 'shader_asset.dart';
import 'smooth_fade.dart';

enum LiquidPhase { idle, busy, active }

class LiquidLevels {
  const LiquidLevels({
    required this.idle,
    required this.busy,
    required this.quiet,
    required this.loud,
    this.inDp = false,
  });

  final double idle;
  final double busy;

  // Ð¿Ñ€Ð¸ Ð¿Ð¾Ð´ÐºÐ»ÑŽÑ‡ÐµÐ½Ð¸Ð¸ Ð²Ð¾Ð´Ð° ÑÑ‚Ð¾Ð¸Ñ‚ Ð¼ÐµÐ¶Ð´Ñƒ Ð½Ð¸Ð¼Ð¸: Ñ‚Ð¸Ñ…Ð¾ Ð±ÐµÐ· Ñ‚Ñ€Ð°Ñ„Ð¸ÐºÐ°, Ð²Ñ‹ÑÐ¾ÐºÐ¾ Ð¿Ñ€Ð¸ Ð¿Ð¾Ð»Ð½Ð¾Ð¹ Ð·Ð°Ð³Ñ€ÑƒÐ·ÐºÐµ
  final double quiet;
  final double loud;

  // false: Ð´Ð¾Ð»Ñ Ð²Ñ‹ÑÐ¾Ñ‚Ñ‹ Ð¾Ñ‚ Ð´Ð½Ð°
  final bool inDp;

  double target(LiquidPhase phase, double load) => switch (phase) {
    LiquidPhase.idle => idle,
    LiquidPhase.busy => busy,
    LiquidPhase.active => quiet + (loud - quiet) * load,
  };
}

class _LiquidLayer {
  const _LiquidLayer(
    this.length,
    this.pace,
    this.swellLength,
    this.swellPace,
    this.breath,
  );

  final double length;
  final double pace;
  final double swellLength;
  final double swellPace;
  final double breath;
}

class LiquidWaveSim {
  double level = 0;
  double amplitude = 0;
  double alpha = 0;
  double speed = 0;
  double load = 0;
  double time = 0;

  // Ð³Ð´Ðµ ÐºÐ½Ð¾Ð¿ÐºÐ°, Ð´Ð¾Ð»Ñ ÑˆÐ¸Ñ€Ð¸Ð½Ñ‹ ÑÐ»ÐµÐ²Ð° Ð½Ð°Ð¿Ñ€Ð°Ð²Ð¾: Ñ‚ÑƒÑ‚ Ð²Ð¾Ð´Ð° Ð¿Ð¾Ð´Ð½Ð¸Ð¼Ð°ÐµÑ‚ÑÑ Ð¿ÐµÑ€Ð²Ð¾Ð¹
  double splashAt = 0.5;

  final List<double> _phases = [0, 0.7 * pi, 0, 1.9];

  // ÑƒÑ€Ð¾Ð²ÐµÐ½ÑŒ Ð¾Ñ‚ ÑÐ¾ÑÑ‚Ð¾ÑÐ½Ð¸Ñ Ñ…Ð¾Ð´Ð¸Ñ‚ Ð½Ð° Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ðµ, Ð´Ð¾Ð±Ð°Ð²ÐºÐ° Ð¾Ñ‚ Ñ‚Ñ€Ð°Ñ„Ð¸ÐºÐ° Ð±ÐµÐ· Ð¿ÐµÑ€ÐµÐ»Ñ‘Ñ‚Ð°
  double _rest = 0;
  double _restSpeed = 0;
  double _lift = 0;

  static const _substep = 1 / 240;

  // ÑƒÑ€Ð¾Ð²ÐµÐ½ÑŒ Ð·Ð° Ð¿Ð¾ÑÐ»ÐµÐ´Ð½ÑŽÑŽ ÑÐµÐºÑƒÐ½Ð´Ñƒ: Ð´Ð°Ð»ÑŒÐ½Ð¸Ðµ Ð¾Ñ‚ ÐºÐ½Ð¾Ð¿ÐºÐ¸ Ð¼ÐµÑÑ‚Ð° Ð¿Ð¾Ð²Ñ‚Ð¾Ñ€ÑÑŽÑ‚ ÐµÐ³Ð¾ Ñ Ð¾Ð¿Ð¾Ð·Ð´Ð°Ð½Ð¸ÐµÐ¼
  static const _historyRate = 120.0;
  static const _fillTravel = 1.1;
  final _history = List<double>.filled(150, 0);
  var _historyHead = 0;
  var _historyClock = 0.0;

  // Ð¿Ñ€Ð¸ Ñ€Ð°Ð²Ð½Ð¾Ð¹ ÑÐºÐ¾Ñ€Ð¾ÑÑ‚Ð¸ ÑÐ»Ð¾Ñ‘Ð² ÐºÐ°Ñ€Ñ‚Ð¸Ð½ÐºÐ° Ð¿Ð¾Ð²Ñ‚Ð¾Ñ€ÑÐ»Ð°ÑÑŒ Ð±Ñ‹ Ñ†ÐµÐ»Ð¸ÐºÐ¾Ð¼ ÐºÐ°Ð¶Ð´Ñ‹Ðµ Ð¿Ð°Ñ€Ñƒ ÑÐµÐºÑƒÐ½Ð´
  static const _front = _LiquidLayer(90, 1.0, 530, 0.09, 11.3);
  static const _back = _LiquidLayer(140, 0.77, 710, 0.064, 16.7);

  static (double, double, double) _targets(LiquidPhase phase, double load) =>
      switch (phase) {
        LiquidPhase.idle => (1.5, 0.07, 1.5),
        LiquidPhase.busy => (6.0, 0.14, 4.5),
        LiquidPhase.active => (3.8 + 2.4 * load, 0.16, 3.2 + load),
      };

  // Ñ„Ð¾Ð½ Ð¼ÐµÑÑÐµÐ½Ð´Ð¶ÐµÑ€Ð¾Ð² Ð² Ð¿Ð°Ñ€Ñƒ Ð´ÐµÑÑÑ‚ÐºÐ¾Ð² ÐšÐ‘/Ñ Ð²Ð¾Ð´Ñƒ Ð½Ðµ Ñ‚Ñ€Ð¾Ð³Ð°ÐµÑ‚, Ð²Ð¸Ð´ÐµÐ¾ Ð¿Ð¾Ð´Ð½Ð¸Ð¼Ð°ÐµÑ‚ Ð¿Ñ€Ð¸Ð¼ÐµÑ€Ð½Ð¾ Ð½Ð°Ð¿Ð¾Ð»Ð¾Ð²Ð¸Ð½Ñƒ
  static double loadFor(int bytesPerSec) {
    const floor = 32 * 1024;
    const ceiling = 8 * 1024 * 1024;
    if (bytesPerSec <= floor) return 0;
    final normalized =
        (log(bytesPerSec) - log(floor)) / (log(ceiling) - log(floor));
    return normalized.clamp(0.0, 1.0);
  }

  void snap(LiquidPhase phase, LiquidLevels levels, double targetLoad) {
    load = targetLoad;
    _rest = levels.target(phase, 0);
    _restSpeed = 0;
    _lift = levels.target(phase, load) - _rest;
    level = _rest + _lift;
    final (amp, a, s) = _targets(phase, load);
    amplitude = amp;
    alpha = a;
    speed = s;
    _history.fillRange(0, _history.length, level);
  }

  void step(
    double dt,
    LiquidPhase phase,
    LiquidLevels levels,
    double targetLoad,
  ) {
    final d = dt.clamp(0.0, 0.1);
    time += d;
    // ÑÐºÐ¾Ñ€Ð¾ÑÑ‚ÑŒ Ñ‚Ñ€Ð°Ñ„Ð¸ÐºÐ° Ð¿Ñ€Ð¸Ñ…Ð¾Ð´Ð¸Ñ‚ Ñ€Ð°Ð· Ð² ÑÐµÐºÑƒÐ½Ð´Ñƒ: Ð±ÐµÐ· ÑÐ³Ð»Ð°Ð¶Ð¸Ð²Ð°Ð½Ð¸Ñ Ð²Ð¾Ð´Ð° ÑÐºÐ°Ñ‡ÐµÑ‚ Ð½Ð° ÐºÐ°Ð¶Ð´Ð¾Ð¼ Ð¾Ñ‚ÑÑ‡Ñ‘Ñ‚Ðµ
    load = _ease(load, targetLoad, d, targetLoad > load ? 1.5 : 3.5);
    final (amp, a, s) = _targets(phase, load);
    final rest = levels.target(phase, 0);
    _lift = _ease(_lift, levels.target(phase, load) - rest, d, 1.0);
    _spring(rest, d);
    amplitude = _ease(amplitude, amp, d, 1.0);
    alpha = _ease(alpha, a, d, 0.5);
    speed = _ease(speed, s, d, 0.8);
    // Ñ„Ð°Ð·Ð° ÐºÐ¾Ð¿Ð¸Ñ‚ÑÑ, Ð° Ð½Ðµ ÑÑ‡Ð¸Ñ‚Ð°ÐµÑ‚ÑÑ Ð¾Ñ‚ Ð²Ñ€ÐµÐ¼ÐµÐ½Ð¸: Ð¿Ñ€Ð¸ ÑÐ¼ÐµÐ½Ðµ ÑÐºÐ¾Ñ€Ð¾ÑÑ‚Ð¸ Ð³Ñ€ÐµÐ±Ð½Ð¸ Ð½Ðµ Ð¿Ñ€Ñ‹Ð³Ð°ÑŽÑ‚
    for (final (i, layer) in [_front, _back].indexed) {
      _phases[i] += layer.pace * speed * d;
      _phases[2 + i] += layer.swellPace * speed * d;
    }
  }

  static double _ease(double value, double target, double dt, double tau) =>
      value + (target - value) * (1 - exp(-dt / tau));

  // Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ð°, Ð° Ð½Ðµ Ð¿Ð»Ð°Ð²Ð½Ñ‹Ð¹ Ð´Ð¾ÐµÐ·Ð´: Ñ€Ð¾Ð²Ð½Ñ‹Ð¹ Ð¿Ð¾Ð´ÑŠÑ‘Ð¼ Ð²Ñ‹Ð³Ð»ÑÐ´ÐµÐ» Ñ‚Ð¾Ð¿Ð¾Ñ€Ð½Ð¾
  void _spring(double target, double dt) {
    const omega = 4.5;
    const zeta = 0.5;
    final n = max(1, (dt / _substep).ceil());
    final h = dt / n;
    for (var i = 0; i < n; i++) {
      _restSpeed +=
          (omega * omega * (target - _rest) - 2 * zeta * omega * _restSpeed) *
          h;
      _rest += _restSpeed * h;
      level = _rest + _lift;
      _historyClock += h;
      while (_historyClock >= 1 / _historyRate) {
        _historyClock -= 1 / _historyRate;
        _history[_historyHead] = level;
        _historyHead = (_historyHead + 1) % _history.length;
      }
    }
  }

  double levelAt(double fraction) {
    if (!fraction.isFinite) fraction = 0.0;
    final n = _history.length;
    final lag = (fraction - splashAt).abs() / _fillTravel * _historyRate;
    final whole = lag.floor();
    if (whole >= n - 2) return _history[_historyHead];
    final t = lag - whole;
    final newer = _history[(_historyHead - 1 - whole + n) % n];
    // ÑÐ°Ð¼Ð¾Ðµ ÑÐ²ÐµÐ¶ÐµÐµ Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸Ðµ ÐµÑ‰Ñ‘ Ð½Ðµ Ð² Ð¸ÑÑ‚Ð¾Ñ€Ð¸Ð¸
    if (whole == 0) return level + (newer - level) * t;
    final older = _history[(_historyHead - 2 - whole + n) % n];
    return newer + (older - newer) * t;
  }

  double displacement(double x, {bool back = false}) {
    final layer = back ? _back : _front;
    final i = back ? 1 : 0;
    // Ð³Ñ€ÐµÐ±Ð½Ð¸ Ñ‡ÑƒÑ‚ÑŒ Ñ€Ð°Ð·Ð½Ð¾Ð¹ Ð²Ñ‹ÑÐ¾Ñ‚Ñ‹ Ð¸ Ð¼ÐµÐ´Ð»ÐµÐ½Ð½Ð¾ Ð´Ñ‹ÑˆÐ°Ñ‚, Ñ„Ð¾Ñ€Ð¼Ð° Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ Ð¾Ð´Ð½Ð¾Ð¹ ÑÐ¸Ð½ÑƒÑÐ¾Ð¸Ð´Ð¾Ð¹
    final swell =
        1 + 0.15 * sin(2 * pi * x / layer.swellLength - _phases[2 + i]);
    final breathe = 1 + 0.1 * sin(2 * pi * time / layer.breath + 2.1 * i);
    return amplitude *
        swell *
        breathe *
        sin(2 * pi * x / layer.length - _phases[i]);
  }
}

enum LiquidShapeAnchor { top, side, low }

class LiquidShapeSpot {
  const LiquidShapeSpot(
    this.polygon, {
    required this.anchor,
    required this.x,
    required this.y,
    required this.size,
    this.degrees = 0,
    this.alpha = 0.1,
  });

  final RoundedPolygon polygon;
  final LiquidShapeAnchor anchor;

  // top Ð¸ low: Ð´Ð¾Ð»Ñ ÑˆÐ¸Ñ€Ð¸Ð½Ñ‹; side: dp Ð¾Ñ‚ Ð´Ð°Ð»ÑŒÐ½ÐµÐ³Ð¾ ÐºÑ€Ð°Ñ
  final double x;

  // top Ð¸ side: dp Ð¾Ñ‚ Ð²ÐµÑ€Ñ…Ð°; low: dp Ð¾Ñ‚ Ð´Ð½Ð°, Ð²Ð¾Ð´Ð° Ð¿Ñ€Ð¸ ÑÐ¸Ð»ÑŒÐ½Ð¾Ð¼ Ñ‚Ñ€Ð°Ñ„Ð¸ÐºÐµ Ð¸Ñ… Ð¿Ð¾Ð´Ñ‚Ð°Ð¿Ð»Ð¸Ð²Ð°ÐµÑ‚
  final double y;
  final double size;
  final double degrees;
  final double alpha;
}

// ÐºÐ½Ð¾Ð¿ÐºÐ° Ð½Ð°Ð´ Ð²Ð¾Ð´Ð¾Ð¹: Ð¿Ð¾ Ñ†ÐµÐ½Ñ‚Ñ€Ñƒ ÑˆÐ°Ð¿ÐºÐ¸, Ð²ÐµÑ€Ñ…Ð¾Ð¼ Ð½Ð° shapesTop
class LiquidMirror {
  const LiquidMirror({
    required this.color,
    required this.size,
    required this.corner,
  });

  final Color color;
  final double size;
  final double corner;

  @override
  bool operator ==(Object other) =>
      other is LiquidMirror &&
      other.color == color &&
      other.size == size &&
      other.corner == corner;

  @override
  int get hashCode => Object.hash(color, size, corner);
}

class LiquidWave extends StatefulWidget {
  const LiquidWave({
    super.key,
    required this.clock,
    required this.phase,
    required this.levels,
    required this.load,
    required this.color,
    this.fade = false,
    this.shapePresets = const [],
    this.liveShapes = const [],
    this.shapeColor = Colors.transparent,
    this.lowZoneFree = true,
    this.shapesTop = 0,
    this.splashFromEnd,
    this.overhang = 0,
    this.mirror,
  });

  // Ñ‚Ð¸ÐºÐ°ÐµÑ‚, Ð¿Ð¾ÐºÐ° ÑˆÐ°Ð¿ÐºÐ° Ð°Ð½Ð¸Ð¼Ð¸Ñ€ÑƒÐµÑ‚ÑÑ: Ð²Ð¾Ð»Ð½Ð° ÑÑ‚Ð¾Ð¸Ñ‚ Ð²Ð¼ÐµÑÑ‚Ðµ Ñ Ð½ÐµÐ¹
  final PacedClock clock;
  final LiquidPhase phase;
  final LiquidLevels levels;
  final double load;
  final Color color;

  // ÑƒÑ…Ð¾Ð´Ð¸Ñ‚ Ð² Ð¿Ñ€Ð¾Ð·Ñ€Ð°Ñ‡Ð½Ð¾ÑÑ‚ÑŒ Ðº Ð½Ð¸Ð·Ñƒ, Ñ‡Ñ‚Ð¾Ð±Ñ‹ Ð¿Ð¾Ð´ ÑˆÐ°Ð¿ÐºÐ¾Ð¹ Ð½Ðµ Ð±Ñ‹Ð»Ð¾ ÐºÑ€Ð°Ñ
  final bool fade;

  final List<List<LiquidShapeSpot>> shapePresets;

  // ÑÑ‚Ð¾ÑÑ‚ Ð½Ð° ÑÐ²Ð¾Ð¸Ñ… Ð¼ÐµÑÑ‚Ð°Ñ…, Ð½Ð¾ Ð¿Ð»Ð°Ð²Ð°ÑŽÑ‚ Ð¸ Ð¿ÐµÑ€ÐµÑ‚ÐµÐºÐ°ÑŽÑ‚ ÐºÐ°Ð¶Ð´Ð°Ñ Ð² Ñ„Ð¾Ñ€Ð¼Ñƒ ÑÐ¾ÑÐµÐ´ÐºÐ¸
  final List<LiquidShapeSpot> liveShapes;
  final Color shapeColor;

  // Ñ„Ð¸Ð³ÑƒÑ€Ñ‹ Ñƒ Ð²Ð¾Ð´Ñ‹ Ð¿Ñ€ÑÑ‡ÑƒÑ‚ÑÑ, ÐºÐ¾Ð³Ð´Ð° Ð½Ð°Ð´ Ð½ÐµÐ¹ ÑÑ‚Ñ€Ð¾ÐºÐ° Ð¼ÐµÑ‚Ñ€Ð¸Ðº
  final bool lowZoneFree;

  // ÑÐ´Ð²Ð¸Ð³ top Ð¸ side Ð²Ð½Ð¸Ð·: Ð² Ð›ÐµÐ³Ð°ÑÐ¸ Ð½Ð°Ð´ ÐºÐ½Ð¾Ð¿ÐºÐ¾Ð¹ ÐµÑ‰Ñ‘ ÑÑ‚Ð°Ñ‚ÑƒÑ-Ð±Ð°Ñ€
  final double shapesTop;

  // Ñ†ÐµÐ½Ñ‚Ñ€ ÐºÐ½Ð¾Ð¿ÐºÐ¸ Ð² dp Ð¾Ñ‚ Ð´Ð°Ð»ÑŒÐ½ÐµÐ³Ð¾ ÐºÑ€Ð°Ñ, null: Ð¿Ð¾ÑÐµÑ€ÐµÐ´Ð¸Ð½Ðµ
  final double? splashFromEnd;

  // ÑÐºÐ¾Ð»ÑŒÐºÐ¾ ÑÐ»Ð¾Ñ ÑÐ²Ð¸ÑÐ°ÐµÑ‚ Ð½Ð¸Ð¶Ðµ ÑˆÐ°Ð¿ÐºÐ¸: ÑƒÑ€Ð¾Ð²Ð½Ð¸ ÑÑ‡Ð¸Ñ‚Ð°ÑŽÑ‚ÑÑ Ð¾Ñ‚ ÐµÑ‘ Ð½Ð¸Ð·Ð°, Ð° Ð²Ð¾Ð´Ð° Ð³Ð°ÑÐ½ÐµÑ‚ Ð´Ð¾ ÐºÐ¾Ð½Ñ†Ð° ÑÐ»Ð¾Ñ
  final double overhang;

  final LiquidMirror? mirror;

  static ui.FragmentProgram? _reflection;
  static Future<void>? _loading;

  static Future<void> loadShaders() => _loading ??= _load();

  static Future<void> _load() async {
    try {
      _reflection = await loadKequiShader('shaders/reflection.frag');
    } catch (e) {
      KequiLog.warn('Reflection shader not loaded', error: e);
    }
  }

  static const presetEvery = Duration(seconds: 30);
  static const presetChange = Duration(milliseconds: 1400);

  @override
  State<LiquidWave> createState() => LiquidWaveState();
}

class LiquidWaveState extends State<LiquidWave>
    with SingleTickerProviderStateMixin {
  final sim = LiquidWaveSim();
  final _tick = ValueNotifier<int>(0);
  final _morphs = <LiquidShapeSpot, Morph>{};
  final _wholeShapes = <(LiquidShapeSpot, bool), Path>{};
  final ui.FragmentShader? _mirror = LiquidWave._reflection?.fragmentShader();
  final _paths = <LiquidShapeSpot, Path>{};
  // ÑÐ²Ð¾Ð¹ Ð½Ð° ÐºÐ°Ð¶Ð´Ñ‹Ð¹ ÑÐ»Ð¾Ð¹: Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸Ñ ÑˆÐµÐ¹Ð´ÐµÑ€Ð° Ð¼ÐµÐ½ÑÑŽÑ‚ÑÑ Ð¿ÐµÑ€ÐµÐ´ ÐºÐ°Ð¶Ð´Ñ‹Ð¼ Ñ€Ð¸ÑÐ¾Ð²Ð°Ð½Ð¸ÐµÐ¼
  final _fades = [SmoothFade.newFadeShader(), SmoothFade.newFadeShader()];
  Duration? _lastElapsed;
  Timer? _timer;
  ValueListenable<TickerModeData>? _tickerMode;
  var _from = 0;
  var _to = 1;

  // Ñ‡Ð°ÑÑ‹ ÑˆÐ°Ð¿ÐºÐ¸ Ð²ÑÑ‚Ð°ÑŽÑ‚ Ñ‡ÐµÑ€ÐµÐ· 2 Ñ Ð¿Ð¾ÑÐ»Ðµ Ð¾Ñ‚ÐºÐ»ÑŽÑ‡ÐµÐ½Ð¸Ñ: Ñ„Ð¸Ð³ÑƒÑ€ÐºÐ¸ Ðº ÑÑ‚Ð¾Ð¼Ñƒ Ð²Ñ€ÐµÐ¼ÐµÐ½Ð¸ ÑƒÐ¶Ðµ Ð·Ð°Ð¼ÐµÐ´Ð»Ð¸Ð»Ð¸ÑÑŒ,
  // Ð° Ð½Ðµ Ð¾Ð±Ñ€Ñ‹Ð²Ð°ÑŽÑ‚ÑÑ Ð½Ð° Ð¿Ð¾Ð»Ð½Ð¾Ð¼ Ñ…Ð¾Ð´Ñƒ
  double _shapeTime = 0;
  late double _life = widget.phase == LiquidPhase.idle ? 0 : 1;

  // Ñ„Ð¸Ð³ÑƒÑ€Ñ‹ Ñƒ Ð²Ð¾Ð´Ñ‹ Ñ‚Ð¾Ð½ÑƒÑ‚ Ð¿Ð¾Ð´ ÑÑ‚Ñ€Ð¾ÐºÐ¾Ð¹ Ð¼ÐµÑ‚Ñ€Ð¸Ðº Ð¸ Ð²ÑÐ¿Ð»Ñ‹Ð²Ð°ÑŽÑ‚, Ð° Ð½Ðµ Ð¿Ñ€Ð¾Ð¿Ð°Ð´Ð°ÑŽÑ‚
  late double _low = widget.lowZoneFree ? 1 : 0;

  late final AnimationController _change = AnimationController(
    vsync: this,
    duration: LiquidWave.presetChange,
  );

  @visibleForTesting
  int get shownPreset => _change.value >= 0.5 ? _to : _from;

  @visibleForTesting
  double get shapeLife => _life;

  @visibleForTesting
  double get lowShown => _low;

  bool get _tickersEnabled => _tickerMode?.value.enabled ?? true;

  @override
  void initState() {
    super.initState();
    sim.snap(widget.phase, widget.levels, widget.load);
    widget.clock.addListener(_onTick);
  }

  void _followTickerMode() {
    final notifier = TickerMode.getValuesNotifier(context);
    if (notifier != _tickerMode) {
      _tickerMode?.removeListener(_syncPresetsTimer);
      _tickerMode = notifier..addListener(_syncPresetsTimer);
    }
    _syncPresetsTimer();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _followTickerMode();
  }

  @override
  void activate() {
    super.activate();
    _followTickerMode();
  }

  @override
  void didUpdateWidget(LiquidWave oldWidget) {
    super.didUpdateWidget(oldWidget);
    final old = oldWidget;
    if (old.clock != widget.clock) {
      old.clock.removeListener(_onTick);
      widget.clock.addListener(_onTick);
      _lastElapsed = null;
    }
    if (old.shapePresets.length != widget.shapePresets.length) {
      _from = 0;
      _to = widget.shapePresets.length > 1 ? 1 : 0;
      _change.value = 0;
      _timer?.cancel();
      _timer = null;
      _syncPresetsTimer();
    }
  }

  @override
  void dispose() {
    widget.clock.removeListener(_onTick);
    _tickerMode?.removeListener(_syncPresetsTimer);
    _timer?.cancel();
    _change.dispose();
    _tick.dispose();
    for (final fade in _fades) {
      fade?.dispose();
    }
    _mirror?.dispose();
    super.dispose();
  }

  void _syncPresetsTimer() {
    if (widget.shapePresets.length < 2 || !_tickersEnabled) {
      _timer?.cancel();
      _timer = null;
      return;
    }
    _timer ??= Timer.periodic(LiquidWave.presetEvery, (_) => _nextPreset());
  }

  void _nextPreset() {
    // Ð·Ð° Ð´Ñ€ÑƒÐ³Ð¾Ð¹ Ð²ÐºÐ»Ð°Ð´ÐºÐ¾Ð¹ Ð½Ðµ Ð»Ð¸ÑÑ‚Ð°ÐµÐ¼: Ð²ÐµÑ€Ð½Ñ‘ÑˆÑŒÑÑ, Ð° Ð½Ð°Ð±Ð¾Ñ€Ñ‹ Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‡ÐµÐ½Ñ‹
    if (!mounted || !_tickersEnabled) return;
    if (_change.isAnimating) return;
    if (_change.isCompleted) {
      setState(() {
        _from = _to;
        _to = (_to + 1) % widget.shapePresets.length;
      });
    }
    if (MediaQuery.disableAnimationsOf(context)) {
      _change.value = 1;
    } else {
      _change.forward(from: 0);
    }
  }

  void _onTick() {
    final elapsed = widget.clock.lastElapsedDuration;
    final last = _lastElapsed;
    _lastElapsed = elapsed;
    // ÐºÐ¾Ð½Ñ‚Ñ€Ð¾Ð»Ð»ÐµÑ€ Ð¿ÐµÑ€ÐµÐ·Ð°Ð¿ÑƒÑÐºÐ°Ð»ÑÑ: Ð²Ñ€ÐµÐ¼Ñ Ð¿Ð¾ÑˆÐ»Ð¾ Ñ Ð½ÑƒÐ»Ñ, Ð±ÐµÑ€Ñ‘Ð¼ Ð¾Ð´Ð¸Ð½ ÐºÐ°Ð´Ñ€
    final dt = elapsed != null && last != null && elapsed > last
        ? (elapsed - last).inMicroseconds / Duration.microsecondsPerSecond
        : 1 / 60;
    sim.step(dt, widget.phase, widget.levels, widget.load);
    final d = dt.clamp(0.0, 0.1);
    _life = LiquidWaveSim._ease(
      _life,
      widget.phase == LiquidPhase.idle ? 0 : 1,
      d,
      0.4,
    );
    _shapeTime += d * _life;
    _low = LiquidWaveSim._ease(_low, widget.lowZoneFree ? 1 : 0, d, 0.15);
    _tick.value++;
  }

  // Ñ„Ð¾Ñ€Ð¼Ð° Ð´ÐµÑ€Ð¶Ð¸Ñ‚ÑÑ Ð¸ Ð¿ÐµÑ€ÐµÑ‚ÐµÐºÐ°ÐµÑ‚ Ð² ÑÐ¾ÑÐµÐ´Ð½ÑŽÑŽ Ð·Ð° ÑÐµÐºÑƒÐ½Ð´Ñƒ: Ð½ÐµÐ¿Ñ€ÐµÑ€Ñ‹Ð²Ð½Ð¾Ðµ Ð¿ÐµÑ€ÐµÑ‚ÐµÐºÐ°Ð½Ð¸Ðµ Ð²Ñ‹Ð³Ð»ÑÐ´ÐµÐ»Ð¾ ÐºÐ°ÑˆÐµÐ¹
  @visibleForTesting
  static double morphAt(double time, int i) {
    const hold = 4.0;
    const morph = 1.0;
    final x = (time + i * 2.3) % (2 * (hold + morph));
    double ease(double v) => Curves.easeInOutCubic.transform(v.clamp(0.0, 1.0));
    if (x < morph) return ease(x / morph);
    if (x < morph + hold) return 1;
    if (x < 2 * morph + hold) return 1 - ease((x - morph - hold) / morph);
    return 0;
  }

  Path _pathFor(LiquidShapeSpot spot) => _paths.putIfAbsent(
    spot,
    () => RoundedPolygonBorder(polygon: spot.polygon).getOuterPath(
      Rect.fromCenter(center: Offset.zero, width: spot.size, height: spot.size),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return LayoutBuilder(
      builder: (context, constraints) {
        final fromEnd = widget.splashFromEnd;
        final w = constraints.maxWidth;
        final at = fromEnd == null || !w.isFinite || w <= 0
            ? 0.5
            : (1 - fromEnd / w).clamp(0.0, 1.0);
        sim.splashAt = rtl ? 1 - at : at;
        return RepaintBoundary(
          child: CustomPaint(
            painter: _LiquidPainter(
              state: this,
              repaint: Listenable.merge([_tick, _change]),
              color: widget.color,
              shapeColor: widget.shapeColor,
              mirror: widget.mirror,
              fade: widget.fade,
              shapesTop: widget.shapesTop,
              rtl: rtl,
              devicePixelRatio:
                  MediaQuery.maybeDevicePixelRatioOf(context) ?? 1,
            ),
          ),
        );
      },
    );
  }
}

class _LiquidPainter extends CustomPainter {
  _LiquidPainter({
    required this.state,
    required Listenable repaint,
    required this.color,
    required this.shapeColor,
    required this.mirror,
    required this.fade,
    required this.shapesTop,
    required this.rtl,
    required this.devicePixelRatio,
  }) : super(repaint: repaint);

  final LiquidWaveState state;
  final Color color;
  final Color shapeColor;
  final LiquidMirror? mirror;
  final bool fade;
  final double shapesTop;
  final bool rtl;
  final double devicePixelRatio;

  @override
  void paint(Canvas canvas, Size size) {
    if (!size.width.isFinite ||
        !size.height.isFinite ||
        size.width <= 0 ||
        size.height <= state.widget.overhang) {
      return;
    }
    final sim = state.sim;
    final w = size.width;
    final h = size.height - state.widget.overhang;
    final levels = state.widget.levels;
    final base = h - (levels.inDp ? sim.level : sim.level * h);

    _liveShapes(canvas, size);
    final presets = state.widget.shapePresets;
    if (presets.isNotEmpty) {
      final t = Curves.easeInOut.transform(state._change.value);
      for (final (preset, fadeIn) in [(state._from, 1 - t), (state._to, t)]) {
        if (fadeIn <= 0 || preset >= presets.length) continue;
        for (final spot in presets[preset]) {
          _drawSpot(canvas, spot, fadeIn, w, h);
        }
      }
    }

    _wave(canvas, size, base, back: true, alpha: sim.alpha * 0.55, lift: 7);
    _wave(canvas, size, base, back: false, alpha: sim.alpha, lift: 0);
    _reflection(canvas, size, base);
  }

  void _liveShapes(Canvas canvas, Size size) {
    final spots = state.widget.liveShapes;
    final t = state._shapeTime;
    final w = size.width;
    final h = size.height - state.widget.overhang;
    for (var i = 0; i < spots.length; i++) {
      final spot = spots[i];
      final next = spots[(i + 1) % spots.length];
      final morph = state._morphs.putIfAbsent(
        spot,
        () => Morph(spot.polygon, next.polygon),
      );
      // Ð½Ð° Ð¾ÑÑ‚Ð°Ð½Ð¾Ð²ÐºÐµ Ð´Ð¾Ñ…Ð¾Ð´Ð¸Ñ‚ Ð´Ð¾ Ñ†ÐµÐ»Ð¾Ð¹ Ñ„Ð¾Ñ€Ð¼Ñ‹, Ð° Ð½Ðµ Ð·Ð°Ð¼Ð¸Ñ€Ð°ÐµÑ‚ Ð½Ð° Ð¿Ð¾Ð»Ð¿ÑƒÑ‚Ð¸
      final p = LiquidWaveState.morphAt(t, i);
      final whole = p.roundToDouble();
      final progress = whole + (p - whole) * state._life;
      final (double dx, double dy) = switch (spot.anchor) {
        LiquidShapeAnchor.top => (w * spot.x, shapesTop + spot.y),
        LiquidShapeAnchor.side => (w - spot.x, shapesTop + spot.y),
        LiquidShapeAnchor.low => (w * spot.x, h - spot.y),
      };
      final sunk = _sunk(spot);
      if (sunk > 0.99) continue;
      final x = (rtl ? w - dx : dx) + sin(t * 0.25 + i * 1.7) * 10;
      final y = dy + cos(t * 0.21 + i) * 7 + sunk * _sinkDepth;
      final s = spot.size * 1.15;
      Path shape() => morph
          .toPath(progress: progress)
          .transform(
            (Matrix4.identity()
                  ..translateByDouble(-s / 2, -s / 2, 0, 1)
                  ..scaleByDouble(s, s, 1, 1))
                .storage,
          );
      // Ñ†ÐµÐ»ÑƒÑŽ Ñ„Ð¾Ñ€Ð¼Ñƒ Ñ„Ð¸Ð³ÑƒÑ€ÐºÐ° Ð´ÐµÑ€Ð¶Ð¸Ñ‚ 4 Ñ Ð¸Ð· 5: ÐºÐ¾Ð½Ñ‚ÑƒÑ€ Ð½Ð° ÐºÐ°Ð¶Ð´Ñ‹Ð¹ ÐºÐ°Ð´Ñ€ ÑÑ‚Ð¾Ð¸Ð» ~9% ÑÐ´Ñ€Ð° Pixel 6a
      final path = progress == 0 || progress == 1
          ? state._wholeShapes.putIfAbsent((spot, progress == 1), shape)
          : shape();
      canvas
        ..save()
        ..translate(x, y)
        ..rotate((spot.degrees + t * 9 * (i.isEven ? 1 : -1)) * pi / 180)
        ..drawPath(
          path,
          Paint()
            ..color = shapeColor.withValues(
              alpha: spot.alpha * 1.3 * (1 - sunk),
            ),
        )
        ..restore();
    }
  }

  static const _sinkDepth = 18.0;

  double _sunk(LiquidShapeSpot spot) =>
      spot.anchor == LiquidShapeAnchor.low ? 1 - state._low : 0;

  void _reflection(Canvas canvas, Size size, double base) {
    final mirror = this.mirror;
    final shader = state._mirror;
    if (mirror == null || shader == null) return;
    final w = size.width;
    final h = size.height;
    final sim = state.sim;
    final headerBottom = h - state.widget.overhang;
    final inDp = state.widget.levels.inDp;
    double surface(double x) {
      final level = sim.levelAt(x / w);
      return headerBottom -
          (inDp ? level : level * headerBottom) -
          sim.displacement(x);
    }

    final water = Path()..moveTo(0, h);
    for (double x = 0; x < w; x += 4) {
      water.lineTo(x, surface(x));
    }
    water
      ..lineTo(w, surface(w))
      ..lineTo(w, h)
      ..close();
    var i = 0;
    for (final v in [
      w,
      h,
      sim.time,
      w / 2,
      shapesTop,
      mirror.size / 2,
      mirror.corner,
      base,
      mirror.size * 0.85,
      0.8 + 0.5 * sim.amplitude,
      mirror.color.r,
      mirror.color.g,
      mirror.color.b,
      0.55 * mirror.color.a,
    ]) {
      shader.setFloat(i++, v);
    }
    canvas
      ..save()
      ..clipPath(water)
      ..drawRect(Offset.zero & size, Paint()..shader = shader)
      ..restore();
  }

  void _drawSpot(
    Canvas canvas,
    LiquidShapeSpot spot,
    double fadeIn,
    double w,
    double h,
  ) {
    final (double dx, double dy) = switch (spot.anchor) {
      LiquidShapeAnchor.top => (w * spot.x, shapesTop + spot.y),
      LiquidShapeAnchor.side => (w - spot.x, shapesTop + spot.y),
      LiquidShapeAnchor.low => (w * spot.x, h - spot.y),
    };
    final sunk = _sunk(spot);
    if (sunk > 0.99) return;
    final x = rtl ? w - dx : dx;
    canvas
      ..save()
      ..translate(x, dy + sunk * _sinkDepth)
      ..rotate(spot.degrees * pi / 180);
    canvas.drawPath(
      state._pathFor(spot),
      Paint()
        ..color = shapeColor.withValues(
          alpha: spot.alpha * fadeIn * (1 - sunk),
        ),
    );
    canvas.restore();
  }

  void _wave(
    Canvas canvas,
    Size size,
    double base, {
    required bool back,
    required double alpha,
    required double lift,
  }) {
    final sim = state.sim;
    final w = size.width;
    final h = size.height;
    final headerBottom = h - state.widget.overhang;
    if (alpha <= 0.001 || base >= h) return;
    final inDp = state.widget.levels.inDp;
    double surface(double x) {
      final level = sim.levelAt(x / w);
      return headerBottom -
          (inDp ? level : level * headerBottom) -
          lift -
          sim.displacement(x, back: back);
    }

    final path = Path()..moveTo(0, h);
    for (double x = 0; x < w; x += 4) {
      path.lineTo(x, surface(x));
    }
    path
      ..lineTo(w, surface(w))
      ..lineTo(w, h)
      ..close();
    final paint = Paint();
    if (fade) {
      paint.shader = SmoothFade.shader(
        state._fades[back ? 0 : 1],
        Rect.fromLTRB(0, base - lift - sim.amplitude * 1.5, w, h),
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        color: color,
        curve: FadeCurve.settle(alpha, 0),
        devicePixelRatio: devicePixelRatio,
      );
    } else {
      paint.color = color.withValues(alpha: alpha);
    }
    canvas.drawPath(path, paint);
  }

  @override
  bool shouldRepaint(_LiquidPainter old) =>
      old.color != color ||
      old.shapeColor != shapeColor ||
      old.mirror != mirror ||
      old.fade != fade ||
      old.shapesTop != shapesTop ||
      old.rtl != rtl ||
      old.devicePixelRatio != devicePixelRatio ||
      old.state != state;
}

// Ð½Ð°Ð±Ð¾Ñ€Ñ‹ Ñ„Ð¸Ð³ÑƒÑ€ Ð¿Ð°Ð½ÐµÐ»Ð¸ Ð¼ÐµÐ½ÑÑŽÑ‚ÑÑ Ñ€Ð°Ð· Ð² Ð¿Ð¾Ð»Ð¼Ð¸Ð½ÑƒÑ‚Ñ‹; top Ð¸ side Ð¶Ð¸Ð²ÑƒÑ‚ Ð²Ð¾ÐºÑ€ÑƒÐ³ ÐºÐ½Ð¾Ð¿ÐºÐ¸, low Ñƒ Ð²Ð¾Ð´Ñ‹,
// Ð¿Ð¾ Ð¿ÑÑ‚ÑŒ, Ñƒ Ð²Ð¾Ð´Ñ‹ Ð¿Ð¾ Ð´Ð²Ðµ, Ñ Ð¼ÐµÑ‚Ñ€Ð¸ÐºÐ°Ð¼Ð¸ Ð¾ÑÑ‚Ð°Ñ‘Ñ‚ÑÑ Ñ‚Ñ€Ð¸
final panelLiquidShapes = [
  [
    LiquidShapeSpot(
      MaterialShapes.sunny,
      anchor: LiquidShapeAnchor.top,
      x: 0.40,
      y: 14,
      size: 26,
      degrees: 17,
    ),
    LiquidShapeSpot(
      MaterialShapes.flower,
      anchor: LiquidShapeAnchor.top,
      x: 0.08,
      y: 16,
      size: 22,
      degrees: -11,
    ),
    LiquidShapeSpot(
      MaterialShapes.clover4Leaf,
      anchor: LiquidShapeAnchor.side,
      x: 16,
      y: 52,
      size: 16,
      degrees: 29,
    ),
    LiquidShapeSpot(
      MaterialShapes.cookie7Sided,
      anchor: LiquidShapeAnchor.low,
      x: 0.50,
      y: 56,
      size: 20,
      degrees: 15,
    ),
    LiquidShapeSpot(
      MaterialShapes.gem,
      anchor: LiquidShapeAnchor.low,
      x: 0.30,
      y: 62,
      size: 14,
      degrees: 24,
    ),
  ],
  [
    LiquidShapeSpot(
      MaterialShapes.cookie9Sided,
      anchor: LiquidShapeAnchor.top,
      x: 0.30,
      y: 14,
      size: 24,
      degrees: 10,
    ),
    LiquidShapeSpot(
      MaterialShapes.gem,
      anchor: LiquidShapeAnchor.top,
      x: 0.56,
      y: 18,
      size: 16,
      degrees: 20,
    ),
    LiquidShapeSpot(
      MaterialShapes.softBurst,
      anchor: LiquidShapeAnchor.side,
      x: 16,
      y: 118,
      size: 18,
    ),
    LiquidShapeSpot(
      MaterialShapes.puffy,
      anchor: LiquidShapeAnchor.low,
      x: 0.42,
      y: 56,
      size: 24,
      degrees: -15,
    ),
    LiquidShapeSpot(
      MaterialShapes.clover4Leaf,
      anchor: LiquidShapeAnchor.low,
      x: 0.22,
      y: 60,
      size: 14,
      degrees: -20,
    ),
  ],
  [
    LiquidShapeSpot(
      MaterialShapes.flower,
      anchor: LiquidShapeAnchor.top,
      x: 0.20,
      y: 15,
      size: 24,
    ),
    LiquidShapeSpot(
      MaterialShapes.clover4Leaf,
      anchor: LiquidShapeAnchor.top,
      x: 0.52,
      y: 13,
      size: 18,
      degrees: 35,
    ),
    LiquidShapeSpot(
      MaterialShapes.pill,
      anchor: LiquidShapeAnchor.side,
      x: 16,
      y: 86,
      size: 18,
      degrees: 46,
    ),
    LiquidShapeSpot(
      MaterialShapes.sunny,
      anchor: LiquidShapeAnchor.low,
      x: 0.56,
      y: 56,
      size: 22,
      degrees: -10,
    ),
    LiquidShapeSpot(
      MaterialShapes.cookie9Sided,
      anchor: LiquidShapeAnchor.low,
      x: 0.36,
      y: 62,
      size: 15,
      degrees: 8,
    ),
  ],
];

// Ð›ÐµÐ³Ð°ÑÐ¸: Ð¿Ð¾ Ð±Ð¾ÐºÐ°Ð¼ Ð¾Ñ‚ ÐºÐ½Ð¾Ð¿ÐºÐ¸ Ð² Ñ†ÐµÐ½Ñ‚Ñ€Ðµ, Ñ‚Ñ€Ð¸ Ñ Ð¾Ð´Ð½Ð¾Ð¹ ÑÑ‚Ð¾Ñ€Ð¾Ð½Ñ‹ Ð¸ Ð´Ð²Ðµ Ñ Ð´Ñ€ÑƒÐ³Ð¾Ð¹
final legacyLiquidShapes = [
  LiquidShapeSpot(
    MaterialShapes.sunny,
    anchor: LiquidShapeAnchor.top,
    x: 0.14,
    y: 8,
    size: 26,
    degrees: 17,
  ),
  LiquidShapeSpot(
    MaterialShapes.clover4Leaf,
    anchor: LiquidShapeAnchor.top,
    x: 0.27,
    y: 66,
    size: 16,
    degrees: 29,
  ),
  LiquidShapeSpot(
    MaterialShapes.puffy,
    anchor: LiquidShapeAnchor.top,
    x: 0.10,
    y: 116,
    size: 22,
    degrees: -15,
  ),
  LiquidShapeSpot(
    MaterialShapes.flower,
    anchor: LiquidShapeAnchor.top,
    x: 0.84,
    y: 28,
    size: 24,
    degrees: -11,
  ),
  LiquidShapeSpot(
    MaterialShapes.cookie7Sided,
    anchor: LiquidShapeAnchor.top,
    x: 0.76,
    y: 106,
    size: 18,
    degrees: 15,
  ),
];
