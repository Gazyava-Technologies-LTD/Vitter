import 'package:kequi/kequi.dart';
import 'package:material_ui/material_ui.dart';

/// Signature Viber Violet seed color.
const int kVitterSeedArgb = 0xFF7360F2;

/// Builds Material 3 Expressive themes powered by `kequi`.
ThemeData buildVitterTheme({
  required Brightness brightness,
  ColorScheme? dynamicScheme,
  Color seedColor = const Color(kVitterSeedArgb),
  IconShape iconShape = IconShape.square,
}) {
  final scheme = dynamicScheme ??
      ColorScheme.fromSeed(
        seedColor: seedColor,
        brightness: brightness,
      );

  final textTheme = buildExpressiveTextTheme(brightness);
  final components = buildExpressiveComponentThemes(scheme);

  return ThemeData(
    useMaterial3: true,
    brightness: brightness,
    colorScheme: scheme,
    textTheme: textTheme,
    scaffoldBackgroundColor: scheme.surface,
    appBarTheme: components.appBar.copyWith(
      backgroundColor: scheme.surface,
      surfaceTintColor: Colors.transparent,
      scrolledUnderElevation: 0,
    ),
    cardTheme: components.card,
    dialogTheme: components.dialog,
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
      color: scheme.surfaceContainerHigh,
    ),
    segmentedButtonTheme: components.segmentedButton,
    progressIndicatorTheme: components.progressIndicator,
    sliderTheme: components.slider,
    extensions: [
      ExpressiveIconShapeTheme(shape: iconShape),
    ],
  );
}
