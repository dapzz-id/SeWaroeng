import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/auth/auth_service.dart';
import 'package:frontend/core/auth/token_storage.dart';
import 'package:frontend/core/device/device_service.dart';
import 'package:frontend/core/theme/app_motion.dart';
import 'package:frontend/core/theme/app_theme.dart';
import 'package:frontend/presentation/auth/login_screen.dart';
import 'package:frontend/presentation/landing/landing_screen.dart';

void main() {
  late Directory tempDir;
  late DeviceService deviceService;

  setUp(() async {
    tempDir = await Directory.systemTemp.createTemp('theme_a11y_test_');
    deviceService = DeviceService(tempDir);
  });

  tearDown(() async {
    try {
      if (await tempDir.exists()) {
        await tempDir.delete(recursive: true);
      }
    } catch (_) {}
  });

  test('AppTheme.lightTheme uses warm-neutral enterprise tokens', () {
    final theme = AppTheme.lightTheme;
    expect(theme.brightness, equals(Brightness.light));
    expect(theme.scaffoldBackgroundColor, equals(AppColors.canvas));
    expect(theme.colorScheme.primary, equals(AppColors.primary));
    expect(theme.colorScheme.secondary, equals(AppColors.textPrimary));
    expect(theme.colorScheme.onPrimary, equals(Colors.white));
    expect(theme.colorScheme.onSurface, equals(AppColors.textPrimary));
  });

  testWidgets(
    'LoginScreen renders cleanly with Sky-Azure showcase and zero system jargon',
    (tester) async {
      tester.view.physicalSize = const Size(1280, 900);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      final apiClient = ApiClient(baseUrl: 'http://localhost:8000');
      final authService = AuthService(
        apiClient: apiClient,
        tokenStorage: InMemoryTokenStorage(),
        deviceService: deviceService,
      );

      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.lightTheme,
          scrollBehavior: const AppScrollBehavior(),
          home: LoginScreen(authService: authService),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('Selamat datang!'), findsOneWidget);
      expect(
        find.text(
          'Hanya akun terdaftar dan aktif yang dapat mengakses panel ini.',
        ),
        findsOneWidget,
      );
      expect(find.text('SeWaroeng'), findsNothing);
      expect(find.byKey(const Key('large_text_toggle_button')), findsNothing);
      expect(find.textContaining('Argon2id'), findsNothing);
      expect(find.textContaining('Huruf A+'), findsNothing);
    },
  );

  testWidgets(
    'LandingScreen renders Sky-Azure editorial sections on desktop & mobile without overflow',
    (tester) async {
      tester.view.physicalSize = const Size(1280, 900);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      await tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.lightTheme,
          scrollBehavior: const AppScrollBehavior(),
          home: const LandingScreen(),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.text('SeWaroeng'), findsOneWidget);
      expect(find.text('Rp 28.750.000'), findsOneWidget);
      expect(find.text('Halo, Pemilik Usaha!'), findsOneWidget);
      expect(find.byKey(const Key('landing_login_button')), findsOneWidget);
      expect(find.byKey(const Key('landing_register_button')), findsOneWidget);
      expect(find.byKey(const Key('login_identity_input')), findsNothing);
      expect(find.textContaining('Argon2id'), findsNothing);
      expect(find.textContaining('OWASP'), findsNothing);
      expect(find.textContaining('RBAC'), findsNothing);

      // All FAQs start closed on initial load and can open/close independently
      expect(
        find.textContaining('Kasir tetap berjalan lancar'),
        findsNothing,
      );
      expect(
        find.textContaining('Seluruh menu menggunakan bahasa Indonesia'),
        findsNothing,
      );

      final faq0 = find.byKey(const Key('landing_faq_item_0'));
      final faq1 = find.byKey(const Key('landing_faq_item_1'));
      await tester.ensureVisible(faq0);
      await tester.pumpAndSettle();
      await tester.tap(faq0);
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Kasir tetap berjalan lancar'),
        findsOneWidget,
      );

      // Opening FAQ #1 keeps FAQ #0 open simultaneously
      await tester.ensureVisible(faq1);
      await tester.pumpAndSettle();
      await tester.tap(faq1);
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Kasir tetap berjalan lancar'),
        findsOneWidget,
      );
      expect(
        find.textContaining('Seluruh menu menggunakan bahasa Indonesia'),
        findsOneWidget,
      );

      // Tapping FAQ #0 closes only FAQ #0
      await tester.ensureVisible(faq0);
      await tester.pumpAndSettle();
      await tester.tap(faq0);
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Kasir tetap berjalan lancar'),
        findsNothing,
      );
      expect(
        find.textContaining('Seluruh menu menggunakan bahasa Indonesia'),
        findsOneWidget,
      );

      // Resize to narrow iPhone viewport and verify zero overflow
      tester.view.physicalSize = const Size(390, 844);
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('landing_hero_primary_cta')), findsOneWidget);
    },
  );
}
