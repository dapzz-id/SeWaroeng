import 'package:flutter/material.dart';

/// SeWaroeng Enterprise Design System.
/// Warm neutral alabaster canvas (#F7F7F5), crisp white surfaces (#FFFFFF),
/// architectural 1px stone hairlines (#E5E5E0), high-contrast charcoal ink (#18181B),
/// and a single disciplined functional cobalt accent (#1D4ED8).
class AppColors {
  AppColors._();

  // Warm Neutral Surfaces (Zero cold blue-wash or decorative gradients)
  static const Color canvas = Color(0xFFF7F7F5); // warm alabaster workspace
  static const Color surface = Color(0xFFFFFFFF); // pure white primary surface
  static const Color surfaceWarm = Color(0xFFF2F2EE); // subtle stone band
  static const Color surfaceSkyBand = Color(0xFFF2F2EE);
  static const Color surfaceElevated = Color(0xFFF4F4F1); // subtle tonal step
  static const Color surfaceInput = Color(0xFFFFFFFF); // clean bordered input
  static const Color surfaceHover = Color(0xFFF4F4F2);
  static const Color border = Color(0xFFE5E5E0); // 1px architectural hairline
  static const Color borderStrong = Color(0xFFD1D1CA);

  // High-Contrast Charcoal Ink Typography
  static const Color textPrimary = Color(0xFF18181B); // zinc-900
  static const Color textBody = Color(0xFF27272A); // zinc-800
  static const Color textLabel = Color(0xFF3F3F46); // zinc-700
  static const Color textSecondary = Color(0xFF52525B); // zinc-600
  static const Color textMuted = Color(0xFF71717A); // zinc-500
  static const Color textPlaceholder = Color(0xFFA1A1AA); // zinc-400

  // Single Disciplined Functional Brand Accent (Flat Editorial Cobalt)
  static const Color primary = Color(0xFF1D4ED8); // cobalt-700
  static const Color primaryDark = Color(0xFF1E40AF); // cobalt-800
  static const Color primaryPressed = Color(0xFF1E3A8A);
  static const Color primaryDeep = Color(0xFF172554);
  static const Color primaryLight = Color(0xFF2563EB);
  static const Color skyBright = Color(0xFF1D4ED8);
  static const Color skyDeep = Color(0xFF1E40AF);
  static const Color primarySoft = Color(0xFFEFF4FF); // restrained active tint
  static const Color primaryBorder = Color(0xFFD6E2FF);
  static const Color primaryBadgeBorder = Color(0xFFBFDBFE);

  // Backward-compatible semantic aliases across operational modules
  static const Color emerald = primary;
  static const Color emeraldDark = primaryDark;
  static const Color emeraldSoft = primarySoft;

  // Restrained Neutral & Semantic Tints (Functional use only, never decorative)
  static const Color pastelSky = Color(0xFFF4F7FD);
  static const Color pastelSkyBorder = Color(0xFFDCE6F7);

  static const Color pastelMint = Color(0xFFF2FBF5);
  static const Color pastelMintBorder = Color(0xFFD1EEDB);

  static const Color pastelLavender = Color(0xFFF6F6F9);
  static const Color pastelLavenderBorder = Color(0xFFE4E4EC);

  static const Color pastelCream = Color(0xFFFEFBF2);
  static const Color pastelCreamBorder = Color(0xFFF3E2B3);

  static const Color pastelCoral = Color(0xFFFEF4F5);
  static const Color pastelCoralBorder = Color(0xFFF6CFD5);

  // Functional Status Colors
  static const Color success = Color(0xFF15803D); // green-700
  static const Color successDark = Color(0xFF166534);
  static const Color successSoft = Color(0xFFF0FDF4);

  static const Color brandOrange = Color(0xFF1D4ED8);
  static const Color brandOrangeSoft = Color(0xFFEFF4FF);
  static const Color ctaGold = Color(0xFFB45309);
  static const Color ctaGoldHover = Color(0xFF92400E);

  static const Color amber = Color(0xFFB45309); // amber-700
  static const Color amberBright = Color(0xFFD97706);
  static const Color amberSoft = Color(0xFFFFFBEB);

  static const Color sky = Color(0xFF1D4ED8);
  static const Color skyDark = Color(0xFF1E40AF);
  static const Color skySoft = Color(0xFFEFF4FF);

  static const Color indigo = Color(0xFF3730A3);
  static const Color indigoSoft = Color(0xFFEEF2FF);

  static const Color violet = Color(0xFF52525B);
  static const Color violetSoft = Color(0xFFF4F4F5);
  static const Color violetBorder = Color(0xFFE4E4E7);

  static const Color rose = Color(0xFFBE123C); // rose-700 (destructive/logout)
  static const Color roseDark = Color(0xFF9F1239);
  static const Color roseAsterisk = Color(0xFFE11D48);
  static const Color roseSoft = Color(0xFFFFF1F2);

  static const Color teal = Color(0xFF15803D);
  static const Color tealSoft = Color(0xFFF0FDF4);
}

class AppTextStyles {
  AppTextStyles._();

  static const String primaryFont = 'Plus Jakarta Sans';

  static const List<String> sansFallback = [
    'Plus Jakarta Sans',
    'Figtree',
    'Segoe UI',
    'Roboto',
    'sans-serif',
  ];

  /// Disciplined editorial display heading (proportional, never oversized).
  static TextStyle editorialDisplay({
    double fontSize = 38,
    Color color = AppColors.textPrimary,
  }) {
    return TextStyle(
      fontFamily: primaryFont,
      fontFamilyFallback: sansFallback,
      fontSize: fontSize,
      fontWeight: FontWeight.w700,
      color: color,
      height: 1.16,
      letterSpacing: -0.85,
    );
  }

  /// Section & workspace heading.
  static TextStyle editorialHeading({
    double fontSize = 24,
    Color color = AppColors.textPrimary,
  }) {
    return TextStyle(
      fontFamily: primaryFont,
      fontFamilyFallback: sansFallback,
      fontSize: fontSize,
      fontWeight: FontWeight.w700,
      color: color,
      height: 1.24,
      letterSpacing: -0.45,
    );
  }

  /// Concise section kicker in sentence case.
  static TextStyle friendlyLead({
    double fontSize = 13,
    Color color = AppColors.primary,
  }) {
    return TextStyle(
      fontFamily: primaryFont,
      fontFamilyFallback: sansFallback,
      fontSize: fontSize,
      fontWeight: FontWeight.w600,
      color: color,
      height: 1.35,
      letterSpacing: -0.05,
    );
  }
}

class AppCardShadows {
  AppCardShadows._();

  /// Ultra-restrained 1-layer enterprise elevation (no colored glow).
  static const List<BoxShadow> soft = [
    BoxShadow(
      color: Color(0x0A18181B),
      blurRadius: 3,
      offset: Offset(0, 1),
    ),
  ];

  static const List<BoxShadow> hover = [
    BoxShadow(
      color: Color(0x1218181B),
      blurRadius: 10,
      offset: Offset(0, 3),
    ),
  ];

  /// Subtle floating panel shadow for auth & modal containers.
  static const List<BoxShadow> elevated = [
    BoxShadow(
      color: Color(0x0A18181B),
      blurRadius: 4,
      offset: Offset(0, 1),
    ),
    BoxShadow(
      color: Color(0x0F18181B),
      blurRadius: 20,
      offset: Offset(0, 8),
    ),
  ];

  static const List<BoxShadow> primaryButton = [];
  static const List<BoxShadow> skyPillButton = [];
}

class AppFormatters {
  AppFormatters._();

  /// Formats integer Rupiah amount cleanly with thousands dots.
  static String rupiah(int amount) {
    final isNegative = amount < 0;
    final absStr = amount.abs().toString();
    final buffer = StringBuffer();
    for (int i = 0; i < absStr.length; i++) {
      if (i > 0 && (absStr.length - i) % 3 == 0) {
        buffer.write('.');
      }
      buffer.write(absStr[i]);
    }
    return '${isNegative ? '-' : ''}Rp ${buffer.toString()}';
  }
}

class AppTheme {
  AppTheme._();

  static const String _fontFamily = AppTextStyles.primaryFont;
  static const List<String> _fontFallback = AppTextStyles.sansFallback;

  static ThemeData get lightTheme {
    final base = ThemeData.light(useMaterial3: true);
    final textTheme = base.textTheme
        .copyWith(
          headlineLarge: const TextStyle(
            fontSize: 28,
            fontWeight: FontWeight.w700,
            color: AppColors.textPrimary,
            letterSpacing: -0.65,
            height: 1.2,
          ),
          headlineMedium: const TextStyle(
            fontSize: 22,
            fontWeight: FontWeight.w700,
            color: AppColors.textPrimary,
            letterSpacing: -0.45,
            height: 1.25,
          ),
          titleLarge: const TextStyle(
            fontSize: 18,
            fontWeight: FontWeight.w700,
            color: AppColors.textPrimary,
            letterSpacing: -0.25,
          ),
          titleMedium: const TextStyle(
            fontSize: 15.5,
            fontWeight: FontWeight.w600,
            color: AppColors.textPrimary,
          ),
          titleSmall: const TextStyle(
            fontSize: 14,
            fontWeight: FontWeight.w600,
            color: AppColors.textPrimary,
          ),
          bodyLarge: const TextStyle(
            fontSize: 15,
            fontWeight: FontWeight.w400,
            color: AppColors.textBody,
            height: 1.55,
          ),
          bodyMedium: const TextStyle(
            fontSize: 13.8,
            fontWeight: FontWeight.w400,
            color: AppColors.textBody,
            height: 1.48,
          ),
          bodySmall: const TextStyle(
            fontSize: 12.2,
            fontWeight: FontWeight.w500,
            color: AppColors.textMuted,
          ),
          labelLarge: const TextStyle(
            fontSize: 13.5,
            fontWeight: FontWeight.w600,
            color: AppColors.textLabel,
          ),
        )
        .apply(
          fontFamily: _fontFamily,
          fontFamilyFallback: _fontFallback,
          bodyColor: AppColors.textBody,
          displayColor: AppColors.textPrimary,
        );

    return base.copyWith(
      brightness: Brightness.light,
      scaffoldBackgroundColor: AppColors.canvas,
      canvasColor: AppColors.canvas,
      cardColor: AppColors.surface,
      dividerColor: AppColors.border,
      pageTransitionsTheme: const PageTransitionsTheme(
        builders: {
          TargetPlatform.android: ZoomPageTransitionsBuilder(),
          TargetPlatform.iOS: ZoomPageTransitionsBuilder(),
          TargetPlatform.windows: ZoomPageTransitionsBuilder(),
          TargetPlatform.macOS: ZoomPageTransitionsBuilder(),
          TargetPlatform.linux: ZoomPageTransitionsBuilder(),
        },
      ),
      colorScheme: const ColorScheme.light(
        primary: AppColors.primary,
        onPrimary: Colors.white,
        primaryContainer: AppColors.primarySoft,
        onPrimaryContainer: AppColors.primaryDark,
        secondary: AppColors.textPrimary,
        onSecondary: Colors.white,
        secondaryContainer: AppColors.surfaceElevated,
        onSecondaryContainer: AppColors.textPrimary,
        tertiary: AppColors.success,
        onTertiary: Colors.white,
        tertiaryContainer: AppColors.successSoft,
        onTertiaryContainer: AppColors.successDark,
        surface: AppColors.surface,
        onSurface: AppColors.textPrimary,
        surfaceContainerHighest: AppColors.surfaceElevated,
        onSurfaceVariant: AppColors.textSecondary,
        error: AppColors.rose,
        onError: Colors.white,
        outline: AppColors.borderStrong,
        outlineVariant: AppColors.border,
      ),
      appBarTheme: const AppBarTheme(
        backgroundColor: AppColors.surface,
        foregroundColor: AppColors.textPrimary,
        elevation: 0,
        scrolledUnderElevation: 0,
        surfaceTintColor: Colors.transparent,
        centerTitle: false,
        shape: Border(bottom: BorderSide(color: AppColors.border, width: 1)),
        titleTextStyle: TextStyle(
          fontFamily: _fontFamily,
          fontFamilyFallback: _fontFallback,
          color: AppColors.textPrimary,
          fontSize: 16.5,
          fontWeight: FontWeight.w700,
          letterSpacing: -0.25,
        ),
        iconTheme: IconThemeData(color: AppColors.textSecondary, size: 20),
      ),
      cardTheme: CardThemeData(
        color: AppColors.surface,
        elevation: 0,
        surfaceTintColor: Colors.transparent,
        margin: EdgeInsets.zero,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: const BorderSide(color: AppColors.border, width: 1),
        ),
      ),
      drawerTheme: const DrawerThemeData(
        backgroundColor: AppColors.surface,
        surfaceTintColor: Colors.transparent,
      ),
      dividerTheme: const DividerThemeData(
        color: AppColors.border,
        thickness: 1,
        space: 1,
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: ElevatedButton.styleFrom(
          backgroundColor: AppColors.primary,
          foregroundColor: Colors.white,
          elevation: 0,
          shadowColor: Colors.transparent,
          minimumSize: const Size(0, 40),
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 10),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(8),
          ),
          textStyle: const TextStyle(
            fontFamily: _fontFamily,
            fontFamilyFallback: _fontFallback,
            fontSize: 13.8,
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          backgroundColor: AppColors.primary,
          foregroundColor: Colors.white,
          elevation: 0,
          minimumSize: const Size(0, 40),
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 10),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(8),
          ),
          textStyle: const TextStyle(
            fontFamily: _fontFamily,
            fontFamilyFallback: _fontFallback,
            fontSize: 13.8,
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(
          foregroundColor: AppColors.textPrimary,
          side: const BorderSide(color: AppColors.borderStrong, width: 1),
          backgroundColor: AppColors.surface,
          minimumSize: const Size(0, 40),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(8),
          ),
          textStyle: const TextStyle(
            fontFamily: _fontFamily,
            fontFamilyFallback: _fontFallback,
            fontSize: 13.5,
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          foregroundColor: AppColors.primary,
          minimumSize: const Size(0, 36),
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(6),
          ),
          textStyle: const TextStyle(
            fontFamily: _fontFamily,
            fontFamilyFallback: _fontFallback,
            fontSize: 13.5,
            fontWeight: FontWeight.w600,
          ),
        ),
      ),
      floatingActionButtonTheme: FloatingActionButtonThemeData(
        backgroundColor: AppColors.primary,
        foregroundColor: Colors.white,
        elevation: 1,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
      ),
      dialogTheme: DialogThemeData(
        backgroundColor: AppColors.surface,
        surfaceTintColor: Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: const BorderSide(color: AppColors.border),
        ),
        titleTextStyle: const TextStyle(
          fontFamily: _fontFamily,
          fontFamilyFallback: _fontFallback,
          color: AppColors.textPrimary,
          fontSize: 17,
          fontWeight: FontWeight.w700,
        ),
        contentTextStyle: const TextStyle(
          fontFamily: _fontFamily,
          fontFamilyFallback: _fontFallback,
          color: AppColors.textSecondary,
          fontSize: 14,
          height: 1.5,
        ),
      ),
      bottomSheetTheme: const BottomSheetThemeData(
        backgroundColor: AppColors.surface,
        surfaceTintColor: Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.vertical(top: Radius.circular(16)),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: AppColors.surfaceInput,
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 14,
          vertical: 13,
        ),
        hintStyle: const TextStyle(
          color: AppColors.textPlaceholder,
          fontSize: 13.8,
          fontWeight: FontWeight.w400,
        ),
        labelStyle: const TextStyle(
          color: AppColors.textLabel,
          fontSize: 13.5,
          fontWeight: FontWeight.w600,
        ),
        floatingLabelStyle: const TextStyle(
          color: AppColors.primary,
          fontSize: 13,
          fontWeight: FontWeight.w600,
        ),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: AppColors.borderStrong, width: 1),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: AppColors.borderStrong, width: 1),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: AppColors.primary, width: 1.5),
        ),
        errorBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: AppColors.rose, width: 1),
        ),
        focusedErrorBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(8),
          borderSide: const BorderSide(color: AppColors.rose, width: 1.5),
        ),
      ),
      checkboxTheme: CheckboxThemeData(
        fillColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.selected)) {
            return AppColors.primary;
          }
          return AppColors.surface;
        }),
        side: const BorderSide(color: AppColors.borderStrong, width: 1.2),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(4)),
      ),
      chipTheme: ChipThemeData(
        backgroundColor: AppColors.surface,
        selectedColor: AppColors.textPrimary,
        checkmarkColor: Colors.white,
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        labelStyle: const TextStyle(
          color: AppColors.textLabel,
          fontSize: 12.8,
          fontWeight: FontWeight.w600,
        ),
        secondaryLabelStyle: const TextStyle(
          color: Colors.white,
          fontSize: 12.8,
          fontWeight: FontWeight.w600,
        ),
        side: const BorderSide(color: AppColors.borderStrong),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(7)),
      ),
      tabBarTheme: const TabBarThemeData(
        labelColor: AppColors.textPrimary,
        unselectedLabelColor: AppColors.textMuted,
        indicatorColor: AppColors.primary,
        labelStyle: TextStyle(fontWeight: FontWeight.w600, fontSize: 13.8),
        unselectedLabelStyle: TextStyle(
          fontWeight: FontWeight.w500,
          fontSize: 13.8,
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        backgroundColor: AppColors.textPrimary,
        contentTextStyle: const TextStyle(
          color: Colors.white,
          fontSize: 13.5,
          fontWeight: FontWeight.w500,
        ),
        behavior: SnackBarBehavior.floating,
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
      ),
      listTileTheme: const ListTileThemeData(
        textColor: AppColors.textLabel,
        iconColor: AppColors.textSecondary,
      ),
      dropdownMenuTheme: const DropdownMenuThemeData(
        textStyle: TextStyle(color: AppColors.textBody, fontSize: 13.8),
      ),
      textTheme: textTheme,
    );
  }

  /// Alias retained for compatibility across modules.
  static ThemeData get darkTheme => lightTheme;
}

/// Functional status label with restrained 6px radius and hairline border.
class AppStatusBadge extends StatelessWidget {
  final String label;
  final Color color;
  final IconData? icon;

  const AppStatusBadge({
    super.key,
    required this.label,
    required this.color,
    this.icon,
  });

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.08),
        borderRadius: BorderRadius.circular(6),
        border: Border.all(color: color.withValues(alpha: 0.2)),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (icon != null) ...[
            Icon(icon, size: 12, color: color),
            const SizedBox(width: 4),
          ],
          Text(
            label,
            style: TextStyle(
              color: color,
              fontSize: 11.5,
              fontWeight: FontWeight.w600,
            ),
          ),
        ],
      ),
    );
  }
}

/// Clean architectural monogram mark for SeWaroeng.
class AppBrandMark extends StatelessWidget {
  final double size;
  final bool filledBlue;

  const AppBrandMark({
    super.key,
    this.size = 32,
    this.filledBlue = false,
  });

  @override
  Widget build(BuildContext context) {
    final iconWidget = Image.asset(
      'assets/images/sewaroeng_icon.png',
      width: size,
      height: size,
      fit: BoxFit.contain,
      filterQuality: FilterQuality.medium,
      errorBuilder: (_, _, _) => Icon(
        Icons.storefront_rounded,
        color: filledBlue ? AppColors.primary : AppColors.textPrimary,
        size: size * 0.72,
      ),
    );

    if (!filledBlue) {
      return SizedBox(width: size, height: size, child: iconWidget);
    }

    return Container(
      width: size,
      height: size,
      padding: EdgeInsets.all(size * 0.08),
      decoration: BoxDecoration(
        color: Colors.white,
        borderRadius: BorderRadius.circular(size * 0.24),
      ),
      child: iconWidget,
    );
  }
}
