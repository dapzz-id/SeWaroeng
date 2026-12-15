import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/auth/auth_service.dart';
import 'package:frontend/core/auth/auth_state.dart';
import 'package:frontend/core/auth/token_storage.dart';
import 'package:frontend/core/dashboard/dashboard_service.dart';
import 'package:frontend/core/device/device_service.dart';
import 'package:frontend/core/notification/notification_service.dart';
import 'package:frontend/core/order/order_service.dart';
import 'package:frontend/core/tenant/tenant_model.dart';
import 'package:frontend/core/tenant/tenant_service.dart';
import 'package:frontend/presentation/dashboard/dashboard_placeholder_screen.dart';
import 'package:frontend/presentation/order/order_management_screen.dart';
import 'package:frontend/presentation/platform/superadmin_portal_screen.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  late Directory tempDir;
  late DeviceService deviceService;

  setUp(() async {
    tempDir = await Directory.systemTemp.createTemp('rbac_kds_test_');
    deviceService = DeviceService(tempDir);
  });

  tearDown(() async {
    try {
      if (await tempDir.exists()) {
        await tempDir.delete(recursive: true);
      }
    } catch (_) {}
  });

  MockClient buildMockClient({List<String>? statusPatchRecorder}) {
    return MockClient((request) async {
      final path = request.url.path;
      if (path == '/api/v1/dashboard') {
        return http.Response(
          jsonEncode({
            'data': {
              'period': {'name': 'today'},
              'kpi': {
                'gross_sales_minor': 1000000,
                'refunds_minor': 0,
                'net_sales_minor': 1000000,
                'transaction_count': 10,
                'average_order_value_minor': 100000,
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
      if (path == '/api/v1/orders' && request.method == 'GET') {
        return http.Response(
          jsonEncode({
            'data': [
              {
                'id': 'ord-1',
                'tenant_id': 't-1',
                'outlet_id': 'out-1',
                'order_number': 'ORD-007',
                'status': 'submitted',
                'total_minor': 35000,
                'source': 'qr_table',
                'table': {'id': 'tbl-1', 'code': 'M07', 'name': 'M07'},
                'items': [
                  {
                    'id': 'oi-1',
                    'product_variant_id': 'pv-1',
                    'product_name': 'Mie Goreng Spesial',
                    'variant_name': 'Pedas',
                    'quantity': 1,
                    'unit_price_minor': 35000,
                    'subtotal_minor': 35000,
                    'notes': 'Tanpa acar',
                  },
                ],
              },
            ],
          }),
          200,
        );
      }
      if (path == '/api/v1/orders/ord-1/status' && request.method == 'PATCH') {
        final decoded = jsonDecode(request.body) as Map<String, dynamic>;
        statusPatchRecorder?.add(decoded['status'] as String);
        return http.Response(jsonEncode({'data': {'id': 'ord-1', 'status': decoded['status']}}), 200);
      }
      if (path.startsWith('/api/v1/platform/tenants')) {
        return http.Response(jsonEncode({'data': []}), 200);
      }
      if (path == '/api/v1/platform/subscription-plans') {
        return http.Response(jsonEncode({'data': []}), 200);
      }
      return http.Response(jsonEncode({'data': []}), 200);
    });
  }

  testWidgets('Dashboard enforces distinct UI permissions for staff, accountant, cashier, and superadmin', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1080, 1920);
    tester.view.devicePixelRatio = 1.0;
    addTearDown(() {
      tester.view.resetPhysicalSize();
      tester.view.resetDevicePixelRatio();
    });

    final apiClient = ApiClient(baseUrl: 'http://localhost:8000', httpClient: buildMockClient());
    final tokenStorage = InMemoryTokenStorage();
    final authService = AuthService(
      apiClient: apiClient,
      tokenStorage: tokenStorage,
      deviceService: deviceService,
    );
    final tenantService = TenantService(apiClient: apiClient, tokenStorage: tokenStorage);

    Future<void> pumpWithRole(String roleSlug, {bool isSuperadmin = false}) async {
      authService.setAuthenticatedUserForTesting(
        AuthUser(
          id: 'u-$roleSlug',
          name: 'User $roleSlug',
          email: '$roleSlug@waroeng.id',
          isSuperadmin: isSuperadmin,
        ),
      );
      await tenantService.setActiveTenant(
        TenantModel(
          id: 't-1',
          name: 'Waroeng Test',
          slug: 'waroeng-test',
          businessType: 'fnb',
          status: 'active',
          role: roleSlug,
        ),
        reloadOutlets: false,
      );
      await tester.pumpWidget(
        MaterialApp(
          home: DashboardPlaceholderScreen(
            tenantService: tenantService,
            authService: authService,
            dashboardService: DashboardService(apiClient: apiClient),
            notificationService: NotificationService(apiClient: apiClient),
          ),
        ),
      );
      await tester.pumpAndSettle();
    }

    // 1. Staff: Catalog only
    await pumpWithRole('staff');
    expect(find.byKey(const Key('dashboard_catalog_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_pos_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_finance_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_employees_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_superadmin_portal_button')), findsNothing);

    // 2. Accountant: Finance, Recipes, AI Copilot — NO POS or Employees
    await pumpWithRole('accountant');
    expect(find.byKey(const Key('dashboard_finance_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_recipes_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_ai_copilot_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_pos_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_orders_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_employees_button')), findsNothing);

    // 3. Cashier: POS, Orders, Tables, Customers — NO Finance or Purchasing or Employees
    await pumpWithRole('cashier');
    expect(find.byKey(const Key('dashboard_pos_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_orders_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_tables_button')), findsOneWidget);
    expect(find.byKey(const Key('dashboard_finance_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_purchasing_button')), findsNothing);
    expect(find.byKey(const Key('dashboard_employees_button')), findsNothing);

    // 4. Superadmin: opens Superadmin SaaS Console
    await pumpWithRole('owner', isSuperadmin: true);
    expect(find.byKey(const Key('dashboard_superadmin_portal_button')), findsOneWidget);
    await tester.tap(find.byKey(const Key('dashboard_superadmin_portal_button')));
    await tester.pumpAndSettle();
    expect(find.byType(SuperadminPortalScreen), findsOneWidget);
  });

  testWidgets('OrderManagementScreen renders submitted KDS ticket and sends accepted status', (
    tester,
  ) async {
    final statusPatches = <String>[];
    final apiClient = ApiClient(
      baseUrl: 'http://localhost:8000',
      httpClient: buildMockClient(statusPatchRecorder: statusPatches),
    );
    final tokenStorage = InMemoryTokenStorage();
    final tenantService = TenantService(apiClient: apiClient, tokenStorage: tokenStorage);
    tenantService.setOutletsForTesting(const []);
    final orderService = OrderService(apiClient: apiClient);
    await orderService.fetchOrders(outletId: 'out-1');

    await tester.pumpWidget(
      MaterialApp(
        home: OrderManagementScreen(
          orderService: orderService,
          tenantService: tenantService,
        ),
      ),
    );
    await tester.pumpAndSettle();

    expect(find.text('#ORD-007'), findsOneWidget);
    expect(find.text('Pesanan Masuk'), findsWidgets);
    expect(find.textContaining('Mie Goreng Spesial'), findsOneWidget);
    expect(find.text('Terima'), findsOneWidget);

    await tester.tap(find.text('Terima'));
    await tester.pumpAndSettle();
    expect(statusPatches, equals(['accepted']));
  });
}
