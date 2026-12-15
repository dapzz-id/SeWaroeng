import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../api/api_client.dart';
import 'payment_models.dart';

/// Snapshot of payments and outstanding balance for a finalized POS sale.
@immutable
class SalePaymentsBundle {
  final SalePaymentSummary summary;
  final List<SalePaymentRecord> payments;

  const SalePaymentsBundle({
    required this.summary,
    required this.payments,
  });
}

/// Handles POS payment creation, provider execution, status polling, and split tenders.
class PosPaymentService extends ChangeNotifier {
  final ApiClient apiClient;
  final Uuid _uuid = const Uuid();

  bool _isProcessing = false;
  String? _errorMessage;
  SalePaymentRecord? _lastPayment;
  SalePaymentSummary? _lastSummary;

  bool get isProcessing => _isProcessing;
  String? get errorMessage => _errorMessage;
  SalePaymentRecord? get lastPayment => _lastPayment;
  SalePaymentSummary? get lastSummary => _lastSummary;

  PosPaymentService({required this.apiClient});

  void _setProcessing(bool value) {
    _isProcessing = value;
    notifyListeners();
  }

  void _setError(String? message) {
    _errorMessage = message;
    notifyListeners();
  }

  /// Create a payment record for [saleId] and immediately process it through [provider].
  Future<SalePaymentRecord?> createAndProcessPayment({
    required String saleId,
    required int amountMinor,
    required String method,
    String? provider,
    Map<String, dynamic>? options,
    Map<String, dynamic>? metadata,
  }) async {
    _setProcessing(true);
    _setError(null);

    try {
      final createRes = await apiClient.post<Map<String, dynamic>>(
        '/api/v1/payments',
        idempotencyKey: _uuid.v7(),
        body: {
          'sale_id': saleId,
          'amount_minor': amountMinor,
          'method': method,
          'provider': ?provider,
          'client_reference': _uuid.v7(),
          'metadata': ?metadata,
        },
      );

      if (!createRes.isSuccess || createRes.data == null) {
        _setError(createRes.message ?? 'Gagal membuat catatan pembayaran.');
        return null;
      }

      final created = SalePaymentRecord.fromJson(createRes.data!);
      if (created.id.isEmpty) {
        _setError('ID pembayaran tidak valid dari server.');
        return null;
      }

      final processRes = await apiClient.post<Map<String, dynamic>>(
        '/api/v1/payments/${created.id}/process',
        idempotencyKey: _uuid.v7(),
        body: {
          if (options != null && options.isNotEmpty) 'options': options,
        },
      );

      if (!processRes.isSuccess || processRes.data == null) {
        _setError(processRes.message ?? 'Gagal memproses pembayaran.');
        _lastPayment = created;
        return created;
      }

      final processed = SalePaymentRecord.fromJson(processRes.data!);
      _lastPayment = processed;
      await fetchSalePayments(saleId);
      return processed;
    } catch (e) {
      _setError('Kesalahan pembayaran: $e');
      return null;
    } finally {
      _setProcessing(false);
    }
  }

  /// Synchronize pending async payment (such as QRIS or VA) with provider.
  Future<SalePaymentRecord?> syncPaymentStatus(String paymentId) async {
    _setProcessing(true);
    _setError(null);

    try {
      final res = await apiClient.post<Map<String, dynamic>>(
        '/api/v1/payments/$paymentId/sync-status',
        idempotencyKey: _uuid.v7(),
      );

      if (res.isSuccess && res.data != null) {
        final record = SalePaymentRecord.fromJson(res.data!);
        _lastPayment = record;
        if (record.saleId.isNotEmpty) {
          await fetchSalePayments(record.saleId);
        }
        return record;
      }
      _setError(res.message ?? 'Gagal memeriksa status pembayaran.');
      return null;
    } catch (e) {
      _setError('Gagal sinkronisasi pembayaran: $e');
      return null;
    } finally {
      _setProcessing(false);
    }
  }

  /// Retrieve all payment records and settlement summary for [saleId].
  Future<SalePaymentsBundle?> fetchSalePayments(String saleId) async {
    try {
      final res = await apiClient.get<Map<String, dynamic>>(
        '/api/v1/sales/$saleId/payments',
      );
      if (!res.isSuccess || res.data == null) return null;

      final data = res.data!;
      final summaryJson = data['summary'] as Map<String, dynamic>? ?? const {};
      final summary = SalePaymentSummary.fromJson(summaryJson);
      final rawPayments = data['payments'] as List<dynamic>? ?? const [];
      final payments = rawPayments
          .whereType<Map<String, dynamic>>()
          .map(SalePaymentRecord.fromJson)
          .toList();

      _lastSummary = summary;
      notifyListeners();
      return SalePaymentsBundle(summary: summary, payments: payments);
    } catch (_) {
      return null;
    }
  }

  /// Cancel an unfinalized payment intent.
  Future<bool> cancelPayment(String paymentId, {String? reason}) async {
    _setProcessing(true);
    _setError(null);

    try {
      final res = await apiClient.post<Map<String, dynamic>>(
        '/api/v1/payments/$paymentId/cancel',
        idempotencyKey: _uuid.v7(),
        body: {
          if (reason != null && reason.isNotEmpty) 'reason': reason,
        },
      );
      if (res.isSuccess) return true;
      _setError(res.message ?? 'Gagal membatalkan pembayaran.');
      return false;
    } catch (e) {
      _setError('Gagal membatalkan pembayaran: $e');
      return false;
    } finally {
      _setProcessing(false);
    }
  }
}
