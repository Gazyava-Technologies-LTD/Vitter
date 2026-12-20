import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

/// Signature Viber Violet seed color.
const int kVitterSeedArgb = 0xFF7360F2;

/// Viber Plus app icon & accent presets (unlocked via Morphe Viber Plus patch).
class ViberPlusIconPreset {
  const ViberPlusIconPreset({
    required this.id,
    required this.primary,
    required this.lightAccent,
    required this.bubbleDark,
    required this.bubbleLight,
    required this.iconBgArgb,
    this.iconFgArgb = 0xFFFFFFFF,
  });

  final String id;
  final Color primary;
  final Color lightAccent;
  final Color bubbleDark;
  final Color bubbleLight;
  final int iconBgArgb;
  final int iconFgArgb;

  static const classic = ViberPlusIconPreset(
    id: 'classic',
    primary: Color(0xFF7360F2),
    lightAccent: Color(0xFF8C7BF7),
    bubbleDark: Color(0xFF6B59E8),
    bubbleLight: Color(0xFF7360F2),
    iconBgArgb: 0xFF7360F2,
  );

  static const midnight = ViberPlusIconPreset(
    id: 'midnight',
    primary: Color(0xFF5C6BC0),
    lightAccent: Color(0xFF8E99F3),
    bubbleDark: Color(0xFF394263),
    bubbleLight: Color(0xFF3F4B73),
    iconBgArgb: 0xFF23273A,
    iconFgArgb: 0xFFB8C4FF,
  );

  static const gold = ViberPlusIconPreset(
    id: 'gold',
    primary: Color(0xFFD49B2A),
    lightAccent: Color(0xFFF0BE52),
    bubbleDark: Color(0xFFA67617),
    bubbleLight: Color(0xFFB8831C),
    iconBgArgb: 0xFFD49B2A,
    iconFgArgb: 0xFF1A1405,
  );

  static const neon = ViberPlusIconPreset(
    id: 'neon',
    primary: Color(0xFFD946EF),
    lightAccent: Color(0xFFF07BFF),
    bubbleDark: Color(0xFFA828BF),
    bubbleLight: Color(0xFFC026D3),
    iconBgArgb: 0xFFD946EF,
  );

  static const emerald = ViberPlusIconPreset(
    id: 'emerald',
    primary: Color(0xFF10B981),
    lightAccent: Color(0xFF34D399),
    bubbleDark: Color(0xFF0E8F64),
    bubbleLight: Color(0xFF059669),
    iconBgArgb: 0xFF10B981,
  );

  static const rose = ViberPlusIconPreset(
    id: 'rose',
    primary: Color(0xFFEC4899),
    lightAccent: Color(0xFFF472B6),
    bubbleDark: Color(0xFFBE2B73),
    bubbleLight: Color(0xFFDB2777),
    iconBgArgb: 0xFFEC4899,
  );

  static const ocean = ViberPlusIconPreset(
    id: 'ocean',
    primary: Color(0xFF0EA5E9),
    lightAccent: Color(0xFF38BDF8),
    bubbleDark: Color(0xFF0A7DB3),
    bubbleLight: Color(0xFF0284C7),
    iconBgArgb: 0xFF0EA5E9,
  );

  static const List<ViberPlusIconPreset> all = [
    classic,
    midnight,
    gold,
    neon,
    emerald,
    rose,
    ocean,
  ];

  static ViberPlusIconPreset byId(String id) {
    for (final p in all) {
      if (p.id == id) return p;
    }
    return classic;
  }
}

/// Semantic color tokens matching official Rakuten Viber Desktop (Dark & Light).
@immutable
class ViberColors extends ThemeExtension<ViberColors> {
  const ViberColors({
    required this.sidebarBg,
    required this.chatCanvasBg,
    required this.headerBg,
    required this.composerBg,
    required this.rightPanelBg,
    required this.hairline,
    required this.searchFill,
    required this.selectedChatBg,
    required this.hoverChatBg,
    required this.incomingBubble,
    required this.outgoingBubble,
    required this.outgoingText,
    required this.outgoingMuted,
    required this.incomingText,
    required this.incomingMuted,
    required this.viberPurple,
    required this.viberPurpleLight,
    required this.readCyan,
    required this.datePillBg,
    required this.quoteCardBg,
    required this.doodleColor,
    required this.dangerRed,
    required this.verifiedBlue,
    required this.onlineGreen,
  });

  final Color sidebarBg;
  final Color chatCanvasBg;
  final Color headerBg;
  final Color composerBg;
  final Color rightPanelBg;
  final Color hairline;
  final Color searchFill;
  final Color selectedChatBg;
  final Color hoverChatBg;
  final Color incomingBubble;
  final Color outgoingBubble;
  final Color outgoingText;
  final Color outgoingMuted;
  final Color incomingText;
  final Color incomingMuted;
  final Color viberPurple;
  final Color viberPurpleLight;
  final Color readCyan;
  final Color datePillBg;
  final Color quoteCardBg;
  final Color doodleColor;
  final Color dangerRed;
  final Color verifiedBlue;
  final Color onlineGreen;

  static const dark = ViberColors(
    sidebarBg: Color(0xFF0A0A0D),
    chatCanvasBg: Color(0xFF0D0D10),
    headerBg: Color(0xFF0E0E12),
    composerBg: Color(0xFF0E0E12),
    rightPanelBg: Color(0xFF0A0A0D),
    hairline: Color(0xFF1E1E24),
    searchFill: Color(0xFF1C1C22),
    selectedChatBg: Color(0xFF26262C),
    hoverChatBg: Color(0xFF16161B),
    incomingBubble: Color(0xFF232328),
    outgoingBubble: Color(0xFF7360F2),
    outgoingText: Color(0xFFFFFFFF),
    outgoingMuted: Color(0xD9FFFFFF),
    incomingText: Color(0xFFF2F2F5),
    incomingMuted: Color(0xFF8E8E98),
    viberPurple: Color(0xFF7360F2),
    viberPurpleLight: Color(0xFF8B7BFF),
    readCyan: Color(0xFF4CC9F0),
    datePillBg: Color(0xFF2A2A30),
    quoteCardBg: Color(0xFF18181D),
    doodleColor: Color(0x11FFFFFF),
    dangerRed: Color(0xFFEF5350),
    verifiedBlue: Color(0xFF38B6FF),
    onlineGreen: Color(0xFF4CAF50),
  );

  static const light = ViberColors(
    sidebarBg: Color(0xFFFFFFFF),
    chatCanvasBg: Color(0xFFF2F3F7),
    headerBg: Color(0xFFFFFFFF),
    composerBg: Color(0xFFFFFFFF),
    rightPanelBg: Color(0xFFFFFFFF),
    hairline: Color(0xFFE4E5EC),
    searchFill: Color(0xFFF0F1F5),
    selectedChatBg: Color(0xFFE8E6F7),
    hoverChatBg: Color(0xFFF5F5F8),
    incomingBubble: Color(0xFFFFFFFF),
    outgoingBubble: Color(0xFF7360F2),
    outgoingText: Color(0xFFFFFFFF),
    outgoingMuted: Color(0xD9FFFFFF),
    incomingText: Color(0xFF18181E),
    incomingMuted: Color(0xFF72727E),
    viberPurple: Color(0xFF7360F2),
    viberPurpleLight: Color(0xFF624CE8),
    readCyan: Color(0xFF1FA6E0),
    datePillBg: Color(0xFFDDE0EA),
    quoteCardBg: Color(0xFFF0F1F6),
    doodleColor: Color(0x0D000000),
    dangerRed: Color(0xFFD9383A),
    verifiedBlue: Color(0xFF1D9BF0),
    onlineGreen: Color(0xFF38A169),
  );

  static ViberColors of(BuildContext context) {
    final ext = Theme.of(context).extension<ViberColors>();
    if (ext != null) return ext;
    return Theme.of(context).brightness == Brightness.dark ? dark : light;
  }

  /// Deterministic high-contrast sender name color for group chats.
  static Color senderNameColor(String seed, Brightness brightness) {
    const darkPalette = [
      Color(0xFF8B7BFF),
      Color(0xFF4CC9F0),
      Color(0xFFF472B6),
      Color(0xFF4ADE80),
      Color(0xFFFB923C),
      Color(0xFFFACC15),
      Color(0xFFC084FC),
      Color(0xFF38BDF8),
    ];
    const lightPalette = [
      Color(0xFF624CE8),
      Color(0xFF0284C7),
      Color(0xFFDB2777),
      Color(0xFF16A34A),
      Color(0xFFEA580C),
      Color(0xFFCA8A04),
      Color(0xFF9333EA),
      Color(0xFF0891B2),
    ];
    var h = 0;
    for (final cu in seed.codeUnits) {
      h = ((h * 31) + cu) & 0x7FFFFFFF;
    }
    final list = brightness == Brightness.dark ? darkPalette : lightPalette;
    return list[h % list.length];
  }

  @override
  ViberColors copyWith({
    Color? sidebarBg,
    Color? chatCanvasBg,
    Color? headerBg,
    Color? composerBg,
    Color? rightPanelBg,
    Color? hairline,
    Color? searchFill,
    Color? selectedChatBg,
    Color? hoverChatBg,
    Color? incomingBubble,
    Color? outgoingBubble,
    Color? outgoingText,
    Color? outgoingMuted,
    Color? incomingText,
    Color? incomingMuted,
    Color? viberPurple,
    Color? viberPurpleLight,
    Color? readCyan,
    Color? datePillBg,
    Color? quoteCardBg,
    Color? doodleColor,
    Color? dangerRed,
    Color? verifiedBlue,
    Color? onlineGreen,
  }) {
    return ViberColors(
      sidebarBg: sidebarBg ?? this.sidebarBg,
      chatCanvasBg: chatCanvasBg ?? this.chatCanvasBg,
      headerBg: headerBg ?? this.headerBg,
      composerBg: composerBg ?? this.composerBg,
      rightPanelBg: rightPanelBg ?? this.rightPanelBg,
      hairline: hairline ?? this.hairline,
      searchFill: searchFill ?? this.searchFill,
      selectedChatBg: selectedChatBg ?? this.selectedChatBg,
      hoverChatBg: hoverChatBg ?? this.hoverChatBg,
      incomingBubble: incomingBubble ?? this.incomingBubble,
      outgoingBubble: outgoingBubble ?? this.outgoingBubble,
      outgoingText: outgoingText ?? this.outgoingText,
      outgoingMuted: outgoingMuted ?? this.outgoingMuted,
      incomingText: incomingText ?? this.incomingText,
      incomingMuted: incomingMuted ?? this.incomingMuted,
      viberPurple: viberPurple ?? this.viberPurple,
      viberPurpleLight: viberPurpleLight ?? this.viberPurpleLight,
      readCyan: readCyan ?? this.readCyan,
      datePillBg: datePillBg ?? this.datePillBg,
      quoteCardBg: quoteCardBg ?? this.quoteCardBg,
      doodleColor: doodleColor ?? this.doodleColor,
      dangerRed: dangerRed ?? this.dangerRed,
      verifiedBlue: verifiedBlue ?? this.verifiedBlue,
      onlineGreen: onlineGreen ?? this.onlineGreen,
    );
  }

  @override
  ViberColors lerp(ThemeExtension<ViberColors>? other, double t) {
    if (other is! ViberColors) return this;
    return ViberColors(
      sidebarBg: Color.lerp(sidebarBg, other.sidebarBg, t)!,
      chatCanvasBg: Color.lerp(chatCanvasBg, other.chatCanvasBg, t)!,
      headerBg: Color.lerp(headerBg, other.headerBg, t)!,
      composerBg: Color.lerp(composerBg, other.composerBg, t)!,
      rightPanelBg: Color.lerp(rightPanelBg, other.rightPanelBg, t)!,
      hairline: Color.lerp(hairline, other.hairline, t)!,
      searchFill: Color.lerp(searchFill, other.searchFill, t)!,
      selectedChatBg: Color.lerp(selectedChatBg, other.selectedChatBg, t)!,
      hoverChatBg: Color.lerp(hoverChatBg, other.hoverChatBg, t)!,
      incomingBubble: Color.lerp(incomingBubble, other.incomingBubble, t)!,
      outgoingBubble: Color.lerp(outgoingBubble, other.outgoingBubble, t)!,
      outgoingText: Color.lerp(outgoingText, other.outgoingText, t)!,
      outgoingMuted: Color.lerp(outgoingMuted, other.outgoingMuted, t)!,
      incomingText: Color.lerp(incomingText, other.incomingText, t)!,
      incomingMuted: Color.lerp(incomingMuted, other.incomingMuted, t)!,
      viberPurple: Color.lerp(viberPurple, other.viberPurple, t)!,
      viberPurpleLight:
          Color.lerp(viberPurpleLight, other.viberPurpleLight, t)!,
      readCyan: Color.lerp(readCyan, other.readCyan, t)!,
      datePillBg: Color.lerp(datePillBg, other.datePillBg, t)!,
      quoteCardBg: Color.lerp(quoteCardBg, other.quoteCardBg, t)!,
      doodleColor: Color.lerp(doodleColor, other.doodleColor, t)!,
      dangerRed: Color.lerp(dangerRed, other.dangerRed, t)!,
      verifiedBlue: Color.lerp(verifiedBlue, other.verifiedBlue, t)!,
      onlineGreen: Color.lerp(onlineGreen, other.onlineGreen, t)!,
    );
  }
}

/// Builds Material 3 Expressive themes powered by `kequi` tuned 1:1 to Rakuten Viber Desktop.
ThemeData buildVitterTheme({
  required Brightness brightness,
  ColorScheme? dynamicScheme,
  Color seedColor = const Color(kVitterSeedArgb),
  ViberPlusIconPreset plusPreset = ViberPlusIconPreset.classic,
  IconShape iconShape = IconShape.square,
}) {
  final isDark = brightness == Brightness.dark;
  final baseViber = isDark ? ViberColors.dark : ViberColors.light;
  final viber = plusPreset.id == ViberPlusIconPreset.classic.id
      ? baseViber
      : baseViber.copyWith(
          viberPurple: plusPreset.primary,
          viberPurpleLight: plusPreset.lightAccent,
          outgoingBubble:
              isDark ? plusPreset.bubbleDark : plusPreset.bubbleLight,
          selectedChatBg: isDark
              ? baseViber.selectedChatBg
              : Color.lerp(Colors.white, plusPreset.primary, 0.12),
        );

  final effectiveSeed = plusPreset.id == ViberPlusIconPreset.classic.id
      ? seedColor
      : plusPreset.primary;

  final baseScheme = dynamicScheme ??
      ColorScheme.fromSeed(
        seedColor: effectiveSeed,
        brightness: brightness,
      );

  final scheme = dynamicScheme != null
      ? baseScheme
      : (isDark
          ? baseScheme.copyWith(
              primary: viber.viberPurple,
              onPrimary: Colors.white,
              primaryContainer: viber.viberPurple,
              onPrimaryContainer: Colors.white,
              secondary: viber.viberPurpleLight,
              onSecondary: Colors.white,
              secondaryContainer: viber.selectedChatBg,
              onSecondaryContainer: viber.incomingText,
              surface: viber.chatCanvasBg,
              onSurface: viber.incomingText,
              onSurfaceVariant: viber.incomingMuted,
              surfaceContainerLowest: const Color(0xFF070709),
              surfaceContainerLow: viber.sidebarBg,
              surfaceContainer: const Color(0xFF141419),
              surfaceContainerHigh: viber.searchFill,
              surfaceContainerHighest: viber.incomingBubble,
              outline: const Color(0xFF3A3A44),
              outlineVariant: viber.hairline,
              error: viber.dangerRed,
              onError: Colors.white,
              errorContainer: const Color(0xFF5C1515),
              onErrorContainer: const Color(0xFFFFDAD6),
            )
          : baseScheme.copyWith(
              primary: viber.viberPurple,
              onPrimary: Colors.white,
              primaryContainer: viber.viberPurple,
              onPrimaryContainer: Colors.white,
              surface: viber.sidebarBg,
              surfaceContainerLow: viber.sidebarBg,
              surfaceContainerHigh: viber.searchFill,
              outlineVariant: viber.hairline,
            ));

  final textTheme = buildExpressiveTextTheme(brightness);
  final components = buildExpressiveComponentThemes(scheme);

  return ThemeData(
    useMaterial3: true,
    brightness: brightness,
    colorScheme: scheme,
    textTheme: textTheme,
    scaffoldBackgroundColor: viber.sidebarBg,
    dividerColor: viber.hairline,
    appBarTheme: components.appBar.copyWith(
      backgroundColor: viber.headerBg,
      surfaceTintColor: Colors.transparent,
      scrolledUnderElevation: 0,
    ),
    cardTheme: components.card.copyWith(
      color: isDark ? const Color(0xFF15151A) : Colors.white,
    ),
    dialogTheme: components.dialog.copyWith(
      backgroundColor: isDark ? const Color(0xFF16161C) : Colors.white,
    ),
    bottomSheetTheme: components.sheet,
    snackBarTheme: components.snackBar,
    chipTheme: components.chip,
    filledButtonTheme: components.filledButton,
    outlinedButtonTheme: components.outlinedButton,
    textButtonTheme: components.textButton,
    floatingActionButtonTheme: components.fab,
    navigationBarTheme: components.navigationBar,
    listTileTheme: components.listTile,
    inputDecorationTheme: components.inputDecoration,
    popupMenuTheme: components.popupMenu.copyWith(
      color: isDark ? const Color(0xFF1B1B22) : Colors.white,
      surfaceTintColor: Colors.transparent,
    ),
    segmentedButtonTheme: components.segmentedButton,
    progressIndicatorTheme: components.progressIndicator,
    sliderTheme: components.slider,
    extensions: [
      ExpressiveIconShapeTheme(shape: iconShape),
      viber,
    ],
  );
}
