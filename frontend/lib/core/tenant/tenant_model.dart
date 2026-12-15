class TenantModel {
  final String id;
  final String name;
  final String slug;
  final String businessType;
  final String status;
  final String? phone;
  final String? email;
  final String? description;
  final String? addressLine;
  final String? city;
  final String? province;
  final String? postalCode;
  final String countryCode;
  final double? latitude;
  final double? longitude;
  final String currency;
  final String timezone;
  final String? role;
  final String outletAccess;
  final List<String> assignedOutletIds;
  final List<String> permissions;
  final Map<String, dynamic> settings;

  const TenantModel({
    required this.id,
    required this.name,
    required this.slug,
    this.businessType = 'fnb',
    this.status = 'active',
    this.phone,
    this.email,
    this.description,
    this.addressLine,
    this.city,
    this.province,
    this.postalCode,
    this.countryCode = 'ID',
    this.latitude,
    this.longitude,
    this.currency = 'IDR',
    this.timezone = 'Asia/Jakarta',
    this.role,
    this.outletAccess = 'all',
    this.assignedOutletIds = const [],
    this.permissions = const [],
    this.settings = const {},
  });

  String get normalizedRole => (role ?? 'owner').toLowerCase();
  bool get isOwner => normalizedRole == 'owner' || permissions.contains('*');

  /// Configurable business feature keys so any merchant (toko bangunan, warung,
  /// toko kelontong, kafe, restoran) can show only the modules they need.
  static const List<Map<String, String>> configurableFeatures = [
    {
      'key': 'stock_opname',
      'label': 'Stock Opname (Inti & Eceran)',
      'subtitle': 'Audit fisik stok barang grosir/inti dan eceran',
    },
    {
      'key': 'purchasing',
      'label': 'Pembelian & Supplier (PO)',
      'subtitle': 'Catat kulakan, supplier, dan penerimaan barang',
    },
    {
      'key': 'finance',
      'label': 'Keuangan & Laporan',
      'subtitle': 'Pencatatan pengeluaran, arus kas, dan laporan usaha',
    },
    {
      'key': 'shifts',
      'label': 'Shift & Laci Kasir',
      'subtitle': 'Kontrol buka/tutup kasir dan selisih uang tunai',
    },
    {
      'key': 'customers_loyalty',
      'label': 'Pelanggan & Poin Loyalitas',
      'subtitle': 'Database pelanggan tetap dan promo poin',
    },
    {
      'key': 'tables',
      'label': 'Meja & Reservasi',
      'subtitle': 'Denah meja dan booking tempat (untuk restoran/kafe)',
    },
    {
      'key': 'orders_kds',
      'label': 'Dapur & Antrean Pesanan',
      'subtitle': 'Layar antrean masak dapur dan barista',
    },
    {
      'key': 'recipes',
      'label': 'Resep & Bahan Baku (BOM)',
      'subtitle': 'Hitung HPP dan potong stok bahan baku otomatis',
    },
    {
      'key': 'employees',
      'label': 'Karyawan & Hak Akses',
      'subtitle': 'Kelola akun staf kasir, gudang, dan manajer',
    },
    {
      'key': 'outlets',
      'label': 'Multi-Cabang / Outlet',
      'subtitle': 'Kelola lebih dari satu lokasi toko atau gudang',
    },
    {
      'key': 'ai_copilot',
      'label': 'Asisten Pintar AI',
      'subtitle': 'Tanya ringkasan penjualan, stok menipis, dan saran usaha',
    },
  ];

  static Map<String, bool> defaultModulesForBusinessType(String businessType) {
    final isRetailOrService =
        businessType == 'retail' ||
        businessType == 'online_seller' ||
        businessType == 'service';
    return {
      'stock_opname': true,
      'purchasing': true,
      'finance': true,
      'shifts': true,
      'customers_loyalty': true,
      'tables': !isRetailOrService,
      'orders_kds': !isRetailOrService,
      'recipes': !isRetailOrService && businessType != 'production' ? true : (businessType == 'production'),
      'employees': true,
      'outlets': true,
      'ai_copilot': true,
    };
  }

  Map<String, bool> get enabledModules {
    final defaults = defaultModulesForBusinessType(businessType);
    final raw = settings['enabled_modules'];
    if (raw is Map) {
      for (final entry in raw.entries) {
        if (entry.value is bool) {
          defaults[entry.key.toString()] = entry.value as bool;
        }
      }
    }
    return defaults;
  }

  bool isFeatureEnabled(String featureKey) {
    final raw = settings['enabled_modules'];
    if (raw is Map && raw.containsKey(featureKey) && raw[featureKey] is bool) {
      return raw[featureKey] as bool;
    }
    return defaultModulesForBusinessType(businessType)[featureKey] ?? true;
  }

  /// Evaluates permission using server-authoritative permission list when present,
  /// with a canonical role fallback matching backend DatabaseSeeder.
  bool hasPermission(String permission) {
    if (isOwner) return true;
    if (permissions.isNotEmpty) {
      return permissions.contains(permission);
    }
    return _fallbackPermissionsForRole(normalizedRole).contains(permission);
  }

  bool hasAnyPermission(Iterable<String> requiredPermissions) {
    if (isOwner) return true;
    for (final perm in requiredPermissions) {
      if (hasPermission(perm)) return true;
    }
    return false;
  }

  static Set<String> _fallbackPermissionsForRole(String roleSlug) {
    switch (roleSlug) {
      case 'manager':
        return {
          'pos.sell', 'pos.view', 'pos.create', 'pos.finalize', 'pos.cancel',
          'pos.history.view', 'pos.discount', 'pos.refund', 'pos.void',
          'inventory.view', 'inventory.adjust', 'inventory.opname.create',
          'inventory.opname.review', 'inventory.opname.approve',
          'inventory.transfer.create', 'inventory.transfer.approve',
          'inventory.transfer.receive', 'inventory.location.manage',
          'inventory.threshold.manage', 'report.view', 'booking.manage',
          'booking.view', 'table.view', 'table.manage', 'order.view',
          'order.manage', 'catalog.view', 'catalog.create', 'catalog.update',
          'catalog.archive', 'catalog.modifier.manage',
          'catalog.category.manage', 'purchasing.view',
          'purchasing.supplier.manage', 'purchasing.create',
          'purchasing.update', 'purchasing.submit', 'purchasing.approve',
          'purchasing.receive', 'purchasing.cancel', 'recipe.view',
          'recipe.create', 'recipe.update', 'recipe.publish', 'recipe.archive',
          'payment.view', 'payment.create', 'payment.process', 'payment.refund',
          'payment.cancel', 'payment.reconcile', 'shift.view', 'shift.open',
          'shift.close', 'cash.view', 'cash.in', 'cash.out', 'cash.adjust',
          'customer.view', 'customer.create', 'customer.update',
          'customer.history.view', 'receipt.view', 'receipt.reprint',
          'finance.expense.view', 'finance.expense.create',
          'finance.expense.update', 'finance.expense.post',
          'finance.report.view', 'dashboard.view', 'notification.view',
          'notification.read', 'loyalty.view', 'loyalty.manage',
          'loyalty.redeem', 'loyalty.report', 'whatsapp.view',
          'whatsapp.manage', 'whatsapp.send',
        };
      case 'cashier':
        return {
          'pos.sell', 'pos.view', 'pos.create', 'pos.finalize',
          'pos.history.view', 'pos.discount', 'catalog.view', 'inventory.view',
          'payment.view', 'payment.create', 'payment.process', 'shift.view',
          'shift.open', 'shift.close', 'cash.view', 'cash.in', 'cash.out',
          'customer.view', 'customer.create', 'customer.update',
          'customer.history.view', 'receipt.view', 'receipt.reprint',
          'notification.view', 'notification.read', 'table.view',
          'table.manage', 'booking.view', 'booking.manage', 'order.view',
          'order.manage', 'loyalty.view', 'loyalty.redeem', 'whatsapp.view',
          'whatsapp.send',
        };
      case 'accountant':
        return {
          'finance.view', 'finance.edit', 'finance.expense.view',
          'finance.expense.create', 'finance.expense.update',
          'finance.expense.post', 'finance.expense.reverse',
          'finance.report.view', 'report.view', 'recipe.view',
          'recipe.cost.view', 'payment.view', 'payment.reconcile',
          'dashboard.view', 'dashboard.view.finance', 'notification.view',
          'notification.read',
        };
      case 'staff':
        return {'catalog.view', 'notification.view', 'notification.read'};
      default:
        return {};
    }
  }

  factory TenantModel.fromJson(Map<String, dynamic> json) {
    return TenantModel(
      id: json['id'] as String,
      name: json['name'] as String,
      slug: (json['slug'] ?? json['code'] ?? '') as String,
      businessType: (json['business_type'] ?? 'fnb') as String,
      status: (json['status'] ?? 'active') as String,
      phone: json['phone'] as String?,
      email: json['email'] as String?,
      description: json['description'] as String?,
      addressLine: json['address_line'] as String?,
      city: json['city'] as String?,
      province: json['province'] as String?,
      postalCode: json['postal_code'] as String?,
      countryCode: (json['country_code'] ?? 'ID') as String,
      latitude: json['latitude'] != null
          ? (json['latitude'] as num).toDouble()
          : null,
      longitude: json['longitude'] != null
          ? (json['longitude'] as num).toDouble()
          : null,
      currency: (json['currency'] ?? 'IDR') as String,
      timezone: (json['timezone'] ?? 'Asia/Jakarta') as String,
      role: json['role'] as String?,
      outletAccess: (json['outlet_access'] ?? 'all') as String,
      assignedOutletIds: (json['assigned_outlet_ids'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      permissions: (json['permissions'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      settings: json['settings'] is Map
          ? Map<String, dynamic>.from(json['settings'] as Map)
          : const {},
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'id': id,
      'name': name,
      'slug': slug,
      'business_type': businessType,
      'status': status,
      if (phone != null) 'phone': phone,
      if (email != null) 'email': email,
      if (description != null) 'description': description,
      if (addressLine != null) 'address_line': addressLine,
      if (city != null) 'city': city,
      if (province != null) 'province': province,
      if (postalCode != null) 'postal_code': postalCode,
      'country_code': countryCode,
      if (latitude != null) 'latitude': latitude,
      if (longitude != null) 'longitude': longitude,
      'currency': currency,
      'timezone': timezone,
      if (role != null) 'role': role,
      'outlet_access': outletAccess,
      if (assignedOutletIds.isNotEmpty) 'assigned_outlet_ids': assignedOutletIds,
      if (permissions.isNotEmpty) 'permissions': permissions,
      if (settings.isNotEmpty) 'settings': settings,
    };
  }

  TenantModel copyWith({
    String? name,
    String? slug,
    String? businessType,
    String? status,
    String? phone,
    String? email,
    String? description,
    String? addressLine,
    String? city,
    String? province,
    String? postalCode,
    String? countryCode,
    double? latitude,
    double? longitude,
    String? currency,
    String? timezone,
    String? role,
    String? outletAccess,
    List<String>? assignedOutletIds,
    List<String>? permissions,
    Map<String, dynamic>? settings,
  }) {
    return TenantModel(
      id: id,
      name: name ?? this.name,
      slug: slug ?? this.slug,
      businessType: businessType ?? this.businessType,
      status: status ?? this.status,
      phone: phone ?? this.phone,
      email: email ?? this.email,
      description: description ?? this.description,
      addressLine: addressLine ?? this.addressLine,
      city: city ?? this.city,
      province: province ?? this.province,
      postalCode: postalCode ?? this.postalCode,
      countryCode: countryCode ?? this.countryCode,
      latitude: latitude ?? this.latitude,
      longitude: longitude ?? this.longitude,
      currency: currency ?? this.currency,
      timezone: timezone ?? this.timezone,
      role: role ?? this.role,
      outletAccess: outletAccess ?? this.outletAccess,
      assignedOutletIds: assignedOutletIds ?? this.assignedOutletIds,
      permissions: permissions ?? this.permissions,
      settings: settings ?? this.settings,
    );
  }

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is TenantModel &&
          runtimeType == other.runtimeType &&
          id == other.id;

  @override
  int get hashCode => id.hashCode;
}
