library;

import 'dart:math';

import 'package:material_ui/material_ui.dart';

import 'bidi.dart';
import 'expressive.dart';
import 'halloween/seasonal_icons.dart';

class StatLine {
  final IconData icon;

  final String label;

  final String value;

  final String template;

  const StatLine({
    required this.icon,
    required this.label,
    required this.value,
    required this.template,
  });
}

class StatMetric {
  final String tag;

  final String label;

  final List<StatLine> lines;

  StatMetric({
    required IconData icon,
    required String label,
    required String value,
    required String template,
  }) : tag = '',
       label = label,
       lines = [
         StatLine(icon: icon, label: label, value: value, template: template),
       ];

  const StatMetric.channel({
    required this.tag,
    required this.label,
    required this.lines,
  });
}

typedef _CellWidths = ({double tag, double slot});

class StatStrip extends StatelessWidget {
  final List<StatMetric> metrics;

  // Ð²Ð¾ Ð²ÑÑŽ ÑˆÐ¸Ñ€Ð¸Ð½Ñƒ: ÑÑ‡ÐµÐ¹ÐºÐ¸ Ð´ÐµÐ»ÑÑ‚ ÐµÑ‘ Ð¿Ð¾Ñ€Ð¾Ð²Ð½Ñƒ, Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸Ðµ Ð¿Ñ€Ð¸Ð¶Ð°Ñ‚Ð¾ Ðº Ð·Ð½Ð°Ñ‡ÐºÑƒ, Ð° Ð½Ðµ ÑÑ‚Ð¾Ð¸Ñ‚
  // Ð¿Ð¾ÑÐµÑ€ÐµÐ´Ð¸Ð½Ðµ Ð¼ÐµÑÑ‚Ð° Ð¿Ð¾Ð´ ÑÐ°Ð¼Ð¾Ðµ Ð´Ð»Ð¸Ð½Ð½Ð¾Ðµ Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸Ðµ
  final bool fill;

  const StatStrip({super.key, required this.metrics, this.fill = false});

  static const double _cellPadding = ExpressiveSpacing.medium;
  static const double _gap = 6;

  static const double _divider = 1;

  @override
  Widget build(BuildContext context) {
    if (metrics.isEmpty) return const SizedBox.shrink();
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    return LayoutBuilder(
      builder: (context, constraints) {
        // Ð·Ð°Ð¼ÐµÑ€Ñ‹ Ñ‚ÐµÐºÑÑ‚Ð° Ñ€Ð°Ð· Ð·Ð° Ñ€Ð°ÑÐºÐ»Ð°Ð´ÐºÑƒ: Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸Ñ Ð¼ÐµÐ½ÑÑŽÑ‚ÑÑ ÐºÐ°Ð¶Ð´Ñ‹Ð¹ Ñ‚Ð¸Ðº Ñ‚ÐµÐ»ÐµÐ¼ÐµÑ‚Ñ€Ð¸Ð¸
        final valueStyle = _valueStyle(theme);
        final tagStyle = _tagStyle(theme);
        final widths = [
          for (final m in metrics)
            (
              tag: _tagWidth(context, m, tagStyle),
              slot: _slotWidth(context, m, valueStyle),
            ),
        ];
        final cellWidth = widths.map(_cellWidth).reduce(max);
        final columns = statStripColumns(
          count: metrics.length,
          cellWidth: cellWidth,
          dividerWidth: _divider,
          maxWidth: constraints.maxWidth,
        );

        final rows = <List<int>>[];
        for (var i = 0; i < metrics.length; i += columns) {
          rows.add([
            for (var j = i; j < min(i + columns, metrics.length); j++) j,
          ]);
        }
        final table = Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var r = 0; r < rows.length; r++) ...[
              if (r > 0)
                Divider(
                  height: _divider,
                  thickness: _divider,
                  indent: _cellPadding,
                  endIndent: _cellPadding,
                  color: scheme.outlineVariant,
                ),
              _buildRow(context, rows[r], widths, cellWidth, columns),
            ],
          ],
        );

        return DecoratedBox(
          decoration: BoxDecoration(
            color: scheme.surfaceContainerHigh,
            borderRadius: ExpressiveShape.radius(ExpressiveShape.large),
          ),
          child: fill ? table : IntrinsicWidth(child: table),
        );
      },
    );
  }

  Widget _buildRow(
    BuildContext context,
    List<int> row,
    List<_CellWidths> widths,
    double cellWidth,
    int columns,
  ) {
    final scheme = Theme.of(context).colorScheme;
    Widget cell(int i) => _buildCell(context, metrics[row[i]], widths[row[i]]);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < columns; i++) ...[
          if (i > 0)
            Container(
              width: _divider,
              height: 20,
              color: scheme.outlineVariant,
            ),
          if (fill)
            Expanded(child: i < row.length ? cell(i) : const SizedBox.shrink())
          else
            SizedBox(width: cellWidth, child: i < row.length ? cell(i) : null),
        ],
      ],
    );
  }

  Widget _buildCell(
    BuildContext context,
    StatMetric metric,
    _CellWidths widths,
  ) {
    final theme = Theme.of(context);
    final color = theme.colorScheme.onSurfaceVariant;
    final valueStyle = _valueStyle(theme);
    final tagWidth = widths.tag;
    final slotWidth = widths.slot;

    return Semantics(
      label: metric.label,
      value: metric.lines.length == 1
          ? metric.lines.first.value
          : [
              for (final line in metric.lines) '${line.label} ${line.value}',
            ].join(', '),
      // Ð¸Ð½Ð°Ñ‡Ðµ Ð´Ð»Ñ ÑÐºÑ€Ð¸Ð½Ñ€Ð¸Ð´ÐµÑ€Ð° Ð¿Ð¾Ð´Ð¿Ð¸ÑÑŒ ÑÑ‡ÐµÐ¹ÐºÐ¸ ÑÐ»Ð¸Ð»Ð°ÑÑŒ Ð±Ñ‹ ÑÐ¾ Ð·Ð½Ð°Ñ‡ÐµÐ½Ð¸ÐµÐ¼ Ð² Ð¾Ð´Ð½Ñƒ ÑÑ‚Ñ€Ð¾ÐºÑƒ
      excludeSemantics: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: _cellPadding,
          vertical: 10,
        ),
        child: Row(
          mainAxisAlignment: fill
              ? MainAxisAlignment.start
              : MainAxisAlignment.center,
          children: [
            if (tagWidth > 0) ...[
              SizedBox(
                width: tagWidth,
                child: Text(metric.tag, style: _tagStyle(theme), maxLines: 1),
              ),
              const SizedBox(width: _gap),
            ],
            Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final line in metric.lines)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      SeasonalIcon(
                        line.icon,
                        size: ExpressiveIconSize.inline,
                        color: color,
                      ),
                      const SizedBox(width: _gap),
                      SizedBox(
                        width: slotWidth,
                        child: Text(
                          // Ð² Ñ„Ð°Ñ€ÑÐ¸ Ñ†Ð¸Ñ„Ñ€Ñ‹ Ð¸ Ð»Ð°Ñ‚Ð¸Ð½Ð¸Ñ†Ð° Ð²Ð¾ÐºÑ€ÑƒÐ³ Ð¿Ñ€Ð¾Ð±ÐµÐ»Ð° Ð¿ÐµÑ€ÐµÑÑ‚Ð°Ð²Ð»ÑÑŽÑ‚ÑÑ: MB/s 1.5
                          ltrIsolate(line.value),
                          style: valueStyle,
                          maxLines: 1,
                          textAlign: fill ? TextAlign.start : TextAlign.center,
                        ),
                      ),
                    ],
                  ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  static double _cellWidth(_CellWidths w) =>
      _cellPadding * 2 +
      (w.tag > 0 ? w.tag + _gap : 0) +
      ExpressiveIconSize.inline +
      _gap +
      w.slot;

  static TextStyle? _valueStyle(ThemeData theme) =>
      theme.textTheme.labelMedium?.copyWith(
        color: theme.colorScheme.onSurface,
        fontFeatures: const [FontFeature.tabularFigures()],
      );

  static TextStyle? _tagStyle(ThemeData theme) => theme.textTheme.labelSmall
      ?.copyWith(color: theme.colorScheme.onSurfaceVariant);

  static double _tagWidth(
    BuildContext context,
    StatMetric metric,
    TextStyle? style,
  ) => metric.tag.isEmpty
      ? 0
      : _measureFixed(context, metric.tag, style).ceilToDouble();

  static double _slotWidth(
    BuildContext context,
    StatMetric metric,
    TextStyle? style,
  ) {
    var width = 0.0;
    for (final line in metric.lines) {
      // Ð¾Ð±Ñ€Ð°Ð·ÐµÑ† Ð² Ñ‚Ð¾Ð¹ Ð¶Ðµ Ð¾Ð±Ñ‘Ñ€Ñ‚ÐºÐµ: Ð¸Ð·Ð¾Ð»ÑÑ‚Ð¾Ñ€Ñ‹ Ð´Ð»Ñ Ð´Ð²Ð¸Ð¶ÐºÐ° Ð¾Ð±Ñ‹Ñ‡Ð½Ñ‹Ðµ ÑÐ¸Ð¼Ð²Ð¾Ð»Ñ‹ ÑÐ¾ ÑÐ²Ð¾ÐµÐ¹ ÑˆÐ¸Ñ€Ð¸Ð½Ð¾Ð¹
      width = max(
        width,
        _measureFixed(context, ltrIsolate(line.template), style),
      );
      width = max(width, _measure(context, ltrIsolate(line.value), style));
    }
    return width.ceilToDouble();
  }

  static final _fixedWidths =
      <(String, TextStyle?, TextScaler, TextDirection), double>{};
  static var _watchingFonts = false;

  // Ð¾Ð±Ñ€Ð°Ð·Ñ†Ñ‹ Ð¸ Ð¼ÐµÑ‚ÐºÐ¸ Ð½Ðµ Ð¼ÐµÐ½ÑÑŽÑ‚ÑÑ, Ð° Ð¼ÐµÑ€ÑÑŽÑ‚ÑÑ Ð½Ð° ÐºÐ°Ð¶Ð´Ð¾Ð¼ Ñ‚Ð¸ÐºÐµ, Ð¸ Ð½Ð° A55 Ñ‚Ð°ÐºÐ¾Ð¹ Ð·Ð°Ð¼ÐµÑ€ Ð·Ð°Ð½Ð¸Ð¼Ð°ÐµÑ‚ Ð·Ð°Ð¼ÐµÑ‚Ð½ÑƒÑŽ Ð´Ð¾Ð»ÑŽ ÐºÐ°Ð´Ñ€Ð°
  static double _measureFixed(
    BuildContext context,
    String text,
    TextStyle? style,
  ) {
    if (!_watchingFonts) {
      _watchingFonts = true;
      PaintingBinding.instance.systemFonts.addListener(_fixedWidths.clear);
    }
    if (_fixedWidths.length > 64) _fixedWidths.clear();
    final key = (
      text,
      style,
      MediaQuery.textScalerOf(context),
      Directionality.of(context),
    );
    return _fixedWidths[key] ??= _measure(context, text, style);
  }

  static double _measure(BuildContext context, String text, TextStyle? style) {
    final painter = TextPainter(
      text: TextSpan(text: text, style: style),
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
      maxLines: 1,
    )..layout();
    final width = painter.width;
    painter.dispose();
    return width;
  }
}

int statStripColumns({
  required int count,
  required double cellWidth,
  required double dividerWidth,
  required double maxWidth,
}) {
  if (count <= 1) return 1;
  bool fits(int columns) =>
      columns * cellWidth + (columns - 1) * dividerWidth <= maxWidth;

  for (final columns in <int>{count, (count / 2).ceil(), 2, 1}) {
    if (columns >= 1 && fits(columns)) return columns;
  }
  return 1;
}
