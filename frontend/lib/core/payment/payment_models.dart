class PaymentProviderDefinition {
  final String id;
  final String provider;
  final String displayName;
  final bool isEnabled;
  final List<String> supportedMethods;
  final Map<String, dynamic> capabilities;

  PaymentProviderDefinition({
    required this.id,
    required this.provider,
    required this.displayName,
    required this.isEnabled,
    required this.supportedMethods,
    required this.capabilities,
  });

  factory PaymentProviderDefinition.fromJson(Map<String, dynamic> json) {
    return PaymentProviderDefinition(
      id: json['id'] as String? ?? '',
      provider: json['provider'] as String? ?? '',
      displayName: json['display_name'] as String? ?? '',
      isEnabled: json['is_enabled'] as bool? ?? true,
      supportedMethods: (json['supported_methods'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          [],
      capabilities: (json['capabilities'] as Map<String, dynamic>?) ?? {},
    );
  }
}

class TenantPaymentConnection {
  final String id;
  final String tenantId;
  final String provider;
  final String environment;
  final String status;
  final bool isDefault;
  final String merchantIdentifier;
  final Map<String, String> maskedCredentials;
  final String verificationStatus;
  final DateTime? verifiedAt;
  final String? lastErrorCode;
  final String? lastErrorMessage;

  TenantPaymentConnection({
    required this.id,
    required this.tenantId,
    required this.provider,
    required this.environment,
    required this.status,
    required this.isDefault,
    required this.merchantIdentifier,
    required this.maskedCredentials,
    required this.verificationStatus,
    this.verifiedAt,
    this.lastErrorCode,
    this.lastErrorMessage,
  });

  factory TenantPaymentConnection.fromJson(Map<String, dynamic> json) {
    return TenantPaymentConnection(
      id: json['id'] as String? ?? '',
      tenantId: json['tenant_id'] as String? ?? '',
      provider: json['provider'] as String? ?? '',
      environment: json['environment'] as String? ?? 'sandbox',
      status: json['status'] as String? ?? 'active',
      isDefault: json['is_default'] as bool? ?? false,
      merchantIdentifier: json['merchant_identifier'] as String? ?? '',
      maskedCredentials: (json['masked_credentials'] as Map<String, dynamic>?)
              ?.map((k, v) => MapEntry(k, v.toString())) ??
          {},
      verificationStatus: json['verification_status'] as String? ?? 'unverified',
      verifiedAt: json['verified_at'] != null
          ? DateTime.tryParse(json['verified_at'].toString())
          : null,
      lastErrorCode: json['last_error_code'] as String?,
      lastErrorMessage: json['last_error_message'] as String?,
    );
  }
}

class NormalizedPaymentResponse {
  final String status;
  final String? providerReference;
  final String? paymentUrl;
  final String? vaNumber;
  final String? qrString;
  final String? appUrl;
  final DateTime? expiresAt;
  final String? responseCode;
  final String? statusMessage;

  NormalizedPaymentResponse({
    required this.status,
    this.providerReference,
    this.paymentUrl,
    this.vaNumber,
    this.qrString,
    this.appUrl,
    this.expiresAt,
    this.responseCode,
    this.statusMessage,
  });

  factory NormalizedPaymentResponse.fromResponsePayload(
    String status,
    String? providerReference,
    String? responseCode,
    Map<String, dynamic>? payload,
  ) {
    return NormalizedPaymentResponse(
      status: status,
      providerReference: providerReference ?? payload?['reference'] as String?,
      paymentUrl: payload?['payment_url'] as String?,
      vaNumber: payload?['va_number'] as String?,
      qrString: payload?['qr_string'] as String?,
      appUrl: payload?['app_url'] as String?,
      expiresAt: payload?['expires_at'] != null
          ? DateTime.tryParse(payload!['expires_at'].toString())
          : null,
      responseCode: responseCode ?? payload?['response_code'] as String?,
      statusMessage: payload?['status_message'] as String?,
    );
  }
}

class SalePaymentRecord {
  final String id;
  final String saleId;
  final String referenceNumber;
  final String status;
  final int amountMinor;
  final String currency;
  final String method;
  final String provider;
  final String? providerPaymentId;
  final NormalizedPaymentResponse? instructions;
  final DateTime? paidAt;

  const SalePaymentRecord({
    required this.id,
    required this.saleId,
    required this.referenceNumber,
    required this.status,
    required this.amountMinor,
    required this.currency,
    required this.method,
    required this.provider,
    this.providerPaymentId,
    this.instructions,
    this.paidAt,
  });

  bool get isSucceeded => status == 'succeeded';
  bool get isPendingOrProcessing => status == 'pending' || status == 'processing';

  factory SalePaymentRecord.fromJson(Map<String, dynamic> json) {
    Map<String, dynamic>? latestPayload;
    final attempts = json['attempts'] as List<dynamic>?;
    if (attempts != null && attempts.isNotEmpty) {
      final last = attempts.last;
      if (last is Map<String, dynamic> && last['response_payload'] is Map<String, dynamic>) {
        latestPayload = last['response_payload'] as Map<String, dynamic>;
      }
    }
    if (latestPayload == null && json['metadata'] is Map<String, dynamic>) {
      latestPayload = json['metadata'] as Map<String, dynamic>;
    }

    final status = json['status'] as String? ?? 'pending';
    final providerRef = json['provider_payment_id'] as String?;

    return SalePaymentRecord(
      id: json['id'] as String? ?? '',
      saleId: json['sale_id'] as String? ?? '',
      referenceNumber: json['reference_number'] as String? ?? '',
      status: status,
      amountMinor: (json['amount_minor'] as num?)?.toInt() ?? 0,
      currency: json['currency'] as String? ?? 'IDR',
      method: json['method'] as String? ?? 'cash',
      provider: json['provider'] as String? ?? 'manual',
      providerPaymentId: providerRef,
      instructions: latestPayload != null
          ? NormalizedPaymentResponse.fromResponsePayload(
              status,
              providerRef,
              null,
              latestPayload,
            )
          : null,
      paidAt: json['paid_at'] != null
          ? DateTime.tryParse(json['paid_at'].toString())
          : null,
    );
  }
}

class SalePaymentSummary {
  final int saleTotalMinor;
  final int paidMinor;
  final int refundedMinor;
  final int outstandingMinor;
  final bool isFullyPaid;

  const SalePaymentSummary({
    required this.saleTotalMinor,
    required this.paidMinor,
    required this.refundedMinor,
    required this.outstandingMinor,
    required this.isFullyPaid,
  });

  factory SalePaymentSummary.fromJson(Map<String, dynamic> json) {
    final total = (json['sale_total_minor'] as num?)?.toInt() ??
        (json['total_minor'] as num?)?.toInt() ??
        0;
    final paid = (json['paid_minor'] as num?)?.toInt() ?? 0;
    final refunded = (json['refunded_minor'] as num?)?.toInt() ?? 0;
    final outstanding = (json['outstanding_minor'] as num?)?.toInt() ??
        (total - paid > 0 ? total - paid : 0);

    return SalePaymentSummary(
      saleTotalMinor: total,
      paidMinor: paid,
      refundedMinor: refunded,
      outstandingMinor: outstanding,
      isFullyPaid: json['is_fully_paid'] as bool? ?? outstanding == 0,
    );
  }
}
