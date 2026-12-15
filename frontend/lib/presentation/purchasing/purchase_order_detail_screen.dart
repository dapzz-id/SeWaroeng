import 'package:flutter/material.dart';
import '../../core/purchasing/purchasing_models.dart';
import '../../core/purchasing/purchasing_service.dart';
import '../../core/theme/app_theme.dart';
import 'receive_goods_screen.dart';

class PurchaseOrderDetailScreen extends StatefulWidget {
  final String purchaseOrderId;
  final PurchasingService purchasingService;

  const PurchaseOrderDetailScreen({
    super.key,
    required this.purchaseOrderId,
    required this.purchasingService,
  });

  @override
  State<PurchaseOrderDetailScreen> createState() =>
      _PurchaseOrderDetailScreenState();
}

class _PurchaseOrderDetailScreenState extends State<PurchaseOrderDetailScreen> {
  PurchaseOrderModel? _purchaseOrder;
  bool _isLoading = true;

  @override
  void initState() {
    super.initState();
    _loadDetail();
  }

  Future<void> _loadDetail() async {
    setState(() => _isLoading = true);
    final po = await widget.purchasingService.getPurchaseOrder(
      widget.purchaseOrderId,
    );
    await widget.purchasingService.fetchPurchaseReceipts(
      purchaseOrderId: widget.purchaseOrderId,
    );
    if (mounted) {
      setState(() {
        _purchaseOrder = po;
        _isLoading = false;
      });
    }
  }

  Color _getStatusColor(String status) {
    switch (status) {
      case 'draft':
        return AppColors.textSecondary;
      case 'submitted':
        return AppColors.sky;
      case 'approved':
        return AppColors.amber;
      case 'partially_received':
        return AppColors.indigo;
      case 'received':
        return AppColors.emerald;
      case 'cancelled':
        return AppColors.rose;
      default:
        return AppColors.textMuted;
    }
  }

  String _getStatusLabel(String status) {
    switch (status) {
      case 'draft':
        return 'DRAFT';
      case 'submitted':
        return 'MENUNGGU PERSETUJUAN';
      case 'approved':
        return 'DISETUJUI';
      case 'partially_received':
        return 'SEBAGIAN DITERIMA';
      case 'received':
        return 'LENGKAP DITERIMA';
      case 'cancelled':
        return 'DIBATALKAN';
      default:
        return status.toUpperCase();
    }
  }

  @override
  Widget build(BuildContext context) {
    if (_isLoading) {
      return Scaffold(
        backgroundColor: AppColors.canvas,
        appBar: AppBar(
          title: const Text(
            'Detail Purchase Order',
            style: TextStyle(
              color: AppColors.textPrimary,
              fontWeight: FontWeight.w800,
            ),
          ),
          backgroundColor: AppColors.surface,
        ),
        body: const Center(
          child: CircularProgressIndicator(color: AppColors.emerald),
        ),
      );
    }

    final po = _purchaseOrder;
    if (po == null) {
      return Scaffold(
        backgroundColor: AppColors.canvas,
        appBar: AppBar(
          title: const Text(
            'Detail Purchase Order',
            style: TextStyle(
              color: AppColors.textPrimary,
              fontWeight: FontWeight.w800,
            ),
          ),
          backgroundColor: AppColors.surface,
        ),
        body: const Center(
          child: Text(
            'Purchase order tidak ditemukan',
            style: TextStyle(color: AppColors.textPrimary, fontSize: 16),
          ),
        ),
      );
    }

    final statusColor = _getStatusColor(po.status);

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: Text(
          po.referenceNumber,
          style: const TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh_rounded, color: AppColors.emerald),
            onPressed: _loadDetail,
          ),
        ],
      ),
      bottomNavigationBar: _buildBottomActions(po),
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
                      Text(
                        po.referenceNumber,
                        style: const TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 19,
                          fontWeight: FontWeight.w800,
                        ),
                      ),
                      AppStatusBadge(
                        label: _getStatusLabel(po.status),
                        color: statusColor,
                      ),
                    ],
                  ),
                  const Divider(color: AppColors.border, height: 24),
                  _buildInfoRow(
                    'Supplier',
                    po.supplier?.name ?? po.supplierId,
                  ),
                  _buildInfoRow(
                    'Lokasi Tujuan',
                    po.destinationLocationName ?? po.destinationLocationId,
                  ),
                  _buildInfoRow(
                    'Tanggal Order',
                    po.orderedAt != null
                        ? po.orderedAt!.toLocal().toString().split('.')[0]
                        : '-',
                  ),
                  if (po.expectedAt != null)
                    _buildInfoRow(
                      'Estimasi Tiba',
                      po.expectedAt!.toLocal().toString().split('.')[0],
                    ),
                  if (po.notes != null) _buildInfoRow('Catatan', po.notes!),
                  const Divider(color: AppColors.border, height: 24),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      const Text(
                        'Total Estimasi Pembelian:',
                        style: TextStyle(
                          color: AppColors.textSecondary,
                          fontSize: 14.5,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        po.formattedTotalCost,
                        style: const TextStyle(
                          color: AppColors.emerald,
                          fontSize: 19,
                          fontWeight: FontWeight.w800,
                          fontFeatures: [FontFeature.tabularFigures()],
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
            const SizedBox(height: 20),

            const Text(
              'Rincian Barang',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 17,
                fontWeight: FontWeight.w800,
              ),
            ),
            const SizedBox(height: 10),

            ...po.items.map((item) {
              return Container(
                margin: const EdgeInsets.only(bottom: 12),
                padding: const EdgeInsets.all(16),
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(16),
                  border: Border.all(color: AppColors.border),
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
                          '${item.orderedQuantity} ${item.baseUnit ?? ""}',
                          AppColors.sky,
                        ),
                        const SizedBox(width: 8),
                        _buildStatBox(
                          'Diterima',
                          '${item.receivedQuantity} ${item.baseUnit ?? ""}',
                          AppColors.emerald,
                        ),
                        const SizedBox(width: 8),
                        _buildStatBox(
                          'Sisa',
                          '${item.remainingQuantity} ${item.baseUnit ?? ""}',
                          AppColors.amber,
                        ),
                      ],
                    ),
                  ],
                ),
              );
            }),

            const SizedBox(height: 20),

            const Text(
              'Riwayat Penerimaan Barang (GRN)',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 17,
                fontWeight: FontWeight.w800,
              ),
            ),
            const SizedBox(height: 10),

            AnimatedBuilder(
              animation: widget.purchasingService,
              builder: (context, _) {
                final receipts = widget.purchasingService.purchaseReceipts;
                if (receipts.isEmpty) {
                  return Container(
                    padding: const EdgeInsets.all(18),
                    decoration: BoxDecoration(
                      color: AppColors.surface,
                      borderRadius: BorderRadius.circular(14),
                      border: Border.all(color: AppColors.border),
                    ),
                    child: const Center(
                      child: Text(
                        'Belum ada penerimaan barang untuk PO ini',
                        style: TextStyle(color: AppColors.textSecondary, fontSize: 14),
                      ),
                    ),
                  );
                }

                return Column(
                  children: receipts.map((grn) {
                    return Container(
                      margin: const EdgeInsets.only(bottom: 10),
                      decoration: BoxDecoration(
                        color: AppColors.surface,
                        borderRadius: BorderRadius.circular(14),
                        border: Border.all(color: AppColors.border),
                      ),
                      child: ListTile(
                        leading: const Icon(
                          Icons.receipt_long_rounded,
                          color: AppColors.emerald,
                        ),
                        title: Text(
                          grn.referenceNumber,
                          style: const TextStyle(
                            color: AppColors.textPrimary,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                        subtitle: Text(
                          'Diterima: ${grn.receivedAt != null ? grn.receivedAt!.toLocal().toString().split('.')[0] : "-"} | Total: ${grn.totalReceivedQuantity} unit',
                          style: const TextStyle(
                            color: AppColors.textSecondary,
                            fontSize: 12.5,
                          ),
                        ),
                        trailing: AppStatusBadge(
                          label: grn.status.toUpperCase(),
                          color: AppColors.emerald,
                        ),
                      ),
                    );
                  }).toList(),
                );
              },
            ),
            const SizedBox(height: 40),
          ],
        ),
      ),
    );
  }

  Widget? _buildBottomActions(PurchaseOrderModel po) {
    if (po.isDraft) {
      return Container(
        padding: const EdgeInsets.all(16),
        decoration: const BoxDecoration(
          color: AppColors.surface,
          border: Border(top: BorderSide(color: AppColors.border)),
        ),
        child: Row(
          children: [
            Expanded(
              child: OutlinedButton(
                style: OutlinedButton.styleFrom(
                  foregroundColor: AppColors.rose,
                  side: const BorderSide(color: AppColors.rose, width: 1.5),
                  minimumSize: const Size(0, 50),
                ),
                onPressed: () async {
                  await widget.purchasingService.cancelPurchaseOrder(po.id);
                  _loadDetail();
                },
                child: const Text('Batalkan PO'),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: ElevatedButton(
                key: const Key('submit_po_button'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.emerald,
                  foregroundColor: Colors.white,
                  minimumSize: const Size(0, 50),
                ),
                onPressed: () async {
                  await widget.purchasingService.submitPurchaseOrder(po.id);
                  _loadDetail();
                },
                child: const Text('Ajukan Persetujuan'),
              ),
            ),
          ],
        ),
      );
    }

    if (po.isSubmitted) {
      return Container(
        padding: const EdgeInsets.all(16),
        decoration: const BoxDecoration(
          color: AppColors.surface,
          border: Border(top: BorderSide(color: AppColors.border)),
        ),
        child: Row(
          children: [
            Expanded(
              child: OutlinedButton(
                style: OutlinedButton.styleFrom(
                  foregroundColor: AppColors.rose,
                  side: const BorderSide(color: AppColors.rose, width: 1.5),
                  minimumSize: const Size(0, 50),
                ),
                onPressed: () async {
                  await widget.purchasingService.cancelPurchaseOrder(po.id);
                  _loadDetail();
                },
                child: const Text('Batalkan PO'),
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: ElevatedButton(
                key: const Key('approve_po_button'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.emerald,
                  foregroundColor: Colors.white,
                  minimumSize: const Size(0, 50),
                ),
                onPressed: () async {
                  await widget.purchasingService.approvePurchaseOrder(po.id);
                  _loadDetail();
                },
                child: const Text('Setujui PO (Approve)'),
              ),
            ),
          ],
        ),
      );
    }

    if (po.canReceive) {
      return Container(
        padding: const EdgeInsets.all(16),
        decoration: const BoxDecoration(
          color: AppColors.surface,
          border: Border(top: BorderSide(color: AppColors.border)),
        ),
        child: SizedBox(
          height: 54,
          child: ElevatedButton.icon(
            key: const Key('receive_goods_action_button'),
            icon: const Icon(Icons.move_to_inbox_rounded, color: Colors.white),
            label: const Text(
              'Terima Barang (Goods Receipt)',
              style: TextStyle(
                color: Colors.white,
                fontSize: 16,
                fontWeight: FontWeight.w800,
              ),
            ),
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.emerald,
              foregroundColor: Colors.white,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(14),
              ),
            ),
            onPressed: () async {
              final result = await Navigator.of(context).push<bool>(
                MaterialPageRoute(
                  builder: (_) => ReceiveGoodsScreen(
                    purchaseOrder: po,
                    purchasingService: widget.purchasingService,
                  ),
                ),
              );
              if (result == true) {
                _loadDetail();
              }
            },
          ),
        ),
      );
    }

    return null;
  }

  Widget _buildInfoRow(String label, String value) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(
            label,
            style: const TextStyle(
              color: AppColors.textSecondary,
              fontSize: 14,
            ),
          ),
          Text(
            value,
            style: const TextStyle(
              color: AppColors.textPrimary,
              fontSize: 14,
              fontWeight: FontWeight.w700,
            ),
          ),
        ],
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
                fontSize: 14,
                fontWeight: FontWeight.w800,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
