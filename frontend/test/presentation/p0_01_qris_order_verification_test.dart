import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/auth/token_storage.dart';
import 'package:frontend/core/order/order_models.dart';
import 'package:frontend/core/order/order_service.dart';
import 'package:frontend/core/tenant/tenant_service.dart';
import 'package:frontend/presentation/order/order_management_screen.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  MockClient buildOrderMockClient({
    required String paymentStatus,
    bool? verified,
    String status = 'submitted',
    String? saleId,
    String? pickupCode = 'PKP-QR01',
    String? verificationMessage,
  }) {
    final orderJson = {
      'id': 'ord-qris-1',
      'tenant_id': 't-1',
      'outlet_id': 'out-1',
      'sale_id': saleId,
      'order_number': 'ORD-QR01',
      'status': status,
      'payment_method': 'qris',
      'payment_status': paymentStatus,
      'pickup_code': pickupCode,
      'customer_name': 'Sari',
      'total_minor': 45000,
      'source': 'qr_table',
      'table': {'id': 'tbl-1', 'code': 'M01', 'name': 'Meja 1'},
      'items': [
        {
          'id': 'oi-1',
          'product_variant_id': 'var-1',
          'product_name': 'Kopi Susu',
          'variant_name': 'Reguler',
          'quantity': 1,
          'unit_price_minor': 45000,
          'subtotal_minor': 45000,
        },
      ],
    };
    if (verified != null) {
      orderJson['verified'] = verified;
    }
    if (verificationMessage != null) {
      orderJson['verification_message'] = verificationMessage;
    }

    return MockClient((request) async {
      if (request.url.path == '/api/v1/orders' && request.method == 'GET') {
        return http.Response(
          jsonEncode({
            'data': [orderJson],
          }),
          200,
        );
      }
      if ((request.url.path == '/api/v1/orders/pickup/PKP-QR01' ||
              request.url.path == '/api/v1/orders/pickup/ORD-QR01') &&
          request.method == 'GET') {
        return http.Response(jsonEncode({'data': orderJson}), 200);
      }
      return http.Response(jsonEncode({'data': {}}), 200);
    });
  }

  test(
    'QRIS needs explicit server verification and protects legacy pickup data',
    () {
      for (final flag in <Object?>[null, false, 'true', 1]) {
        final order = OrderModel.fromJson({
          'payment_method': 'QRIS',
          'payment_status': 'paid',
          'status': 'completed',
          'verified': ?flag,
          'pickup_code': 'PKP-OLD',
        });
        expect(order.isPaymentSettled, isFalse);
        expect(order.pickupCode, isNull);
        expect(order.toJson()['pickup_code'], isNull);
      }
      expect(
        OrderModel.fromJson({
          'payment_method': 'qris',
          'payment_status': 'paid',
          'verified': null,
        }).isPaymentSettled,
        isFalse,
      );
      for (final method in ['cod', 'qris']) {
        final order = OrderModel.fromJson({
          'payment_method': method,
          'payment_status': method == 'qris' ? 'paid' : 'unpaid',
          'verified': method == 'qris',
          'pickup_code': 'PKP-VALID',
        });
        expect(order.pickupCode, 'PKP-VALID');
        expect(order.isPaymentSettled, method == 'qris');
      }
    },
  );

  test(
    'OrderModel.isQrisUnverified distinguishes unverified, legacy paid-but-unverified, and verified QRIS',
    () {
      const unverified = OrderModel(
        id: '1',
        tenantId: 't1',
        outletId: 'o1',
        orderNumber: 'ORD-1',
        status: 'submitted',
        paymentMethod: 'qris',
        paymentStatus: 'pending_qris',
        verified: false,
        totalMinor: 25000,
      );
      const legacyPaidUnverified = OrderModel(
        id: '2',
        tenantId: 't1',
        outletId: 'o1',
        orderNumber: 'ORD-2',
        status: 'completed',
        paymentMethod: 'qris',
        paymentStatus: 'paid',
        verified: false,
        totalMinor: 25000,
      );
      const needsReview = OrderModel(
        id: '3',
        tenantId: 't1',
        outletId: 'o1',
        orderNumber: 'ORD-3',
        status: 'completed',
        paymentMethod: 'qris',
        paymentStatus: 'needs_review',
        verified: false,
        totalMinor: 25000,
      );
      const verified = OrderModel(
        id: '4',
        tenantId: 't1',
        outletId: 'o1',
        orderNumber: 'ORD-4',
        status: 'submitted',
        paymentMethod: 'qris',
        paymentStatus: 'paid',
        verified: true,
        totalMinor: 25000,
      );

      expect(unverified.isQrisOrder, isTrue);
      expect(unverified.isPaymentSettled, isFalse);
      expect(unverified.isQrisUnverified, isTrue);

      expect(legacyPaidUnverified.isQrisOrder, isTrue);
      expect(legacyPaidUnverified.isPaymentSettled, isFalse);
      expect(legacyPaidUnverified.isQrisUnverified, isTrue);

      expect(needsReview.isQrisOrder, isTrue);
      expect(needsReview.isPaymentSettled, isFalse);
      expect(needsReview.isQrisUnverified, isTrue);

      expect(verified.isQrisOrder, isTrue);
      expect(verified.isPaymentSettled, isTrue);
      expect(verified.isQrisUnverified, isFalse);
    },
  );

  testWidgets(
    'Unverified QRIS order shows honest warning and disables Konfirmasi Pengakhiran without admin settle button',
    (tester) async {
      final apiClient = ApiClient(
        baseUrl: 'http://localhost:8000',
        httpClient: buildOrderMockClient(paymentStatus: 'pending_qris'),
      );
      final tenantService = TenantService(
        apiClient: apiClient,
        tokenStorage: InMemoryTokenStorage(),
      );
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

      expect(find.textContaining('QRIS • Belum Terverifikasi'), findsOneWidget);

      expect(find.textContaining('PKP-QR01'), findsNothing);
      await tester.tap(find.text('Proses Ambil'));
      await tester.pumpAndSettle();

      expect(find.text('QRIS • BELUM TERVERIFIKASI'), findsOneWidget);
      expect(
        find.byKey(const Key('qris_unverified_warning_banner')),
        findsOneWidget,
      );

      final confirmBtn = tester.widget<ElevatedButton>(
        find.widgetWithText(ElevatedButton, 'Konfirmasi Pengakhiran'),
      );
      expect(confirmBtn.onPressed, isNull);
      expect(find.textContaining('Tandai Lunas'), findsNothing);
    },
  );

  testWidgets(
    'Verified QRIS order displays verified badge and enables Konfirmasi Pengakhiran',
    (tester) async {
      final apiClient = ApiClient(
        baseUrl: 'http://localhost:8000',
        httpClient: buildOrderMockClient(paymentStatus: 'paid', verified: true),
      );
      final tenantService = TenantService(
        apiClient: apiClient,
        tokenStorage: InMemoryTokenStorage(),
      );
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

      expect(find.textContaining('QRIS • Terverifikasi'), findsOneWidget);

      await tester.tap(find.text('Proses Ambil'));
      await tester.pumpAndSettle();

      expect(find.text('QRIS • TERVERIFIKASI'), findsOneWidget);
      expect(
        find.byKey(const Key('qris_unverified_warning_banner')),
        findsNothing,
      );

      final confirmBtn = tester.widget<ElevatedButton>(
        find.widgetWithText(ElevatedButton, 'Konfirmasi Pengakhiran'),
      );
      expect(confirmBtn.onPressed, isNotNull);
    },
  );

  testWidgets(
    'Historical completed QRIS order without verified evidence blocks receipt printing and shows standard merchant check banner',
    (tester) async {
      final apiClient = ApiClient(
        baseUrl: 'http://localhost:8000',
        httpClient: buildOrderMockClient(
          paymentStatus: 'needs_review',
          verified: false,
          status: 'completed',
          saleId: 'sale-hist-1',
          pickupCode: null,
          verificationMessage:
              'Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.',
        ),
      );
      final tenantService = TenantService(
        apiClient: apiClient,
        tokenStorage: InMemoryTokenStorage(),
      );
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

      expect(find.textContaining('QRIS • Belum Terverifikasi'), findsOneWidget);
      expect(find.text('Cetak Struk'), findsNothing);

      await tester.tap(find.text('Scan QR Ambil'));
      await tester.pumpAndSettle();
      await tester.enterText(find.byType(TextField).first, 'ORD-QR01');
      await tester.tap(find.text('Cari'));
      await tester.pumpAndSettle();

      expect(find.text('QRIS • BELUM TERVERIFIKASI'), findsOneWidget);
      expect(
        find.byKey(const Key('qris_unverified_warning_banner')),
        findsOneWidget,
      );
      expect(
        find.text(
          'Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.',
        ),
        findsOneWidget,
      );
      expect(find.text('Cetak Struk'), findsNothing);
      expect(find.text('Konfirmasi Pengakhiran'), findsNothing);
    },
  );
}
