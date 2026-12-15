import 'package:flutter/material.dart';
import '../../core/purchasing/purchasing_service.dart';
import '../../core/theme/app_theme.dart';

class PurchaseReceiptHistoryScreen extends StatefulWidget {
  final PurchasingService purchasingService;

  const PurchaseReceiptHistoryScreen({
    super.key,
    required this.purchasingService,
  });

  @override
  State<PurchaseReceiptHistoryScreen> createState() =>
      _PurchaseReceiptHistoryScreenState();
}

class _PurchaseReceiptHistoryScreenState
    extends State<PurchaseReceiptHistoryScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      widget.purchasingService.fetchPurchaseReceipts();
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: const Text(
          'Riwayat Penerimaan Barang (GRN)',
          style: TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh_rounded, color: AppColors.emerald),
            onPressed: () => widget.purchasingService.fetchPurchaseReceipts(),
          ),
        ],
      ),
      body: AnimatedBuilder(
        animation: widget.purchasingService,
        builder: (context, _) {
          if (widget.purchasingService.isLoading &&
              widget.purchasingService.purchaseReceipts.isEmpty) {
            return const Center(
              child: CircularProgressIndicator(color: AppColors.emerald),
            );
          }

          final receipts = widget.purchasingService.purchaseReceipts;
          if (receipts.isEmpty) {
            return const Center(
              child: Text(
                'Belum ada riwayat penerimaan barang',
                style: TextStyle(
                  color: AppColors.textSecondary,
                  fontSize: 16,
                  fontWeight: FontWeight.w600,
                ),
              ),
            );
          }

          return ListView.separated(
            padding: const EdgeInsets.all(16),
            itemCount: receipts.length,
            separatorBuilder: (context, index) => const SizedBox(height: 12),
            itemBuilder: (context, index) {
              final grn = receipts[index];
              return Container(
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
                          grn.referenceNumber,
                          style: const TextStyle(
                            color: AppColors.textPrimary,
                            fontWeight: FontWeight.w800,
                            fontSize: 17,
                          ),
                        ),
                        AppStatusBadge(
                          label: grn.status.toUpperCase(),
                          color: AppColors.emerald,
                        ),
                      ],
                    ),
                    const SizedBox(height: 8),
                    Text(
                      'PO: ${grn.purchaseOrderReference ?? grn.purchaseOrderId}',
                      style: const TextStyle(
                        color: AppColors.sky,
                        fontSize: 14,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    if (grn.destinationLocationName != null) ...[
                      const SizedBox(height: 4),
                      Text(
                        'Lokasi: ${grn.destinationLocationName!}',
                        style: const TextStyle(
                          color: AppColors.textSecondary,
                          fontSize: 13.5,
                        ),
                      ),
                    ],
                    if (grn.receivedAt != null) ...[
                      const SizedBox(height: 4),
                      Text(
                        'Diterima Pada: ${grn.receivedAt!.toLocal().toString().split('.')[0]}',
                        style: const TextStyle(
                          color: AppColors.textMuted,
                          fontSize: 12.5,
                        ),
                      ),
                    ],
                    if (grn.notes != null) ...[
                      const SizedBox(height: 4),
                      Text(
                        'Catatan: ${grn.notes!}',
                        style: const TextStyle(
                          color: AppColors.textSecondary,
                          fontSize: 13.5,
                        ),
                      ),
                    ],
                    const Divider(color: AppColors.border, height: 18),
                    Text(
                      'Total Kuantitas Masuk: ${grn.totalReceivedQuantity} unit',
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontWeight: FontWeight.w700,
                        fontSize: 14.5,
                      ),
                    ),
                  ],
                ),
              );
            },
          );
        },
      ),
    );
  }
}
