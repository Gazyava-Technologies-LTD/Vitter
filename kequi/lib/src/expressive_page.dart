library;

import 'package:material_ui/material_ui.dart';

import 'expressive.dart';
import 'scrolled_under.dart';
import 'smooth_scroll.dart';

class ExpressivePage extends StatelessWidget {
  final String title;

  final List<Widget> children;

  final List<Widget>? actions;

  final EdgeInsets padding;

  final Widget? floatingActionButton;

  final ScrollPhysics? physics;

  final bool? largeTitle;

  static const double _largeTitleMinHeight = 600;

  const ExpressivePage({
    super.key,
    required this.title,
    required this.children,
    this.actions,
    this.padding = const EdgeInsets.fromLTRB(
      ExpressiveSpacing.large,
      ExpressiveSpacing.none,
      ExpressiveSpacing.large,
      ExpressiveSpacing.extraLarge,
    ),
    this.floatingActionButton,
    this.physics,
    this.largeTitle,
  });

  @override
  Widget build(BuildContext context) {
    final useLarge =
        largeTitle ?? MediaQuery.sizeOf(context).height >= _largeTitleMinHeight;
    final titleText = Text(title);

    return Scaffold(
      backgroundColor: Theme.of(context).colorScheme.surface,
      floatingActionButton: floatingActionButton,
      body: SmoothScroll(
        builder: (context, controller) => CustomScrollView(
          controller: controller,
          physics: physics,
          slivers: [
            // Ð·Ð°Ð»Ð¸Ð²ÐºÑƒ Ð·Ð°Ð´Ð°Ñ‘Ð¼ ÑÐ°Ð¼Ð¸: Ð¸Ð· Ñ‚ÐµÐ¼Ñ‹ Ð¾Ð½Ð° Ð¿ÐµÑ€ÐµÐºÐ»ÑŽÑ‡Ð¸Ð»Ð°ÑÑŒ Ð±Ñ‹ Ñ€Ñ‹Ð²ÐºÐ¾Ð¼, Ð° animateColor Ñƒ SliverAppBar Ð½ÐµÑ‚
            ExpressiveScrolledUnderBuilder(
              builder: (context, background) => useLarge
                  ? SliverAppBar.large(
                      title: titleText,
                      actions: actions,
                      backgroundColor: background,
                    )
                  : SliverAppBar(
                      title: titleText,
                      actions: actions,
                      pinned: true,
                      backgroundColor: background,
                    ),
            ),
            SliverPadding(
              padding: padding,
              sliver: SliverList.list(children: children),
            ),
          ],
        ),
      ),
    );
  }
}
