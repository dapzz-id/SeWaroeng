import 'package:flutter/material.dart';
import '../../core/purchasing/purchasing_models.dart';
import '../../core/purchasing/purchasing_service.dart';
import '../../core/theme/app_theme.dart';

class ReceiveGoodsScreen extends StatefulWidget {
  final PurchaseOrderModel purchaseOrder;
  final PurchasingService purchasingService;

  const ReceiveGoodsScreen({
    super.key,
    required this.purchaseOrder,
    required this.purchasingService,
  });

  @override
  State<ReceiveGoodsScreen> createState() => _ReceiveGoodsScreenState();
}

class _ReceiveGoodsScreenState extends State<ReceiveGoodsScreen> {
  final _notesController = TextEditingController();
  final Map<String, TextEditingController> _quantityControllers = {};
  final Map<String, String?> _quantityErrors = {};
  bool _isSubmitting = false;

  @override
  void initState() {
    super.initState();
    for (final item in widget.purchaseOrder.items) {
      _quantityControllers[item.id] = TextEditingController(
        text: item.remainingQuantity > 0
            ? item.remainingQuantity.toString()
            : '0',
      );
    }
  }

  @override
  void dispose() {
    _notesController.dispose();
    for (final c in _quantityControllers.values) {
      c.dispose();
    }
    super.dispose();
  }

  bool _validateQuantities() {
    bool hasValidItem = false;
    _quantityErrors.clear();

    for (final item in widget.purchaseOrder.items) {
      final text = _quantityControllers[item.id]?.text.trim() ?? '0';
      final qty = double.tryParse(text) ?? 0.0;

      if (qty < 0) {
        _quantityErrors[item.id] = 'Jumlah tidak boleh negatif';
      } else if (qty > item.remainingQuantity) {
        _quantityErrors[item.id] =
            'Tidak boleh melebihi sisa pesanan (${item.remainingQuantity})';
      } else if (qty > 0) {
        hasValidItem = true;
      }
    }

    setState(() {});
    return hasValidItem && _quantityErrors.isEmpty;
  }

  Future<void> _submitAndPostReceipt() async {
    if (!_validateQuantities()) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Periksa kembali input penerimaan barang'),
          backgroundColor: AppColors.rose,
        ),
      );
      return;
    }

    setState(() => _isSubmitting = true);

    try {
      final receiptItems = <Map<String, dynamic>>[];
      for (final item in widget.purchaseOrder.items) {
        final text = _quantityControllers[item.id]?.text.trim() ?? '0';
        final qty = double.tryParse(text) ?? 0.0;
        if (qty > 0) {
          receiptItems.add({
            'purchase_order_item_id': item.id,
            'quantity': qty,
            'unit_cost_minor': item.unitCostMinor,
          });
        }
      }

      if (receiptItems.isEmpty) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Masukkan minimal satu barang yang diterima'),
            backgroundColor: AppColors.amber,
          ),
        );
        setState(() => _isSubmitting = false);
        return;
      }

      final grn = await widget.purchasingService.createPurchaseReceipt(
        purchaseOrderId: widget.purchaseOrder.id,
        destinationLocationId: widget.purchaseOrder.destinationLocationId,
        notes: _notesController.text.trim().isEmpty
            ? null
            : _notesController.text.trim(),
        items: receiptItems,
      );

      if (grn == null) {
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                widget.purchasingService.errorMessage ??
                    'Gagal membuat bukti penerimaan',
              ),
              backgroundColor: AppColors.rose,
            ),
          );
        }
        setState(() => _isSubmitting = false);
        return;
      }

      final postedGrn = await widget.purchasingService.postPurchaseReceipt(
        grn.id,
      );

      if (mounted) {
        if (postedGrn != null) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text(
                'Penerimaan ${postedGrn.referenceNumber} berhasil dibukukan ke stok inventory!',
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
                    'Gagal membukukan penerimaan ke stok',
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
    final po = widget.purchaseOrder;

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: Text(
          'Terima Barang - ${po.referenceNumber}',
          style: const TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
      ),
      body: SingleChildScrollView(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Container(
              padding: const EdgeInsets.all(18),
              decoration: BoxDecoration(
                color: AppColors.surface,
                borderRadius: BorderRadius.circular(18),
                border: Border.all(color: AppColors.border),
                boxShadow: AppCardShadows.soft,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      Flexible(
                        child: Text(
                          'Supplier: ${po.supplier?.name ?? po.supplierId}',
                          style: const TextStyle(
                            color: AppColors.textPrimary,
                            fontWeight: FontWeight.w800,
                            fontSize: 16.5,
                          ),
                        ),
                      ),
                      AppStatusBadge(
                        label: 'Status PO: ${po.status.toUpperCase()}',
                        color: AppColors.sky,
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  Text(
                    'Lokasi Tujuan Penerimaan: ${po.destinationLocationName ?? po.destinationLocationId}',
                    style: const TextStyle(
                      color: AppColors.emerald,
                      fontSize: 14.5,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 18),

            const Text(
              'Item Pesanan & Kuantitas Diterima',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 17,
                fontWeight: FontWeight.w800,
              ),
            ),
            const SizedBox(height: 10),

            ...po.items.map((item) {
              final errorText = _quantityErrors[item.id];
              return Container(
                margin: const EdgeInsets.only(bottom: 12),
                padding: const EdgeInsets.all(16),
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(16),
                  border: Border.all(
                    color: errorText != null ? AppColors.rose : AppColors.border,
                    width: errorText != null ? 1.5 : 1,
                  ),
                  boxShadow: AppCardShadows.soft,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        Expanded(
                          child: Text(
                            item.inventoryItemName ??
                                'Item (${item.inventoryItemId})',
                            style: const TextStyle(
                              color: AppColors.textPrimary,
                              fontWeight: FontWeight.w700,
                              fontSize: 16,
                            ),
                          ),
                        ),
                        Text(
                          item.formattedUnitCost,
                          style: const TextStyle(
                            color: AppColors.emerald,
                            fontWeight: FontWeight.w700,
                            fontSize: 14.5,
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Row(
                      children: [
                        _buildStatBox(
                          'Dipesan',
                          item.orderedQuantity.toString(),
                          AppColors.sky,
                        ),
                        const SizedBox(width: 8),
                        _buildStatBox(
                          'Sudah Diterima',
                          item.receivedQuantity.toString(),
                          AppColors.emerald,
                        ),
                        const SizedBox(width: 8),
                        _buildStatBox(
                          'Sisa Pesanan',
                          item.remainingQuantity.toString(),
                          AppColors.amber,
                        ),
                      ],
                    ),
                    const SizedBox(height: 14),
                    TextField(
                      key: Key('received_qty_field_${item.id}'),
                      controller: _quantityControllers[item.id],
                      keyboardType: const TextInputType.numberWithOptions(
                        decimal: true,
                      ),
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontSize: 16,
                        fontWeight: FontWeight.w700,
                      ),
                      decoration: InputDecoration(
                        labelText:
                            'Jumlah Diterima Saat Ini (${item.baseUnit ?? "unit"}) *',
                        errorText: errorText,
                        filled: true,
                        fillColor: AppColors.surfaceElevated,
                        border: OutlineInputBorder(
                          borderRadius: BorderRadius.circular(12),
                        ),
                      ),
                      onChanged: (_) => _validateQuantities(),
                    ),
                  ],
                ),
              );
            }),

            const SizedBox(height: 12),
            TextField(
              controller: _notesController,
              maxLines: 2,
              style: const TextStyle(color: AppColors.textPrimary, fontSize: 15),
              decoration: const InputDecoration(
                labelText: 'Catatan Penerimaan / Surat Jalan (Opsional)',
              ),
            ),
            const SizedBox(height: 24),

            SizedBox(
              height: 54,
              child: ElevatedButton(
                key: const Key('confirm_receive_goods_button'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.emerald,
                  foregroundColor: Colors.white,
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(14),
                  ),
                ),
                onPressed: _isSubmitting ? null : _submitAndPostReceipt,
                child: _isSubmitting
                    ? const CircularProgressIndicator(color: Colors.white)
                    : const Text(
                        'Bukukan Penerimaan Barang (GRN)',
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

  Widget _buildStatBox(String label, String value, Color color) {
    return Expanded(
      child: Container(
        padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 8),
        decoration: BoxDecoration(
          color: color.withValues(alpha: 0.1),
          borderRadius: BorderRadius.circular(10),
          border: Border.all(color: color.withValues(alpha: 0.3)),
        ),
        child: Column(
          children: [
            Text(
              label,
              style: TextStyle(
                color: color,
                fontSize: 12,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: 2),
            Text(
              value,
              style: TextStyle(
                color: color,
                fontSize: 14.5,
                fontWeight: FontWeight.w800,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
