import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/payment/pos_payment_service.dart';
import 'package:frontend/core/pos/pos_models.dart';
import 'package:frontend/core/pos/pos_service.dart';
import 'package:frontend/core/receipt/receipt_models.dart';
import 'package:frontend/core/receipt/thermal_receipt_builder.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';

void main() {
  group('PosService F&B Enhancements & ThermalReceiptBuilder', () {
    test('SKU quick lookup, outlet PB1 + Service Charge calculation, and voucher flow', () async {
      final calls = <String>[];
      final mockClient = MockClient((request) async {
        calls.add('${request.method} ${request.url.path}');
        if (request.url.path == '/api/v1/pos/sales' && request.method == 'POST') {
          return http.Response(
            jsonEncode({
              'data': {
                'id': 'sale-open-1',
                'tenant_id': 't-1',
                'outlet_id': 'o-1',
                'reference_number': 'DRAFT-001',
                'status': 'open',
                'subtotal_minor': 50000,
                'discount_minor': 0,
                'tax_minor': 8250,
                'total_minor': 58250,
                'items': [],
              },
            }),
            201,
          );
        }
        if (request.url.path == '/api/v1/pos/sales/sale-open-1/apply-voucher' &&
            request.method == 'POST') {
          return http.Response(
            jsonEncode({
              'data': {
                'id': 'sale-open-1',
                'tenant_id': 't-1',
                'outlet_id': 'o-1',
                'reference_number': 'DRAFT-001',
                'status': 'open',
                'subtotal_minor': 50000,
                'discount_minor': 10000,
                'tax_minor': 0,
                'total_minor': 40000,
                'items': [],
              },
            }),
            200,
          );
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://localhost:8000', httpClient: mockClient);
      final posService = PosService(apiClient: apiClient);

      const product = PosCatalogProduct(
        id: 'prod-1',
        name: 'Kopi Susu Gula Aren',
        variants: [
          PosCatalogVariant(
            id: 'var-1',
            name: 'Regular',
            sku: 'KSGA-REG',
            resolvedPrice: PosCatalogPrice(priceId: 'p-1', amount: 25000, currency: 'IDR'),
          ),
        ],
        modifierGroups: [],
      );

      posService.addToCart(product: product, variant: product.variants.first, quantity: 2);
      posService.configureOutletRates(taxRatePercent: 10, serviceChargePercent: 5);
      posService.setOrderChannel('dine_in');
      posService.setTableLabel('Meja 07');

      // After-discount = 50,000; Service = 5% (2,500); PB1 = 10% of 52,500 (5,250) -> Tax = 7,750
      expect(posService.cartSubtotalMinor, equals(50000));
      expect(posService.computedServiceChargeMinor, equals(2500));
      expect(posService.computedPb1TaxMinor, equals(5250));
      expect(posService.taxMinor, equals(7750));
      expect(posService.cartTotalMinor, equals(57750));
      expect(posService.effectiveNotes, contains('[Dine-In • Meja 07]'));

      final applied = await posService.applyVoucherToOpenSale(
        outletId: 'o-1',
        voucherCode: 'HEMAT10K',
      );
      expect(applied, isTrue);
      expect(posService.discountMinor, equals(10000));
      expect(posService.appliedVoucherCode, equals('HEMAT10K'));
      expect(calls, contains('POST /api/v1/pos/sales'));
      expect(calls, contains('POST /api/v1/pos/sales/sale-open-1/apply-voucher'));
    });

    test('PosPaymentService createAndProcessPayment and syncPaymentStatus hit /api/v1/payments', () async {
      final mockClient = MockClient((request) async {
        if (request.url.path == '/api/v1/payments' && request.method == 'POST') {
          return http.Response(
            jsonEncode({
              'data': {
                'id': 'pay-1',
                'sale_id': 'sale-1',
                'reference_number': 'PAY-001',
                'status': 'pending',
                'amount_minor': 50000,
                'currency': 'IDR',
                'method': 'qris',
                'provider': 'midtrans',
              },
            }),
            201,
          );
        }
        if (request.url.path == '/api/v1/payments/pay-1/process' && request.method == 'POST') {
          return http.Response(
            jsonEncode({
              'data': {
                'id': 'pay-1',
                'sale_id': 'sale-1',
                'reference_number': 'PAY-001',
                'status': 'processing',
                'amount_minor': 50000,
                'currency': 'IDR',
                'method': 'qris',
                'provider': 'midtrans',
                'metadata': {'qr_string': '000201QRIS_SAMPLE'},
              },
            }),
            200,
          );
        }
        if (request.url.path == '/api/v1/sales/sale-1/payments' && request.method == 'GET') {
          return http.Response(
            jsonEncode({
              'data': {
                'summary': {
                  'sale_total_minor': 50000,
                  'paid_minor': 50000,
                  'refunded_minor': 0,
                  'outstanding_minor': 0,
                  'is_fully_paid': true,
                },
                'payments': [
                  {
                    'id': 'pay-1',
                    'sale_id': 'sale-1',
                    'reference_number': 'PAY-001',
                    'status': 'succeeded',
                    'amount_minor': 50000,
                    'currency': 'IDR',
                    'method': 'qris',
                    'provider': 'midtrans',
                  },
                ],
              },
            }),
            200,
          );
        }
        if (request.url.path == '/api/v1/payments/pay-1/sync-status' && request.method == 'POST') {
          return http.Response(
            jsonEncode({
              'data': {
                'id': 'pay-1',
                'sale_id': 'sale-1',
                'reference_number': 'PAY-001',
                'status': 'succeeded',
                'amount_minor': 50000,
                'currency': 'IDR',
                'method': 'qris',
                'provider': 'midtrans',
              },
            }),
            200,
          );
        }
        return http.Response('Not Found', 404);
      });

      final apiClient = ApiClient(baseUrl: 'http://localhost:8000', httpClient: mockClient);
      final paymentService = PosPaymentService(apiClient: apiClient);

      final processed = await paymentService.createAndProcessPayment(
        saleId: 'sale-1',
        amountMinor: 50000,
        method: 'qris',
        provider: 'midtrans',
      );
      expect(processed, isNotNull);
      expect(processed!.instructions?.qrString, equals('000201QRIS_SAMPLE'));
      expect(paymentService.lastSummary?.isFullyPaid, isTrue);

      final synced = await paymentService.syncPaymentStatus('pay-1');
      expect(synced?.isSucceeded, isTrue);
    });

    test('ThermalReceiptBuilder builds 58mm/80mm formatted text and ESC/POS frame bytes', () {
      final receipt = ReceiptModel(
        receiptNumber: 'STRUK-2026-001',
        saleReferenceNumber: 'POS-001',
        issuedAt: DateTime(2026, 11, 17, 14, 30),
        businessName: 'Waroeng Nusantara',
        outletName: 'Cabang Sudirman',
        cashierName: 'Rina',
        items: const [
          ReceiptItemModel(
            name: 'Nasi Goreng Kampung',
            variantName: 'Pedas',
            quantity: 2,
            unitPriceMinor: 25000,
            discountMinor: 0,
            subtotalMinor: 50000,
          ),
        ],
        subtotalMinor: 50000,
        discountMinor: 0,
        taxMinor: 5000,
        totalMinor: 55000,
        payments: const [
          ReceiptPaymentModel(
            method: 'cash',
            amountMinor: 100000,
            status: 'succeeded',
            changeMinor: 45000,
          ),
        ],
        status: 'finalized',
      );

      final text58 = ThermalReceiptBuilder.buildReceiptText(receipt, paperWidthMm: 58);
      expect(text58, contains('WAROENG NUSANTARA'));
      expect(text58, contains('STRUK-2026-001'));
      expect(text58, contains('Nasi Goreng Kampung (Pedas)'));
      expect(text58, contains('Rp 55.000'));
      expect(text58, contains('Rp 45.000'));

      final bytes = ThermalReceiptBuilder.buildEscPosBytes(receipt, paperWidthMm: 80);
      expect(bytes.take(2), equals([0x1B, 0x40])); // ESC @ init
      expect(bytes.sublist(bytes.length - 4), equals([0x1D, 0x56, 0x41, 0x03])); // GS V A 3 cut
    });
  });
}
