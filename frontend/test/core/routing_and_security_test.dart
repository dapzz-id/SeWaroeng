import 'dart:convert';
import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/auth/auth_service.dart';
import 'package:frontend/core/auth/auth_state.dart';
import 'package:frontend/core/auth/token_storage.dart';
import 'package:frontend/core/device/device_service.dart';
import 'package:frontend/core/routing/app_routes.dart';
import 'package:frontend/core/security/security_validator.dart';
import 'package:frontend/core/tenant/tenant_model.dart';
import 'package:frontend/core/tenant/tenant_service.dart';
import 'package:frontend/main.dart';
import 'package:frontend/presentation/auth/login_screen.dart';
import 'package:frontend/presentation/auth/register_screen.dart';
import 'package:frontend/presentation/common/error_screens.dart';
import 'package:frontend/presentation/dashboard/dashboard_placeholder_screen.dart';
import 'package:frontend/presentation/platform/superadmin_portal_screen.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  late Directory tempDir;
  late DeviceService deviceService;

  setUp(() async {
    tempDir = await Directory.systemTemp.createTemp('routing_sec_test_');
    deviceService = DeviceService(tempDir);
  });

  tearDown(() async {
    try {
      if (await tempDir.exists()) {
        await tempDir.delete(recursive: true);
      }
    } catch (_) {}
  });

  group('OWASP Top 10 SecurityValidator', () {
    test('blocks open redirects and accepts safe relative routes', () {
      expect(SecurityValidator.sanitizeRedirectPath('/dashboard'), '/dashboard');
      expect(SecurityValidator.sanitizeRedirectPath('/pos'), '/pos');
      expect(SecurityValidator.sanitizeRedirectPath('https://evil.com'), isNull);
      expect(SecurityValidator.sanitizeRedirectPath('//evil.com/phish'), isNull);
      expect(SecurityValidator.sanitizeRedirectPath('/\\evil.com'), isNull);
      expect(SecurityValidator.sanitizeRedirectPath('javascript:alert(1)'), isNull);
      expect(SecurityValidator.sanitizeRedirectPath('/pos\r\nSet-Cookie:a=1'), isNull);
    });

    test('enforces Argon2id-compatible password strength and max length DoS guard', () {
      expect(SecurityValidator.validateRegistrationPassword('weak'), isNotNull);
      expect(SecurityValidator.validateRegistrationPassword('alllower123'), isNotNull);
      expect(SecurityValidator.validateRegistrationPassword('NoDigitsHere'), isNotNull);
      expect(SecurityValidator.validateRegistrationPassword('A' * 129), isNotNull);
      expect(SecurityValidator.validateRegistrationPassword('SeWaroeng2026!'), isNull);
    });
  });

  group('Laravel-Style AppRouter Middleware Guards (OWASP A01)', () {
    MockClient createStubClient() {
      return MockClient((request) async {
        final path = request.url.path;
        if (path == '/api/v1/auth/register') {
          return http.Response(
            jsonEncode({
              'data': {
                'user': {
                  'id': 'u-new-1',
                  'name': 'Siti Pemilik',
                  'email': 'siti@warung.id',
                  'phone_number': '+6281234567890',
                  'is_active': true,
                  'is_superadmin': false,
                },
                'token': 'reg-token-123',
              },
              'message': 'User registered successfully.',
            }),
            201,
          );
        }
        if (path == '/api/v1/tenants') {
          return http.Response(jsonEncode({'data': []}), 200);
        }
        if (path == '/api/v1/dashboard') {
          return http.Response(
            jsonEncode({
              'data': {
                'period': {'name': 'today'},
                'kpi': {
                  'gross_sales_minor': 0,
                  'refunds_minor': 0,
                  'net_sales_minor': 0,
                  'transaction_count': 0,
                  'average_order_value_minor': 0,
                },
                'top_products': [],
                'low_stock': [],
                'top_customers': [],
                'payment_summary': {},
                'outlet_summary': [],
                'alerts': {'unread_count': 0, 'has_critical': false},
              },
            }),
            200,
          );
        }
        if (path == '/api/v1/notifications/unread-count') {
          return http.Response(jsonEncode({'data': {'unread_count': 0}}), 200);
        }
        return http.Response(jsonEncode({'data': []}), 200);
      });
    }

    testWidgets(
      'unauthenticated navigation to protected /dashboard redirects to /login',
      (tester) async {
        final apiClient = ApiClient(
          baseUrl: 'http://localhost:8000',
          httpClient: createStubClient(),
        );
        final tokenStorage = InMemoryTokenStorage();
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
            initialRoute: AppRoutes.dashboard,
          ),
        );
        await tester.pumpAndSettle();

        expect(find.byType(LoginScreen), findsOneWidget);
        expect(find.byType(DashboardPlaceholderScreen), findsNothing);
      },
    );

    testWidgets(
      'RBAC middleware blocks cashier from /finance and /admin with 403 ForbiddenScreen',
      (tester) async {
        final apiClient = ApiClient(
          baseUrl: 'http://localhost:8000',
          httpClient: createStubClient(),
        );
        final tokenStorage = InMemoryTokenStorage();
        final authService = AuthService(
          apiClient: apiClient,
          tokenStorage: tokenStorage,
          deviceService: deviceService,
        );
        authService.setAuthenticatedUserForTesting(
          const AuthUser(
            id: 'u-cashier',
            name: 'Kasir Satu',
            email: 'kasir@warung.id',
            isSuperadmin: false,
          ),
        );
        final tenantService = TenantService(
          apiClient: apiClient,
          tokenStorage: tokenStorage,
        );
        await tenantService.setActiveTenant(
          const TenantModel(
            id: 't-1',
            name: 'Warung Berkah',
            slug: 'warung-berkah',
            businessType: 'fnb',
            status: 'active',
            role: 'cashier',
          ),
          reloadOutlets: false,
        );

        await tester.pumpWidget(
          SeWaroengApp(
            key: const ValueKey('cashier_finance_app'),
            apiClient: apiClient,
            authService: authService,
            tenantService: tenantService,
            initialRoute: AppRoutes.finance,
          ),
        );
        await tester.pumpAndSettle();
        expect(find.byType(ForbiddenScreen), findsOneWidget);

        // Also block non-superadmin from /admin
        await tester.pumpWidget(
          SeWaroengApp(
            key: const ValueKey('cashier_admin_app'),
            apiClient: apiClient,
            authService: authService,
            tenantService: tenantService,
            initialRoute: AppRoutes.admin,
          ),
        );
        await tester.pumpAndSettle();
        expect(find.byType(ForbiddenScreen), findsOneWidget);
      },
    );

    testWidgets(
      'unknown URL renders 404 NotFoundScreen and superadmin opens /admin',
      (tester) async {
        final apiClient = ApiClient(
          baseUrl: 'http://localhost:8000',
          httpClient: createStubClient(),
        );
        final tokenStorage = InMemoryTokenStorage();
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
            key: const ValueKey('unknown_route_app'),
            apiClient: apiClient,
            authService: authService,
            tenantService: tenantService,
            initialRoute: '/halaman-tidak-terdaftar',
          ),
        );
        await tester.pumpAndSettle();
        expect(find.byType(NotFoundScreen), findsOneWidget);

        authService.setAuthenticatedUserForTesting(
          const AuthUser(
            id: 'u-root',
            name: 'Platform Admin',
            email: 'admin@sewaroeng.id',
            isSuperadmin: true,
          ),
        );
        await tester.pumpWidget(
          SeWaroengApp(
            key: const ValueKey('superadmin_route_app'),
            apiClient: apiClient,
            authService: authService,
            tenantService: tenantService,
            initialRoute: AppRoutes.admin,
          ),
        );
        await tester.pumpAndSettle();
        expect(find.byType(SuperadminPortalScreen), findsOneWidget);
      },
    );

    testWidgets(
      'RegisterScreen validates password policy and registers a new account via API',
      (tester) async {
        tester.view.physicalSize = const Size(1080, 1400);
        tester.view.devicePixelRatio = 1.0;
        addTearDown(() {
          tester.view.resetPhysicalSize();
          tester.view.resetDevicePixelRatio();
        });

        final apiClient = ApiClient(
          baseUrl: 'http://localhost:8000',
          httpClient: createStubClient(),
        );
        final tokenStorage = InMemoryTokenStorage();
        final authService = AuthService(
          apiClient: apiClient,
          tokenStorage: tokenStorage,
          deviceService: deviceService,
        );

        bool registered = false;
        await tester.pumpWidget(
          MaterialApp(
            home: RegisterScreen(
              authService: authService,
              onRegisterSuccess: () => registered = true,
            ),
          ),
        );
        await tester.pumpAndSettle();

        await tester.enterText(
          find.byKey(const Key('register_name_input')),
          'Siti Pemilik',
        );
        await tester.enterText(
          find.byKey(const Key('register_email_input')),
          'siti@warung.id',
        );
        await tester.enterText(
          find.byKey(const Key('register_phone_input')),
          '081234567890',
        );
        await tester.enterText(
          find.byKey(const Key('register_password_input')),
          'SeWaroeng2026!',
        );
        await tester.enterText(
          find.byKey(const Key('register_confirm_password_input')),
          'SeWaroeng2026!',
        );

        await tester.ensureVisible(
          find.byKey(const Key('register_submit_button')),
        );
        await tester.runAsync(() async {
          await tester.tap(find.byKey(const Key('register_submit_button')));
          for (int i = 0; i < 50; i++) {
            if (authService.state.status != AuthStatus.authenticating &&
                authService.state.status != AuthStatus.unknown) {
              break;
            }
            await Future.delayed(const Duration(milliseconds: 20));
          }
        });
        await tester.pumpAndSettle();

        expect(registered, isTrue);
        expect(authService.state.isAuthenticated, isTrue);
        expect(authService.state.user?.email, equals('siti@warung.id'));
      },
    );
  });
}
