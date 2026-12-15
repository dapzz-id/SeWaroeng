import 'package:flutter/material.dart';

import '../../core/customer/customer_models.dart';
import '../../core/customer/customer_service.dart';
import '../../core/loyalty/loyalty_service.dart';
import '../../core/payment/pos_payment_service.dart';
import '../../core/pos/pos_models.dart';
import '../../core/pos/pos_service.dart';
import '../../core/receipt/receipt_service.dart';
import '../../core/table/table_service.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import '../../core/whatsapp/whatsapp_service.dart';
import '../common/app_workspace_shell.dart';
import 'pos_checkout_sheet.dart';

/// Responsive F&B Point of Sale terminal supporting multi-channel orders,
/// SKU/barcode quick-add, modifiers, loyalty vouchers, held drafts, offline mode,
/// and multi-method/split checkout.
class PosScreen extends StatefulWidget {
  final PosService posService;
  final CustomerService? customerService;
  final ReceiptService? receiptService;
  final PosPaymentService? paymentService;
  final LoyaltyService? loyaltyService;
  final TableService? tableService;
  final WhatsAppService? whatsAppService;
  final String outletId;
  final String outletName;
  final String? activeShiftId;
  final String? cashierUserId;
  final double taxRatePercent;
  final double serviceChargePercent;
  final String? defaultPrinterIp;
  final int defaultPrinterPort;
  final String? receiptFooter;
  final String? initialOpenSaleId;

  const PosScreen({
    super.key,
    required this.posService,
    this.customerService,
    this.receiptService,
    this.paymentService,
    this.loyaltyService,
    this.tableService,
    this.whatsAppService,
    required this.outletId,
    this.outletName = 'Outlet Utama',
    this.activeShiftId,
    this.cashierUserId,
    this.taxRatePercent = 0,
    this.serviceChargePercent = 0,
    this.defaultPrinterIp,
    this.defaultPrinterPort = 9100,
    this.receiptFooter,
    this.initialOpenSaleId,
  });

  @override
  State<PosScreen> createState() => _PosScreenState();
}

class _PosScreenState extends State<PosScreen> {
  final TextEditingController _searchController = TextEditingController();
  late final CustomerService _customerService;
  late final ReceiptService _receiptService;
  late final PosPaymentService _paymentService;
  bool _showCartDrawerOnMobile = false;

  @override
  void initState() {
    super.initState();
    _customerService = widget.customerService ??
        CustomerService(apiClient: widget.posService.apiClient);
    _receiptService = widget.receiptService ??
        ReceiptService(apiClient: widget.posService.apiClient);
    _paymentService = widget.paymentService ??
        PosPaymentService(apiClient: widget.posService.apiClient);

    widget.posService.addListener(_onServiceUpdate);
    _bootstrapPos();
  }

  Future<void> _bootstrapPos() async {
    await widget.posService.fetchCatalog(outletId: widget.outletId);
    if (!mounted) return;
    if (widget.taxRatePercent > 0 || widget.serviceChargePercent > 0) {
      widget.posService.configureOutletRates(
        taxRatePercent: widget.taxRatePercent,
        serviceChargePercent: widget.serviceChargePercent,
      );
    }
    if (widget.initialOpenSaleId != null &&
        widget.initialOpenSaleId!.isNotEmpty) {
      final sale = await widget.posService.getSaleDetail(widget.initialOpenSaleId!);
      if (mounted && sale != null && sale.isOpen) {
        widget.posService.loadOpenSaleIntoCart(sale);
      }
    }
  }

  @override
  void dispose() {
    widget.posService.removeListener(_onServiceUpdate);
    _searchController.dispose();
    super.dispose();
  }

  void _onServiceUpdate() {
    if (mounted) setState(() {});
  }

  void _handleSearchSubmit(String raw) {
    final hit = widget.posService.findVariantBySku(raw);
    if (hit == null) return;

    if (!hit.variant.hasPrice) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('${hit.product.name} (${hit.variant.name}) belum memiliki harga.'),
          backgroundColor: AppColors.amber,
        ),
      );
      return;
    }

    if (!widget.posService.canAddVariantQuantity(hit.variant, 1)) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            'Stok ${hit.product.name} (${hit.variant.name}) sudah habis / tidak mencukupi.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
      return;
    }

    widget.posService.addToCart(
      product: hit.product,
      variant: hit.variant,
    );
    _searchController.clear();
    widget.posService.setSearchQuery('');
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text('+1 ${hit.product.name} (${hit.variant.sku})'),
        duration: const Duration(milliseconds: 900),
        backgroundColor: AppColors.emeraldDark,
      ),
    );
  }

  void _onProductTapped(PosCatalogProduct product) {
    if (product.variants.isEmpty) return;

    if (product.variants.length == 1 && product.modifierGroups.isEmpty) {
      final variant = product.variants.first;
      if (!variant.hasPrice) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Harga belum dikonfigurasi untuk produk ini.'),
          ),
        );
        return;
      }
      if (!widget.posService.canAddVariantQuantity(variant, 1)) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Stok ${product.name} tidak mencukupi.'),
            backgroundColor: AppColors.rose,
          ),
        );
        return;
      }
      widget.posService.addToCart(product: product, variant: variant);
      return;
    }

    _showVariantModifierSheet(product);
  }

  String _formatStockNumber(double value) {
    if (value < 0) return '0';
    return value % 1 == 0
        ? value.toInt().toString()
        : value.toStringAsFixed(1);
  }

  void _showVariantModifierSheet(PosCatalogProduct product) {
    PosCatalogVariant selectedVariant = product.variants.firstWhere(
      (v) => v.hasPrice,
      orElse: () => product.variants.first,
    );
    final selectedModifiersByGroup = <String, List<PosCatalogModifier>>{};
    final notesCtrl = TextEditingController();
    int qty = 1;

    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModalState) {
          final modExtra = selectedModifiersByGroup.values
              .expand((list) => list)
              .fold<int>(0, (s, m) => s + m.priceAdjustment);
          final unitPrice =
              (selectedVariant.resolvedPrice?.amount ?? 0) + modExtra;

          return Padding(
            padding: EdgeInsets.only(
              bottom: MediaQuery.of(ctx).viewInsets.bottom,
            ),
            child: SafeArea(
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxHeight: MediaQuery.of(ctx).size.height * 0.85,
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Padding(
                      padding: const EdgeInsets.fromLTRB(20, 18, 12, 12),
                      child: Row(
                        children: [
                          Expanded(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Text(
                                  product.name,
                                  style: const TextStyle(
                                    fontSize: 18,
                                    fontWeight: FontWeight.w800,
                                    color: AppColors.textPrimary,
                                  ),
                                ),
                                if (product.description != null &&
                                    product.description!.isNotEmpty)
                                  Text(
                                    product.description!,
                                    maxLines: 2,
                                    overflow: TextOverflow.ellipsis,
                                    style: const TextStyle(
                                      fontSize: 12,
                                      color: AppColors.textSecondary,
                                    ),
                                  ),
                              ],
                            ),
                          ),
                          IconButton(
                            onPressed: () => Navigator.pop(ctx),
                            icon: const Icon(Icons.close),
                          ),
                        ],
                      ),
                    ),
                    const Divider(height: 1),
                    Flexible(
                      child: SingleChildScrollView(
                        padding: const EdgeInsets.all(20),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const Text(
                              'Pilih Varian / Ukuran',
                              style: TextStyle(
                                fontSize: 13,
                                fontWeight: FontWeight.w700,
                                color: AppColors.textSecondary,
                              ),
                            ),
                            const SizedBox(height: 8),
                            Wrap(
                              spacing: 8,
                              runSpacing: 8,
                              children: product.variants.map((v) {
                                final isSelected = selectedVariant.id == v.id;
                                final priceLabel = v.hasPrice
                                    ? AppFormatters.rupiah(v.resolvedPrice!.amount)
                                    : 'No Price';
                                final remStock = widget.posService
                                    .remainingStockForVariant(v);
                                final stockText = remStock != null
                                    ? ' • Stok ${_formatStockNumber(remStock)}'
                                    : '';
                                final canSelect = v.hasPrice &&
                                    (remStock == null ||
                                        v.allowNegativeStock ||
                                        remStock > 0.0001);
                                return ChoiceChip(
                                  label: Text('${v.name} • $priceLabel$stockText'),
                                  selected: isSelected,
                                  onSelected: canSelect
                                      ? (_) => setModalState(() {
                                            selectedVariant = v;
                                            if (remStock != null &&
                                                !v.allowNegativeStock &&
                                                qty > remStock.floor()) {
                                              qty = remStock.floor().clamp(1, 999);
                                            }
                                          })
                                      : null,
                                );
                              }).toList(),
                            ),
                            for (final group in product.modifierGroups) ...[
                              const SizedBox(height: 18),
                              Row(
                                children: [
                                  Text(
                                    group.name,
                                    style: const TextStyle(
                                      fontSize: 13,
                                      fontWeight: FontWeight.w700,
                                      color: AppColors.textPrimary,
                                    ),
                                  ),
                                  const SizedBox(width: 8),
                                  if (group.isRequired)
                                    const AppStatusBadge(
                                      label: 'Wajib',
                                      color: AppColors.rose,
                                    ),
                                ],
                              ),
                              const SizedBox(height: 8),
                              Wrap(
                                spacing: 8,
                                runSpacing: 8,
                                children: group.modifiers.map((mod) {
                                  final list = selectedModifiersByGroup[group.id] ??
                                      <PosCatalogModifier>[];
                                  final isSelected =
                                      list.any((m) => m.id == mod.id);
                                  final label = mod.priceAdjustment > 0
                                      ? '${mod.name} (+${AppFormatters.rupiah(mod.priceAdjustment)})'
                                      : mod.name;
                                  return FilterChip(
                                    label: Text(label),
                                    selected: isSelected,
                                    onSelected: (checked) {
                                      setModalState(() {
                                        final current = List<PosCatalogModifier>.from(
                                          selectedModifiersByGroup[group.id] ?? [],
                                        );
                                        if (group.isSingle) {
                                          current
                                            ..clear()
                                            ..add(mod);
                                        } else if (checked) {
                                          if (group.maxSelection <= 0 ||
                                              current.length < group.maxSelection) {
                                            current.add(mod);
                                          }
                                        } else {
                                          current.removeWhere((m) => m.id == mod.id);
                                        }
                                        selectedModifiersByGroup[group.id] = current;
                                      });
                                    },
                                  );
                                }).toList(),
                              ),
                            ],
                            const SizedBox(height: 18),
                            TextField(
                              controller: notesCtrl,
                              decoration: const InputDecoration(
                                labelText: 'Catatan Dapur (Opsional)',
                                hintText: 'Contoh: Less ice, pedas level 2...',
                                prefixIcon: Icon(Icons.edit_note),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                    const Divider(height: 1),
                    Padding(
                      padding: const EdgeInsets.all(16),
                      child: Row(
                        children: [
                          Container(
                            decoration: BoxDecoration(
                              color: AppColors.canvas,
                              borderRadius: BorderRadius.circular(12),
                              border: Border.all(color: AppColors.border),
                            ),
                            child: Row(
                              children: [
                                IconButton(
                                  icon: const Icon(Icons.remove, size: 18),
                                  onPressed: qty > 1
                                      ? () => setModalState(() => qty--)
                                      : null,
                                ),
                                Text(
                                  '$qty',
                                  style: const TextStyle(
                                    fontWeight: FontWeight.w800,
                                    fontSize: 15,
                                  ),
                                ),
                                IconButton(
                                  icon: const Icon(Icons.add, size: 18),
                                  onPressed: widget.posService
                                          .canAddVariantQuantity(
                                              selectedVariant, qty + 1)
                                      ? () => setModalState(() => qty++)
                                      : null,
                                ),
                              ],
                            ),
                          ),
                          const SizedBox(width: 12),
                          Expanded(
                            child: SizedBox(
                              height: 48,
                              child: ElevatedButton(
                                style: ElevatedButton.styleFrom(
                                  backgroundColor: AppColors.emerald,
                                  foregroundColor: Colors.white,
                                ),
                                onPressed: (selectedVariant.hasPrice &&
                                        widget.posService.canAddVariantQuantity(
                                            selectedVariant, qty))
                                    ? () {
                                        for (final group in product.modifierGroups) {
                                          if (group.isRequired) {
                                            final picked =
                                                selectedModifiersByGroup[group.id] ?? [];
                                            if (picked.length < group.minSelection ||
                                                picked.isEmpty) {
                                              ScaffoldMessenger.of(ctx).showSnackBar(
                                                SnackBar(
                                                  content: Text(
                                                    'Pilih wajib pada opsi "${group.name}".',
                                                  ),
                                                ),
                                              );
                                              return;
                                            }
                                          }
                                        }
                                        final allMods = selectedModifiersByGroup.values
                                            .expand((e) => e)
                                            .toList();
                                        widget.posService.addToCart(
                                          product: product,
                                          variant: selectedVariant,
                                          quantity: qty,
                                          modifiers: allMods,
                                          notes: notesCtrl.text.trim().isEmpty
                                              ? null
                                              : notesCtrl.text.trim(),
                                        );
                                        Navigator.pop(ctx);
                                      }
                                    : null,
                                child: Text(
                                  'Tambah • ${AppFormatters.rupiah(unitPrice * qty)}',
                                  style: const TextStyle(fontWeight: FontWeight.w800),
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    );
  }

  Future<void> _showCustomerPickerDialog() async {
    await _customerService.fetchCustomers();
    if (!mounted) return;

    final searchCtrl = TextEditingController();
    await showDialog(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) {
          final query = searchCtrl.text.trim().toLowerCase();
          final filtered = _customerService.customers.where((c) {
            if (query.isEmpty) return true;
            return c.name.toLowerCase().contains(query) ||
                (c.phone?.toLowerCase().contains(query) ?? false);
          }).toList();

          return AlertDialog(
            title: const Text('Pilih Pelanggan POS'),
            content: SizedBox(
              width: 420,
              height: 360,
              child: Column(
                children: [
                  TextField(
                    controller: searchCtrl,
                    decoration: const InputDecoration(
                      hintText: 'Cari nama atau No. HP...',
                      prefixIcon: Icon(Icons.search),
                    ),
                    onChanged: (_) => setDialogState(() {}),
                  ),
                  const SizedBox(height: 12),
                  Expanded(
                    child: _customerService.isLoading
                        ? const Center(child: CircularProgressIndicator())
                        : filtered.isEmpty
                            ? const Center(
                                child: Text(
                                  'Pelanggan belum ditemukan.',
                                  style: TextStyle(color: AppColors.textSecondary),
                                ),
                              )
                            : ListView.separated(
                                itemCount: filtered.length,
                                separatorBuilder: (_, _) =>
                                    const Divider(height: 1),
                                itemBuilder: (_, i) {
                                  final CustomerModel cust = filtered[i];
                                  return ListTile(
                                    contentPadding: const EdgeInsets.symmetric(
                                      horizontal: 8,
                                      vertical: 2,
                                    ),
                                    leading: CircleAvatar(
                                      backgroundColor:
                                          AppColors.sky.withValues(alpha: 0.16),
                                      child: Text(
                                        cust.name.isNotEmpty
                                            ? cust.name[0].toUpperCase()
                                            : '?',
                                        style: const TextStyle(
                                          color: AppColors.sky,
                                          fontWeight: FontWeight.bold,
                                        ),
                                      ),
                                    ),
                                    title: Text(
                                      cust.name,
                                      style: const TextStyle(
                                        fontWeight: FontWeight.w600,
                                        color: AppColors.textPrimary,
                                      ),
                                    ),
                                    subtitle: Text(
                                      cust.phone ?? cust.email ?? '-',
                                      style: const TextStyle(
                                        fontSize: 12,
                                        color: AppColors.textSecondary,
                                      ),
                                    ),
                                    trailing: AppStatusBadge(
                                      label: cust.segment.toUpperCase(),
                                      color: AppColors.amber,
                                    ),
                                    onTap: () {
                                      widget.posService.setSelectedCustomer(cust);
                                      Navigator.pop(ctx);
                                    },
                                  );
                                },
                              ),
                  ),
                ],
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(ctx),
                child: const Text('Tutup'),
              ),
            ],
          );
        },
      ),
    );
  }

  Future<void> _showTablePickerDialog() async {
    final tableService =
        widget.tableService ?? TableService(apiClient: widget.posService.apiClient);
    await tableService.fetchFloorPlan(widget.outletId);
    if (!mounted) return;

    final customCtrl = TextEditingController(
      text: widget.posService.tableLabel ?? '',
    );

    await showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Pilih Meja Dine-In'),
        content: SizedBox(
          width: 380,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (tableService.tables.isNotEmpty) ...[
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: tableService.tables.map((t) {
                    final label = '${t.code} (${t.name})';
                    return ChoiceChip(
                      label: Text(label),
                      selected: widget.posService.tableLabel == label,
                      onSelected: (_) {
                        widget.posService.setTableLabel(label);
                        Navigator.pop(ctx);
                      },
                    );
                  }).toList(),
                ),
                const SizedBox(height: 14),
              ],
              TextField(
                controller: customCtrl,
                decoration: const InputDecoration(
                  labelText: 'Atau ketik Nomor / Label Meja',
                  hintText: 'Contoh: Meja 04 / VIP A',
                ),
              ),
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () {
              widget.posService.setTableLabel(null);
              Navigator.pop(ctx);
            },
            child: const Text('Tanpa Meja'),
          ),
          ElevatedButton(
            onPressed: () {
              widget.posService.setTableLabel(customCtrl.text);
              Navigator.pop(ctx);
            },
            child: const Text('Simpan Meja'),
          ),
        ],
      ),
    );
  }

  Future<void> _showDraftsSheet() async {
    final drafts = await widget.posService.fetchOpenDrafts(
      outletId: widget.outletId,
    );
    if (!mounted) return;

    showModalBottomSheet(
      context: context,
      builder: (ctx) => SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const Text(
                'Draf & Bill Tersimpan (Open Sales)',
                style: TextStyle(
                  fontSize: 16,
                  fontWeight: FontWeight.w800,
                  color: AppColors.textPrimary,
                ),
              ),
              const SizedBox(height: 12),
              if (drafts.isEmpty)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 24),
                  child: Center(
                    child: Text(
                      'Tidak ada draf bill terbuka di outlet ini.',
                      style: TextStyle(color: AppColors.textSecondary),
                    ),
                  ),
                )
              else
                ConstrainedBox(
                  constraints: const BoxConstraints(maxHeight: 340),
                  child: ListView.separated(
                    shrinkWrap: true,
                    itemCount: drafts.length,
                    separatorBuilder: (_, _) => const Divider(height: 1),
                    itemBuilder: (_, i) {
                      final d = drafts[i];
                      return ListTile(
                        title: Text(
                          d.referenceNumber.isEmpty ? d.id : d.referenceNumber,
                          style: const TextStyle(fontWeight: FontWeight.w700),
                        ),
                        subtitle: Text(
                          '${d.items.length} item${d.notes != null && d.notes!.isNotEmpty ? ' • ${d.notes}' : ''}',
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        trailing: Text(
                          AppFormatters.rupiah(d.totalMinor),
                          style: const TextStyle(
                            fontWeight: FontWeight.w700,
                            color: AppColors.emerald,
                          ),
                        ),
                        onTap: () {
                          widget.posService.loadOpenSaleIntoCart(d);
                          Navigator.pop(ctx);
                        },
                      );
                    },
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Future<void> _showDiscountOrVoucherDialog({required bool isVoucher}) async {
    final ctrl = TextEditingController(
      text: isVoucher
          ? (widget.posService.appliedVoucherCode ?? '')
          : widget.posService.discountMinor.toString(),
    );

    await showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(isVoucher ? 'Terapkan Voucher Loyalitas' : 'Diskon Manual'),
        content: TextField(
          controller: ctrl,
          keyboardType: isVoucher ? TextInputType.text : TextInputType.number,
          textCapitalization:
              isVoucher ? TextCapitalization.characters : TextCapitalization.none,
          decoration: InputDecoration(
            labelText: isVoucher ? 'Kode Voucher' : 'Nominal Diskon (Rp)',
            hintText: isVoucher ? 'VOUCHER-...' : '10000',
            prefixText: isVoucher ? null : 'Rp ',
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Batal'),
          ),
          ElevatedButton(
            onPressed: () async {
              Navigator.pop(ctx);
              if (isVoucher) {
                final ok = await widget.posService.applyVoucherToOpenSale(
                  outletId: widget.outletId,
                  voucherCode: ctrl.text,
                );
                if (!mounted) return;
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(
                    content: Text(
                      ok
                          ? 'Voucher berhasil diterapkan!'
                          : (widget.posService.errorMessage ??
                              'Gagal menggunakan voucher.'),
                    ),
                    backgroundColor: ok ? AppColors.emeraldDark : AppColors.rose,
                  ),
                );
              } else {
                final disc = int.tryParse(
                      ctrl.text.replaceAll(RegExp(r'[^0-9]'), ''),
                    ) ??
                    0;
                widget.posService.setDiscount(disc);
              }
            },
            child: const Text('Terapkan'),
          ),
        ],
      ),
    );
  }

  Future<void> _showCartNotesDialog() async {
    final ctrl = TextEditingController(text: widget.posService.cartNotes ?? '');
    await showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Catatan Pesanan'),
        content: TextField(
          controller: ctrl,
          maxLines: 3,
          decoration: const InputDecoration(
            hintText: 'Contoh: Pisah kuah, antar ke gazebo 2...',
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Batal'),
          ),
          ElevatedButton(
            onPressed: () {
              widget.posService.setCartNotes(ctrl.text.trim());
              Navigator.pop(ctx);
            },
            child: const Text('Simpan'),
          ),
        ],
      ),
    );
  }

  Future<void> _holdBill() async {
    if (widget.posService.cartItems.isEmpty) return;
    final saved = await widget.posService.saveOpenSale(outletId: widget.outletId);
    if (!mounted) return;
    if (saved != null) {
      widget.posService.clearCart();
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Draf bill ${saved.referenceNumber} disimpan (Hold).'),
          backgroundColor: AppColors.skyDark,
        ),
      );
    } else {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            widget.posService.errorMessage ?? 'Gagal menyimpan draf bill.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
    }
  }

  void _openCheckoutSheet() {
    if (widget.posService.cartItems.isEmpty) return;
    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      isDismissible: false,
      builder: (_) => PosCheckoutSheet(
        posService: widget.posService,
        paymentService: _paymentService,
        receiptService: _receiptService,
        whatsAppService: widget.whatsAppService,
        outletId: widget.outletId,
        outletName: widget.outletName,
        activeShiftId: widget.activeShiftId,
        cashierUserId: widget.cashierUserId,
        defaultPrinterIp: widget.defaultPrinterIp,
        defaultPrinterPort: widget.defaultPrinterPort,
        receiptFooter: widget.receiptFooter,
      ),
    ).then((_) {
      if (mounted &&
          widget.posService.cartItems.isEmpty &&
          !widget.posService.isOffline) {
        widget.posService.fetchCatalog(outletId: widget.outletId);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        automaticallyImplyLeading: AppWorkspaceShellScope.maybeOf(context) == null,
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              widget.outletName,
              style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800),
            ),
            const Text(
              'Kasir F&B Terpadu',
              style: TextStyle(fontSize: 11, color: AppColors.textSecondary),
            ),
          ],
        ),
        actions: [
          if (widget.posService.isOffline)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 4),
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                decoration: BoxDecoration(
                  color: AppColors.amber.withValues(alpha: 0.16),
                  borderRadius: BorderRadius.circular(999),
                  border: Border.all(color: AppColors.amber),
                ),
                child: const Text(
                  'OFFLINE',
                  style: TextStyle(
                    fontSize: 11,
                    fontWeight: FontWeight.w800,
                    color: AppColors.amber,
                  ),
                ),
              ),
            ),
          IconButton(
            tooltip: widget.posService.isOffline
                ? 'Kembali Online'
                : 'Simulasi / Mode Offline',
            icon: Icon(
              widget.posService.isOffline ? Icons.cloud_off : Icons.cloud_done,
              color: widget.posService.isOffline
                  ? AppColors.amber
                  : AppColors.emerald,
            ),
            onPressed: () {
              widget.posService.setOfflineMode(!widget.posService.isOffline);
            },
          ),
          IconButton(
            tooltip: 'Draf & Pesanan Tersimpan',
            icon: const Icon(Icons.folder_open_outlined),
            onPressed: widget.posService.isOffline ? null : _showDraftsSheet,
          ),
          IconButton(
            tooltip: 'Muat Ulang Katalog',
            icon: const Icon(Icons.refresh),
            onPressed: () =>
                widget.posService.fetchCatalog(outletId: widget.outletId),
          ),
        ],
      ),
      body: LayoutBuilder(
        builder: (context, constraints) {
          final isWide = constraints.maxWidth >= 720;
          if (isWide) {
            return Row(
              children: [
                Expanded(flex: 7, child: _buildCatalogPane()),
                const VerticalDivider(width: 1, color: AppColors.border),
                Expanded(flex: 5, child: _buildCartPane()),
              ],
            );
          }
          return Stack(
            children: [
              AnimatedSwitcher(
                duration: const Duration(milliseconds: 220),
                switchInCurve: Curves.easeOutCubic,
                switchOutCurve: Curves.easeInCubic,
                child: KeyedSubtree(
                  key: ValueKey<bool>(_showCartDrawerOnMobile),
                  child: _showCartDrawerOnMobile
                      ? _buildCartPane()
                      : _buildCatalogPane(),
                ),
              ),
              Positioned(
                left: 16,
                right: 16,
                bottom: 16,
                child: SafeArea(
                  child: ElevatedButton.icon(
                    style: ElevatedButton.styleFrom(
                      backgroundColor: _showCartDrawerOnMobile
                          ? AppColors.textPrimary
                          : AppColors.emerald,
                      foregroundColor: Colors.white,
                      minimumSize: const Size(double.infinity, 52),
                      padding: const EdgeInsets.symmetric(vertical: 15),
                    ),
                    onPressed: () => setState(
                      () => _showCartDrawerOnMobile = !_showCartDrawerOnMobile,
                    ),
                    icon: Icon(
                      _showCartDrawerOnMobile
                          ? Icons.restaurant_menu_rounded
                          : Icons.shopping_bag_outlined,
                    ),
                    label: Text(
                      _showCartDrawerOnMobile
                          ? 'Kembali ke Daftar Menu'
                          : 'Keranjang (${widget.posService.cartTotalItemCount}) • ${AppFormatters.rupiah(widget.posService.cartTotalMinor)}',
                      style: const TextStyle(fontWeight: FontWeight.w800),
                    ),
                  ),
                ),
              ),
            ],
          );
        },
      ),
    );
  }

  Widget _buildCatalogPane() {
    final products = widget.posService.filteredProducts;
    final categories = widget.posService.categories;

    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(16, 14, 16, 10),
          child: TextField(
            controller: _searchController,
            textInputAction: TextInputAction.search,
            onChanged: widget.posService.setSearchQuery,
            onSubmitted: _handleSearchSubmit,
            decoration: InputDecoration(
              hintText: 'Cari nama menu atau scan kode...',
              prefixIcon: const Icon(
                Icons.search_rounded,
                color: AppColors.textSecondary,
              ),
              suffixIcon: _searchController.text.isNotEmpty
                  ? IconButton(
                      icon: const Icon(Icons.clear),
                      onPressed: () {
                        _searchController.clear();
                        widget.posService.setSearchQuery('');
                      },
                    )
                  : null,
            ),
          ),
        ),
        SizedBox(
          height: 44,
          child: ListView(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: 16),
            children: [
              Padding(
                padding: const EdgeInsets.only(right: 8),
                child: ChoiceChip(
                  label: const Text('Semua Menu'),
                  selected: widget.posService.selectedCategoryId == null,
                  onSelected: (_) => widget.posService.selectCategory(null),
                ),
              ),
              ...categories.map(
                (cat) => Padding(
                  padding: const EdgeInsets.only(right: 8),
                  child: ChoiceChip(
                    label: Text(cat.name),
                    selected: widget.posService.selectedCategoryId == cat.id,
                    onSelected: (_) => widget.posService.selectCategory(cat.id),
                  ),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 10),
        Expanded(
          child: widget.posService.isLoading && products.isEmpty
              ? const Center(child: CircularProgressIndicator())
              : products.isEmpty
                  ? const Center(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(Icons.restaurant_menu,
                              size: 48, color: AppColors.textMuted),
                          SizedBox(height: 8),
                          Text(
                            'Belum ada menu sesuai pencarian.',
                            style: TextStyle(color: AppColors.textSecondary),
                          ),
                        ],
                      ),
                    )
                  : GridView.builder(
                      padding: const EdgeInsets.fromLTRB(16, 4, 16, 80),
                      gridDelegate:
                          const SliverGridDelegateWithMaxCrossAxisExtent(
                        maxCrossAxisExtent: 215,
                        mainAxisSpacing: 12,
                        crossAxisSpacing: 12,
                        childAspectRatio: 1.08,
                      ),
                      itemCount: products.length,
                      itemBuilder: (_, i) => _buildProductCard(products[i]),
                    ),
        ),
      ],
    );
  }

  Widget _buildProductCard(PosCatalogProduct product) {
    final defaultVariant =
        product.variants.isNotEmpty ? product.variants.first : null;
    final hasPrice = product.hasActivePrice;
    final trackedVariants =
        product.variants.where((v) => v.trackInventory).toList();
    double? aggregateRemainingStock;
    bool isTrackedOut = false;
    bool isTrackedLow = false;
    String stockUnit = defaultVariant?.stockUnit ?? 'pcs';
    if (trackedVariants.isNotEmpty) {
      aggregateRemainingStock = trackedVariants.fold<double>(
        0,
        (sum, v) => sum + (widget.posService.remainingStockForVariant(v) ?? 0),
      );
      isTrackedOut = trackedVariants.every(
        (v) =>
            !v.allowNegativeStock &&
            (widget.posService.remainingStockForVariant(v) ?? 0) <= 0.0001,
      );
      isTrackedLow = !isTrackedOut &&
          trackedVariants.any(
            (v) =>
                v.stockReorderLevel != null &&
                (widget.posService.remainingStockForVariant(v) ?? 0) <=
                    v.stockReorderLevel!,
          );
      stockUnit = trackedVariants.first.stockUnit;
    }

    final isInteractive = hasPrice && !isTrackedOut;
    final displayPrice = defaultVariant?.hasPrice == true
        ? AppFormatters.rupiah(defaultVariant!.resolvedPrice!.amount)
        : (product.variants
                .where((v) => v.hasPrice)
                .map((v) => AppFormatters.rupiah(v.resolvedPrice!.amount))
                .firstOrNull ??
            'Harga belum diset');

    return AppInteractiveCard(
      onTap: isInteractive ? () => _onProductTapped(product) : null,
      padding: const EdgeInsets.all(14),
      borderRadius: BorderRadius.circular(16),
      borderColor: isInteractive
          ? AppColors.border
          : AppColors.border.withValues(alpha: 0.5),
      boxShadow: isInteractive ? AppCardShadows.soft : const [],
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(
                  product.categoryName ?? 'Menu',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 11.5,
                    fontWeight: FontWeight.w600,
                    color: AppColors.textMuted,
                  ),
                ),
              ),
              if (aggregateRemainingStock != null) ...[
                const SizedBox(width: 4),
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                  decoration: BoxDecoration(
                    color: (isTrackedOut
                            ? AppColors.rose
                            : isTrackedLow
                                ? AppColors.amber
                                : AppColors.emerald)
                        .withValues(alpha: 0.14),
                    borderRadius: BorderRadius.circular(999),
                  ),
                  child: Text(
                    isTrackedOut
                        ? 'Habis'
                        : '${isTrackedLow ? 'Sisa' : 'Stok'} ${_formatStockNumber(aggregateRemainingStock)} $stockUnit',
                    style: TextStyle(
                      fontSize: 10,
                      fontWeight: FontWeight.w700,
                      color: isTrackedOut
                          ? AppColors.rose
                          : isTrackedLow
                              ? AppColors.amber
                              : AppColors.emeraldDark,
                    ),
                  ),
                ),
              ],
              if (product.modifierGroups.isNotEmpty) ...[
                const SizedBox(width: 4),
                const Icon(Icons.tune, size: 15, color: AppColors.brandOrange),
              ],
            ],
          ),
          const SizedBox(height: 8),
          Expanded(
            child: Text(
              product.name,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                fontSize: 15,
                fontWeight: FontWeight.w700,
                color: isInteractive ? AppColors.textPrimary : AppColors.textMuted,
              ),
            ),
          ),
          if (product.variants.length > 1)
            Padding(
              padding: const EdgeInsets.only(bottom: 4),
              child: Text(
                '${product.variants.length} pilihan',
                style: const TextStyle(
                  fontSize: 12,
                  color: AppColors.textSecondary,
                ),
              ),
            ),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Expanded(
                child: Text(
                  displayPrice,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 15,
                    fontWeight: FontWeight.w800,
                    fontFeatures: const [FontFeature.tabularFigures()],
                    color: isInteractive ? AppColors.emerald : AppColors.rose,
                  ),
                ),
              ),
              if (isInteractive)
                Container(
                  padding: const EdgeInsets.all(6),
                  decoration: BoxDecoration(
                    color: AppColors.emeraldSoft,
                    borderRadius: BorderRadius.circular(999),
                  ),
                  child: const Icon(
                    Icons.add_rounded,
                    size: 18,
                    color: AppColors.emerald,
                  ),
                ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildCartPane() {
    final customer = widget.posService.selectedCustomer;
    final items = widget.posService.cartItems;
    final ps = widget.posService;

    return Container(
      color: AppColors.surface,
      child: Column(
        children: [
          // Order Channel + Table strip
          Container(
            padding: const EdgeInsets.fromLTRB(12, 10, 12, 8),
            decoration: const BoxDecoration(
              border: Border(bottom: BorderSide(color: AppColors.border)),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  child: Row(
                    children: [
                      for (final ch in [
                        ('dine_in', 'Makan di Tempat', Icons.restaurant),
                        ('takeaway', 'Bungkus', Icons.takeout_dining),
                        ('delivery', 'Antar', Icons.delivery_dining),
                      ])
                        Padding(
                          padding: const EdgeInsets.only(right: 6),
                          child: ChoiceChip(
                            avatar: Icon(ch.$3, size: 14),
                            label: Text(ch.$2),
                            selected: ps.orderChannel == ch.$1,
                            onSelected: (_) => ps.setOrderChannel(ch.$1),
                          ),
                        ),
                      if (ps.orderChannel == 'dine_in')
                        ActionChip(
                          avatar: const Icon(
                            Icons.table_bar,
                            size: 14,
                            color: AppColors.amber,
                          ),
                          label: Text(ps.tableLabel ?? 'Pilih Meja'),
                          onPressed: _showTablePickerDialog,
                        ),
                    ],
                  ),
                ),
                const SizedBox(height: 8),
                // Customer bar (preserves existing integration test labels cleanly)
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                  decoration: BoxDecoration(
                    color: AppColors.canvas,
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: AppColors.border),
                  ),
                  child: Row(
                    children: [
                      const Icon(
                        Icons.person_outline,
                        size: 18,
                        color: AppColors.sky,
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Row(
                              children: [
                                Flexible(
                                  child: Text(
                                    customer?.name ?? 'Pelanggan Umum (Walk-in)',
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: const TextStyle(
                                      fontSize: 13,
                                      fontWeight: FontWeight.w700,
                                      color: AppColors.textPrimary,
                                    ),
                                  ),
                                ),
                                if (customer != null &&
                                    customer.segment.isNotEmpty) ...[
                                  const SizedBox(width: 6),
                                  AppStatusBadge(
                                    label: customer.segment.toUpperCase(),
                                    color: AppColors.amber,
                                  ),
                                ],
                              ],
                            ),
                            if (customer?.phone != null)
                              Text(
                                customer!.phone!,
                                style: const TextStyle(
                                  fontSize: 11,
                                  color: AppColors.textSecondary,
                                ),
                              ),
                          ],
                        ),
                      ),
                      if (customer != null)
                        IconButton(
                          tooltip: 'Hapus Pelanggan',
                          icon: const Icon(
                            Icons.close,
                            size: 16,
                            color: AppColors.rose,
                          ),
                          onPressed: () => ps.setSelectedCustomer(null),
                        ),
                      TextButton(
                        onPressed: _showCustomerPickerDialog,
                        child: Text(customer == null ? 'Pilih' : 'Ganti'),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),

          // Cart Items
          Expanded(
            child: items.isEmpty
                ? const Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          Icons.shopping_cart_outlined,
                          size: 40,
                          color: AppColors.textMuted,
                        ),
                        SizedBox(height: 8),
                        Text(
                          'Keranjang masih kosong',
                          style: TextStyle(color: AppColors.textSecondary),
                        ),
                      ],
                    ),
                  )
                : ListView.separated(
                    padding: const EdgeInsets.all(12),
                    itemCount: items.length,
                    separatorBuilder: (_, _) => const SizedBox(height: 8),
                    itemBuilder: (_, i) => _buildCartItemTile(items[i]),
                  ),
          ),

          // Financial Breakdown & Checkout Actions
          _buildCartSummaryFooter(ps),
        ],
      ),
    );
  }

  Widget _buildCartItemTile(PosCartItem item) {
    return Container(
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: AppColors.canvas,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: AppColors.border),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  '${item.product.name} (${item.variant.name})',
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w700,
                    color: AppColors.textPrimary,
                  ),
                ),
                if (item.selectedModifiers.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 2),
                    child: Text(
                      item.selectedModifiers.map((m) => '+ ${m.name}').join(', '),
                      style: const TextStyle(
                        fontSize: 11,
                        color: AppColors.amber,
                      ),
                    ),
                  ),
                if (item.notes != null && item.notes!.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 2),
                    child: Text(
                      'Note: ${item.notes}',
                      style: const TextStyle(
                        fontSize: 11,
                        fontStyle: FontStyle.italic,
                        color: AppColors.textSecondary,
                      ),
                    ),
                  ),
                const SizedBox(height: 4),
                Text(
                  AppFormatters.rupiah(item.subtotalMinor),
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w800,
                    color: AppColors.emerald,
                  ),
                ),
              ],
            ),
          ),
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              IconButton(
                visualDensity: VisualDensity.compact,
                icon: const Icon(Icons.remove_circle_outline, size: 20),
                onPressed: () => widget.posService
                    .updateCartItemQuantity(item.id, item.quantity - 1),
              ),
              Text(
                '${item.quantity}',
                style: const TextStyle(
                  fontWeight: FontWeight.w800,
                  color: AppColors.textPrimary,
                ),
              ),
              IconButton(
                visualDensity: VisualDensity.compact,
                icon: const Icon(
                  Icons.add_circle_outline,
                  size: 20,
                  color: AppColors.sky,
                ),
                onPressed: () {
                  if (!widget.posService
                      .canAddVariantQuantity(item.variant, 1)) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      SnackBar(
                        content: Text(
                          'Stok ${item.product.name} tidak mencukupi.',
                        ),
                        backgroundColor: AppColors.rose,
                      ),
                    );
                    return;
                  }
                  widget.posService
                      .updateCartItemQuantity(item.id, item.quantity + 1);
                },
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildCartSummaryFooter(PosService ps) {
    return Container(
      padding: const EdgeInsets.fromLTRB(14, 10, 14, 14),
      decoration: const BoxDecoration(
        color: AppColors.surfaceElevated,
        border: Border(top: BorderSide(color: AppColors.borderStrong)),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Expanded(
                child: OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    visualDensity: VisualDensity.compact,
                  ),
                  onPressed: () => _showDiscountOrVoucherDialog(isVoucher: false),
                  icon: const Icon(Icons.discount_outlined, size: 15),
                  label: const Text('Diskon', style: TextStyle(fontSize: 12)),
                ),
              ),
              const SizedBox(width: 6),
              Expanded(
                child: OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    visualDensity: VisualDensity.compact,
                  ),
                  onPressed: ps.isOffline
                      ? null
                      : () => _showDiscountOrVoucherDialog(isVoucher: true),
                  icon: const Icon(Icons.confirmation_number_outlined, size: 15),
                  label: Text(
                    ps.appliedVoucherCode != null ? 'Voucher ✓' : 'Voucher',
                    style: const TextStyle(fontSize: 12),
                  ),
                ),
              ),
              const SizedBox(width: 6),
              Expanded(
                child: OutlinedButton.icon(
                  style: OutlinedButton.styleFrom(
                    visualDensity: VisualDensity.compact,
                  ),
                  onPressed: _showCartNotesDialog,
                  icon: const Icon(Icons.notes, size: 15),
                  label: const Text('Catatan', style: TextStyle(fontSize: 12)),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          _summaryRow('Subtotal', AppFormatters.rupiah(ps.cartSubtotalMinor)),
          if (ps.discountMinor > 0)
            _summaryRow(
              ps.appliedVoucherCode != null
                  ? 'Voucher (${ps.appliedVoucherCode})'
                  : 'Diskon',
              '-${AppFormatters.rupiah(ps.discountMinor)}',
              valueColor: AppColors.emerald,
            ),
          if (ps.computedServiceChargeMinor > 0)
            _summaryRow(
              'Service Charge (${ps.serviceChargePercent.toStringAsFixed(0)}%)',
              AppFormatters.rupiah(ps.computedServiceChargeMinor),
            ),
          if (ps.computedPb1TaxMinor > 0)
            _summaryRow(
              'PB1 Pajak (${ps.taxRatePercent.toStringAsFixed(0)}%)',
              AppFormatters.rupiah(ps.computedPb1TaxMinor),
            ),
          if (ps.computedServiceChargeMinor == 0 &&
              ps.computedPb1TaxMinor == 0 &&
              ps.taxMinor > 0)
            _summaryRow('Pajak', AppFormatters.rupiah(ps.taxMinor)),
          const Divider(height: 14),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              const Text(
                'Total Tagihan',
                style: TextStyle(
                  fontSize: 15,
                  fontWeight: FontWeight.w800,
                  color: AppColors.textPrimary,
                ),
              ),
              Text(
                AppFormatters.rupiah(ps.cartTotalMinor),
                style: const TextStyle(
                  fontSize: 18,
                  fontWeight: FontWeight.w900,
                  color: AppColors.emerald,
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          Row(
            children: [
              OutlinedButton(
                onPressed: (ps.cartItems.isEmpty || ps.isOffline || ps.isLoading)
                    ? null
                    : _holdBill,
                child: const Text('Hold'),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: SizedBox(
                  height: 50,
                  child: ElevatedButton.icon(
                    style: ElevatedButton.styleFrom(
                      backgroundColor: AppColors.emerald,
                      foregroundColor: Colors.white,
                    ),
                    onPressed: (ps.cartItems.isEmpty || ps.isFinalizing)
                        ? null
                        : _openCheckoutSheet,
                    icon: const Icon(Icons.payments_outlined),
                    label: const Text(
                      'Bayar Sekarang',
                      style: TextStyle(fontSize: 16, fontWeight: FontWeight.w800),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _summaryRow(String label, String value, {Color? valueColor}) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(
            label,
            style: const TextStyle(fontSize: 12, color: AppColors.textSecondary),
          ),
          Text(
            value,
            style: TextStyle(
              fontSize: 12,
              fontWeight: FontWeight.w600,
              color: valueColor ?? AppColors.textPrimary,
            ),
          ),
        ],
      ),
    );
  }
}
