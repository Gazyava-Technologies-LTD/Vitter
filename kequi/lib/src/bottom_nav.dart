import 'package:material_ui/material_ui.dart';

import 'app_theme.dart';
import 'expressive.dart';
import 'halloween/seasonal_icons.dart';
import 'haptics.dart';

class KequiNavDestination {
  final IconData icon;
  final String label;
  final bool badge;

  const KequiNavDestination({
    required this.icon,
    required this.label,
    this.badge = false,
  });
}

// ÑÐ²Ð¾Ñ Ñ€ÐµÐ°Ð»Ð¸Ð·Ð°Ñ†Ð¸Ñ: Ñƒ NavigationBar Ð²Ð¾ Flutter 3.44 Ð¿Ð¾Ð´Ð¿Ð¸ÑÑŒ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ Ð¿Ð¾Ð´ Ð¸ÐºÐ¾Ð½ÐºÐ¾Ð¹;
// Ð°Ð½Ð¸Ð¼Ð°Ñ†Ð¸Ñ Ð·Ð´ÐµÑÑŒ, Ð° Ð½Ðµ Ð² Ð¿ÑƒÐ½ÐºÑ‚Ð°Ñ…, Ð¿Ð¾Ñ‚Ð¾Ð¼Ñƒ Ñ‡Ñ‚Ð¾ Ð´Ð¾Ð»Ñ Ñ€ÑÐ´Ð° ÑÑ‡Ð¸Ñ‚Ð°ÐµÑ‚ÑÑ Ð¸Ð· Ñ‚Ð¾Ð¹ Ð¶Ðµ Ð²ÐµÐ»Ð¸Ñ‡Ð¸Ð½Ñ‹, Ñ‡Ñ‚Ð¾ Ð¾Ñ‚ÑÑ‚ÑƒÐ¿Ñ‹
class KequiBottomNav extends StatefulWidget {
  final int index;
  final List<KequiNavDestination> destinations;
  final void Function(int) onTap;

  const KequiBottomNav({
    super.key,
    required this.index,
    required this.destinations,
    required this.onTap,
  }) : assert(destinations.length > 0);

  @override
  State<KequiBottomNav> createState() => _KequiBottomNavState();
}

class _KequiBottomNavState extends State<KequiBottomNav>
    with TickerProviderStateMixin {
  // unbounded: Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ð° Ð´Ð¾Ð»Ð¶Ð½Ð° Ð¿ÐµÑ€ÐµÐ»ÐµÑ‚Ð°Ñ‚ÑŒ Ð·Ð° Ñ†ÐµÐ»ÑŒ
  late List<AnimationController> _ctrls = _createCtrls(
    widget.destinations.length,
  );

  List<AnimationController> _createCtrls(int count) => List.generate(
    count,
    (i) => AnimationController.unbounded(
      vsync: this,
      value: widget.index == i ? 1 : 0,
    ),
  );

  @override
  void didUpdateWidget(KequiBottomNav old) {
    super.didUpdateWidget(old);
    if (old.destinations.length != widget.destinations.length) {
      for (final c in _ctrls) {
        c.dispose();
      }
      _ctrls = _createCtrls(widget.destinations.length);
      return;
    }
    if (old.index == widget.index) return;
    for (var i = 0; i < _ctrls.length; i++) {
      ExpressiveMotion.springTo(
        _ctrls[i],
        widget.index == i ? 1 : 0,
        spring: ExpressiveMotion.spatialFast,
      );
    }
  }

  @override
  void dispose() {
    for (final c in _ctrls) {
      c.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final items = widget.destinations;

    return Container(
      color: cs.surface,
      child: SafeArea(
        top: false,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
          child: AnimatedBuilder(
            animation: Listenable.merge(_ctrls),
            builder: (context, _) => LayoutBuilder(
              builder: (context, constraints) {
                final ts = [for (final c in _ctrls) c.value.clamp(0.0, 1.0)];
                final budgets = _labelBudgets(ts, constraints.maxWidth);
                return Row(
                  mainAxisAlignment: MainAxisAlignment.spaceAround,
                  children: [
                    for (var i = 0; i < items.length; i++)
                      _NavItem(
                        icon: items[i].icon,
                        label: items[i].label,
                        badge: items[i].badge,
                        selected: widget.index == i,
                        t: _ctrls[i].value,
                        maxLabelWidth: budgets[i],
                        onTap: () {
                          if (i != widget.index) AppHaptics.selection();
                          widget.onTap(i);
                        },
                      ),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }

  // ÑÐ²Ð½Ð¾, Ð° Ð½Ðµ Flexible: Ð´Ð¾Ð»Ñ Flex Ð½Ðµ Ð·Ð½Ð°ÐµÑ‚ Ð¼Ð¸Ð½Ð¸Ð¼ÑƒÐ¼Ð° Ð¿ÑƒÐ½ÐºÑ‚Ð°, Ð¸ ÑƒÐ·ÐºÐ¸Ð¹ Ñ€ÑÐ´ Ð¿ÐµÑ€ÐµÐ¿Ð¾Ð»Ð½ÑÐ»ÑÑ
  static List<double> _labelBudgets(List<double> ts, double maxWidth) {
    var fixed = 0.0;
    var openSum = 0.0;
    for (final t in ts) {
      fixed += _NavItem.fixedWidth(t);
      openSum += t;
    }
    if (!maxWidth.isFinite || openSum <= 0) {
      return List.filled(ts.length, double.infinity);
    }
    final budget = (maxWidth - fixed).clamp(0.0, double.infinity);
    return [for (final t in ts) budget * t / openSum];
  }
}

class _NavItem extends StatelessWidget {
  final IconData icon;
  final String label;
  final bool selected;
  final bool badge;

  final double t;

  final double maxLabelWidth;
  final VoidCallback onTap;

  const _NavItem({
    required this.icon,
    required this.label,
    required this.selected,
    required this.t,
    required this.maxLabelWidth,
    required this.onTap,
    this.badge = false,
  });

  static const double _iconSize = 24;
  static const double _padMin = 12;
  static const double _padGrowth = 8;

  static double fixedWidth(double t) =>
      _iconSize + 2 * (_padMin + _padGrowth * t.clamp(0.0, 1.0));

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    final shape = ExpressiveShape.border(ExpressiveShape.full);
    final tc = t.clamp(0.0, 1.0);

    return Semantics(
      selected: selected,
      button: true,
      label: label,
      child: Material(
        color: Color.lerp(Colors.transparent, cs.secondaryContainer, tc),
        shape: shape,
        clipBehavior: Clip.antiAlias,
        // Ñ†Ð²ÐµÑ‚ Ð²ÐµÐ´Ñ‘Ð¼ Ð¿Ñ€ÑƒÐ¶Ð¸Ð½Ð¾Ð¹ Ð¿Ð¾ÐºÐ°Ð´Ñ€Ð¾Ð²Ð¾, Ð½ÐµÑÐ²Ð½Ð°Ñ Ð°Ð½Ð¸Ð¼Ð°Ñ†Ð¸Ñ Material Ð¾Ñ‚ÑÑ‚Ð°Ð²Ð°Ð»Ð° Ð±Ñ‹
        animationDuration: Duration.zero,
        child: InkWell(
          onTap: onTap,
          customBorder: shape,
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: _padMin + _padGrowth * tc,
              vertical: 12,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                NavIcon(
                  icon: icon,
                  badge: badge,
                  color: Color.lerp(cs.onSurfaceVariant, cs.onSurface, tc)!,
                ),
                ConstrainedBox(
                  constraints: BoxConstraints(maxWidth: maxLabelWidth),
                  child: ClipRect(
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      widthFactor: tc,
                      // Ð±ÐµÐ· heightFactor Align Ñ€Ð°ÑÑ‚Ñ‘Ñ‚ Ð´Ð¾ Ð²Ñ‹ÑÐ¾Ñ‚Ñ‹ ÑÐºÑ€Ð°Ð½Ð°
                      heightFactor: 1,
                      child: Opacity(
                        opacity: tc,
                        child: Padding(
                          padding: const EdgeInsetsDirectional.only(start: 8),
                          child: Text(
                            label,
                            style: theme.textTheme.labelLarge?.copyWith(
                              color: cs.onSurface,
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
    );
  }
}

class NavIcon extends StatelessWidget {
  final IconData icon;
  final bool badge;
  final Color color;

  const NavIcon({
    super.key,
    required this.icon,
    required this.badge,
    required this.color,
  });

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        SeasonalIcon(icon, size: 24, color: color),
        if (badge)
          Positioned(
            top: -1,
            right: -1,
            child: Container(
              decoration: BoxDecoration(
                color: cs.surface,
                shape: BoxShape.circle,
              ),
              padding: const EdgeInsets.all(1.5),
              child: Container(
                width: 8,
                height: 8,
                decoration: BoxDecoration(
                  color: AppTheme.green(context),
                  shape: BoxShape.circle,
                ),
              ),
            ),
          ),
      ],
    );
  }
}
