import 'package:flutter/material.dart';
import '../../core/inventory/inventory_service.dart';
import '../../core/purchasing/purchasing_models.dart';
import '../../core/purchasing/purchasing_service.dart';
import '../../core/theme/app_theme.dart';
import 'purchase_order_create_screen.dart';
import 'purchase_order_detail_screen.dart';
import 'purchase_receipt_history_screen.dart';
import 'supplier_list_screen.dart';

class PurchaseOrderListScreen extends StatefulWidget {
  final PurchasingService purchasingService;
  final InventoryService inventoryService;

  const PurchaseOrderListScreen({
    super.key,
    required this.purchasingService,
    required this.inventoryService,
  });

  @override
  State<PurchaseOrderListScreen> createState() =>
      _PurchaseOrderListScreenState();
}

class _PurchaseOrderListScreenState extends State<PurchaseOrderListScreen> {
  String _selectedStatus = 'all';

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _loadOrders();
    });
  }

  void _loadOrders() {
    widget.purchasingService.fetchPurchaseOrders(
      status: _selectedStatus == 'all' ? null : _selectedStatus,
    );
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
        return 'PENGAJUAN';
      case 'approved':
        return 'DISETUJUI';
      case 'partially_received':
        return 'SEBAGIAN';
      case 'received':
        return 'LENGKAP';
      case 'cancelled':
        return 'BATAL';
      default:
        return status.toUpperCase();
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: const Text(
          'Pengadaan & Pembelian (PO)',
          style: TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
        foregroundColor: AppColors.textPrimary,
        actions: [
          IconButton(
            key: const Key('open_suppliers_action'),
            icon: const Icon(Icons.people_outline_rounded, color: AppColors.sky),
            tooltip: 'Kelola Supplier',
            onPressed: () {
              Navigator.of(context).push(
                MaterialPageRoute(
                  builder: (_) => SupplierListScreen(
                    purchasingService: widget.purchasingService,
                  ),
                ),
              );
            },
          ),
          IconButton(
            key: const Key('open_receipts_history_action'),
            icon: const Icon(Icons.receipt_long_rounded, color: AppColors.emerald),
            tooltip: 'Riwayat Penerimaan (GRN)',
            onPressed: () {
              Navigator.of(context).push(
                MaterialPageRoute(
                  builder: (_) => PurchaseReceiptHistoryScreen(
                    purchasingService: widget.purchasingService,
                  ),
                ),
              );
            },
          ),
          IconButton(
            key: const Key('smart_reorder_recommendations_action'),
            icon: const Icon(Icons.tips_and_updates_rounded, color: AppColors.amberBright),
            tooltip: 'Rekomendasi Smart Reorder',
            onPressed: _showSmartReorderDialog,
          ),
          IconButton(
            key: const Key('refresh_po_button'),
            icon: const Icon(Icons.refresh_rounded, color: AppColors.emerald),
            onPressed: _loadOrders,
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        key: const Key('create_purchase_order_fab'),
        backgroundColor: AppColors.emerald,
        foregroundColor: Colors.white,
        icon: const Icon(Icons.add_shopping_cart_rounded),
        label: const Text(
          'Buat PO Baru',
          style: TextStyle(fontWeight: FontWeight.w800),
        ),
        onPressed: () async {
          final created = await Navigator.of(context).push<bool>(
            MaterialPageRoute(
              builder: (_) => PurchaseOrderCreateScreen(
                purchasingService: widget.purchasingService,
                inventoryService: widget.inventoryService,
              ),
            ),
          );
          if (created == true) {
            _loadOrders();
          }
        },
      ),
      body: Column(
        children: [
          Container(
            width: double.infinity,
            color: AppColors.surface,
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  _buildFilterChip('all', 'Semua Status'),
                  const SizedBox(width: 8),
                  _buildFilterChip('draft', 'Draft'),
                  const SizedBox(width: 8),
                  _buildFilterChip('submitted', 'Pengajuan'),
                  const SizedBox(width: 8),
                  _buildFilterChip('approved', 'Disetujui'),
                  const SizedBox(width: 8),
                  _buildFilterChip('partially_received', 'Sebagian Diterima'),
                  const SizedBox(width: 8),
                  _buildFilterChip('received', 'Lengkap'),
                  const SizedBox(width: 8),
                  _buildFilterChip('cancelled', 'Dibatalkan'),
                ],
              ),
            ),
          ),
          const Divider(height: 1, color: AppColors.border),

          Expanded(
            child: AnimatedBuilder(
              animation: widget.purchasingService,
              builder: (context, _) {
                if (widget.purchasingService.isLoading &&
                    widget.purchasingService.purchaseOrders.isEmpty) {
                  return const Center(
                    child: CircularProgressIndicator(color: AppColors.emerald),
                  );
                }

                final orders = widget.purchasingService.purchaseOrders;
                if (orders.isEmpty) {
                  return const Center(
                    child: Text(
                      'Tidak ada Purchase Order yang ditemukan',
                      style: TextStyle(
                        color: AppColors.textSecondary,
                        fontSize: 16,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  );
                }

                return ListView.separated(
                  padding: const EdgeInsets.fromLTRB(16, 16, 16, 88),
                  itemCount: orders.length,
                  separatorBuilder: (context, index) =>
                      const SizedBox(height: 12),
                  itemBuilder: (context, index) {
                    final po = orders[index];
                    final statusColor = _getStatusColor(po.status);

                    return Container(
                      decoration: BoxDecoration(
                        color: AppColors.surface,
                        borderRadius: BorderRadius.circular(18),
                        border: Border.all(color: AppColors.border),
                        boxShadow: AppCardShadows.soft,
                      ),
                      child: Material(
                        color: Colors.transparent,
                        child: InkWell(
                          borderRadius: BorderRadius.circular(18),
                          onTap: () async {
                            await Navigator.of(context).push(
                              MaterialPageRoute(
                                builder: (_) => PurchaseOrderDetailScreen(
                                  purchaseOrderId: po.id,
                                  purchasingService: widget.purchasingService,
                                ),
                              ),
                            );
                            _loadOrders();
                          },
                          child: Padding(
                            padding: const EdgeInsets.all(18),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Row(
                                  mainAxisAlignment:
                                      MainAxisAlignment.spaceBetween,
                                  children: [
                                    Text(
                                      po.referenceNumber,
                                      style: const TextStyle(
                                        color: AppColors.textPrimary,
                                        fontWeight: FontWeight.w800,
                                        fontSize: 17,
                                      ),
                                    ),
                                    AppStatusBadge(
                                      label: _getStatusLabel(po.status),
                                      color: statusColor,
                                    ),
                                  ],
                                ),
                                const SizedBox(height: 8),
                                Text(
                                  'Supplier: ${po.supplier?.name ?? po.supplierId}',
                                  style: const TextStyle(
                                    color: AppColors.sky,
                                    fontSize: 14.5,
                                    fontWeight: FontWeight.w700,
                                  ),
                                ),
                                if (po.destinationLocationName != null) ...[
                                  const SizedBox(height: 4),
                                  Text(
                                    'Tujuan: ${po.destinationLocationName!}',
                                    style: const TextStyle(
                                      color: AppColors.textSecondary,
                                      fontSize: 13.5,
                                    ),
                                  ),
                                ],
                                const SizedBox(height: 10),
                                Row(
                                  mainAxisAlignment:
                                      MainAxisAlignment.spaceBetween,
                                  children: [
                                    Text(
                                      'Diterima: ${po.totalReceivedQuantity} / ${po.totalOrderedQuantity} unit',
                                      style: const TextStyle(
                                        color: AppColors.textSecondary,
                                        fontSize: 13.5,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                    Text(
                                      po.formattedTotalCost,
                                      style: const TextStyle(
                                        color: AppColors.emerald,
                                        fontWeight: FontWeight.w800,
                                        fontSize: 15.5,
                                        fontFeatures: [
                                          FontFeature.tabularFigures(),
                                        ],
                                      ),
                                    ),
                                  ],
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    );
                  },
                );
              },
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildFilterChip(String status, String label) {
    final isSelected = _selectedStatus == status;
    return ChoiceChip(
      label: Text(label),
      selected: isSelected,
      selectedColor: AppColors.emerald,
      backgroundColor: AppColors.surfaceElevated,
      checkmarkColor: Colors.white,
      labelStyle: TextStyle(
        color: isSelected ? Colors.white : AppColors.textPrimary,
        fontWeight: isSelected ? FontWeight.w700 : FontWeight.w600,
        fontSize: 13.5,
      ),
      side: BorderSide(
        color: isSelected ? AppColors.emerald : AppColors.borderStrong,
      ),
      onSelected: (selected) {
        if (selected) {
          setState(() => _selectedStatus = status);
          _loadOrders();
        }
      },
    );
  }

  Future<void> _showSmartReorderDialog() async {
    showModalBottomSheet<void>(
      context: context,
      isScrollControlled: true,
      backgroundColor: AppColors.surface,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(24)),
      ),
      builder: (modalCtx) {
        return FutureBuilder<List<SmartReorderRecommendationModel>>(
          future: widget.purchasingService.fetchSmartReorderRecommendations(),
          builder: (ctx, snapshot) {
            return SafeArea(
              child: Container(
                padding: const EdgeInsets.all(20),
                constraints: BoxConstraints(
                  maxHeight: MediaQuery.of(context).size.height * 0.8,
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        const Row(
                          children: [
                            Icon(
                              Icons.tips_and_updates_rounded,
                              color: AppColors.amberBright,
                            ),
                            SizedBox(width: 8),
                            Text(
                              'Smart Reorder (PRD #13)',
                              style: TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 18,
                                fontWeight: FontWeight.w800,
                              ),
                            ),
                          ],
                        ),
                        IconButton(
                          icon: const Icon(
                            Icons.close_rounded,
                            color: AppColors.textSecondary,
                          ),
                          onPressed: () => Navigator.pop(modalCtx),
                        ),
                      ],
                    ),
                    const SizedBox(height: 4),
                    const Text(
                      'Formula: (Rata-rata Harian × Lead Time 3 Hari) + Ambang Batas - Stok Tersedia',
                      style: TextStyle(color: AppColors.textSecondary, fontSize: 13),
                    ),
                    const Divider(color: AppColors.border, height: 24),
                    if (snapshot.connectionState == ConnectionState.waiting)
                      const Center(
                        child: Padding(
                          padding: EdgeInsets.all(32.0),
                          child: CircularProgressIndicator(
                            color: AppColors.emerald,
                          ),
                        ),
                      )
                    else if (snapshot.hasError)
                      Center(
                        child: Text(
                          'Gagal memuat rekomendasi: ${snapshot.error}',
                          style: const TextStyle(color: AppColors.rose),
                        ),
                      )
                    else if (!snapshot.hasData || snapshot.data!.isEmpty)
                      const Center(
                        child: Padding(
                          padding: EdgeInsets.symmetric(vertical: 32.0),
                          child: Column(
                            children: [
                              Icon(
                                Icons.check_circle_outline_rounded,
                                color: AppColors.emerald,
                                size: 48,
                              ),
                              SizedBox(height: 12),
                              Text(
                                'Semua stok dalam ambang batas aman',
                                style: TextStyle(
                                  color: AppColors.textPrimary,
                                  fontWeight: FontWeight.w700,
                                  fontSize: 16,
                                ),
                              ),
                              SizedBox(height: 4),
                              Text(
                                'Tidak ada item yang membutuhkan pemesanan ulang saat ini.',
                                style: TextStyle(
                                  color: AppColors.textSecondary,
                                  fontSize: 13.5,
                                ),
                              ),
                            ],
                          ),
                        ),
                      )
                    else
                      Expanded(
                        child: ListView.separated(
                          itemCount: snapshot.data!.length,
                          separatorBuilder: (_, _) =>
                              const Divider(color: AppColors.border),
                          itemBuilder: (itemCtx, idx) {
                            final item = snapshot.data![idx];
                            return ListTile(
                              contentPadding: EdgeInsets.zero,
                              title: Text(
                                item.name,
                                style: const TextStyle(
                                  color: AppColors.textPrimary,
                                  fontWeight: FontWeight.w700,
                                  fontSize: 15.5,
                                ),
                              ),
                              subtitle: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    'SKU: ${item.sku} • Lokasi: ${item.locationName}',
                                    style: const TextStyle(
                                      color: AppColors.textSecondary,
                                      fontSize: 13,
                                    ),
                                  ),
                                  const SizedBox(height: 2),
                                  Text(
                                    'Tersedia: ${item.currentAvailable} ${item.baseUnit} | Aman: ${item.safetyStock}',
                                    style: const TextStyle(
                                      color: AppColors.textPrimary,
                                      fontSize: 13,
                                    ),
                                  ),
                                  if (item.supplierName != null)
                                    Text(
                                      'Supplier: ${item.supplierName}',
                                      style: const TextStyle(
                                        color: AppColors.sky,
                                        fontSize: 13,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                ],
                              ),
                              trailing: Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                crossAxisAlignment: CrossAxisAlignment.end,
                                children: [
                                  Text(
                                    'Order: ${item.recommendedOrderQuantity} ${item.baseUnit}',
                                    style: const TextStyle(
                                      color: AppColors.amber,
                                      fontWeight: FontWeight.w800,
                                      fontSize: 14,
                                    ),
                                  ),
                                  if (item.estimatedTotalCostMinor > 0)
                                    Text(
                                      AppFormatters.rupiah(
                                        item.estimatedTotalCostMinor ~/ 100,
                                      ),
                                      style: const TextStyle(
                                        color: AppColors.textSecondary,
                                        fontSize: 12.5,
                                      ),
                                    ),
                                ],
                              ),
                            );
                          },
                        ),
                      ),
                  ],
                ),
              ),
            );
          },
        );
      },
    );
  }
}
