import 'package:flutter/material.dart';
import '../../core/inventory/inventory_service.dart';
import '../../core/purchasing/purchasing_service.dart';
import '../../core/theme/app_theme.dart';

class PurchaseOrderCreateScreen extends StatefulWidget {
  final PurchasingService purchasingService;
  final InventoryService inventoryService;

  const PurchaseOrderCreateScreen({
    super.key,
    required this.purchasingService,
    required this.inventoryService,
  });

  @override
  State<PurchaseOrderCreateScreen> createState() =>
      _PurchaseOrderCreateScreenState();
}

class _PurchaseOrderCreateScreenState extends State<PurchaseOrderCreateScreen> {
  String? _selectedSupplierId;
  String? _selectedLocationId;
  final _notesController = TextEditingController();
  final List<_OrderItemInput> _items = [];
  bool _isSubmitting = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      widget.purchasingService.fetchSuppliers(status: 'active');
      widget.inventoryService.fetchLocations();
      widget.inventoryService.fetchItems();
    });
  }

  @override
  void dispose() {
    _notesController.dispose();
    for (final item in _items) {
      item.dispose();
    }
    super.dispose();
  }

  void _addItem() {
    setState(() {
      _items.add(_OrderItemInput());
    });
  }

  void _removeItem(int index) {
    setState(() {
      _items[index].dispose();
      _items.removeAt(index);
    });
  }

  Future<void> _submitCreatePO() async {
    if (_selectedSupplierId == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Pilih supplier terlebih dahulu'),
          backgroundColor: AppColors.amber,
        ),
      );
      return;
    }

    if (_selectedLocationId == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Pilih lokasi tujuan penerimaan'),
          backgroundColor: AppColors.amber,
        ),
      );
      return;
    }

    if (_items.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Tambahkan minimal 1 item pesanan'),
          backgroundColor: AppColors.amber,
        ),
      );
      return;
    }

    final payloadItems = <Map<String, dynamic>>[];
    for (final item in _items) {
      if (item.inventoryItemId == null) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Pastikan semua item telah dipilih'),
            backgroundColor: AppColors.amber,
          ),
        );
        return;
      }
      final qty = double.tryParse(item.quantityController.text.trim()) ?? 0.0;
      if (qty <= 0) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Kuantitas pesanan harus lebih dari 0'),
            backgroundColor: AppColors.amber,
          ),
        );
        return;
      }
      final cost = int.tryParse(item.costController.text.trim()) ?? 0;

      payloadItems.add({
        'inventory_item_id': item.inventoryItemId,
        'ordered_quantity': qty,
        'unit_cost_minor': cost,
      });
    }

    setState(() => _isSubmitting = true);

    try {
      final po = await widget.purchasingService.createPurchaseOrder(
        supplierId: _selectedSupplierId!,
        destinationLocationId: _selectedLocationId!,
        notes: _notesController.text.trim().isEmpty
            ? null
            : _notesController.text.trim(),
        items: payloadItems,
      );

      if (mounted) {
        if (po != null) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                'Purchase Order ${po.referenceNumber} berhasil dibuat!',
              ),
              backgroundColor: AppColors.emerald,
            ),
          );
          Navigator.of(context).pop(true);
        } else {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                widget.purchasingService.errorMessage ??
                    'Gagal membuat Purchase Order',
              ),
              backgroundColor: AppColors.rose,
            ),
          );
        }
      }
    } finally {
      if (mounted) {
        setState(() => _isSubmitting = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final suppliers = widget.purchasingService.activeSuppliers;
    final locations = widget.inventoryService.locations;
    final inventoryItems = widget.inventoryService.items;

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: const Text(
          'Buat Purchase Order Baru',
          style: TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
        foregroundColor: AppColors.textPrimary,
      ),
      body: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            const Text(
              'Supplier / Pemasok *',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontWeight: FontWeight.w700,
                fontSize: 15,
              ),
            ),
            const SizedBox(height: 8),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 2),
              decoration: BoxDecoration(
                color: AppColors.surface,
                borderRadius: BorderRadius.circular(14),
                border: Border.all(color: AppColors.borderStrong, width: 1.5),
              ),
              child: DropdownButtonHideUnderline(
                child: DropdownButton<String>(
                  key: const Key('po_supplier_dropdown'),
                  isExpanded: true,
                  value: _selectedSupplierId,
                  hint: const Text(
                    'Pilih Supplier Aktif',
                    style: TextStyle(color: AppColors.textMuted),
                  ),
                  dropdownColor: AppColors.surface,
                  style: const TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 15.5,
                  ),
                  items: suppliers.map((s) {
                    return DropdownMenuItem(
                      value: s.id,
                      child: Text('${s.name} (${s.code})'),
                    );
                  }).toList(),
                  onChanged: (val) => setState(() => _selectedSupplierId = val),
                ),
              ),
            ),
            const SizedBox(height: 16),

            const Text(
              'Lokasi Gudang / Outlet Tujuan *',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontWeight: FontWeight.w700,
                fontSize: 15,
              ),
            ),
            const SizedBox(height: 8),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 2),
              decoration: BoxDecoration(
                color: AppColors.surface,
                borderRadius: BorderRadius.circular(14),
                border: Border.all(color: AppColors.borderStrong, width: 1.5),
              ),
              child: DropdownButtonHideUnderline(
                child: DropdownButton<String>(
                  key: const Key('po_location_dropdown'),
                  isExpanded: true,
                  value: _selectedLocationId,
                  hint: const Text(
                    'Pilih Lokasi Tujuan',
                    style: TextStyle(color: AppColors.textMuted),
                  ),
                  dropdownColor: AppColors.surface,
                  style: const TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 15.5,
                  ),
                  items: locations.map((loc) {
                    return DropdownMenuItem(
                      value: loc.id,
                      child: Text('${loc.name} (${loc.type})'),
                    );
                  }).toList(),
                  onChanged: (val) => setState(() => _selectedLocationId = val),
                ),
              ),
            ),
            const SizedBox(height: 16),

            TextField(
              controller: _notesController,
              maxLines: 2,
              style: const TextStyle(color: AppColors.textPrimary, fontSize: 15),
              decoration: const InputDecoration(
                labelText: 'Catatan / Keterangan PO (Opsional)',
              ),
            ),
            const SizedBox(height: 24),

            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                const Text(
                  'Item Barang yang Dipesan',
                  style: TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 17,
                    fontWeight: FontWeight.w800,
                  ),
                ),
                TextButton.icon(
                  key: const Key('add_po_item_row_button'),
                  icon: const Icon(Icons.add_circle_rounded, color: AppColors.emerald),
                  label: const Text(
                    'Tambah Baris Item',
                    style: TextStyle(
                      color: AppColors.emerald,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  onPressed: _addItem,
                ),
              ],
            ),
            const SizedBox(height: 10),

            if (_items.isEmpty)
              Container(
                padding: const EdgeInsets.all(24),
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(18),
                  border: Border.all(color: AppColors.border),
                ),
                child: Center(
                  child: Column(
                    children: [
                      const Icon(
                        Icons.shopping_cart_outlined,
                        color: AppColors.textMuted,
                        size: 44,
                      ),
                      const SizedBox(height: 10),
                      const Text(
                        'Belum ada item pesanan yang ditambahkan',
                        style: TextStyle(
                          color: AppColors.textSecondary,
                          fontSize: 14.5,
                        ),
                      ),
                      const SizedBox(height: 14),
                      ElevatedButton(
                        style: ElevatedButton.styleFrom(
                          backgroundColor: AppColors.emerald,
                          foregroundColor: Colors.white,
                        ),
                        onPressed: _addItem,
                        child: const Text('Tambah Item Pertama'),
                      ),
                    ],
                  ),
                ),
              ),

            ..._items.asMap().entries.map((entry) {
              final index = entry.key;
              final item = entry.value;

              return Container(
                margin: const EdgeInsets.only(bottom: 12),
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(16),
                  border: Border.all(color: AppColors.border),
                  boxShadow: AppCardShadows.soft,
                ),
                child: Column(
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: DropdownButtonHideUnderline(
                            child: DropdownButton<String>(
                              isExpanded: true,
                              value: item.inventoryItemId,
                              hint: const Text(
                                'Pilih Bahan/Barang *',
                                style: TextStyle(color: AppColors.textMuted),
                              ),
                              dropdownColor: AppColors.surface,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15,
                                fontWeight: FontWeight.w600,
                              ),
                              items: inventoryItems.map((invItem) {
                                return DropdownMenuItem(
                                  value: invItem.id,
                                  child: Text(
                                    '${invItem.name} (${invItem.sku ?? invItem.baseUnit})',
                                  ),
                                );
                              }).toList(),
                              onChanged: (val) {
                                setState(() => item.inventoryItemId = val);
                              },
                            ),
                          ),
                        ),
                        IconButton(
                          icon: const Icon(
                            Icons.delete_outline_rounded,
                            color: AppColors.rose,
                          ),
                          onPressed: () => _removeItem(index),
                        ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Row(
                      children: [
                        Expanded(
                          child: TextField(
                            controller: item.quantityController,
                            keyboardType:
                                const TextInputType.numberWithOptions(
                                  decimal: true,
                                ),
                            style: const TextStyle(
                              color: AppColors.textPrimary,
                              fontSize: 15,
                            ),
                            decoration: InputDecoration(
                              labelText: 'Kuantitas *',
                              filled: true,
                              fillColor: AppColors.surfaceElevated,
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(12),
                              ),
                            ),
                          ),
                        ),
                        const SizedBox(width: 12),
                        Expanded(
                          child: TextField(
                            controller: item.costController,
                            keyboardType: TextInputType.number,
                            style: const TextStyle(
                              color: AppColors.textPrimary,
                              fontSize: 15,
                            ),
                            decoration: InputDecoration(
                              labelText: 'Harga Beli Satuan (Rp) *',
                              filled: true,
                              fillColor: AppColors.surfaceElevated,
                              border: OutlineInputBorder(
                                borderRadius: BorderRadius.circular(12),
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              );
            }),

            const SizedBox(height: 24),
            SizedBox(
              height: 54,
              child: ElevatedButton(
                key: const Key('submit_create_po_button'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.emerald,
                  foregroundColor: Colors.white,
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(14),
                  ),
                ),
                onPressed: _isSubmitting ? null : _submitCreatePO,
                child: _isSubmitting
                    ? const CircularProgressIndicator(color: Colors.white)
                    : const Text(
                        'Simpan Purchase Order (Draft)',
                        style: TextStyle(
                          fontSize: 16.5,
                          fontWeight: FontWeight.w800,
                        ),
                      ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _OrderItemInput {
  String? inventoryItemId;
  final TextEditingController quantityController = TextEditingController();
  final TextEditingController costController = TextEditingController();

  void dispose() {
    quantityController.dispose();
    costController.dispose();
  }
}
