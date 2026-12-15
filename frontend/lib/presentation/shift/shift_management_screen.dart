import 'package:flutter/material.dart';
import '../../core/shift/shift_models.dart';
import '../../core/shift/shift_service.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_theme.dart';

class ShiftManagementScreen extends StatefulWidget {
  final ShiftService shiftService;
  final TenantService tenantService;

  const ShiftManagementScreen({
    super.key,
    required this.shiftService,
    required this.tenantService,
  });

  @override
  State<ShiftManagementScreen> createState() => _ShiftManagementScreenState();
}

class _ShiftManagementScreenState extends State<ShiftManagementScreen> {
  final TextEditingController _openingCashController = TextEditingController(
    text: '100000',
  );
  final TextEditingController _openingNotesController = TextEditingController();

  @override
  void initState() {
    super.initState();
    _loadShiftData();
  }

  void _loadShiftData() {
    final outlet = widget.tenantService.activeOutlet;
    if (outlet != null) {
      widget.shiftService.fetchCurrentShift(outlet.id);
    }
  }

  @override
  void dispose() {
    _openingCashController.dispose();
    _openingNotesController.dispose();
    super.dispose();
  }

  String _formatCurrency(int minor) => AppFormatters.rupiah(minor);

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.shiftService,
      builder: (context, _) {
        final shift = widget.shiftService.currentShift;
        final summary = widget.shiftService.currentSummary;
        final movements = widget.shiftService.movements;
        final isLoading = widget.shiftService.isLoading;
        final error = widget.shiftService.errorMessage;

        return Scaffold(
          backgroundColor: AppColors.canvas,
          appBar: AppBar(
            backgroundColor: AppColors.surface,
            foregroundColor: AppColors.textPrimary,
            title: const Text(
              'Manajemen Shift & Kasir',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontWeight: FontWeight.w800,
              ),
            ),
            actions: [
              IconButton(
                key: const Key('shift_refresh_button'),
                icon: const Icon(Icons.refresh_rounded, color: AppColors.emerald),
                onPressed: _loadShiftData,
                tooltip: 'Refresh',
              ),
            ],
          ),
          body: isLoading && shift == null
              ? const Center(
                  child: CircularProgressIndicator(color: AppColors.emerald),
                )
              : SingleChildScrollView(
                  padding: const EdgeInsets.all(16),
                  child: Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 760),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          // Online-only policy banner
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 16,
                              vertical: 12,
                            ),
                            decoration: BoxDecoration(
                              color: AppColors.skySoft,
                              borderRadius: BorderRadius.circular(14),
                              border: Border.all(
                                color: AppColors.sky.withValues(alpha: 0.4),
                              ),
                            ),
                            child: const Row(
                              children: [
                                Icon(Icons.wifi_rounded, color: AppColors.sky, size: 20),
                                SizedBox(width: 10),
                                Expanded(
                                  child: Text(
                                    'Mutasi laci kasir wajib online untuk menjamin integritas saldo dan audit trail.',
                                    style: TextStyle(
                                      color: AppColors.skyDark,
                                      fontSize: 13.5,
                                      fontWeight: FontWeight.w600,
                                    ),
                                  ),
                                ),
                              ],
                            ),
                          ),
                          const SizedBox(height: 16),

                          if (error != null) ...[
                            Container(
                              padding: const EdgeInsets.all(14),
                              decoration: BoxDecoration(
                                color: AppColors.roseSoft,
                                borderRadius: BorderRadius.circular(14),
                                border: Border.all(color: AppColors.rose),
                              ),
                              child: Row(
                                children: [
                                  const Icon(
                                    Icons.error_outline_rounded,
                                    color: AppColors.rose,
                                  ),
                                  const SizedBox(width: 10),
                                  Expanded(
                                    child: Text(
                                      error,
                                      style: const TextStyle(
                                        color: Color(0xFF7F1D1D),
                                        fontSize: 14,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                            ),
                            const SizedBox(height: 16),
                          ],

                          if (shift == null || !shift.isOpen)
                            _buildOpenShiftCard()
                          else ...[
                            _buildActiveShiftCard(shift),
                            const SizedBox(height: 16),
                            if (summary != null) _buildSummaryGrid(summary),
                            const SizedBox(height: 16),
                            _buildActionButtons(shift, summary),
                            const SizedBox(height: 24),
                            _buildMovementsSection(movements),
                          ],
                        ],
                      ),
                    ),
                  ),
                ),
        );
      },
    );
  }

  Widget _buildOpenShiftCard() {
    return Container(
      padding: const EdgeInsets.all(24),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(20),
        border: Border.all(color: AppColors.border),
        boxShadow: AppCardShadows.soft,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Container(
                width: 48,
                height: 48,
                decoration: BoxDecoration(
                  color: AppColors.amberSoft,
                  borderRadius: BorderRadius.circular(14),
                ),
                child: const Icon(
                  Icons.lock_clock_rounded,
                  color: AppColors.amber,
                  size: 28,
                ),
              ),
              const SizedBox(width: 14),
              const Expanded(
                child: Text(
                  'Laci Kasir Belum Dibuka',
                  style: TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 19,
                    fontWeight: FontWeight.w800,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          const Text(
            'Masukkan modal awal uang tunai (float) di laci sebelum memulai transaksi kasir.',
            style: TextStyle(
              color: AppColors.textSecondary,
              fontSize: 14.5,
              height: 1.4,
            ),
          ),
          const SizedBox(height: 20),
          TextField(
            key: const Key('shift_opening_cash_input'),
            controller: _openingCashController,
            keyboardType: TextInputType.number,
            style: const TextStyle(
              color: AppColors.textPrimary,
              fontSize: 20,
              fontWeight: FontWeight.w800,
            ),
            decoration: InputDecoration(
              labelText: 'Modal Awal Tunai (Rp)',
              prefixText: 'Rp ',
              prefixStyle: const TextStyle(
                color: AppColors.emerald,
                fontWeight: FontWeight.w800,
                fontSize: 18,
              ),
              filled: true,
              fillColor: AppColors.surfaceElevated,
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(14),
                borderSide: const BorderSide(color: AppColors.borderStrong),
              ),
              enabledBorder: OutlineInputBorder(
                borderRadius: BorderRadius.circular(14),
                borderSide: const BorderSide(color: AppColors.borderStrong),
              ),
            ),
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [50000, 100000, 200000, 500000].map((amt) {
              return ActionChip(
                label: Text(_formatCurrency(amt)),
                labelStyle: const TextStyle(
                  color: AppColors.emerald,
                  fontSize: 13.5,
                  fontWeight: FontWeight.w700,
                ),
                backgroundColor: AppColors.emeraldSoft,
                side: BorderSide(color: AppColors.emerald.withValues(alpha: 0.4)),
                onPressed: () {
                  setState(() {
                    _openingCashController.text = amt.toString();
                  });
                },
              );
            }).toList(),
          ),
          const SizedBox(height: 16),
          TextField(
            key: const Key('shift_opening_notes_input'),
            controller: _openingNotesController,
            style: const TextStyle(color: AppColors.textPrimary, fontSize: 15),
            decoration: InputDecoration(
              labelText: 'Catatan Pembukaan (Opsional)',
              filled: true,
              fillColor: AppColors.surfaceElevated,
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(14),
                borderSide: const BorderSide(color: AppColors.borderStrong),
              ),
              enabledBorder: OutlineInputBorder(
                borderRadius: BorderRadius.circular(14),
                borderSide: const BorderSide(color: AppColors.borderStrong),
              ),
            ),
          ),
          const SizedBox(height: 24),
          SizedBox(
            height: 54,
            child: ElevatedButton.icon(
              key: const Key('shift_open_button'),
              icon: const Icon(Icons.key_rounded, size: 22),
              label: const Text(
                'Buka Shift Sekarang',
                style: TextStyle(fontWeight: FontWeight.w800, fontSize: 16.5),
              ),
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.emerald,
                foregroundColor: Colors.white,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                ),
              ),
              onPressed: () async {
                final amt = int.tryParse(_openingCashController.text.trim()) ?? 0;
                final outlet = widget.tenantService.activeOutlet;
                if (outlet != null) {
                  final ok = await widget.shiftService.openShift(
                    outlet.id,
                    amt,
                    notes: _openingNotesController.text.trim(),
                  );
                  if (ok && mounted) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(
                        content: Text('Shift berhasil dibuka!'),
                        backgroundColor: AppColors.emerald,
                      ),
                    );
                  }
                }
              },
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildActiveShiftCard(ShiftModel shift) {
    return Container(
      padding: const EdgeInsets.all(18),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(18),
        border: Border.all(color: AppColors.emerald, width: 1.5),
        boxShadow: AppCardShadows.soft,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              const AppStatusBadge(
                label: 'SHIFT AKTIF',
                color: AppColors.emerald,
                icon: Icons.circle,
              ),
              Text(
                'ID: ${shift.id.substring(0, 8)}...',
                style: const TextStyle(color: AppColors.textMuted, fontSize: 12),
              ),
            ],
          ),
          const SizedBox(height: 14),
          Text(
            'Dibuka oleh: ${shift.openedByName ?? "Kasir"}',
            style: const TextStyle(
              color: AppColors.textPrimary,
              fontWeight: FontWeight.w700,
              fontSize: 16,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            'Waktu buka: ${shift.openedAt.toLocal().toString().substring(0, 19)}',
            style: const TextStyle(color: AppColors.textSecondary, fontSize: 13.5),
          ),
          if (shift.notes != null && shift.notes!.isNotEmpty) ...[
            const SizedBox(height: 6),
            Text(
              'Catatan: ${shift.notes}',
              style: const TextStyle(
                color: AppColors.textSecondary,
                fontSize: 13.5,
                fontStyle: FontStyle.italic,
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildSummaryGrid(CashSummaryModel summary) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // Big Expected Cash Hero Card
        Container(
          padding: const EdgeInsets.all(22),
          decoration: BoxDecoration(
            gradient: const LinearGradient(
              colors: [Color(0xFF064E3B), AppColors.emerald],
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
            ),
            borderRadius: BorderRadius.circular(18),
            boxShadow: AppCardShadows.elevated,
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                'SALDO KAS DIHARAPKAN (SERVER AUTHORITY)',
                style: TextStyle(
                  color: Color(0xFFD1FAE5),
                  fontSize: 12,
                  fontWeight: FontWeight.w800,
                  letterSpacing: 0.5,
                ),
              ),
              const SizedBox(height: 8),
              Text(
                _formatCurrency(summary.expectedClosing),
                key: const Key('shift_expected_cash_text'),
                style: const TextStyle(
                  color: Colors.white,
                  fontSize: 32,
                  fontWeight: FontWeight.w800,
                  fontFeatures: [FontFeature.tabularFigures()],
                ),
              ),
              const SizedBox(height: 4),
              const Text(
                'Total saldo fisik yang seharusnya ada di laci saat ini',
                style: TextStyle(color: Color(0xFFD1FAE5), fontSize: 13.5),
              ),
            ],
          ),
        ),
        const SizedBox(height: 14),

        Container(
          padding: const EdgeInsets.all(18),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(18),
            border: Border.all(color: AppColors.border),
            boxShadow: AppCardShadows.soft,
          ),
          child: Column(
            children: [
              _buildSummaryRow(
                'Modal Awal (Opening)',
                summary.openingCash,
                AppColors.sky,
              ),
              const Divider(color: AppColors.border),
              _buildSummaryRow(
                'Penjualan Tunai (+)',
                summary.cashSales,
                AppColors.emerald,
              ),
              const Divider(color: AppColors.border),
              _buildSummaryRow(
                'Kas Masuk (+)',
                summary.cashIn,
                AppColors.emerald,
              ),
              const Divider(color: AppColors.border),
              _buildSummaryRow(
                'Kas Keluar (-)',
                summary.cashOut,
                AppColors.rose,
              ),
              const Divider(color: AppColors.border),
              _buildSummaryRow(
                'Refund Tunai (-)',
                summary.cashRefund,
                AppColors.rose,
              ),
              const Divider(color: AppColors.border),
              _buildSummaryRow(
                'Penyesuaian (+/-)',
                summary.adjustments,
                AppColors.amber,
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildSummaryRow(String label, int minor, Color valueColor) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(
            label,
            style: const TextStyle(
              color: AppColors.textSecondary,
              fontSize: 14.5,
              fontWeight: FontWeight.w600,
            ),
          ),
          Text(
            _formatCurrency(minor),
            style: TextStyle(
              color: valueColor,
              fontWeight: FontWeight.w800,
              fontSize: 15.5,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildActionButtons(ShiftModel shift, CashSummaryModel? summary) {
    return Row(
      children: [
        Expanded(
          child: SizedBox(
            height: 52,
            child: ElevatedButton.icon(
              key: const Key('shift_cash_in_button'),
              icon: const Icon(Icons.add_circle_outline_rounded, size: 19),
              label: const Text('Cash In'),
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.teal,
                foregroundColor: Colors.white,
                padding: const EdgeInsets.symmetric(horizontal: 10),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                ),
              ),
              onPressed: () => _showCashInOutDialog(shift, isCashIn: true),
            ),
          ),
        ),
        const SizedBox(width: 10),
        Expanded(
          child: SizedBox(
            height: 52,
            child: ElevatedButton.icon(
              key: const Key('shift_cash_out_button'),
              icon: const Icon(Icons.remove_circle_outline_rounded, size: 19),
              label: const Text('Cash Out'),
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.rose,
                foregroundColor: Colors.white,
                padding: const EdgeInsets.symmetric(horizontal: 10),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                ),
              ),
              onPressed: () => _showCashInOutDialog(shift, isCashIn: false),
            ),
          ),
        ),
        const SizedBox(width: 10),
        Expanded(
          child: SizedBox(
            height: 52,
            child: ElevatedButton.icon(
              key: const Key('shift_close_button'),
              icon: const Icon(Icons.check_circle_outline_rounded, size: 19),
              label: const Text('Tutup Shift'),
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.indigo,
                foregroundColor: Colors.white,
                padding: const EdgeInsets.symmetric(horizontal: 10),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(14),
                ),
              ),
              onPressed: () =>
                  _showCloseShiftDialog(shift, summary?.expectedClosing ?? 0),
            ),
          ),
        ),
      ],
    );
  }

  void _showCashInOutDialog(ShiftModel shift, {required bool isCashIn}) {
    final amtController = TextEditingController();
    final reasonController = TextEditingController();

    showDialog(
      context: context,
      builder: (dialogCtx) => AlertDialog(
        backgroundColor: AppColors.surface,
        title: Text(
          isCashIn
              ? 'Catat Uang Masuk (Cash In)'
              : 'Catat Uang Keluar (Cash Out)',
          style: const TextStyle(
            color: AppColors.textPrimary,
            fontSize: 18,
            fontWeight: FontWeight.w800,
          ),
        ),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            TextField(
              controller: amtController,
              keyboardType: TextInputType.number,
              style: const TextStyle(color: AppColors.textPrimary, fontSize: 17),
              decoration: InputDecoration(
                labelText: 'Jumlah Nominal (Rp)',
                prefixText: 'Rp ',
                filled: true,
                fillColor: AppColors.surfaceElevated,
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(12),
                ),
              ),
            ),
            const SizedBox(height: 14),
            TextField(
              controller: reasonController,
              style: const TextStyle(color: AppColors.textPrimary, fontSize: 15),
              decoration: InputDecoration(
                labelText: isCashIn
                    ? 'Alasan (misal: tambah receh)'
                    : 'Alasan (misal: beli plastik)',
                filled: true,
                fillColor: AppColors.surfaceElevated,
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(12),
                ),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            child: const Text('Batal'),
            onPressed: () => Navigator.of(dialogCtx).pop(),
          ),
          ElevatedButton(
            style: ElevatedButton.styleFrom(
              backgroundColor: isCashIn ? AppColors.emerald : AppColors.rose,
              foregroundColor: Colors.white,
            ),
            child: const Text('Simpan'),
            onPressed: () async {
              final amt = int.tryParse(amtController.text.trim()) ?? 0;
              final reason = reasonController.text.trim();
              if (amt <= 0 || reason.isEmpty) return;

              Navigator.of(dialogCtx).pop();

              final ok = isCashIn
                  ? await widget.shiftService.cashIn(shift.id, amt, reason)
                  : await widget.shiftService.cashOut(shift.id, amt, reason);

              if (ok && mounted) {
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(
                    content: Text(
                      isCashIn
                          ? 'Cash in berhasil disimpan'
                          : 'Cash out berhasil disimpan',
                    ),
                    backgroundColor: AppColors.emerald,
                  ),
                );
              }
            },
          ),
        ],
      ),
    );
  }

  void _showCloseShiftDialog(ShiftModel shift, int expectedCash) {
    final actualController = TextEditingController(
      text: expectedCash.toString(),
    );
    final notesController = TextEditingController();

    showDialog(
      context: context,
      builder: (dialogCtx) => StatefulBuilder(
        builder: (ctx, setDialogState) {
          final actual = int.tryParse(actualController.text.trim()) ?? 0;
          final variance = actual - expectedCash;

          Color varColor = AppColors.textSecondary;
          String varPrefix = 'Pas';
          if (variance > 0) {
            varColor = AppColors.emerald;
            varPrefix = 'Lebih';
          } else if (variance < 0) {
            varColor = AppColors.rose;
            varPrefix = 'Kurang';
          }

          return AlertDialog(
            backgroundColor: AppColors.surface,
            title: const Text(
              'Tutup Shift & Hitung Uang Fisik',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 18,
                fontWeight: FontWeight.w800,
              ),
            ),
            content: SingleChildScrollView(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    'Saldo Sistem: ${_formatCurrency(expectedCash)}',
                    style: const TextStyle(
                      color: AppColors.textSecondary,
                      fontSize: 14.5,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 14),
                  TextField(
                    key: const Key('shift_close_actual_cash_input'),
                    controller: actualController,
                    keyboardType: TextInputType.number,
                    style: const TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 19,
                      fontWeight: FontWeight.w800,
                    ),
                    decoration: InputDecoration(
                      labelText: 'Uang Fisik Dihitung (Rp)',
                      prefixText: 'Rp ',
                      filled: true,
                      fillColor: AppColors.surfaceElevated,
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(12),
                      ),
                    ),
                    onChanged: (_) => setDialogState(() {}),
                  ),
                  const SizedBox(height: 12),
                  Container(
                    padding: const EdgeInsets.all(14),
                    decoration: BoxDecoration(
                      color: varColor.withValues(alpha: 0.1),
                      borderRadius: BorderRadius.circular(12),
                      border: Border.all(color: varColor),
                    ),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        Text(
                          'Selisih ($varPrefix):',
                          style: const TextStyle(
                            color: AppColors.textPrimary,
                            fontSize: 14.5,
                            fontWeight: FontWeight.w700,
                          ),
                        ),
                        Text(
                          _formatCurrency(variance),
                          style: TextStyle(
                            color: varColor,
                            fontWeight: FontWeight.w800,
                            fontSize: 16,
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 12),
                  TextField(
                    key: const Key('shift_close_notes_input'),
                    controller: notesController,
                    style: const TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 15,
                    ),
                    decoration: InputDecoration(
                      labelText: 'Catatan Penutupan',
                      filled: true,
                      fillColor: AppColors.surfaceElevated,
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(12),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            actions: [
              TextButton(
                child: const Text('Batal'),
                onPressed: () => Navigator.of(dialogCtx).pop(),
              ),
              ElevatedButton(
                key: const Key('shift_confirm_close_button'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.indigo,
                  foregroundColor: Colors.white,
                ),
                child: const Text('Konfirmasi Tutup Shift'),
                onPressed: () async {
                  final actualAmt =
                      int.tryParse(actualController.text.trim()) ?? 0;
                  Navigator.of(dialogCtx).pop();

                  final ok = await widget.shiftService.closeShift(
                    shift.id,
                    actualAmt,
                    notes: notesController.text.trim(),
                  );

                  if (ok && mounted) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(
                        content: Text('Shift berhasil ditutup!'),
                        backgroundColor: AppColors.emerald,
                      ),
                    );
                  }
                },
              ),
            ],
          );
        },
      ),
    );
  }

  Widget _buildMovementsSection(List<CashMovementModel> movements) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const Text(
          'RIWAYAT MUTASI KASIR',
          style: TextStyle(
            color: AppColors.textSecondary,
            fontSize: 13.5,
            fontWeight: FontWeight.w800,
            letterSpacing: 0.5,
          ),
        ),
        const SizedBox(height: 10),
        if (movements.isEmpty)
          Container(
            padding: const EdgeInsets.all(24),
            decoration: BoxDecoration(
              color: AppColors.surface,
              borderRadius: BorderRadius.circular(16),
              border: Border.all(color: AppColors.border),
            ),
            child: const Center(
              child: Text(
                'Belum ada mutasi kas pada shift ini.',
                style: TextStyle(color: AppColors.textSecondary, fontSize: 14),
              ),
            ),
          )
        else
          ListView.separated(
            shrinkWrap: true,
            physics: const NeverScrollableScrollPhysics(),
            itemCount: movements.length,
            separatorBuilder: (context, index) => const SizedBox(height: 10),
            itemBuilder: (ctx, i) {
              final m = movements[i];
              final isIn = m.isIn;
              return Container(
                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(color: AppColors.border),
                  boxShadow: AppCardShadows.soft,
                ),
                child: Row(
                  children: [
                    CircleAvatar(
                      radius: 18,
                      backgroundColor:
                          isIn ? AppColors.emeraldSoft : AppColors.roseSoft,
                      child: Icon(
                        isIn ? Icons.arrow_downward_rounded : Icons.arrow_upward_rounded,
                        color: isIn ? AppColors.emerald : AppColors.rose,
                        size: 18,
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            m.reason ?? m.type.toUpperCase(),
                            style: const TextStyle(
                              color: AppColors.textPrimary,
                              fontSize: 14.5,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                          const SizedBox(height: 2),
                          Text(
                            'Tipe: ${m.type} • Oleh: ${m.performedByName ?? "Kasir"}',
                            style: const TextStyle(
                              color: AppColors.textSecondary,
                              fontSize: 12.5,
                            ),
                          ),
                        ],
                      ),
                    ),
                    Text(
                      '${isIn ? "+" : "-"}${_formatCurrency(m.amountMinor)}',
                      style: TextStyle(
                        color: isIn ? AppColors.emerald : AppColors.rose,
                        fontWeight: FontWeight.w800,
                        fontSize: 15,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                  ],
                ),
              );
            },
          ),
      ],
    );
  }
}
