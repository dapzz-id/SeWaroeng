class OrderItemModel {
  final String id;
  final String? productVariantId;
  final String productName;
  final String? variantName;
  final double quantity;
  final int unitPriceMinor;
  final int subtotalMinor;
  final String? notes;
  final List<String> modifierLabels;

  const OrderItemModel({
    required this.id,
    this.productVariantId,
    required this.productName,
    this.variantName,
    required this.quantity,
    required this.unitPriceMinor,
    required this.subtotalMinor,
    this.notes,
    this.modifierLabels = const [],
  });

  factory OrderItemModel.fromJson(Map<String, dynamic> json) {
    final rawMods = json['modifiers'] as List<dynamic>? ?? const [];
    final modLabels = rawMods
        .map((m) {
          if (m is String) return m;
          if (m is Map<String, dynamic>) {
            return (m['name'] ?? m['modifier_name'] ?? m['label'] ?? '')
                .toString();
          }
          return '';
        })
        .where((s) => s.isNotEmpty)
        .toList();

    return OrderItemModel(
      id: json['id'] as String? ?? '',
      productVariantId: json['product_variant_id'] as String?,
      productName: json['product_name'] as String? ?? 'Item',
      variantName: json['variant_name'] as String?,
      quantity: (json['quantity'] as num?)?.toDouble() ?? 1.0,
      unitPriceMinor: json['unit_price_minor'] as int? ?? 0,
      subtotalMinor: json['subtotal_minor'] as int? ?? 0,
      notes: json['notes'] as String?,
      modifierLabels: modLabels,
    );
  }

  Map<String, dynamic> toJson() => {
    'id': id,
    'product_variant_id': productVariantId,
    'product_name': productName,
    'variant_name': variantName,
    'quantity': quantity,
    'unit_price_minor': unitPriceMinor,
    'subtotal_minor': subtotalMinor,
    'notes': notes,
    'modifiers': modifierLabels,
  };
}

class OrderModel {
  final String id;
  final String tenantId;
  final String outletId;
  final String? tableId;
  final String? tableName;
  final String? saleId;
  final String orderNumber;
  final String
  status; // 'submitted', 'accepted', 'preparing', 'ready', 'served', 'converted', 'completed', 'cancelled'
  final String paymentMethod; // 'qris' | 'cod'
  final String
  paymentStatus; // 'unpaid' | 'pending_qris' | 'needs_review' | 'paid'
  final bool? verified;
  final String? verificationStatus;
  final String? verificationMessage;
  final String? _pickupCode;
  final String? customerName;
  final int totalMinor;
  final String? customerNotes;
  final String? source;
  final List<OrderItemModel> items;
  final String? createdAt;

  const OrderModel({
    required this.id,
    required this.tenantId,
    required this.outletId,
    this.tableId,
    this.tableName,
    this.saleId,
    required this.orderNumber,
    required this.status,
    this.paymentMethod = 'cod',
    this.paymentStatus = 'unpaid',
    this.verified,
    this.verificationStatus,
    this.verificationMessage,
    this._pickupCode,
    this.customerName,
    required this.totalMinor,
    this.customerNotes,
    this.source,
    this.items = const [],
    this.createdAt,
  });

  String? get pickupCode => isQrisUnverified ? null : _pickupCode;
  bool get isQrisOrder => paymentMethod.trim().toLowerCase() == 'qris';
  bool get isPaymentSettled =>
      paymentStatus.toLowerCase() == 'paid' &&
      (!isQrisOrder ||
          (verified == true && status.toLowerCase() != 'cancelled'));
  bool get isQrisUnverified => isQrisOrder && !isPaymentSettled;

  factory OrderModel.fromJson(Map<String, dynamic> json) {
    final rawVerified = json['verified'];
    return OrderModel(
      id: json['id'] as String? ?? '',
      tenantId: json['tenant_id'] as String? ?? '',
      outletId: json['outlet_id'] as String? ?? '',
      tableId: json['table_id'] as String?,
      tableName: json['table'] is Map<String, dynamic>
          ? (json['table']['name'] as String?)
          : (json['table_name'] as String?),
      saleId: json['sale_id'] as String?,
      orderNumber: json['order_number'] as String? ?? '',
      status: json['status'] as String? ?? 'submitted',
      paymentMethod: (json['payment_method'] as String?) ?? 'cod',
      paymentStatus: (json['payment_status'] as String?) ?? 'unpaid',
      verified: rawVerified is bool ? rawVerified : null,
      verificationStatus: json['verification_status'] as String?,
      verificationMessage: json['verification_message'] as String?,
      pickupCode: json['pickup_code'] as String?,
      customerName: json['customer_name'] as String?,
      totalMinor: (json['total_minor'] as num?)?.toInt() ?? 0,
      customerNotes: json['customer_notes'] as String?,
      source: json['source'] as String?,
      items:
          (json['items'] as List<dynamic>?)
              ?.map((e) => OrderItemModel.fromJson(e as Map<String, dynamic>))
              .toList() ??
          const [],
      createdAt: json['created_at'] as String?,
    );
  }

  Map<String, dynamic> toJson() => {
    'id': id,
    'tenant_id': tenantId,
    'outlet_id': outletId,
    'table_id': tableId,
    'sale_id': saleId,
    'order_number': orderNumber,
    'status': status,
    'payment_method': paymentMethod,
    'payment_status': paymentStatus,
    'verified': verified,
    'verification_status': verificationStatus,
    'verification_message': verificationMessage,
    'pickup_code': pickupCode,
    'customer_name': customerName,
    'total_minor': totalMinor,
    'customer_notes': customerNotes,
    'source': source,
    'items': items.map((i) => i.toJson()).toList(),
  };
}

class PickupCompletionResult {
  final String orderId;
  final String orderNumber;
  final String? pickupCode;
  final String saleId;
  final String? receiptNumber;
  final String? queueNumber;
  final String paymentMethod;
  final int totalMinor;
  final String status;

  const PickupCompletionResult({
    required this.orderId,
    required this.orderNumber,
    this.pickupCode,
    required this.saleId,
    this.receiptNumber,
    this.queueNumber,
    required this.paymentMethod,
    required this.totalMinor,
    required this.status,
  });

  factory PickupCompletionResult.fromJson(Map<String, dynamic> json) {
    return PickupCompletionResult(
      orderId: (json['order_id'] as String?) ?? '',
      orderNumber: (json['order_number'] as String?) ?? '',
      pickupCode: json['pickup_code'] as String?,
      saleId: (json['sale_id'] as String?) ?? '',
      receiptNumber: json['receipt_number'] as String?,
      queueNumber: json['queue_number'] as String?,
      paymentMethod: (json['payment_method'] as String?) ?? 'cod',
      totalMinor: (json['total_minor'] as num?)?.toInt() ?? 0,
      status: (json['status'] as String?) ?? 'completed',
    );
  }
}
