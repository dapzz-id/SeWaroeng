import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';
import '../api/api_client.dart';
import '../customer/customer_models.dart';
import '../sync/sync_service.dart';
import 'pos_models.dart';

class PosService extends ChangeNotifier {
  static const _uuid = Uuid();

  final ApiClient apiClient;
  final SyncService? syncService;

  bool _isOffline = false;
  bool get isOffline => _isOffline;

  void setOfflineMode(bool offline) {
    _isOffline = offline;
    notifyListeners();
  }

  // Catalog State
  List<PosCatalogCategory> _categories = [];
  List<PosCatalogProduct> _products = [];
  String? _selectedCategoryId;
  String _searchQuery = '';

  // Customer State
  CustomerModel? _selectedCustomer;

  // Sales History State
  List<PosSale> _sales = [];
  PosSale? _currentSaleDetail;

  // Active Cart State
  String? _currentSaleId;
  String? _currentReferenceNumber;
  final List<PosCartItem> _cartItems = [];
  int _discountMinor = 0;
  int _taxMinor = 0;
  bool _manualTaxOverride = false;
  double _taxRatePercent = 0;
  double _serviceChargePercent = 0;
  String _orderChannel = 'dine_in'; // 'dine_in', 'takeaway', 'delivery'
  String? _tableLabel;
  String? _appliedVoucherCode;
  String? _cartNotes;

  // Status & Error
  bool _isLoading = false;
  bool _isFinalizing = false;
  String? _errorMessage;

  // Getters
  List<PosCatalogCategory> get categories => _categories;
  List<PosCatalogProduct> get products => _products;
  String? get selectedCategoryId => _selectedCategoryId;
  String get searchQuery => _searchQuery;

  List<PosSale> get sales => _sales;
  PosSale? get currentSaleDetail => _currentSaleDetail;

  String? get currentSaleId => _currentSaleId;
  String? get currentReferenceNumber => _currentReferenceNumber;
  List<PosCartItem> get cartItems => List.unmodifiable(_cartItems);
  int get discountMinor => _discountMinor;
  double get taxRatePercent => _taxRatePercent;
  double get serviceChargePercent => _serviceChargePercent;
  String get orderChannel => _orderChannel;
  String? get tableLabel => _tableLabel;
  String? get appliedVoucherCode => _appliedVoucherCode;
  String? get cartNotes => _cartNotes;

  bool get isLoading => _isLoading;
  bool get isFinalizing => _isFinalizing;
  String? get errorMessage => _errorMessage;

  CustomerModel? get selectedCustomer => _selectedCustomer;

  void setSelectedCustomer(CustomerModel? customer) {
    _selectedCustomer = customer;
    notifyListeners();
  }

  void configureOutletRates({
    double taxRatePercent = 0,
    double serviceChargePercent = 0,
  }) {
    final normalizedTax = taxRatePercent < 0 ? 0.0 : taxRatePercent;
    final normalizedService =
        serviceChargePercent < 0 ? 0.0 : serviceChargePercent;
    if (_taxRatePercent == normalizedTax &&
        _serviceChargePercent == normalizedService) {
      return;
    }
    _taxRatePercent = normalizedTax;
    _serviceChargePercent = normalizedService;
    notifyListeners();
  }

  void setOrderChannel(String channel) {
    _orderChannel = channel;
    if (channel != 'dine_in') {
      _tableLabel = null;
    }
    notifyListeners();
  }

  void setTableLabel(String? label) {
    final trimmed = label?.trim();
    _tableLabel = (trimmed == null || trimmed.isEmpty) ? null : trimmed;
    notifyListeners();
  }

  // Filtered Catalog
  List<PosCatalogProduct> get filteredProducts {
    return _products.where((product) {
      if (_selectedCategoryId != null &&
          _selectedCategoryId!.isNotEmpty &&
          product.categoryId != _selectedCategoryId) {
        return false;
      }
      if (_searchQuery.isNotEmpty) {
        final query = _searchQuery.toLowerCase();
        final nameMatch = product.name.toLowerCase().contains(query);
        final descMatch =
            product.description?.toLowerCase().contains(query) ?? false;
        final skuMatch = product.variants
            .any((v) => v.sku.toLowerCase().contains(query));
        return nameMatch || descMatch || skuMatch;
      }
      return true;
    }).toList();
  }

  ({PosCatalogProduct product, PosCatalogVariant variant})? findVariantBySku(
    String rawCode,
  ) {
    final code = rawCode.trim().toLowerCase();
    if (code.isEmpty) return null;
    for (final product in _products) {
      for (final variant in product.variants) {
        if (variant.sku.trim().toLowerCase() == code) {
          return (product: product, variant: variant);
        }
      }
    }
    return null;
  }

  // Cart Calculations
  int get cartSubtotalMinor =>
      _cartItems.fold(0, (sum, item) => sum + item.subtotalMinor);

  int get afterDiscountMinor {
    final after = cartSubtotalMinor - _discountMinor;
    return after > 0 ? after : 0;
  }

  int get computedServiceChargeMinor {
    if (_manualTaxOverride || _serviceChargePercent <= 0) return 0;
    return (afterDiscountMinor * (_serviceChargePercent / 100.0)).round();
  }

  int get computedPb1TaxMinor {
    if (_manualTaxOverride || _taxRatePercent <= 0) return 0;
    final taxableBase = afterDiscountMinor + computedServiceChargeMinor;
    return (taxableBase * (_taxRatePercent / 100.0)).round();
  }

  int get taxMinor => _manualTaxOverride
      ? _taxMinor
      : (computedServiceChargeMinor + computedPb1TaxMinor);

  int get cartTotalMinor => afterDiscountMinor + taxMinor;

  String? get effectiveNotes {
    final tags = <String>[];
    final channelLabel = switch (_orderChannel) {
      'takeaway' => 'Takeaway',
      'delivery' => 'Delivery',
      _ => 'Dine-In',
    };
    if (_orderChannel != 'dine_in' || (_tableLabel != null && _tableLabel!.isNotEmpty)) {
      if (_tableLabel != null && _tableLabel!.isNotEmpty) {
        tags.add('[$channelLabel • $_tableLabel]');
      } else {
        tags.add('[$channelLabel]');
      }
    }
    if (_appliedVoucherCode != null && _appliedVoucherCode!.isNotEmpty) {
      tags.add('[Voucher: $_appliedVoucherCode]');
    }
    final userNotes = _cartNotes?.trim();
    if (tags.isEmpty && (userNotes == null || userNotes.isEmpty)) return null;
    if (tags.isEmpty) return userNotes;
    if (userNotes == null || userNotes.isEmpty) return tags.join(' ');
    return '${tags.join(' ')} $userNotes';
  }

  int get cartTotalItemCount =>
      _cartItems.fold(0, (sum, item) => sum + item.quantity);

  PosService({required this.apiClient, this.syncService});

  void _setLoading(bool loading) {
    _isLoading = loading;
    notifyListeners();
  }

  void _setError(String? msg) {
    _errorMessage = msg;
    notifyListeners();
  }

  void selectCategory(String? categoryId) {
    _selectedCategoryId = categoryId;
    notifyListeners();
  }

  void setSearchQuery(String query) {
    _searchQuery = query;
    notifyListeners();
  }

  // -------------------------------------------------------------
  // REALTIME STOCK HELPERS
  // -------------------------------------------------------------

  int cartQtyForVariant(String variantId) {
    return _cartItems
        .where((item) => item.variant.id == variantId)
        .fold<int>(0, (sum, item) => sum + item.quantity);
  }

  /// Remaining stock after subtracting qty currently sitting in the active cart.
  double? remainingStockForVariant(PosCatalogVariant variant) {
    if (!variant.trackInventory || variant.stockAvailable == null) {
      return null;
    }
    return variant.stockAvailable! - cartQtyForVariant(variant.id);
  }

  bool canAddVariantQuantity(PosCatalogVariant variant, int qtyToAdd) {
    if (!variant.trackInventory || variant.allowNegativeStock) {
      return true;
    }
    final rem = remainingStockForVariant(variant);
    if (rem == null) return true;
    return (rem - qtyToAdd) >= -0.0001;
  }

  // -------------------------------------------------------------
  // CART MANAGEMENT
  // -------------------------------------------------------------

  void addToCart({
    required PosCatalogProduct product,
    required PosCatalogVariant variant,
    int quantity = 1,
    List<PosCatalogModifier>? modifiers,
    String? notes,
  }) {
    if (!canAddVariantQuantity(variant, quantity)) {
      final rem = remainingStockForVariant(variant) ?? 0;
      _errorMessage =
          'Stok "${product.name}" tidak mencukupi (tersisa ${rem < 0 ? 0 : rem.toStringAsFixed(rem % 1 == 0 ? 0 : 1)} ${variant.stockUnit}).';
      notifyListeners();
      return;
    }
    _errorMessage = null;
    // Check if identical item already exists in cart (same variant + same modifiers + same notes)
    final existingIndex = _cartItems.indexWhere((item) {
      if (item.variant.id != variant.id) return false;
      if (item.notes != notes) return false;
      if (item.selectedModifiers.length != (modifiers?.length ?? 0)) return false;
      final existingModIds = item.selectedModifiers.map((m) => m.id).toSet();
      final newModIds = (modifiers ?? []).map((m) => m.id).toSet();
      return existingModIds.containsAll(newModIds);
    });

    if (existingIndex >= 0) {
      _cartItems[existingIndex].quantity += quantity;
    } else {
      _cartItems.add(
        PosCartItem(
          id: _uuid.v7(),
          product: product,
          variant: variant,
          quantity: quantity,
          selectedModifiers: modifiers,
          notes: notes,
        ),
      );
    }
    notifyListeners();
  }

  void updateCartItemQuantity(String cartItemId, int newQty) {
    final index = _cartItems.indexWhere((item) => item.id == cartItemId);
    if (index >= 0) {
      if (newQty <= 0) {
        _cartItems.removeAt(index);
      } else {
        final existing = _cartItems[index];
        final delta = newQty - existing.quantity;
        if (delta > 0 && !canAddVariantQuantity(existing.variant, delta)) {
          final rem = remainingStockForVariant(existing.variant) ?? 0;
          _errorMessage =
              'Stok "${existing.product.name}" tidak mencukupi (tersisa ${rem < 0 ? 0 : rem.toStringAsFixed(rem % 1 == 0 ? 0 : 1)} ${existing.variant.stockUnit}).';
          notifyListeners();
          return;
        }
        _errorMessage = null;
        existing.quantity = newQty;
      }
      notifyListeners();
    }
  }

  void removeFromCart(String cartItemId) {
    _cartItems.removeWhere((item) => item.id == cartItemId);
    notifyListeners();
  }

  void setDiscount(int discount) {
    _discountMinor = discount < 0 ? 0 : discount;
    notifyListeners();
  }

  void setTax(int tax) {
    _taxMinor = tax < 0 ? 0 : tax;
    _manualTaxOverride = true;
    notifyListeners();
  }

  void resetTaxToOutletRates() {
    _manualTaxOverride = false;
    _taxMinor = 0;
    notifyListeners();
  }

  void setCartNotes(String? notes) {
    _cartNotes = notes;
    notifyListeners();
  }

  void clearCart({bool keepCustomer = false}) {
    _cartItems.clear();
    _currentSaleId = null;
    _currentReferenceNumber = null;
    _discountMinor = 0;
    _taxMinor = 0;
    _manualTaxOverride = false;
    _tableLabel = null;
    _appliedVoucherCode = null;
    _cartNotes = null;
    _errorMessage = null;
    if (!keepCustomer) {
      _selectedCustomer = null;
    }
    notifyListeners();
  }

  // -------------------------------------------------------------
  // API: CATALOG & SALES
  // -------------------------------------------------------------

  Future<void> fetchCatalog({required String outletId}) async {
    _setLoading(true);
    _setError(null);

    try {
      final response = await apiClient.get<dynamic>('/api/v1/pos/catalog?outlet_id=$outletId');
      if (response.isSuccess && response.data != null) {
        final data = response.data as Map<String, dynamic>;

        _categories = (data['categories'] as List<dynamic>?)
                ?.map((c) => PosCatalogCategory.fromJson(c as Map<String, dynamic>))
                .toList() ??
            [];

        _products = (data['products'] as List<dynamic>?)
                ?.map((p) => PosCatalogProduct.fromJson(p as Map<String, dynamic>))
                .toList() ??
            [];

        if (syncService != null && outletId.isNotEmpty) {
          syncService!.saveCatalogSnapshot(
            tenantId: apiClient.activeTenantId ?? '',
            outletId: outletId,
            products: _products,
            categories: _categories,
          );
        }
      } else {
        _setError(response.message ?? 'Gagal memuat katalog POS.');
        if (_products.isEmpty && syncService != null) {
          await loadOfflineCatalog(outletId: outletId);
        }
      }
    } catch (e) {
      _setError(e.toString());
      if (_products.isEmpty && syncService != null) {
        await loadOfflineCatalog(outletId: outletId);
      }
    } finally {
      _setLoading(false);
    }
  }

  Future<void> loadOfflineCatalog({required String outletId}) async {
    if (syncService == null) return;
    _setLoading(true);
    try {
      final products = await syncService!.getOfflineCatalog(outletId);
      if (products.isNotEmpty) {
        _products = products;
        _setError(null);
      }
    } catch (e) {
      _setError('Gagal memuat katalog offline: $e');
    } finally {
      _setLoading(false);
    }
  }

  Future<void> fetchSales({int page = 1, String? status}) async {
    _setLoading(true);
    _setError(null);

    try {
      final query = status != null ? '?page=$page&status=$status' : '?page=$page';
      final response = await apiClient.get<dynamic>('/api/v1/pos/sales$query');
      if (response.isSuccess && response.data != null) {
        final data = response.data;
        List<dynamic> list = [];
        if (data is List) {
          list = data;
        } else if (data is Map && data['data'] is List) {
          list = data['data'] as List;
        }

        _sales = list
            .map((s) => PosSale.fromJson(s as Map<String, dynamic>))
            .toList();
      } else {
        _setError(response.message ?? 'Gagal memuat riwayat transaksi.');
      }
    } catch (e) {
      _setError(e.toString());
    } finally {
      _setLoading(false);
    }
  }

  Future<PosSale?> getSaleDetail(String saleId) async {
    _setLoading(true);
    _setError(null);

    try {
      final response = await apiClient.get<dynamic>('/api/v1/pos/sales/$saleId');
      if (response.isSuccess && response.data != null) {
        final sale = PosSale.fromJson(response.data as Map<String, dynamic>);
        _currentSaleDetail = sale;
        return sale;
      } else {
        _setError(response.message ?? 'Gagal memuat detail transaksi.');
        return null;
      }
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _setLoading(false);
    }
  }

  // -------------------------------------------------------------
  // API: SALE OPERATIONS
  // -------------------------------------------------------------

  Future<PosSale?> saveOpenSale({required String outletId}) async {
    if (_cartItems.isEmpty) {
      _setError('Cart is empty.');
      return null;
    }

    _setLoading(true);
    _setError(null);

    try {
      final payload = <String, dynamic>{
        'outlet_id': outletId,
        'discount_minor': _discountMinor,
        'tax_minor': taxMinor,
        'notes': effectiveNotes,
        if (_selectedCustomer != null) 'customer_id': _selectedCustomer!.id,
        'items': _cartItems.map((item) => item.toApiItem()).toList(),
      };

      final ApiResponse<dynamic> response;
      if (_currentSaleId != null) {
        response = await apiClient.put<dynamic>(
          '/api/v1/pos/sales/$_currentSaleId',
          idempotencyKey: _uuid.v7(),
          body: payload,
        );
      } else {
        response = await apiClient.post<dynamic>(
          '/api/v1/pos/sales',
          idempotencyKey: _uuid.v7(),
          body: payload,
        );
      }

      if (response.isSuccess && response.data != null) {
        final sale = PosSale.fromJson(response.data as Map<String, dynamic>);
        _currentSaleId = sale.id;
        _currentReferenceNumber = sale.referenceNumber;
        return sale;
      } else {
        _setError(response.message ?? 'Gagal menyimpan draf transaksi.');
        return null;
      }
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _setLoading(false);
    }
  }

  Future<List<PosSale>> fetchOpenDrafts({required String outletId}) async {
    _setLoading(true);
    _setError(null);
    try {
      final response = await apiClient.get<dynamic>(
        '/api/v1/pos/sales?status=open&outlet_id=$outletId&per_page=30',
      );
      if (response.isSuccess && response.data != null) {
        final data = response.data;
        List<dynamic> list = [];
        if (data is List) {
          list = data;
        } else if (data is Map && data['data'] is List) {
          list = data['data'] as List;
        }
        return list
            .whereType<Map<String, dynamic>>()
            .map(PosSale.fromJson)
            .where((s) => s.isOpen && (outletId.isEmpty || s.outletId == outletId))
            .toList();
      }
      return [];
    } catch (e) {
      _setError(e.toString());
      return [];
    } finally {
      _setLoading(false);
    }
  }

  /// Hydrate an open draft/held [sale] (or newly converted QR table order) into active POS cart.
  void loadOpenSaleIntoCart(PosSale sale) {
    clearCart(keepCustomer: false);
    _currentSaleId = sale.id;
    _currentReferenceNumber = sale.referenceNumber;
    _discountMinor = sale.discountMinor;
    _cartNotes = sale.notes;
    if (sale.taxMinor > 0 && _taxRatePercent == 0 && _serviceChargePercent == 0) {
      _taxMinor = sale.taxMinor;
      _manualTaxOverride = true;
    }

    for (final item in sale.items) {
      PosCatalogProduct? matchedProduct;
      PosCatalogVariant? matchedVariant;

      for (final p in _products) {
        for (final v in p.variants) {
          if (v.id == item.productVariantId) {
            matchedProduct = p;
            matchedVariant = v;
            break;
          }
        }
        if (matchedVariant != null) break;
      }

      final priceUnit = item.unitPriceMinor;
      final variant = matchedVariant ??
          PosCatalogVariant(
            id: item.productVariantId,
            name: item.variantNameSnapshot.isEmpty
                ? 'Default'
                : item.variantNameSnapshot,
            sku: '',
            resolvedPrice: PosCatalogPrice(
              priceId: item.priceId ?? '',
              amount: priceUnit,
              currency: 'IDR',
            ),
          );
      final product = matchedProduct ??
          PosCatalogProduct(
            id: item.productVariantId,
            name: item.productNameSnapshot.isEmpty
                ? 'Item Pesanan'
                : item.productNameSnapshot,
            variants: [variant],
            modifierGroups: const [],
          );

      final mods = item.modifiers
          .where((m) => m.modifierId != null)
          .map(
            (m) => PosCatalogModifier(
              id: m.modifierId!,
              name: m.modifierNameSnapshot,
              priceAdjustment: m.unitPriceAdjustmentMinor,
            ),
          )
          .toList();

      _cartItems.add(
        PosCartItem(
          id: _uuid.v7(),
          product: product,
          variant: variant,
          quantity: item.quantity.round().clamp(1, 9999),
          selectedModifiers: mods,
          notes: item.notes,
        ),
      );
    }
    notifyListeners();
  }

  Future<bool> applyVoucherToOpenSale({
    required String outletId,
    required String voucherCode,
  }) async {
    final code = voucherCode.trim();
    if (code.isEmpty) {
      _setError('Masukkan kode voucher terlebih dahulu.');
      return false;
    }
    if (_cartItems.isEmpty) {
      _setError('Tambahkan item ke keranjang sebelum menggunakan voucher.');
      return false;
    }

    _setLoading(true);
    _setError(null);

    try {
      String saleId = _currentSaleId ?? '';
      if (saleId.isEmpty) {
        final saved = await saveOpenSale(outletId: outletId);
        if (saved == null) return false;
        saleId = saved.id;
      }

      final response = await apiClient.post<dynamic>(
        '/api/v1/pos/sales/$saleId/apply-voucher',
        idempotencyKey: _uuid.v7(),
        body: {'voucher_code': code},
      );

      if (response.isSuccess && response.data != null) {
        final sale = PosSale.fromJson(response.data as Map<String, dynamic>);
        _discountMinor = sale.discountMinor;
        _appliedVoucherCode = code;
        notifyListeners();
        return true;
      }
      _setError(response.message ?? 'Voucher tidak valid atau tidak memenuhi syarat.');
      return false;
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  Future<bool> removeVoucherFromOpenSale() async {
    if (_currentSaleId == null) {
      _appliedVoucherCode = null;
      _discountMinor = 0;
      notifyListeners();
      return true;
    }
    _setLoading(true);
    _setError(null);
    try {
      final response = await apiClient.post<dynamic>(
        '/api/v1/pos/sales/$_currentSaleId/remove-voucher',
        idempotencyKey: _uuid.v7(),
      );
      if (response.isSuccess) {
        _appliedVoucherCode = null;
        _discountMinor = 0;
        notifyListeners();
        return true;
      }
      _setError(response.message ?? 'Gagal melepas voucher.');
      return false;
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  Future<PosSale?> finalizeCurrentSale({required String outletId}) async {
    if (_cartItems.isEmpty) {
      _setError('Keranjang kosong.');
      return null;
    }

    _isFinalizing = true;
    _setError(null);
    notifyListeners();

    try {
      // Step 1: Ensure sale exists on server
      String saleId = _currentSaleId ?? '';
      if (saleId.isEmpty) {
        final saved = await saveOpenSale(outletId: outletId);
        if (saved == null) {
          throw Exception(_errorMessage ?? 'Gagal membuat transaksi.');
        }
        saleId = saved.id;
      }

      // Step 2: Finalize atomically
      final response = await apiClient.post<dynamic>(
        '/api/v1/pos/sales/$saleId/finalize',
        idempotencyKey: _uuid.v7(),
        body: {
          'discount_minor': _discountMinor,
          'tax_minor': taxMinor,
        },
      );

      if (response.isSuccess && response.data != null) {
        final finalizedSale =
            PosSale.fromJson(response.data as Map<String, dynamic>);
        clearCart();
        return finalizedSale;
      } else {
        final errorMsg = response.message ??
            (response.code == 'INSUFFICIENT_STOCK'
                ? 'Stok bahan baku tidak mencukupi untuk menyelesaikan pesanan.'
                : response.code == 'PRICE_NOT_CONFIGURED'
                    ? 'Harga jual belum dikonfigurasi untuk salah satu produk.'
                    : 'Gagal menyelesaikan transaksi.');
        _setError(errorMsg);
        return null;
      }
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _isFinalizing = false;
      notifyListeners();
    }
  }

  /// Finalizes an offline sale atomically into local storage and transactional outbox.
  /// Complies with ADR-0004:
  /// - Restricts payments to Cash/Manual (gateways like Midtrans/Duitku blocked offline).
  /// - Enforces shift awareness (active shift snapshot required).
  Future<PosSale?> finalizeOfflineSale({
    required String tenantId,
    required String outletId,
    required String? shiftId,
    required String cashierUserId,
    String paymentMethod = 'cash',
    int? cashReceivedMinor,
  }) async {
    if (_cartItems.isEmpty) {
      _setError('Keranjang kosong.');
      return null;
    }

    final normalizedMethod = paymentMethod.toLowerCase();
    if (normalizedMethod != 'cash' && normalizedMethod != 'manual') {
      _setError(
        'Metode pembayaran online gateway tidak tersedia dalam mode offline. Gunakan pembayaran Tunai.',
      );
      return null;
    }

    if (shiftId == null || shiftId.isEmpty) {
      _setError(
        'Shift kasir belum aktif. Buka shift terlebih dahulu saat online.',
      );
      return null;
    }

    if (syncService == null) {
      _setError('Sync service tidak tersedia.');
      return null;
    }

    _isFinalizing = true;
    _setError(null);
    notifyListeners();

    try {
      final subtotal = cartSubtotalMinor;
      final total = cartTotalMinor;
      final change =
          cashReceivedMinor != null ? (cashReceivedMinor - total) : 0;

      final offlineSale = await syncService!.recordOfflineSale(
        tenantId: tenantId,
        outletId: outletId,
        shiftId: shiftId,
        cashierUserId: cashierUserId,
        customer: _selectedCustomer,
        items: List.from(_cartItems),
        subtotalMinor: subtotal,
        discountMinor: _discountMinor,
        taxMinor: taxMinor,
        totalMinor: total,
        paymentMethod: normalizedMethod,
        cashReceivedMinor: cashReceivedMinor ?? total,
        cashChangeMinor: change > 0 ? change : 0,
        notes: effectiveNotes,
      );

      _sales.insert(0, offlineSale);
      clearCart();
      return offlineSale;
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _isFinalizing = false;
      notifyListeners();
    }
  }

  Future<bool> cancelSale(String saleId, {String? reason}) async {
    _setLoading(true);
    _setError(null);

    try {
      final response = await apiClient.post<dynamic>(
        '/api/v1/pos/sales/$saleId/cancel',
        idempotencyKey: _uuid.v7(),
        body: {'reason': reason ?? 'Dibatalkan oleh kasir'},
      );

      if (response.isSuccess) {
        if (_currentSaleId == saleId) {
          clearCart();
        }
        return true;
      } else {
        _setError(response.message ?? 'Gagal membatalkan transaksi.');
        return false;
      }
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }
}
