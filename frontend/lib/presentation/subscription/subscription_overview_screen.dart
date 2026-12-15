import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:frontend/core/subscription/subscription_models.dart';
import 'package:frontend/core/subscription/subscription_service.dart';
import 'package:frontend/core/theme/app_theme.dart';
import 'package:frontend/presentation/common/app_workspace_shell.dart';

class SubscriptionOverviewScreen extends StatefulWidget {
  final SubscriptionService subscriptionService;

  const SubscriptionOverviewScreen({
    super.key,
    required this.subscriptionService,
  });

  @override
  State<SubscriptionOverviewScreen> createState() => _SubscriptionOverviewScreenState();
}

class _SubscriptionOverviewScreenState extends State<SubscriptionOverviewScreen> {
  @override
  void initState() {
    super.initState();
    widget.subscriptionService.loadSubscriptionData();
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.subscriptionService,
      builder: (context, _) {
        final service = widget.subscriptionService;

        return Scaffold(
          backgroundColor: AppColors.canvas,
          appBar: AppBar(
            automaticallyImplyLeading: AppWorkspaceShellScope.maybeOf(context) == null,
            title: const Text('Langganan & Kuota'),
            actions: [
              IconButton(
                icon: const Icon(Icons.refresh),
                tooltip: 'Perbarui Data',
                onPressed: () => service.loadSubscriptionData(),
              ),
            ],
          ),
          body: _buildBody(service),
        );
      },
    );
  }

  Widget _buildBody(SubscriptionService service) {
    if (service.isLoading && service.subscription == null) {
      return const Center(child: CircularProgressIndicator());
    }

    if (service.errorMessage != null && service.subscription == null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24.0),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.error_outline, size: 48, color: Colors.red),
              const SizedBox(height: 16),
              Text(
                service.errorMessage!,
                textAlign: TextAlign.center,
                style: const TextStyle(fontSize: 16),
              ),
              const SizedBox(height: 16),
              ElevatedButton(
                onPressed: () => service.loadSubscriptionData(),
                child: const Text('Coba Lagi'),
              ),
            ],
          ),
        ),
      );
    }

    final sub = service.subscription;
    if (sub == null) {
      return const Center(child: Text('Tidak ada data langganan.'));
    }

    final usage = service.usage;
    final entitlements = service.entitlements;

    return RefreshIndicator(
      onRefresh: () => service.loadSubscriptionData(),
      child: ListView(
        padding: const EdgeInsets.all(16.0),
        children: [
          _buildPlanCard(sub),
          const SizedBox(height: 16),
          if (service.availablePlans.isNotEmpty) ...[
            _buildUpgradePlansSection(service, sub),
            const SizedBox(height: 16),
          ],
          if (service.upgradeHistory.isNotEmpty) ...[
            _buildUpgradeHistorySection(service),
            const SizedBox(height: 16),
          ],
          if (usage != null) _buildUsageSection(usage),
          const SizedBox(height: 16),
          if (entitlements != null) _buildEntitlementsSection(entitlements),
          const SizedBox(height: 24),
          if (sub.status == 'active' || sub.status == 'trialing')
            _buildCancelButton(service),
        ],
      ),
    );
  }

  Widget _buildPlanCard(TenantSubscription sub) {
    final statusColor = switch (sub.status) {
      'active' => Colors.green,
      'trialing' => Colors.amber.shade800,
      'cancelled' => Colors.orange,
      _ => Colors.red,
    };

    final statusText = switch (sub.status) {
      'active' => 'Aktif',
      'trialing' => 'Masa Uji Coba (Trial)',
      'cancelled' => 'Dibatalkan',
      _ => 'Kadaluarsa',
    };

    return Card(
      elevation: 2,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.all(20.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Expanded(
                  child: Text(
                    sub.plan.name,
                    style: const TextStyle(fontSize: 22, fontWeight: FontWeight.bold),
                  ),
                ),
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                  decoration: BoxDecoration(
                    color: statusColor.withValues(alpha: 0.12),
                    borderRadius: BorderRadius.circular(20),
                    border: Border.all(color: statusColor, width: 1),
                  ),
                  child: Text(
                    statusText,
                    style: TextStyle(color: statusColor, fontWeight: FontWeight.w600, fontSize: 13),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            if (sub.plan.description != null)
              Text(
                sub.plan.description!,
                style: TextStyle(color: Colors.grey.shade700, fontSize: 14),
              ),
            const Divider(height: 24),
            if (sub.isTrial)
              Container(
                margin: const EdgeInsets.only(bottom: 12),
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: Colors.amber.shade50,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: Colors.amber.shade300),
                ),
                child: Row(
                  children: [
                    Icon(Icons.hourglass_top, color: Colors.amber.shade900, size: 20),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        'Trial aktif: ${sub.trialRemainingDays} hari tersisa',
                        style: TextStyle(
                          color: Colors.amber.shade900,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            _buildInfoRow('Periode Aktif', '${_formatDate(sub.currentPeriodStart)} - ${_formatDate(sub.currentPeriodEnd)}'),
            if (sub.cancelledAt != null)
              _buildInfoRow('Akses Berakhir', _formatDate(sub.currentPeriodEnd)),
          ],
        ),
      ),
    );
  }

  Widget _buildInfoRow(String label, String value) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(label, style: TextStyle(color: Colors.grey.shade600, fontSize: 13)),
          Text(value, style: const TextStyle(fontWeight: FontWeight.w500, fontSize: 13)),
        ],
      ),
    );
  }

  Widget _buildUsageSection(SubscriptionUsage usage) {
    return Card(
      elevation: 2,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Penggunaan Kuota',
              style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold),
            ),
            const SizedBox(height: 12),
            _buildQuotaItem('Outlet / Cabang', usage.maxOutlets),
            _buildQuotaItem('Pengguna / Staf', usage.maxUsers),
            _buildQuotaItem('Katalog Produk', usage.maxProducts),
            _buildQuotaItem('Transaksi Bulanan', usage.maxMonthlyTransactions),
          ],
        ),
      ),
    );
  }

  Widget _buildQuotaItem(String label, QuotaDimensionUsage item) {
    final limitStr = item.isUnlimited ? 'Tak Terbatas' : '${item.limit}';
    final progress = item.isUnlimited || item.limit == 0
        ? 0.0
        : (item.current / item.limit!).clamp(0.0, 1.0);

    final isNearLimit = !item.isUnlimited && item.limit != null && item.current >= item.limit!;

    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(label, style: const TextStyle(fontWeight: FontWeight.w500)),
              Text(
                '${item.current} / $limitStr',
                style: TextStyle(
                  fontWeight: FontWeight.w700,
                  color: isNearLimit ? AppColors.rose : AppColors.textPrimary,
                ),
              ),
            ],
          ),
          const SizedBox(height: 6),
          LinearProgressIndicator(
            value: progress,
            backgroundColor: AppColors.border,
            valueColor: AlwaysStoppedAnimation<Color>(
              isNearLimit ? AppColors.rose : AppColors.emerald,
            ),
            minHeight: 7,
          ),
        ],
      ),
    );
  }

  Widget _buildEntitlementsSection(SubscriptionEntitlements entitlements) {
    final featureNames = {
      'pos': 'Kasir POS Online & Offline',
      'inventory': 'Manajemen Stok & Inventaris',
      'customer_crm': 'CRM & Riwayat Pelanggan',
      'finance': 'Laporan Keuangan & Beban',
      'dashboard': 'Dashboard Operasional',
      'offline_pos': 'Offline-First POS',
      'multi_outlet': 'Manajemen Multi-Cabang',
      'advanced_reports': 'Analisis & Laporan Mendalam',
      'whatsapp': 'Notifikasi WhatsApp Resmi',
      'ai_copilot': 'SeWaroeng AI Copilot',
    };

    return Card(
      elevation: 2,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      child: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Fitur Paket',
              style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold),
            ),
            const SizedBox(height: 8),
            ...featureNames.entries.map((entry) {
              final isEnabled = entitlements.can(entry.key);
              return ListTile(
                dense: true,
                contentPadding: EdgeInsets.zero,
                leading: Icon(
                  isEnabled ? Icons.check_circle : Icons.cancel_outlined,
                  color: isEnabled ? Colors.green : Colors.grey.shade400,
                  size: 20,
                ),
                title: Text(
                  entry.value,
                  style: TextStyle(
                    color: isEnabled ? AppColors.textPrimary : AppColors.textMuted,
                    fontWeight: isEnabled ? FontWeight.w600 : FontWeight.normal,
                  ),
                ),
                trailing: isEnabled
                    ? null
                    : Text(
                        'Fitur belum tersedia pada paket Anda.',
                        style: TextStyle(fontSize: 11, color: Colors.grey.shade500),
                      ),
              );
            }),
          ],
        ),
      ),
    );
  }

  Widget _buildCancelButton(SubscriptionService service) {
    return OutlinedButton.icon(
      style: OutlinedButton.styleFrom(
        foregroundColor: Colors.red,
        side: const BorderSide(color: Colors.red),
        padding: const EdgeInsets.symmetric(vertical: 12),
      ),
      icon: const Icon(Icons.cancel_outlined),
      label: const Text('Batalkan Langganan'),
      onPressed: () => _confirmCancel(service),
    );
  }

  void _confirmCancel(SubscriptionService service) {
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Konfirmasi Pembatalan'),
        content: const Text(
          'Apakah Anda yakin ingin membatalkan langganan? '
          'Akses fitur tetap dapat digunakan hingga akhir periode tagihan saat ini.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Kembali'),
          ),
          ElevatedButton(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.rose,
              foregroundColor: Colors.white,
            ),
            onPressed: () async {
              Navigator.pop(ctx);
              final success = await service.cancelSubscription();
              if (mounted) {
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(
                    content: Text(
                      success
                          ? 'Langganan berhasil dibatalkan.'
                          : (service.errorMessage ?? 'Gagal membatalkan langganan.'),
                    ),
                  ),
                );
              }
            },
            child: const Text('Ya, Batalkan', style: TextStyle(color: Colors.white)),
          ),
        ],
      ),
    );
  }

  Widget _buildUpgradePlansSection(
    SubscriptionService service,
    TenantSubscription currentSub,
  ) {
    final paidPlans = service.availablePlans
        .where((p) => p.priceMinor > 0)
        .toList();
    if (paidPlans.isEmpty) return const SizedBox.shrink();

    return Card(
      elevation: 0,
      color: AppColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(14),
        side: const BorderSide(color: AppColors.border),
      ),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Container(
                  padding: const EdgeInsets.all(8),
                  decoration: BoxDecoration(
                    color: AppColors.primarySoft,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: const Icon(Icons.qr_code_2, color: AppColors.primary),
                ),
                const SizedBox(width: 10),
                const Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        'Upgrade Paket via QRIS Dinamis',
                        style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                      ),
                      Text(
                        'Nominal otomatis terisi di QRIS (termasuk 3 digit kode unik) & tercatat di ledger pusat.',
                        style: TextStyle(fontSize: 12, color: AppColors.textSecondary),
                      ),
                    ],
                  ),
                ),
              ],
            ),
            const SizedBox(height: 14),
            ...paidPlans.map((plan) {
              final isCurrent = currentSub.plan.id == plan.id && !currentSub.isTrial;
              return Container(
                margin: const EdgeInsets.only(bottom: 10),
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: AppColors.canvas,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(
                    color: isCurrent ? AppColors.emerald : AppColors.border,
                  ),
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            plan.name,
                            style: const TextStyle(
                              fontWeight: FontWeight.w800,
                              fontSize: 15,
                            ),
                          ),
                          if (plan.description != null && plan.description!.isNotEmpty)
                            Padding(
                              padding: const EdgeInsets.only(top: 2),
                              child: Text(
                                plan.description!,
                                style: const TextStyle(
                                  fontSize: 12,
                                  color: AppColors.textSecondary,
                                ),
                              ),
                            ),
                          const SizedBox(height: 6),
                          Text(
                            '${AppFormatters.rupiah(plan.priceMinor)} / ${plan.billingInterval == 'yearly' ? 'tahun' : 'bulan'}',
                            style: const TextStyle(
                              fontWeight: FontWeight.w800,
                              color: AppColors.primary,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 12),
                    ElevatedButton.icon(
                      onPressed: (isCurrent || service.isProcessingUpgrade)
                          ? null
                          : () => _startQrisUpgrade(service, plan),
                      icon: const Icon(Icons.qr_code_scanner, size: 18),
                      label: Text(isCurrent ? 'Paket Aktif' : 'Bayar QRIS'),
                    ),
                  ],
                ),
              );
            }),
          ],
        ),
      ),
    );
  }

  Widget _buildUpgradeHistorySection(SubscriptionService service) {
    return Card(
      elevation: 0,
      color: AppColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(14),
        side: const BorderSide(color: AppColors.border),
      ),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Riwayat Transaksi Upgrade',
              style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
            ),
            const SizedBox(height: 4),
            const Text(
              'Semua permintaan upgrade tercatat di database termasuk transaksi yang sudah dibayar tetapi menunggu sinkronisasi mutasi admin.',
              style: TextStyle(fontSize: 12, color: AppColors.textSecondary),
            ),
            const SizedBox(height: 12),
            ...service.upgradeHistory.map((tx) {
              Color badgeColor = AppColors.amber;
              if (tx.isVerifiedPaid) badgeColor = AppColors.emerald;
              if (tx.status == 'rejected' || tx.status == 'expired') {
                badgeColor = AppColors.rose;
              } else if (tx.isUnreconciled) {
                badgeColor = AppColors.brandOrange;
              } else if (tx.isUserConfirmed) {
                badgeColor = AppColors.sky;
              }

              return Container(
                margin: const EdgeInsets.only(bottom: 10),
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: AppColors.canvas,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(color: AppColors.border),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        Expanded(
                          child: Text(
                            '${tx.referenceCode} • ${tx.planName}',
                            style: const TextStyle(fontWeight: FontWeight.w700),
                          ),
                        ),
                        Container(
                          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                          decoration: BoxDecoration(
                            color: badgeColor.withValues(alpha: 0.14),
                            borderRadius: BorderRadius.circular(999),
                          ),
                          child: Text(
                            tx.statusLabel,
                            style: TextStyle(
                              fontSize: 11,
                              fontWeight: FontWeight.w700,
                              color: badgeColor,
                            ),
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(height: 6),
                    Text(
                      'Total Tagihan: ${AppFormatters.rupiah(tx.totalAmountMinor)} '
                      '(Paket ${AppFormatters.rupiah(tx.baseAmountMinor)} + Kode Unik ${tx.uniqueCode})',
                      style: const TextStyle(
                        fontSize: 12.5,
                        color: AppColors.textSecondary,
                      ),
                    ),
                    if (tx.adminNotes != null && tx.adminNotes!.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: 4),
                        child: Text(
                          'Catatan Admin: ${tx.adminNotes}',
                          style: const TextStyle(fontSize: 12, color: AppColors.textPrimary),
                        ),
                      ),
                    if (tx.isPendingPayment || tx.isUnreconciled) ...[
                      const SizedBox(height: 8),
                      Align(
                        alignment: Alignment.centerRight,
                        child: OutlinedButton.icon(
                          onPressed: () => _showQrisPaymentDialog(service, tx),
                          icon: const Icon(Icons.qr_code, size: 16),
                          label: Text(
                            tx.isPendingPayment
                                ? 'Buka QRIS & Konfirmasi'
                                : 'Lihat Detail QRIS',
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              );
            }),
          ],
        ),
      ),
    );
  }

  Future<void> _startQrisUpgrade(
    SubscriptionService service,
    SubscriptionPlan plan,
  ) async {
    final tx = await service.createQrisUpgrade(plan.id);
    if (!mounted) return;
    if (tx == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            service.errorMessage ?? 'Gagal membuat QRIS Dinamis. Hubungi Superadmin.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
      return;
    }
    await _showQrisPaymentDialog(service, tx);
  }

  Future<void> _showQrisPaymentDialog(
    SubscriptionService service,
    SubscriptionUpgradeTransaction tx,
  ) async {
    Uint8List? qrBytes;
    if (tx.qrPngBase64 != null && tx.qrPngBase64!.isNotEmpty) {
      try {
        qrBytes = base64Decode(tx.qrPngBase64!);
      } catch (_) {}
    }

    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Row(
          children: [
            const Icon(Icons.qr_code_2, color: AppColors.primary),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                'QRIS Dinamis • ${tx.planName}',
                style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800),
              ),
            ),
          ],
        ),
        content: SingleChildScrollView(
          child: SizedBox(
            width: 380,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (qrBytes != null)
                  Container(
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: Colors.white,
                      borderRadius: BorderRadius.circular(14),
                      border: Border.all(color: AppColors.border),
                    ),
                    child: Image.memory(
                      qrBytes,
                      width: 220,
                      height: 220,
                      fit: BoxFit.contain,
                    ),
                  )
                else
                  Container(
                    padding: const EdgeInsets.all(16),
                    decoration: BoxDecoration(
                      color: AppColors.amber.withValues(alpha: 0.12),
                      borderRadius: BorderRadius.circular(12),
                    ),
                    child: const Text(
                      'QR image tidak tersedia. Anda tetap dapat menyalin string payload QRIS di bawah.',
                      textAlign: TextAlign.center,
                      style: TextStyle(fontSize: 12),
                    ),
                  ),
                const SizedBox(height: 12),
                Text(
                  AppFormatters.rupiah(tx.totalAmountMinor),
                  style: const TextStyle(
                    fontSize: 24,
                    fontWeight: FontWeight.w900,
                    color: AppColors.primary,
                    fontFeatures: [FontFeature.tabularFigures()],
                  ),
                ),
                Text(
                  'Harga Paket ${AppFormatters.rupiah(tx.baseAmountMinor)} + Kode Unik ${tx.uniqueCode}',
                  style: const TextStyle(fontSize: 12, color: AppColors.textSecondary),
                  textAlign: TextAlign.center,
                ),
                const SizedBox(height: 8),
                Text(
                  'Ref: ${tx.referenceCode} • Status: ${tx.statusLabel}',
                  style: const TextStyle(fontSize: 11.5, fontWeight: FontWeight.w600),
                  textAlign: TextAlign.center,
                ),
                const SizedBox(height: 12),
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: AppColors.canvas,
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: AppColors.border),
                  ),
                  child: Row(
                    children: [
                      Expanded(
                        child: Text(
                          tx.dynamicQrisPayload,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: const TextStyle(fontFamily: 'monospace', fontSize: 11),
                        ),
                      ),
                      IconButton(
                        tooltip: 'Salin QRIS Payload',
                        icon: const Icon(Icons.copy, size: 18, color: AppColors.sky),
                        onPressed: () {
                          Clipboard.setData(ClipboardData(text: tx.dynamicQrisPayload));
                          ScaffoldMessenger.of(context).showSnackBar(
                            const SnackBar(content: Text('Payload QRIS disalin.')),
                          );
                        },
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 8),
                const Text(
                  'Pindai menggunakan QRIS / e-wallet / mobile banking. Setelah berhasil transfer, tekan "Saya Sudah Bayar" agar tim admin dapat memeriksa mutasi.',
                  style: TextStyle(fontSize: 11.5, color: AppColors.textSecondary),
                  textAlign: TextAlign.center,
                ),
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Tutup'),
          ),
          if (tx.isPendingPayment)
            ElevatedButton.icon(
              onPressed: () {
                Navigator.pop(ctx);
                _showConfirmPaymentForm(service, tx);
              },
              icon: const Icon(Icons.check_circle_outline, size: 18),
              label: const Text('Saya Sudah Bayar'),
            ),
        ],
      ),
    );
  }

  Future<void> _showConfirmPaymentForm(
    SubscriptionService service,
    SubscriptionUpgradeTransaction tx,
  ) async {
    final senderCtrl = TextEditingController();
    final noteCtrl = TextEditingController();

    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('Konfirmasi Pembayaran ${tx.referenceCode}'),
        content: SizedBox(
          width: 360,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                'Total dibayar: ${AppFormatters.rupiah(tx.totalAmountMinor)}',
                style: const TextStyle(fontWeight: FontWeight.w700),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: senderCtrl,
                decoration: const InputDecoration(
                  labelText: 'Nama Pengirim / Pemilik Rekening E-Wallet',
                  hintText: 'Contoh: Budi Santoso / BCA',
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: noteCtrl,
                maxLines: 2,
                decoration: const InputDecoration(
                  labelText: 'Catatan / RRN Mutasi (Opsional)',
                  hintText: 'Contoh: Jam bayar 14:22 WIB via GoPay',
                ),
              ),
            ],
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
              final updated = await service.confirmQrisUpgrade(
                tx.id,
                senderName: senderCtrl.text,
                paymentProofNote: noteCtrl.text,
              );
              if (!mounted) return;
              ScaffoldMessenger.of(context).showSnackBar(
                SnackBar(
                  content: Text(
                    updated != null
                        ? 'Konfirmasi pembayaran dikirim ke antrean verifikasi admin.'
                        : (service.errorMessage ?? 'Gagal mengirim konfirmasi.'),
                  ),
                  backgroundColor:
                      updated != null ? AppColors.emeraldDark : AppColors.rose,
                ),
              );
            },
            child: const Text('Kirim Konfirmasi'),
          ),
        ],
      ),
    );
  }

  String _formatDate(DateTime dt) {
    return '${dt.day.toString().padLeft(2, '0')}/${dt.month.toString().padLeft(2, '0')}/${dt.year}';
  }
}
