import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'kequi_platform.dart';
import 'shader_asset.dart';

// ÐºÐ°Ð¿Ð»Ñ, ÐºÐ¾Ñ‚Ð¾Ñ€Ð°Ñ Ð²Ñ‹Ñ‚ÐµÐºÐ°ÐµÑ‚ Ð¸Ð· Ð¾Ð´Ð½Ð¾Ð¹ Ð¿Ð»Ð°ÑˆÐºÐ¸ Ð¸ Ñ€Ð°Ð·Ð´ÑƒÐ²Ð°ÐµÑ‚ÑÑ Ð² Ð´Ñ€ÑƒÐ³ÑƒÑŽ
class LiquidBud {
  static ui.FragmentProgram? _program;
  static Future<void>? _loading;

  static Future<void> load() => _loading ??= _load();

  static Future<void> _load() async {
    try {
      _program = await loadKequiShader('shaders/liquid_bud.frag');
    } catch (e) {
      KequiLog.warn('Liquid bud shader not loaded', error: e);
    }
  }

  static ui.FragmentShader? newShader() => _program?.fragmentShader();

  // Ð¸ÑÑ‚Ð¾Ñ‡Ð½Ð¸Ðº Ð½Ðµ Ð·Ð°ÐºÑ€Ð°ÑˆÐ¸Ð²Ð°ÐµÑ‚ÑÑ: Ð¿Ð¾Ð´ Ð½Ð¸Ð¼ Ð½Ð°ÑÑ‚Ð¾ÑÑ‰Ð°Ñ Ð¿Ð»Ð°ÑˆÐºÐ°, Ð²Ð¸Ð´Ð½Ñ‹ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿ÐµÑ€ÐµÐ¼Ñ‹Ñ‡ÐºÐ° Ð¸ ÐºÐ°Ð¿Ð»Ñ
  static void paint(
    Canvas canvas,
    ui.FragmentShader shader, {
    required double devicePixelRatio,
    required Rect source,
    required double sourceRadius,
    required Rect bud,
    required double budRadius,
    required double goo,
    required Color sourceColor,
    required Color budColor,
  }) {
    var i = 0;
    void put(double v) => shader.setFloat(i++, v);
    void rect(Rect r) {
      put(r.left);
      put(r.top);
      put(r.right);
      put(r.bottom);
    }

    void color(Color c) {
      put(c.r);
      put(c.g);
      put(c.b);
      put(c.a);
    }

    final bounds = source.expandToInclude(bud).inflate(goo + 2);
    put(bounds.width);
    put(bounds.height);
    put(devicePixelRatio);
    rect(source);
    put(sourceRadius);
    rect(bud);
    put(budRadius);
    put(goo);
    color(sourceColor);
    color(budColor);
    canvas.drawRect(bounds, Paint()..shader = shader);
  }
}
