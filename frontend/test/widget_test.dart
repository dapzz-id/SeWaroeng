import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/auth/auth_service.dart';
import 'package:frontend/core/auth/token_storage.dart';
import 'package:frontend/core/device/device_service.dart';
import 'package:frontend/core/tenant/tenant_service.dart';
import 'package:frontend/main.dart';
import 'package:frontend/presentation/auth/login_screen.dart';
import 'package:frontend/presentation/auth/register_screen.dart';
import 'package:frontend/presentation/landing/landing_screen.dart';

void main() {
  late Directory tempDir;
  late DeviceService deviceService;

  setUp(() async {
    tempDir = await Directory.systemTemp.createTemp('widget_smoke_test_');
    deviceService = DeviceService(tempDir);
  });

  tearDown(() async {
    try {
      if (await tempDir.exists()) {
        await tempDir.delete(recursive: true);
      }
    } catch (_) {}
  });

  testWidgets(
    'SeWaroeng Android/mobile app skips LandingScreen and boots directly into Login and Register',
    (WidgetTester tester) async {
      tester.view.physicalSize = const Size(1280, 900);
      tester.view.devicePixelRatio = 1.0;
      addTearDown(() {
        tester.view.resetPhysicalSize();
        tester.view.resetDevicePixelRatio();
      });

      final tokenStorage = InMemoryTokenStorage();
      final apiClient = ApiClient(baseUrl: 'http://localhost:8000');
      final authService = AuthService(
        apiClient: apiClient,
        tokenStorage: tokenStorage,
        deviceService: deviceService,
      );
      final tenantService = TenantService(
        apiClient: apiClient,
        tokenStorage: tokenStorage,
      );

      await tester.pumpWidget(
        SeWaroengApp(
          apiClient: apiClient,
          authService: authService,
          tenantService: tenantService,
        ),
      );
      await tester.pumpAndSettle();

      // On Android/non-web, skips LandingScreen and boots directly into LoginScreen
      expect(find.byType(LandingScreen), findsNothing);
      expect(find.byType(LoginScreen), findsOneWidget);

      // Switch to `/register`
      await tester.tap(find.byKey(const Key('login_go_to_register_button')));
      await tester.pumpAndSettle();
      expect(find.byType(RegisterScreen), findsOneWidget);
    },
  );
}
