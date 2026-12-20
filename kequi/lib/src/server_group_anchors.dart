import 'package:material_ui/material_ui.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/scheduler.dart';

// Ð½Ðµ GlobalKey: Ð½Ð° ÐºÑ€Ð¾ÑÑ-Ñ„ÐµÐ¹Ð´Ðµ AnimatedSwitcher Ð² Ð´ÐµÑ€ÐµÐ²Ðµ Ð´Ð²Ð° Ð¿Ð¾Ð´Ð´ÐµÑ€ÐµÐ²Ð°, Ð¸ Ð¾Ð´Ð¸Ð½ ÐºÐ»ÑŽÑ‡ Ð² Ð´Ð²ÑƒÑ… Ð¼ÐµÑÑ‚Ð°Ñ… Ð±Ñ€Ð¾ÑÐ°ÐµÑ‚ Ð¸ÑÐºÐ»ÑŽÑ‡ÐµÐ½Ð¸Ðµ
class ServerGroupAnchors {
  ServerGroupAnchors._();

  static final ServerGroupAnchors instance = ServerGroupAnchors._();

  final Map<String, BuildContext> _anchors = {};

  double leadingInset = 0;

  final ValueNotifier<String?> currentGroup = ValueNotifier<String?>(null);

  bool _updateScheduled = false;

  // Ð² ÐºÐ¾Ð½Ñ†Ðµ ÐºÐ°Ð´Ñ€Ð°: ÑƒÐ²ÐµÐ´Ð¾Ð¼Ð»ÐµÐ½Ð¸Ñ Ð¿Ñ€Ð¾ÐºÑ€ÑƒÑ‚ÐºÐ¸ Ð¿Ñ€Ð¸Ð»ÐµÑ‚Ð°ÑŽÑ‚ Ð¸ Ð²Ð¾ Ð²Ñ€ÐµÐ¼Ñ layout
  void requestUpdate() {
    if (_updateScheduled) return;
    _updateScheduled = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _updateScheduled = false;
      _recomputeCurrent();
    });
  }

  void _recomputeCurrent() {
    String? passed;
    double? passedDy;
    String? nearest;
    double? nearestDy;
    String? lowest;
    double? lowestDy;
    var atEnd = false;

    // Ñ Ð·Ð°Ð¿Ð°ÑÐ¾Ð¼: Ð¿Ð¾ÑÐ»Ðµ Ð¿Ñ€Ñ‹Ð¶ÐºÐ° Ð³Ñ€ÑƒÐ¿Ð¿Ð° ÑÑ‚Ð¾Ð¸Ñ‚ Ñ€Ð¾Ð²Ð½Ð¾ Ð½Ð° leadingInset
    final threshold = leadingInset + 8;

    for (final entry in _anchors.entries) {
      final context = entry.value;
      if (!context.mounted) continue;
      final box = context.findRenderObject();
      if (box is! RenderBox || !box.attached || !box.hasSize) continue;
      final viewport = RenderAbstractViewport.maybeOf(box);
      if (viewport == null) continue;
      final dy = box.localToGlobal(Offset.zero, ancestor: viewport).dy;
      if (viewport is RenderViewportBase) {
        final offset = viewport.offset;
        if (offset is ScrollPosition &&
            offset.hasContentDimensions &&
            offset.maxScrollExtent > 0 &&
            offset.pixels >= offset.maxScrollExtent - 1) {
          atEnd = true;
        }
        if (dy < viewport.size.height && (lowestDy == null || dy > lowestDy)) {
          lowestDy = dy;
          lowest = entry.key;
        }
      }

      if (dy <= threshold) {
        if (passedDy == null || dy > passedDy) {
          passedDy = dy;
          passed = entry.key;
        }
      } else if (nearestDy == null || dy < nearestDy) {
        nearestDy = dy;
        nearest = entry.key;
      }
    }

    // Ñƒ ÐºÐ¾Ð½Ñ†Ð° ÑÐ¿Ð¸ÑÐºÐ° ÐºÐ¾Ñ€Ð¾Ñ‚ÐºÐ°Ñ Ð¿Ð¾ÑÐ»ÐµÐ´Ð½ÑÑ Ð³Ñ€ÑƒÐ¿Ð¿Ð° Ð´Ð¾ Ð²ÐµÑ€Ñ…Ð° Ð½Ðµ Ð´Ð¾ÐµÐ·Ð¶Ð°ÐµÑ‚: Ð¿ÐµÑ€ÐµÑ…Ð¾Ð´ Ðº Ð½ÐµÐ¹ Ð¸Ð· ÐºÐ°Ñ€ÑƒÑÐµÐ»Ð¸
    // Ð¸Ð½Ð°Ñ‡Ðµ Ñ‚ÑƒÑ‚ Ð¶Ðµ Ð¾Ñ‚ÐºÐ°Ñ‚Ñ‹Ð²Ð°Ð»ÑÑ Ð½Ð° Ð¿Ñ€ÐµÐ´Ñ‹Ð´ÑƒÑ‰ÑƒÑŽ
    final next = atEnd && lowest != null ? lowest : passed ?? nearest;
    if (next != currentGroup.value) currentGroup.value = next;
  }

  bool get isEmpty => _anchors.isEmpty;

  void register(String groupKey, BuildContext context) {
    _anchors[groupKey] = context;
  }

  // ÑÐ½Ð¸Ð¼Ð°ÐµÐ¼ Ñ‚Ð¾Ð»ÑŒÐºÐ¾ ÑÐ²Ð¾ÑŽ Ð·Ð°Ð¿Ð¸ÑÑŒ: Ð½Ð° ÐºÑ€Ð¾ÑÑ-Ñ„ÐµÐ¹Ð´Ðµ ÑÐ¼ÐµÐ½Ñ‰Ð¸Ñ†Ð° Ñ€ÐµÐ³Ð¸ÑÑ‚Ñ€Ð¸Ñ€ÑƒÐµÑ‚ÑÑ Ñ€Ð°Ð½ÑŒÑˆÐµ, Ñ‡ÐµÐ¼ ÑƒÑ…Ð¾Ð´ÑÑ‰Ð°Ñ Ð´Ð¸ÑÐ¿Ð¾ÑƒÐ·Ð¸Ñ‚ÑÑ
  void unregister(String groupKey, BuildContext context) {
    if (identical(_anchors[groupKey], context)) _anchors.remove(groupKey);
  }

  ({String serverId, String groupKey, double? offsetInGroup})? _activeServer;

  void registerActiveServer({
    required String serverId,
    required String groupKey,
    required double? offsetInGroup,
  }) {
    _activeServer = (
      serverId: serverId,
      groupKey: groupKey,
      offsetInGroup: offsetInGroup,
    );
  }

  void unregisterActiveServer(String groupKey) {
    if (_activeServer?.groupKey == groupKey) _activeServer = null;
  }

  ({String groupKey, bool collapsed})? placeOfServer(String serverId) {
    final active = _activeServer;
    if (active == null || active.serverId != serverId) return null;
    return (groupKey: active.groupKey, collapsed: active.offsetInGroup == null);
  }

  Future<bool> jumpToServer(
    String serverId, {
    Duration duration = const Duration(milliseconds: 420),
    Curve curve = Curves.easeOutCubic,
  }) async {
    final active = _activeServer;
    if (active == null || active.serverId != serverId) return false;
    final offsetInGroup = active.offsetInGroup;
    if (offsetInGroup == null) return false;
    return jumpTo(
      active.groupKey,
      extraOffset: offsetInGroup,
      duration: duration,
      curve: curve,
    );
  }

  Future<bool> jumpTo(
    String groupKey, {
    double extraOffset = 0,
    Duration duration = const Duration(milliseconds: 420),
    Curve curve = Curves.easeOutCubic,
  }) async {
    final context = _anchors[groupKey];
    if (context == null || !context.mounted) return false;

    final render = context.findRenderObject();
    if (render == null || !render.attached) return false;

    final position = Scrollable.maybeOf(context)?.position;
    final viewport = RenderAbstractViewport.maybeOf(render);
    if (position == null || viewport == null) return false;
    if (!position.hasContentDimensions) return false;

    final target =
        (viewport.getOffsetToReveal(render, 0).offset +
                extraOffset -
                leadingInset)
            .clamp(position.minScrollExtent, position.maxScrollExtent);
    if ((target - position.pixels).abs() < 1) return true;

    await position.animateTo(target, duration: duration, curve: curve);
    return true;
  }
}

class ServerGroupAnchorScope extends StatefulWidget {
  final double leadingInset;
  final Widget child;

  const ServerGroupAnchorScope({
    super.key,
    required this.leadingInset,
    required this.child,
  });

  @override
  State<ServerGroupAnchorScope> createState() => _ServerGroupAnchorScopeState();
}

class _ServerGroupAnchorScopeState extends State<ServerGroupAnchorScope> {
  @override
  void initState() {
    super.initState();
    _apply();
  }

  @override
  void didUpdateWidget(ServerGroupAnchorScope oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.leadingInset != widget.leadingInset) _apply();
  }

  void _apply() {
    ServerGroupAnchors.instance
      ..leadingInset = widget.leadingInset
      ..requestUpdate();
  }

  @override
  Widget build(BuildContext context) {
    return NotificationListener<ScrollNotification>(
      onNotification: (_) {
        ServerGroupAnchors.instance.requestUpdate();
        return false;
      },
      child: widget.child,
    );
  }
}

class ServerGroupAnchor extends StatefulWidget {
  final String groupKey;
  final Widget child;

  const ServerGroupAnchor({
    super.key,
    required this.groupKey,
    required this.child,
  });

  @override
  State<ServerGroupAnchor> createState() => _ServerGroupAnchorState();
}

class _ServerGroupAnchorState extends State<ServerGroupAnchor> {
  @override
  void initState() {
    super.initState();
    ServerGroupAnchors.instance.register(widget.groupKey, context);
  }

  @override
  void didUpdateWidget(ServerGroupAnchor oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.groupKey == widget.groupKey) return;
    ServerGroupAnchors.instance.unregister(oldWidget.groupKey, context);
    ServerGroupAnchors.instance.register(widget.groupKey, context);
  }

  @override
  void dispose() {
    ServerGroupAnchors.instance.unregister(widget.groupKey, context);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
