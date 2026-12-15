import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:frontend/core/receipt/receipt_models.dart';
import 'package:frontend/core/receipt/receipt_service.dart';
import 'package:frontend/core/receipt/thermal_printer_client.dart';
import 'package:frontend/core/receipt/thermal_receipt_builder.dart';
import 'package:frontend/core/theme/app_theme.dart';
import 'package:frontend/core/whatsapp/whatsapp_service.dart';

/// Displays transaction receipt on crisp thermal paper over an F&B obsidian canvas,
/// supporting 58mm/80mm ESC/POS LAN printing, server reprint tracking, and WhatsApp sharing.
class ReceiptScreen extends StatefulWidget {
  final String saleId;
  final ReceiptService receiptService;
  final WhatsAppService? whatsAppService;
  final String? defaultPrinterIp;
  final int defaultPrinterPort;
  final String? receiptFooter;

  const ReceiptScreen({
    super.key,
    required this.saleId,
    required this.receiptService,
    this.whatsAppService,
    this.defaultPrinterIp,
    this.defaultPrinterPort = 9100,
    this.receiptFooter,
  });

  @override
  State<ReceiptScreen> createState() => _ReceiptScreenState();
}

class _ReceiptScreenState extends State<ReceiptScreen> {
  static const _paperBg = Color(0xFFFCFBF7);
  static const _inkPrimary = Color(0xFF0F172A);
  static const _inkSecondary = Color(0xFF475569);
  static const _inkDivider = Color(0xFFCBD5E1);

  ReceiptModel? _receipt;
  bool _isLoading = true;
  bool _isReprinting = false;
  bool _isSendingWhatsApp = false;
  bool _isPrintingThermal = false;
  int _paperWidthMm = 58;
  bool _showRawThermalPreview = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _loadReceipt();
  }

  Future<void> _loadReceipt() async {
    setState(() {
      _isLoading = true;
      _error = null;
    });

    final receipt = await widget.receiptService.getReceipt(widget.saleId);
    if (!mounted) return;

    setState(() {
      _receipt = receipt;
      _isLoading = false;
      _error = receipt == null
          ? (widget.receiptService.errorMessage ?? 'Struk tidak tersedia.')
          : null;
    });
  }

  Future<void> _handleReprint() async {
    setState(() => _isReprinting = true);

    final reprinted = await widget.receiptService.reprintReceipt(widget.saleId);
    if (!mounted) return;

    setState(() {
      _isReprinting = false;
      if (reprinted != null) {
        _receipt = reprinted;
      }
    });

    if (reprinted != null) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            'Struk berhasil dicetak ulang (Cetak ke-${reprinted.reprintCount})',
          ),
          backgroundColor: AppColors.emeraldDark,
        ),
      );
    } else {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            widget.receiptService.errorMessage ?? 'Gagal mencetak ulang.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
    }
  }

  Future<void> _handleThermalPrintDialog() async {
    final receipt = _receipt;
    if (receipt == null) return;

    final ipCtrl = TextEditingController(text: widget.defaultPrinterIp ?? '');
    final portCtrl = TextEditingController(
      text: widget.defaultPrinterPort.toString(),
    );

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Cetak Printer Thermal (ESC/POS LAN)'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Lebar kertas: ${_paperWidthMm}mm. Masukkan IP printer thermal jaringan lokal (port default 9100):',
              style: const TextStyle(fontSize: 13, color: AppColors.textSecondary),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: ipCtrl,
              decoration: const InputDecoration(
                labelText: 'Alamat IP Printer (Contoh: 192.168.1.50)',
                prefixIcon: Icon(Icons.router_outlined),
              ),
            ),
            const SizedBox(height: 10),
            TextField(
              controller: portCtrl,
              keyboardType: TextInputType.number,
              decoration: const InputDecoration(
                labelText: 'Port TCP',
                prefixIcon: Icon(Icons.numbers),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Batal'),
          ),
          ElevatedButton.icon(
            onPressed: () => Navigator.pop(ctx, true),
            icon: const Icon(Icons.print),
            label: const Text('Kirim ke Printer'),
          ),
        ],
      ),
    );

    if (confirmed != true || !mounted) return;
    final host = ipCtrl.text.trim();
    final port = int.tryParse(portCtrl.text.trim()) ?? 9100;
    if (host.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Alamat IP printer wajib diisi.')),
      );
      return;
    }

    setState(() => _isPrintingThermal = true);
    final bytes = ThermalReceiptBuilder.buildEscPosBytes(
      receipt,
      paperWidthMm: _paperWidthMm,
      customFooter: widget.receiptFooter,
    );
    final result = await ThermalPrinterClient.sendEscPosToLanPrinter(
      host: host,
      port: port,
      bytes: bytes,
    );
    if (!mounted) return;
    setState(() => _isPrintingThermal = false);

    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(result.message),
        backgroundColor: result.success ? AppColors.emeraldDark : AppColors.rose,
      ),
    );
  }

  Future<void> _handleSendWhatsApp() async {
    if (widget.whatsAppService == null) return;

    final phone = _receipt?.customerPhone;
    if (phone == null || phone.trim().isEmpty) {
      final enteredPhone = await _showPhoneInputDialog();
      if (enteredPhone == null || enteredPhone.trim().isEmpty) return;
      await _sendWhatsAppReceipt(enteredPhone.trim());
    } else {
      await _sendWhatsAppReceipt(phone.trim());
    }
  }

  Future<String?> _showPhoneInputDialog() async {
    final controller = TextEditingController();
    return showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Kirim Nota ke WhatsApp'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Nomor WhatsApp pelanggan belum tercatat. Masukkan nomor tujuan:',
              style: TextStyle(fontSize: 13),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: controller,
              keyboardType: TextInputType.phone,
              autofocus: true,
              decoration: const InputDecoration(
                labelText: 'Nomor WhatsApp',
                hintText: '081234567890',
                prefixIcon: Icon(Icons.phone),
              ),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, null),
            child: const Text('Batal'),
          ),
          ElevatedButton(
            onPressed: () => Navigator.pop(ctx, controller.text),
            child: const Text('Kirim'),
          ),
        ],
      ),
    );
  }

  Future<void> _sendWhatsAppReceipt(String phone) async {
    setState(() => _isSendingWhatsApp = true);
    final success = await widget.whatsAppService!.sendReceipt(
      saleId: widget.saleId,
      phone: phone,
    );
    if (!mounted) return;
    setState(() => _isSendingWhatsApp = false);

    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          success
              ? 'Nota transaksi berhasil dikirim ke WhatsApp pelanggan.'
              : (widget.whatsAppService!.errorMessage ??
                  'Gagal mengirim nota ke WhatsApp.'),
        ),
        backgroundColor: success ? AppColors.emeraldDark : AppColors.rose,
      ),
    );
  }

  String _formatDateTime(DateTime? dt) {
    if (dt == null) return '-';
    final d = dt.toLocal();
    final day = d.day.toString().padLeft(2, '0');
    final month = d.month.toString().padLeft(2, '0');
    final year = d.year.toString();
    final hour = d.hour.toString().padLeft(2, '0');
    final minute = d.minute.toString().padLeft(2, '0');
    return '$day/$month/$year $hour:$minute';
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: const Text('Struk Transaksi'),
        actions: [
          if (_receipt != null) ...[
            IconButton(
              icon: Icon(_showRawThermalPreview ? Icons.receipt_long : Icons.code),
              tooltip: _showRawThermalPreview
                  ? 'Tampilan Visual Struk'
                  : 'Preview Teks Thermal ($_paperWidthMm mm)',
              onPressed: () => setState(
                () => _showRawThermalPreview = !_showRawThermalPreview,
              ),
            ),
            IconButton(
              icon: const Icon(Icons.copy),
              tooltip: 'Salin Teks Struk',
              onPressed: () {
                final text = ThermalReceiptBuilder.buildReceiptText(
                  _receipt!,
                  paperWidthMm: _paperWidthMm,
                  customFooter: widget.receiptFooter,
                );
                Clipboard.setData(ClipboardData(text: text));
                ScaffoldMessenger.of(context).showSnackBar(
                  const SnackBar(content: Text('Teks struk thermal disalin.')),
                );
              },
            ),
            IconButton(
              icon: const Icon(Icons.settings_ethernet),
              tooltip: 'Cetak LAN ESC/POS',
              onPressed: _isPrintingThermal ? null : _handleThermalPrintDialog,
            ),
          ],
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _isLoading ? null : _loadReceipt,
            tooltip: 'Muat Ulang',
          ),
        ],
      ),
      body: _buildBody(),
      bottomNavigationBar: _buildBottomActions(),
    );
  }

  Widget _buildBody() {
    if (_isLoading) {
      return const Center(
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            CircularProgressIndicator(),
            SizedBox(height: 16),
            Text('Memuat struk transaksi...'),
          ],
        ),
      );
    }

    if (_error != null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(24.0),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              const Icon(Icons.error_outline, size: 48, color: AppColors.rose),
              const SizedBox(height: 16),
              Text(
                _error!,
                textAlign: TextAlign.center,
                style: const TextStyle(fontSize: 16, color: AppColors.textPrimary),
              ),
              const SizedBox(height: 16),
              ElevatedButton.icon(
                onPressed: _loadReceipt,
                icon: const Icon(Icons.refresh),
                label: const Text('Coba Lagi'),
              ),
            ],
          ),
        ),
      );
    }

    if (_receipt == null) {
      return const Center(child: Text('Struk tidak ditemukan.'));
    }

    final r = _receipt!;

    return SingleChildScrollView(
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 16),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 460),
          child: Column(
            children: [
              // Paper width selector bar
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  ChoiceChip(
                    label: const Text('Kertas 58mm'),
                    selected: _paperWidthMm == 58,
                    onSelected: (_) => setState(() => _paperWidthMm = 58),
                  ),
                  const SizedBox(width: 8),
                  ChoiceChip(
                    label: const Text('Kertas 80mm'),
                    selected: _paperWidthMm == 80,
                    onSelected: (_) => setState(() => _paperWidthMm = 80),
                  ),
                ],
              ),
              const SizedBox(height: 14),
              if (_showRawThermalPreview)
                Card(
                  color: _paperBg,
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(14),
                  ),
                  child: Padding(
                    padding: const EdgeInsets.all(20),
                    child: SelectableText(
                      ThermalReceiptBuilder.buildReceiptText(
                        r,
                        paperWidthMm: _paperWidthMm,
                        customFooter: widget.receiptFooter,
                      ),
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 12,
                        color: _inkPrimary,
                        height: 1.4,
                      ),
                    ),
                  ),
                )
              else
                _buildVisualPaperCard(r),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildVisualPaperCard(ReceiptModel r) {
    return Container(
      width: double.infinity,
      decoration: BoxDecoration(
        color: _paperBg,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: AppColors.border),
        boxShadow: AppCardShadows.elevated,
      ),
      padding: const EdgeInsets.all(24.0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (r.isReprint) ...[
            Container(
              padding: const EdgeInsets.symmetric(vertical: 6, horizontal: 12),
              decoration: BoxDecoration(
                color: Colors.amber.shade100,
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: Colors.amber.shade400),
              ),
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  const Icon(Icons.repeat, size: 16, color: Colors.brown),
                  const SizedBox(width: 8),
                  Text(
                    'SALINAN STRUK (Cetak Ulang #${r.reprintCount})',
                    style: const TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.bold,
                      color: Colors.brown,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 16),
          ],
          Text(
            r.businessName,
            textAlign: TextAlign.center,
            style: const TextStyle(
              fontSize: 20,
              fontWeight: FontWeight.bold,
              color: _inkPrimary,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            r.outletName,
            textAlign: TextAlign.center,
            style: const TextStyle(fontSize: 14, color: _inkSecondary),
          ),
          if (r.outletAddress != null && r.outletAddress!.isNotEmpty) ...[
            const SizedBox(height: 2),
            Text(
              r.outletAddress!,
              textAlign: TextAlign.center,
              style: const TextStyle(fontSize: 12, color: _inkSecondary),
            ),
          ],
          if (r.outletPhone != null && r.outletPhone!.isNotEmpty) ...[
            const SizedBox(height: 2),
            Text(
              r.outletPhone!,
              textAlign: TextAlign.center,
              style: const TextStyle(fontSize: 12, color: _inkSecondary),
            ),
          ],
          const SizedBox(height: 12),
          const Divider(thickness: 1, color: _inkDivider),
          const SizedBox(height: 8),
          _buildMetaRow('No. Struk', r.receiptNumber, isBold: true),
          _buildMetaRow('No. Ref Sale', r.saleReferenceNumber),
          _buildMetaRow('Waktu', _formatDateTime(r.issuedAt)),
          _buildMetaRow('Kasir', r.cashierName),
          _buildMetaRow(
            'Pelanggan',
            r.customerName != null
                ? '${r.customerName}${r.customerPhone != null ? ' (${r.customerPhone})' : ''}'
                : 'Pelanggan Umum (Walk-in)',
            isAccent: r.customerName != null,
          ),
          const SizedBox(height: 8),
          const Divider(thickness: 1, color: _inkDivider),
          const SizedBox(height: 8),
          const Text(
            'RINCIAN PESANAN',
            style: TextStyle(
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.8,
              color: _inkSecondary,
            ),
          ),
          const SizedBox(height: 8),
          ...r.items.map(_buildItemRow),
          const SizedBox(height: 8),
          const Divider(thickness: 1, color: _inkDivider),
          const SizedBox(height: 8),
          _buildSummaryRow('Subtotal', AppFormatters.rupiah(r.subtotalMinor)),
          if (r.discountMinor > 0)
            _buildSummaryRow(
              'Diskon',
              '-${AppFormatters.rupiah(r.discountMinor)}',
              isDiscount: true,
            ),
          if (r.taxMinor > 0)
            _buildSummaryRow('Pajak / Service', AppFormatters.rupiah(r.taxMinor)),
          const Divider(thickness: 1.5, color: _inkPrimary),
          _buildSummaryRow(
            'TOTAL',
            AppFormatters.rupiah(r.totalMinor),
            isTotal: true,
          ),
          const SizedBox(height: 12),
          const Divider(thickness: 1, color: _inkDivider),
          const SizedBox(height: 8),
          const Text(
            'PEMBAYARAN',
            style: TextStyle(
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.8,
              color: _inkSecondary,
            ),
          ),
          const SizedBox(height: 8),
          if (r.payments.isEmpty)
            const Text(
              'Belum ada data pembayaran',
              style: TextStyle(
                fontStyle: FontStyle.italic,
                fontSize: 13,
                color: _inkSecondary,
              ),
            )
          else
            ...r.payments.map(_buildPaymentRow),
          const SizedBox(height: 16),
          const Divider(thickness: 1, color: _inkDivider),
          const SizedBox(height: 12),
          Text(
            widget.receiptFooter?.trim().isNotEmpty == true
                ? widget.receiptFooter!
                : 'Terima kasih atas kunjungan Anda!\nBarang yang sudah dibeli tidak dapat ditukar.',
            textAlign: TextAlign.center,
            style: const TextStyle(
              fontSize: 11,
              color: _inkSecondary,
              height: 1.4,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildMetaRow(
    String label,
    String value, {
    bool isBold = false,
    bool isAccent = false,
  }) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(label, style: const TextStyle(fontSize: 12, color: _inkSecondary)),
          const SizedBox(width: 8),
          Flexible(
            child: Text(
              value,
              textAlign: TextAlign.end,
              style: TextStyle(
                fontSize: 12,
                fontWeight: isBold ? FontWeight.bold : FontWeight.w500,
                color: isAccent ? AppColors.indigo : _inkPrimary,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildItemRow(ReceiptItemModel item) {
    final qtyStr = item.quantity % 1 == 0
        ? item.quantity.toInt().toString()
        : item.quantity.toString();
    final title = item.variantName != null && item.variantName!.isNotEmpty
        ? '${item.name} (${item.variantName})'
        : item.name;

    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Expanded(
                child: Text(
                  title,
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w600,
                    color: _inkPrimary,
                  ),
                ),
              ),
              Text(
                AppFormatters.rupiah(item.subtotalMinor),
                style: const TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                  color: _inkPrimary,
                ),
              ),
            ],
          ),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(
                '$qtyStr x ${AppFormatters.rupiah(item.unitPriceMinor)}',
                style: const TextStyle(fontSize: 11, color: _inkSecondary),
              ),
              if (item.discountMinor > 0)
                Text(
                  '-${AppFormatters.rupiah(item.discountMinor)}',
                  style: const TextStyle(fontSize: 11, color: AppColors.rose),
                ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildSummaryRow(
    String label,
    String value, {
    bool isTotal = false,
    bool isDiscount = false,
  }) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 3),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          Text(
            label,
            style: TextStyle(
              fontSize: isTotal ? 15 : 13,
              fontWeight: isTotal ? FontWeight.bold : FontWeight.w500,
              color: isTotal ? _inkPrimary : _inkSecondary,
            ),
          ),
          Text(
            value,
            style: TextStyle(
              fontSize: isTotal ? 16 : 13,
              fontWeight: isTotal ? FontWeight.bold : FontWeight.w600,
              color: isDiscount
                  ? AppColors.rose
                  : (isTotal ? AppColors.indigo : _inkPrimary),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildPaymentRow(ReceiptPaymentModel payment) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Column(
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: [
              Text(
                'Metode: ${payment.method.toUpperCase()}',
                style: const TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                  color: _inkPrimary,
                ),
              ),
              Text(
                AppFormatters.rupiah(payment.amountMinor),
                style: const TextStyle(
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                  color: _inkPrimary,
                ),
              ),
            ],
          ),
          if (payment.changeMinor > 0) ...[
            const SizedBox(height: 2),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                const Text(
                  'Kembalian',
                  style: TextStyle(fontSize: 12, color: _inkSecondary),
                ),
                Text(
                  AppFormatters.rupiah(payment.changeMinor),
                  style: const TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.bold,
                    color: AppColors.emeraldDark,
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildBottomActions() {
    if (_receipt == null) return const SizedBox.shrink();

    return Container(
      padding: const EdgeInsets.all(16),
      decoration: const BoxDecoration(
        color: AppColors.surface,
        border: Border(top: BorderSide(color: AppColors.border)),
      ),
      child: Row(
        children: [
          Expanded(
            child: OutlinedButton.icon(
              onPressed: () => Navigator.pop(context),
              icon: const Icon(Icons.arrow_back),
              label: const Text('Tutup'),
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: ElevatedButton.icon(
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.indigo,
                foregroundColor: Colors.white,
              ),
              onPressed: _isReprinting ? null : _handleReprint,
              icon: _isReprinting
                  ? const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(
                        strokeWidth: 2,
                        color: Colors.white,
                      ),
                    )
                  : const Icon(Icons.print),
              label: const Text('Cetak Ulang'),
            ),
          ),
          if (widget.whatsAppService != null) ...[
            const SizedBox(width: 12),
            Expanded(
              child: ElevatedButton.icon(
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.emeraldDark,
                  foregroundColor: Colors.white,
                ),
                onPressed: _isSendingWhatsApp ? null : _handleSendWhatsApp,
                icon: _isSendingWhatsApp
                    ? const SizedBox(
                        width: 16,
                        height: 16,
                        child: CircularProgressIndicator(
                          strokeWidth: 2,
                          color: Colors.white,
                        ),
                      )
                    : const Icon(Icons.send_to_mobile),
                label: const Text('WhatsApp'),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
