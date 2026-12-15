import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../core/payment/payment_models.dart';
import '../../core/payment/pos_payment_service.dart';
import '../../core/pos/pos_models.dart';
import '../../core/pos/pos_service.dart';
import '../../core/receipt/receipt_service.dart';
import '../../core/theme/app_theme.dart';
import '../../core/whatsapp/whatsapp_service.dart';
import 'receipt_screen.dart';

/// Multi-method F&B checkout & split-payment modal for finalized or active POS carts.
class PosCheckoutSheet extends StatefulWidget {
  final PosService posService;
  final PosPaymentService paymentService;
  final ReceiptService receiptService;
  final WhatsAppService? whatsAppService;
  final String outletId;
  final String outletName;
  final String? activeShiftId;
  final String? cashierUserId;
  final String? defaultPrinterIp;
  final int defaultPrinterPort;
  final String? receiptFooter;

  const PosCheckoutSheet({
    super.key,
    required this.posService,
    required this.paymentService,
    required this.receiptService,
    this.whatsAppService,
    required this.outletId,
    required this.outletName,
    this.activeShiftId,
    this.cashierUserId,
    this.defaultPrinterIp,
    this.defaultPrinterPort = 9100,
    this.receiptFooter,
  });

  @override
  State<PosCheckoutSheet> createState() => _PosCheckoutSheetState();
}

class _PosCheckoutSheetState extends State<PosCheckoutSheet> {
  static const _methods = [
    ('cash', 'Tunai', Icons.payments_outlined),
    ('qris', 'QRIS Toko (Kasir)', Icons.qr_code_2),
    ('card', 'Kartu / EDC', Icons.credit_card),
    ('bank_transfer', 'Transfer Bank', Icons.account_balance),
  ];

  String _selectedMethod = 'cash';
  final String _selectedProvider = 'manual';
  bool _isSplitMode = false;
  bool _isSubmitting = false;

  late final TextEditingController _amountController;
  late final TextEditingController _cashTenderedController;

  PosSale? _finalizedSale;
  SalePaymentSummary? _summary;
  List<SalePaymentRecord> _payments = [];
  SalePaymentRecord? _pendingAsyncPayment;
  int _lastCashChangeMinor = 0;
  String? _localError;

  @override
  void initState() {
    super.initState();
    final initialTotal = widget.posService.cartTotalMinor;
    _amountController = TextEditingController(text: initialTotal.toString());
    _cashTenderedController = TextEditingController(text: initialTotal.toString());
  }

  @override
  void dispose() {
    _amountController.dispose();
    _cashTenderedController.dispose();
    super.dispose();
  }

  int get _billTotalMinor =>
      _finalizedSale?.totalMinor ?? widget.posService.cartTotalMinor;

  int get _outstandingMinor =>
      _summary?.outstandingMinor ?? _billTotalMinor;

  int get _parsedPayAmount =>
      int.tryParse(_amountController.text.replaceAll(RegExp(r'[^0-9]'), '')) ?? 0;

  int get _parsedCashTendered =>
      int.tryParse(_cashTenderedController.text.replaceAll(RegExp(r'[^0-9]'), '')) ?? 0;

  void _syncAmountInputsToOutstanding() {
    final rem = _outstandingMinor;
    _amountController.text = rem.toString();
    _cashTenderedController.text = rem.toString();
  }

  Future<void> _submitPayment() async {
    setState(() {
      _localError = null;
      _isSubmitting = true;
    });

    try {
      // Offline flow (cash only, ADR-0004)
      if (widget.posService.isOffline && _finalizedSale == null) {
        if (_selectedMethod != 'cash') {
          setState(() {
            _localError =
                'Mode offline hanya mendukung pembayaran Tunai. Silakan pilih Tunai.';
            _isSubmitting = false;
          });
          return;
        }
        final cashReceived = _parsedCashTendered;
        if (cashReceived < _billTotalMinor) {
          setState(() {
            _localError = 'Nominal uang diterima kurang dari total tagihan.';
            _isSubmitting = false;
          });
          return;
        }
        final offlineSale = await widget.posService.finalizeOfflineSale(
          tenantId: widget.posService.apiClient.activeTenantId ?? '',
          outletId: widget.outletId,
          shiftId: widget.activeShiftId,
          cashierUserId: widget.cashierUserId ?? 'cashier-local',
          paymentMethod: 'cash',
          cashReceivedMinor: cashReceived,
        );
        if (!mounted) return;
        if (offlineSale == null) {
          setState(() {
            _localError =
                widget.posService.errorMessage ?? 'Gagal menyimpan transaksi offline.';
            _isSubmitting = false;
          });
          return;
        }
        setState(() {
          _finalizedSale = offlineSale;
          _lastCashChangeMinor =
              (cashReceived - offlineSale.totalMinor).clamp(0, 1 << 30);
          _summary = SalePaymentSummary(
            saleTotalMinor: offlineSale.totalMinor,
            paidMinor: offlineSale.totalMinor,
            refundedMinor: 0,
            outstandingMinor: 0,
            isFullyPaid: true,
          );
          _isSubmitting = false;
        });
        return;
      }

      // Online flow: finalize open sale once, then create/process payment(s).
      PosSale? sale = _finalizedSale;
      if (sale == null) {
        sale = await widget.posService.finalizeCurrentSale(
          outletId: widget.outletId,
        );
        if (!mounted) return;
        if (sale == null) {
          setState(() {
            _localError = widget.posService.errorMessage ??
                'Gagal memfinalisasi tagihan di server.';
            _isSubmitting = false;
          });
          return;
        }
        _finalizedSale = sale;
      }

      final targetAmount = _isSplitMode
          ? _parsedPayAmount.clamp(1, _outstandingMinor)
          : _outstandingMinor;
      if (targetAmount <= 0) {
        setState(() {
          _localError = 'Nominal pembayaran harus lebih dari Rp 0.';
          _isSubmitting = false;
        });
        return;
      }

      int cashChange = 0;
      Map<String, dynamic>? metadata;
      if (_selectedMethod == 'cash') {
        final tendered = _isSplitMode ? targetAmount : _parsedCashTendered;
        if (tendered < targetAmount) {
          setState(() {
            _localError = 'Uang tunai diterima kurang dari tagihan.';
            _isSubmitting = false;
          });
          return;
        }
        cashChange = tendered - targetAmount;
        metadata = {
          'cash_received_minor': tendered,
          'change_minor': cashChange,
        };
      }

      final record = await widget.paymentService.createAndProcessPayment(
        saleId: sale.id,
        amountMinor: targetAmount,
        method: _selectedMethod,
        provider: _selectedProvider,
        metadata: metadata,
      );

      if (!mounted) return;
      if (record == null) {
        setState(() {
          _localError = widget.paymentService.errorMessage ??
              'Gagal memproses pembayaran.';
          _isSubmitting = false;
        });
        return;
      }

      final bundle = await widget.paymentService.fetchSalePayments(sale.id);
      if (!mounted) return;

      setState(() {
        _lastCashChangeMinor = cashChange;
        if (bundle != null) {
          _summary = bundle.summary;
          _payments = bundle.payments;
        } else {
          _payments = [..._payments, record];
          final paidTotal = _payments
              .where((p) => p.isSucceeded)
              .fold<int>(0, (s, p) => s + p.amountMinor);
          final out = (sale!.totalMinor - paidTotal).clamp(0, 1 << 30);
          _summary = SalePaymentSummary(
            saleTotalMinor: sale.totalMinor,
            paidMinor: paidTotal,
            refundedMinor: 0,
            outstandingMinor: out,
            isFullyPaid: out == 0,
          );
        }
        _pendingAsyncPayment = record.isPendingOrProcessing ? record : null;
        _isSubmitting = false;
        _syncAmountInputsToOutstanding();
      });
    } finally {
      if (mounted && _isSubmitting) {
        setState(() => _isSubmitting = false);
      }
    }
  }

  Future<void> _syncAsyncStatus() async {
    final pending = _pendingAsyncPayment;
    if (pending == null) return;

    setState(() {
      _isSubmitting = true;
      _localError = null;
    });
    final updated = await widget.paymentService.syncPaymentStatus(pending.id);
    if (!mounted) return;

    if (updated != null && _finalizedSale != null) {
      final bundle = await widget.paymentService.fetchSalePayments(_finalizedSale!.id);
      if (!mounted) return;
      setState(() {
        _pendingAsyncPayment = updated.isPendingOrProcessing ? updated : null;
        if (bundle != null) {
          _summary = bundle.summary;
          _payments = bundle.payments;
        }
        _syncAmountInputsToOutstanding();
      });
    } else {
      setState(() {
        _localError =
            widget.paymentService.errorMessage ?? 'Status pembayaran belum berubah.';
      });
    }
    setState(() => _isSubmitting = false);
  }

  @override
  Widget build(BuildContext context) {
    final isPaid = _summary?.isFullyPaid == true;
    final viewInsets = MediaQuery.of(context).viewInsets;

    return Padding(
      padding: EdgeInsets.only(bottom: viewInsets.bottom),
      child: SafeArea(
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxHeight: MediaQuery.of(context).size.height * 0.9,
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              _buildHeader(isPaid),
              const Divider(height: 1),
              Flexible(
                child: SingleChildScrollView(
                  padding: const EdgeInsets.all(20),
                  child: isPaid
                      ? _buildPaidSuccessBody()
                      : (_pendingAsyncPayment != null
                          ? _buildPendingAsyncBody(_pendingAsyncPayment!)
                          : _buildPaymentFormBody()),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildHeader(bool isPaid) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 16, 12, 14),
      child: Row(
        children: [
          Container(
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: (isPaid ? AppColors.emerald : AppColors.sky)
                  .withValues(alpha: 0.16),
              borderRadius: BorderRadius.circular(12),
            ),
            child: Icon(
              isPaid ? Icons.check_circle : Icons.point_of_sale,
              color: isPaid ? AppColors.emerald : AppColors.sky,
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  isPaid ? 'Pembayaran Lunas' : 'Checkout & Pembayaran',
                  style: const TextStyle(
                    fontSize: 17,
                    fontWeight: FontWeight.w700,
                    color: AppColors.textPrimary,
                  ),
                ),
                Text(
                  _finalizedSale != null
                      ? 'Ref: ${_finalizedSale!.referenceNumber}'
                      : widget.outletName,
                  style: const TextStyle(
                    fontSize: 12,
                    color: AppColors.textSecondary,
                  ),
                ),
              ],
            ),
          ),
          if (!isPaid && _finalizedSale == null)
            IconButton(
              onPressed: _isSubmitting ? null : () => Navigator.pop(context),
              icon: const Icon(Icons.close, color: AppColors.textSecondary),
            ),
        ],
      ),
    );
  }

  Widget _buildPaymentFormBody() {
    final isOffline = widget.posService.isOffline;
    final change = _parsedCashTendered -
        (_isSplitMode ? _parsedPayAmount : _outstandingMinor);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // Bill & Remaining Balance card
        Container(
          padding: const EdgeInsets.all(16),
          decoration: BoxDecoration(
            color: AppColors.canvas,
            borderRadius: BorderRadius.circular(14),
            border: Border.all(color: AppColors.border),
          ),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      _summary == null ? 'Total Tagihan' : 'Sisa Harus Dibayar',
                      style: const TextStyle(
                        fontSize: 12,
                        color: AppColors.textSecondary,
                      ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      AppFormatters.rupiah(_outstandingMinor),
                      style: const TextStyle(
                        fontSize: 26,
                        fontWeight: FontWeight.w800,
                        color: AppColors.emerald,
                        letterSpacing: -0.5,
                      ),
                    ),
                  ],
                ),
              ),
              if (!isOffline)
                FilterChip(
                  label: const Text('Split Bill'),
                  selected: _isSplitMode,
                  onSelected: (val) {
                    setState(() {
                      _isSplitMode = val;
                      _amountController.text = _outstandingMinor.toString();
                    });
                  },
                ),
            ],
          ),
        ),
        if (_payments.isNotEmpty) ...[
          const SizedBox(height: 10),
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: AppColors.surface,
              borderRadius: BorderRadius.circular(12),
              border: Border.all(color: AppColors.border),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const Text(
                  'Pembayaran Tercatat:',
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                    color: AppColors.textSecondary,
                  ),
                ),
                const SizedBox(height: 6),
                ..._payments.map(
                  (p) => Padding(
                    padding: const EdgeInsets.symmetric(vertical: 2),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: [
                        Text(
                          '${p.method.toUpperCase()} (${p.status})',
                          style: const TextStyle(
                            fontSize: 12,
                            color: AppColors.textPrimary,
                          ),
                        ),
                        Text(
                          AppFormatters.rupiah(p.amountMinor),
                          style: const TextStyle(
                            fontSize: 12,
                            fontWeight: FontWeight.bold,
                            color: AppColors.emerald,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ],
        const SizedBox(height: 16),
        if (isOffline)
          Container(
            margin: const EdgeInsets.only(bottom: 12),
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: AppColors.amber.withValues(alpha: 0.14),
              borderRadius: BorderRadius.circular(10),
              border: Border.all(color: AppColors.amber.withValues(alpha: 0.45)),
            ),
            child: const Row(
              children: [
                Icon(Icons.cloud_off, size: 16, color: AppColors.amber),
                SizedBox(width: 8),
                Expanded(
                  child: Text(
                    'Mode Offline aktif: hanya pembayaran Tunai lokal yang diizinkan.',
                    style: TextStyle(fontSize: 12, color: AppColors.amber),
                  ),
                ),
              ],
            ),
          ),
        const Text(
          'Pilih Metode Pembayaran',
          style: TextStyle(
            fontSize: 13,
            fontWeight: FontWeight.w600,
            color: AppColors.textSecondary,
          ),
        ),
        const SizedBox(height: 10),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: _methods.map((item) {
            final (code, label, icon) = item;
            final disabled = isOffline && code != 'cash';
            final selected = _selectedMethod == code;
            return ChoiceChip(
              avatar: Icon(
                icon,
                size: 16,
                color: selected
                    ? Colors.white
                    : (disabled ? AppColors.textMuted : AppColors.textSecondary),
              ),
              label: Text(label),
              selected: selected,
              onSelected: disabled
                  ? null
                  : (_) {
                      setState(() {
                        _selectedMethod = code;
                        _localError = null;
                      });
                    },
            );
          }).toList(),
        ),
        if (_isSplitMode) ...[
          const SizedBox(height: 16),
          TextField(
            controller: _amountController,
            keyboardType: TextInputType.number,
            decoration: const InputDecoration(
              labelText: 'Nominal Bayar Parsial (Rp)',
              prefixText: 'Rp ',
            ),
            onChanged: (_) => setState(() {}),
          ),
        ],
        if (_selectedMethod == 'cash') ...[
          const SizedBox(height: 16),
          TextField(
            controller: _cashTenderedController,
            keyboardType: TextInputType.number,
            decoration: const InputDecoration(
              labelText: 'Uang Tunai Diterima (Rp)',
              prefixText: 'Rp ',
            ),
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 10),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              ('Uang Pas', _isSplitMode ? _parsedPayAmount : _outstandingMinor),
              ('Rp 20rb', 20000),
              ('Rp 50rb', 50000),
              ('Rp 100rb', 100000),
              ('Rp 200rb', 200000),
            ].map((chip) {
              return ActionChip(
                label: Text(chip.$1),
                onPressed: () {
                  setState(() {
                    _cashTenderedController.text = chip.$2.toString();
                  });
                },
              );
            }).toList(),
          ),
          const SizedBox(height: 12),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
            decoration: BoxDecoration(
              color: (change >= 0 ? AppColors.emerald : AppColors.rose)
                  .withValues(alpha: 0.12),
              borderRadius: BorderRadius.circular(10),
              border: Border.all(
                color: (change >= 0 ? AppColors.emerald : AppColors.rose)
                    .withValues(alpha: 0.35),
              ),
            ),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                const Text(
                  'Kembalian',
                  style: TextStyle(
                    fontWeight: FontWeight.w600,
                    color: AppColors.textSecondary,
                  ),
                ),
                Text(
                  change >= 0
                      ? AppFormatters.rupiah(change)
                      : 'Kurang ${AppFormatters.rupiah(change.abs())}',
                  style: TextStyle(
                    fontWeight: FontWeight.w800,
                    fontSize: 15,
                    color: change >= 0 ? AppColors.emerald : AppColors.rose,
                  ),
                ),
              ],
            ),
          ),
        ] else ...[
          const SizedBox(height: 16),
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: AppColors.sky.withValues(alpha: 0.08),
              borderRadius: BorderRadius.circular(12),
              border: Border.all(color: AppColors.sky.withValues(alpha: 0.25)),
            ),
            child: const Row(
              children: [
                Icon(Icons.verified_user_outlined, size: 18, color: AppColors.skyDark),
                SizedBox(width: 10),
                Expanded(
                  child: Text(
                    'Pembayaran POS dicatat langsung secara manual oleh kasir (tanpa integrasi gateway B2B/B2C).',
                    style: TextStyle(fontSize: 12, color: AppColors.textSecondary),
                  ),
                ),
              ],
            ),
          ),
        ],
        if (_localError != null) ...[
          const SizedBox(height: 14),
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: AppColors.rose.withValues(alpha: 0.14),
              borderRadius: BorderRadius.circular(10),
              border: Border.all(color: AppColors.rose.withValues(alpha: 0.4)),
            ),
            child: Text(
              _localError!,
              style: const TextStyle(fontSize: 12, color: AppColors.rose),
            ),
          ),
        ],
        const SizedBox(height: 20),
        SizedBox(
          height: 54,
          child: ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.emerald,
              foregroundColor: Colors.white,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(14),
              ),
            ),
            onPressed: _isSubmitting ? null : _submitPayment,
            icon: _isSubmitting
                ? const SizedBox(
                    width: 18,
                    height: 18,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      color: Colors.white,
                    ),
                  )
                : const Icon(Icons.check_circle_outline),
            label: Text(
              _isSubmitting ? 'Memproses...' : 'Proses Pembayaran',
              style: const TextStyle(fontWeight: FontWeight.w800, fontSize: 16),
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildPendingAsyncBody(SalePaymentRecord pending) {
    final instr = pending.instructions;
    final qrPayload = instr?.qrString ?? instr?.paymentUrl ?? instr?.appUrl;
    final vaNum = instr?.vaNumber;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Container(
          padding: const EdgeInsets.all(16),
          decoration: BoxDecoration(
            color: AppColors.amber.withValues(alpha: 0.12),
            borderRadius: BorderRadius.circular(14),
            border: Border.all(color: AppColors.amber.withValues(alpha: 0.4)),
          ),
          child: Column(
            children: [
              const Icon(Icons.hourglass_top, size: 36, color: AppColors.amber),
              const SizedBox(height: 8),
              Text(
                'Menunggu Pembayaran ${pending.method.toUpperCase()}',
                style: const TextStyle(
                  fontSize: 16,
                  fontWeight: FontWeight.w700,
                  color: AppColors.textPrimary,
                ),
              ),
              const SizedBox(height: 4),
              Text(
                AppFormatters.rupiah(pending.amountMinor),
                style: const TextStyle(
                  fontSize: 22,
                  fontWeight: FontWeight.w800,
                  color: AppColors.amber,
                ),
              ),
            ],
          ),
        ),
        if (vaNum != null && vaNum.isNotEmpty) ...[
          const SizedBox(height: 14),
          _buildCopyableField('Nomor Virtual Account', vaNum),
        ],
        if (qrPayload != null && qrPayload.isNotEmpty) ...[
          const SizedBox(height: 14),
          _buildCopyableField('Payload / URL QRIS', qrPayload),
        ],
        if (_localError != null) ...[
          const SizedBox(height: 12),
          Text(
            _localError!,
            style: const TextStyle(color: AppColors.rose, fontSize: 12),
          ),
        ],
        const SizedBox(height: 18),
        ElevatedButton.icon(
          style: ElevatedButton.styleFrom(
            backgroundColor: AppColors.sky,
            foregroundColor: Colors.white,
            padding: const EdgeInsets.symmetric(vertical: 14),
          ),
          onPressed: _isSubmitting ? null : _syncAsyncStatus,
          icon: const Icon(Icons.sync),
          label: const Text(
            'Cek Status Pembayaran (Sync)',
            style: TextStyle(fontWeight: FontWeight.w700),
          ),
        ),
        const SizedBox(height: 10),
        OutlinedButton(
          onPressed: _isSubmitting
              ? null
              : () => setState(() => _pendingAsyncPayment = null),
          child: const Text('Gunakan Metode Lain'),
        ),
      ],
    );
  }

  Widget _buildCopyableField(String label, String value) {
    return Container(
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppColors.canvas,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: AppColors.border),
      ),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  label,
                  style: const TextStyle(
                    fontSize: 11,
                    color: AppColors.textSecondary,
                  ),
                ),
                const SizedBox(height: 4),
                SelectableText(
                  value,
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: AppColors.textPrimary,
                  ),
                ),
              ],
            ),
          ),
          IconButton(
            tooltip: 'Salin',
            onPressed: () {
              Clipboard.setData(ClipboardData(text: value));
              ScaffoldMessenger.of(context).showSnackBar(
                SnackBar(content: Text('$label disalin ke clipboard')),
              );
            },
            icon: const Icon(Icons.copy, size: 18, color: AppColors.sky),
          ),
        ],
      ),
    );
  }

  Widget _buildPaidSuccessBody() {
    final sale = _finalizedSale!;
    final isOfflineSale = sale.syncStatus != OfflineSyncStatus.synced;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Container(
          padding: const EdgeInsets.all(20),
          decoration: BoxDecoration(
            color: AppColors.emerald.withValues(alpha: 0.12),
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: AppColors.emerald.withValues(alpha: 0.45)),
          ),
          child: Column(
            children: [
              const Icon(Icons.verified, color: AppColors.emerald, size: 48),
              const SizedBox(height: 10),
              Text(
                isOfflineSale
                    ? 'Transaksi Tersimpan Lokal (Antre Sync)'
                    : 'Pembayaran Selesai & Lunas',
                style: const TextStyle(
                  fontSize: 17,
                  fontWeight: FontWeight.w800,
                  color: AppColors.textPrimary,
                ),
              ),
              const SizedBox(height: 6),
              Text(
                AppFormatters.rupiah(sale.totalMinor),
                style: const TextStyle(
                  fontSize: 26,
                  fontWeight: FontWeight.w900,
                  color: AppColors.emerald,
                ),
              ),
              if (sale.queueNumber != null && sale.queueNumber!.isNotEmpty) ...[
                const SizedBox(height: 8),
                AppStatusBadge(
                  label: 'Antrean Dapur / Kasir: ${sale.queueNumber}',
                  color: AppColors.skyDark,
                ),
              ],
              if (_lastCashChangeMinor > 0) ...[
                const SizedBox(height: 8),
                AppStatusBadge(
                  label: 'Kembalian: ${AppFormatters.rupiah(_lastCashChangeMinor)}',
                  color: AppColors.amber,
                ),
              ],
            ],
          ),
        ),
        const SizedBox(height: 20),
        if (!isOfflineSale)
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.sky,
              foregroundColor: Colors.white,
              padding: const EdgeInsets.symmetric(vertical: 14),
            ),
            onPressed: () {
              Navigator.pop(context);
              Navigator.push(
                context,
                MaterialPageRoute(
                  builder: (_) => ReceiptScreen(
                    saleId: sale.id,
                    receiptService: widget.receiptService,
                    whatsAppService: widget.whatsAppService,
                    defaultPrinterIp: widget.defaultPrinterIp,
                    defaultPrinterPort: widget.defaultPrinterPort,
                    receiptFooter: widget.receiptFooter,
                  ),
                ),
              );
            },
            icon: const Icon(Icons.receipt_long),
            label: const Text(
              'Lihat, Cetak Thermal & Kirim WhatsApp',
              style: TextStyle(fontWeight: FontWeight.w700),
            ),
          ),
        const SizedBox(height: 10),
        OutlinedButton.icon(
          onPressed: () => Navigator.pop(context),
          icon: const Icon(Icons.add_shopping_cart),
          label: const Text('Transaksi Baru'),
        ),
      ],
    );
  }
}
