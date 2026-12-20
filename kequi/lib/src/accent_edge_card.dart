import 'package:material_ui/material_ui.dart';

import 'app_theme.dart';

// Ð¿Ð¾Ð»Ð¾ÑÐºÐ° Ñ€ÐµÐ±Ñ‘Ð½ÐºÐ¾Ð¼: Border Ñ Ñ€Ð°Ð·Ð½Ñ‹Ð¼Ð¸ Ñ†Ð²ÐµÑ‚Ð°Ð¼Ð¸ ÑÑ‚Ð¾Ñ€Ð¾Ð½ Ð¸ borderRadius Ð±Ñ€Ð¾ÑÐ°ÐµÑ‚ Ð² paint,
// Ð¸ ÐºÐ°Ñ€Ñ‚Ð¾Ñ‡ÐºÐ° Ð¼Ð¾Ð»Ñ‡Ð° Ð¿Ñ€Ð¾Ð¿Ð°Ð´Ð°ÐµÑ‚
class AccentEdgeCard extends StatelessWidget {
  const AccentEdgeCard({
    super.key,
    required this.edgeColor,
    required this.child,
    this.padding = const EdgeInsets.all(12),
    this.borderRadius = 14,
    this.edgeWidth = 3,
  });

  final Color edgeColor;
  final Widget child;
  final EdgeInsetsGeometry padding;
  final double borderRadius;
  final double edgeWidth;

  @override
  Widget build(BuildContext context) {
    return Container(
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: AppTheme.card(context),
        borderRadius: BorderRadius.circular(borderRadius),
        border: Border.all(color: AppTheme.divider(context)),
      ),
      // Stack: Ð² ListView Ð²Ñ‹ÑÐ¾Ñ‚Ð° Ð½Ðµ Ð¾Ð³Ñ€Ð°Ð½Ð¸Ñ‡ÐµÐ½Ð°, Ð¸ Row ÑÐ¾ stretch Ð¿Ð¾Ð»ÑƒÑ‡Ð¸Ð» Ð±Ñ‹ Ð±ÐµÑÐºÐ¾Ð½ÐµÑ‡Ð½Ð¾ÑÑ‚ÑŒ
      child: Stack(
        children: [
          Padding(
            padding: padding.add(EdgeInsetsDirectional.only(start: edgeWidth)),
            child: child,
          ),
          PositionedDirectional(
            start: 0,
            top: 0,
            bottom: 0,
            width: edgeWidth,
            child: ColoredBox(color: edgeColor),
          ),
        ],
      ),
    );
  }
}
