import 'package:flutter/material.dart';

import '../../core/order/order_models.dart';
import '../../core/order/order_service.dart';
import '../../core/receipt/receipt_service.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import '../common/app_workspace_shell.dart';
import '../pos/receipt_screen.dart';

/// Kitchen Display System (KDS) & Table Order Management board synced
/// with backend `submitted -> accepted -> preparing -> ready -> served -> converted` lifecycle.
class OrderManagementScreen extends StatefulWidget {
  final OrderService orderService;
  final TenantService tenantService;
  final void Function(String saleId)? onOpenConvertedSale;

  const OrderManagementScreen({
    super.key,
    required this.orderService,
    required this.tenantService,
    this.onOpenConvertedSale,
  });

  @override
  State<OrderManagementScreen> createState() => _OrderManagementScreenState();
}

class _OrderManagementScreenState extends State<OrderManagementScreen> {
  static const _statusOptions = [
    (null, 'Semua Status'),
    ('submitted', 'Pesanan Masuk'),
    ('accepted', 'Diterima'),
    ('preparing', 'Sedang Dimasak'),
    ('ready', 'Siap Disajikan'),
    ('served', 'Sudah Diantar'),
    ('converted', 'Masuk Kasir'),
    ('completed', 'Selesai Diambil'),
    ('cancelled', 'Dibatalkan'),
  ];

  String? _selectedOutletId;
  String? _selectedStatus;

  @override
  void initState() {
    super.initState();
    widget.orderService.addListener(_onServiceChanged);
    _selectedOutletId =
        widget.tenantService.activeOutlet?.id ??
        (widget.tenantService.outlets.isNotEmpty
            ? widget.tenantService.outlets.first.id
            : null);
    _loadOrders();
  }

  @override
  void dispose() {
    widget.orderService.removeListener(_onServiceChanged);
    super.dispose();
  }

  void _onServiceChanged() {
    if (mounted) setState(() {});
  }

  void _loadOrders() {
    if (_selectedOutletId != null) {
      widget.orderService.fetchOrders(
        outletId: _selectedOutletId,
        status: _selectedStatus,
      );
    }
  }

  (String label, Color color) _statusBadge(String status) {
    return switch (status) {
      'submitted' => ('Pesanan Masuk', AppColors.amber),
      'accepted' => ('Diterima', AppColors.sky),
      'preparing' => ('Sedang Dimasak', AppColors.indigo),
      'ready' => ('Siap Disajikan', AppColors.emerald),
      'served' => ('Sudah Diantar', AppColors.teal),
      'converted' => ('Masuk Kasir', AppColors.violet),
      'completed' => ('Selesai Diambil', AppColors.emeraldDark),
      'cancelled' => ('Dibatalkan', AppColors.rose),
      _ => (status, AppColors.textMuted),
    };
  }

  ({String label, Color color})? _computeSlaBadge(String? createdAt) {
    if (createdAt == null || createdAt.isEmpty) return null;
    final parsed = DateTime.tryParse(createdAt);
    if (parsed == null) return null;
    final mins = DateTime.now().difference(parsed.toLocal()).inMinutes;
    if (mins < 0) return null;
    final color = mins >= 20
        ? AppColors.rose
        : (mins >= 10 ? AppColors.amber : AppColors.emerald);
    return (label: '${mins}m tunggu', color: color);
  }

  Future<void> _updateStatus(OrderModel order, String newStatus) async {
    final ok = await widget.orderService.updateOrderStatus(
      order.id,
      newStatus,
      outletId: _selectedOutletId,
    );
    if (!mounted) return;
    if (!ok) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            widget.orderService.errorMessage ?? 'Gagal memperbarui status.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
    }
  }

  Future<void> _convertAndOpen(OrderModel order) async {
    final outletId = _selectedOutletId ?? order.outletId;
    final saleId = await widget.orderService.convertToSaleAndReturnId(
      outletId: outletId,
      orderIds: [order.id],
    );
    if (!mounted) return;
    if (saleId != null) {
      if (widget.onOpenConvertedSale != null) {
        widget.onOpenConvertedSale!(saleId);
      } else {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              'Pesanan ${order.orderNumber} berhasil dikonversi ke Kasir (Sale $saleId).',
            ),
            backgroundColor: AppColors.emeraldDark,
          ),
        );
      }
    } else {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            widget.orderService.errorMessage ??
                'Gagal mengonversi pesanan ke POS.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final outlets = widget.tenantService.outlets;
    final orders = widget.orderService.orders;
    final activeCount = orders
        .where(
          (o) =>
              o.status == 'submitted' ||
              o.status == 'accepted' ||
              o.status == 'preparing' ||
              o.status == 'ready',
        )
        .length;

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        automaticallyImplyLeading:
            AppWorkspaceShellScope.maybeOf(context) == null,
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text('Kitchen & Order Board (KDS)'),
            Text(
              '$activeCount pesanan aktif perlu diproses',
              style: const TextStyle(
                fontSize: 11,
                color: AppColors.textSecondary,
              ),
            ),
          ],
        ),
        actions: [
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: ElevatedButton.icon(
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.primary,
                foregroundColor: Colors.white,
                visualDensity: VisualDensity.compact,
              ),
              onPressed: () => _showPickupScannerDialog(),
              icon: const Icon(Icons.qr_code_scanner, size: 17),
              label: const Text('Scan QR Ambil'),
            ),
          ),
          IconButton(
            icon: const Icon(Icons.refresh),
            tooltip: 'Muat Ulang',
            onPressed: _loadOrders,
          ),
        ],
      ),
      body: Column(
        children: [
          Container(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
            decoration: const BoxDecoration(
              color: AppColors.surface,
              border: Border(bottom: BorderSide(color: AppColors.border)),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (outlets.isNotEmpty) ...[
                  DropdownButtonFormField<String>(
                    initialValue: _selectedOutletId,
                    dropdownColor: AppColors.surfaceElevated,
                    decoration: const InputDecoration(
                      labelText: 'Outlet',
                      isDense: true,
                    ),
                    items: outlets
                        .map(
                          (o) => DropdownMenuItem(
                            value: o.id,
                            child: Text(o.name),
                          ),
                        )
                        .toList(),
                    onChanged: (val) {
                      setState(() => _selectedOutletId = val);
                      _loadOrders();
                    },
                  ),
                  const SizedBox(height: 10),
                ],
                SizedBox(
                  height: 36,
                  child: ListView(
                    scrollDirection: Axis.horizontal,
                    children: _statusOptions.map((opt) {
                      final (code, label) = opt;
                      return Padding(
                        padding: const EdgeInsets.only(right: 8),
                        child: ChoiceChip(
                          label: Text(label),
                          selected: _selectedStatus == code,
                          onSelected: (_) {
                            setState(() => _selectedStatus = code);
                            _loadOrders();
                          },
                        ),
                      );
                    }).toList(),
                  ),
                ),
              ],
            ),
          ),
          Expanded(
            child: widget.orderService.isLoading && orders.isEmpty
                ? const AppSkeletonList(itemCount: 4)
                : widget.orderService.errorMessage != null && orders.isEmpty
                ? Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          widget.orderService.errorMessage!,
                          style: const TextStyle(color: AppColors.rose),
                        ),
                        const SizedBox(height: 12),
                        ElevatedButton(
                          onPressed: _loadOrders,
                          child: const Text('Coba Lagi'),
                        ),
                      ],
                    ),
                  )
                : orders.isEmpty
                ? const Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(
                          Icons.kitchen,
                          size: 54,
                          color: AppColors.textMuted,
                        ),
                        SizedBox(height: 10),
                        Text(
                          'Belum ada pesanan masuk pada antrean ini.',
                          style: TextStyle(color: AppColors.textSecondary),
                        ),
                      ],
                    ),
                  )
                : LayoutBuilder(
                    builder: (context, constraints) {
                      if (constraints.maxWidth >= 760) {
                        return GridView.builder(
                          padding: const EdgeInsets.all(16),
                          gridDelegate:
                              const SliverGridDelegateWithMaxCrossAxisExtent(
                                maxCrossAxisExtent: 420,
                                mainAxisSpacing: 14,
                                crossAxisSpacing: 14,
                                mainAxisExtent: 340,
                              ),
                          itemCount: orders.length,
                          itemBuilder: (_, i) => _buildTicketCard(orders[i]),
                        );
                      }
                      return ListView.separated(
                        padding: const EdgeInsets.all(16),
                        itemCount: orders.length,
                        separatorBuilder: (_, _) => const SizedBox(height: 12),
                        itemBuilder: (_, i) => _buildTicketCard(orders[i]),
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }

  Widget _buildTicketCard(OrderModel order) {
    final (statusLabel, statusColor) = _statusBadge(order.status);
    final isClosed = order.status == 'converted' || order.status == 'cancelled';
    final sla = isClosed ? null : _computeSlaBadge(order.createdAt);

    return Container(
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(18),
        border: Border.all(
          color: statusColor.withValues(alpha: 0.45),
          width: 1.5,
        ),
        boxShadow: AppCardShadows.soft,
      ),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        '#${order.orderNumber}',
                        style: const TextStyle(
                          fontSize: 16,
                          fontWeight: FontWeight.w800,
                          color: AppColors.textPrimary,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '${order.tableName != null ? 'Meja ${order.tableName}' : 'Takeaway / Non-Meja'}'
                        ' • ${order.isQrisOrder ? (order.isPaymentSettled ? 'QRIS • Terverifikasi' : 'QRIS • Belum Terverifikasi') : 'COD'}'
                        '${order.pickupCode != null ? ' • ${order.pickupCode}' : ''}',
                        style: const TextStyle(
                          fontSize: 12,
                          color: AppColors.textSecondary,
                        ),
                      ),
                    ],
                  ),
                ),
                Column(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    AppStatusBadge(label: statusLabel, color: statusColor),
                    if (sla != null) ...[
                      const SizedBox(height: 4),
                      AppStatusBadge(
                        label: sla.label,
                        color: sla.color,
                        icon: Icons.schedule,
                      ),
                    ],
                  ],
                ),
              ],
            ),
            const Divider(height: 18),
            Expanded(
              child: ListView(
                shrinkWrap: true,
                children: order.items.map((item) {
                  final qty = item.quantity % 1 == 0
                      ? item.quantity.toInt().toString()
                      : item.quantity.toString();
                  return Padding(
                    padding: const EdgeInsets.only(bottom: 6),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            Expanded(
                              child: Text(
                                '${qty}x ${item.productName}${item.variantName != null ? ' (${item.variantName})' : ''}',
                                style: const TextStyle(
                                  fontWeight: FontWeight.w600,
                                  color: AppColors.textPrimary,
                                  fontSize: 13,
                                ),
                              ),
                            ),
                            Text(
                              AppFormatters.rupiah(item.subtotalMinor),
                              style: const TextStyle(
                                fontSize: 12,
                                color: AppColors.textSecondary,
                              ),
                            ),
                          ],
                        ),
                        if (item.modifierLabels.isNotEmpty)
                          Text(
                            '   + ${item.modifierLabels.join(', ')}',
                            style: const TextStyle(
                              fontSize: 11,
                              color: AppColors.amber,
                            ),
                          ),
                        if (item.notes != null && item.notes!.isNotEmpty)
                          Text(
                            '   Note: ${item.notes}',
                            style: const TextStyle(
                              fontSize: 11,
                              fontStyle: FontStyle.italic,
                              color: AppColors.sky,
                            ),
                          ),
                      ],
                    ),
                  );
                }).toList(),
              ),
            ),
            if (order.customerNotes != null && order.customerNotes!.isNotEmpty)
              Container(
                margin: const EdgeInsets.only(bottom: 8),
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
                decoration: BoxDecoration(
                  color: AppColors.canvas,
                  borderRadius: BorderRadius.circular(8),
                ),
                child: Text(
                  'Catatan Tamu: ${order.customerNotes}',
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 11,
                    color: AppColors.textSecondary,
                  ),
                ),
              ),
            const Divider(height: 12),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                const Text(
                  'Estimasi Bill',
                  style: TextStyle(
                    fontSize: 12,
                    color: AppColors.textSecondary,
                  ),
                ),
                Text(
                  AppFormatters.rupiah(order.totalMinor),
                  style: const TextStyle(
                    fontSize: 15,
                    fontWeight: FontWeight.w800,
                    color: AppColors.emerald,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 10),
            _buildOrderActions(order),
          ],
        ),
      ),
    );
  }

  Widget _buildOrderActions(OrderModel order) {
    final busy = widget.orderService.isLoading;
    final canConvert =
        order.status == 'accepted' ||
        order.status == 'preparing' ||
        order.status == 'ready' ||
        order.status == 'served';

    return Wrap(
      spacing: 8,
      runSpacing: 8,
      children: [
        if (order.status == 'submitted') ...[
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.emeraldDark,
              foregroundColor: Colors.white,
            ),
            onPressed: busy ? null : () => _updateStatus(order, 'accepted'),
            icon: const Icon(Icons.check, size: 16),
            label: const Text('Terima'),
          ),
          OutlinedButton(
            style: OutlinedButton.styleFrom(foregroundColor: AppColors.rose),
            onPressed: busy ? null : () => _updateStatus(order, 'cancelled'),
            child: const Text('Tolak'),
          ),
        ] else if (order.status == 'accepted')
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.indigo,
              foregroundColor: Colors.white,
            ),
            onPressed: busy ? null : () => _updateStatus(order, 'preparing'),
            icon: const Icon(Icons.soup_kitchen, size: 16),
            label: const Text('Mulai Masak'),
          )
        else if (order.status == 'preparing')
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.emerald,
              foregroundColor: Colors.white,
            ),
            onPressed: busy ? null : () => _updateStatus(order, 'ready'),
            icon: const Icon(Icons.notifications_active, size: 17),
            label: const Text('Siap Disajikan'),
          )
        else if (order.status == 'ready')
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.teal,
              foregroundColor: Colors.white,
            ),
            onPressed: busy ? null : () => _updateStatus(order, 'served'),
            icon: const Icon(Icons.room_service, size: 17),
            label: const Text('Sudah Diantar'),
          ),
        if (canConvert)
          ElevatedButton.icon(
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.sky,
              foregroundColor: Colors.white,
            ),
            onPressed: busy ? null : () => _convertAndOpen(order),
            icon: const Icon(Icons.point_of_sale, size: 17),
            label: const Text('Proses ke Kasir'),
          ),
        if ((order.pickupCode != null ||
                (order.isQrisUnverified && order.orderNumber.isNotEmpty)) &&
            order.status != 'completed' &&
            order.status != 'cancelled')
          OutlinedButton.icon(
            onPressed: busy
                ? null
                : () => _showPickupScannerDialog(
                    initialCode: order.pickupCode ?? order.orderNumber,
                  ),
            icon: const Icon(Icons.qr_code_scanner, size: 16),
            label: const Text('Proses Ambil'),
          ),
        if (!order.isQrisUnverified &&
            order.saleId != null &&
            order.saleId!.isNotEmpty)
          OutlinedButton.icon(
            onPressed: () => _openReceiptScreen(order.saleId!),
            icon: const Icon(Icons.receipt_long, size: 16),
            label: const Text('Cetak Struk'),
          ),
      ],
    );
  }

  void _openReceiptScreen(String saleId) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => ReceiptScreen(
          saleId: saleId,
          receiptService: ReceiptService(
            apiClient: widget.orderService.apiClient,
          ),
        ),
      ),
    );
  }

  Future<void> _showPickupScannerDialog({String? initialCode}) async {
    final codeCtrl = TextEditingController(text: initialCode ?? '');
    final cashCtrl = TextEditingController();
    OrderModel? scannedOrder;
    PickupCompletionResult? completedResult;
    String? dialogError;
    bool searching = false;
    bool submitting = false;

    Future<void> performLookup(StateSetter setModalState) async {
      final raw = codeCtrl.text.trim();
      if (raw.isEmpty) {
        setModalState(
          () => dialogError = 'Masukkan atau scan kode QR pengambilan.',
        );
        return;
      }
      setModalState(() {
        searching = true;
        dialogError = null;
        completedResult = null;
      });
      final found = await widget.orderService.lookupPickupOrder(raw);
      if (!mounted) return;
      setModalState(() {
        searching = false;
        scannedOrder = found;
        if (found == null) {
          dialogError =
              widget.orderService.errorMessage ?? 'Pesanan tidak ditemukan.';
        } else {
          cashCtrl.text = found.totalMinor.toString();
        }
      });
    }

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModalState) {
          if (initialCode != null &&
              initialCode.isNotEmpty &&
              scannedOrder == null &&
              !searching &&
              dialogError == null) {
            WidgetsBinding.instance.addPostFrameCallback((_) {
              performLookup(setModalState);
            });
          }

          return AlertDialog(
            title: const Row(
              children: [
                Icon(Icons.qr_code_scanner, color: AppColors.primary),
                SizedBox(width: 8),
                Expanded(child: Text('Scan QR Pengambilan Pelanggan')),
              ],
            ),
            content: SingleChildScrollView(
              child: SizedBox(
                width: 440,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: TextField(
                            controller: codeCtrl,
                            autofocus: true,
                            textInputAction: TextInputAction.search,
                            onSubmitted: (_) => performLookup(setModalState),
                            decoration: const InputDecoration(
                              labelText: 'Kode QR Pengambilan',
                              hintText: 'Scan barcode / ketik PKP-...',
                              prefixIcon: Icon(Icons.qr_code),
                            ),
                          ),
                        ),
                        const SizedBox(width: 8),
                        ElevatedButton(
                          onPressed: searching
                              ? null
                              : () => performLookup(setModalState),
                          child: Text(searching ? '...' : 'Cari'),
                        ),
                      ],
                    ),
                    if (dialogError != null) ...[
                      const SizedBox(height: 12),
                      Container(
                        padding: const EdgeInsets.all(10),
                        decoration: BoxDecoration(
                          color: AppColors.rose.withValues(alpha: 0.12),
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Text(
                          dialogError!,
                          style: const TextStyle(
                            color: AppColors.rose,
                            fontSize: 12.5,
                          ),
                        ),
                      ),
                    ],
                    if (completedResult != null) ...[
                      const SizedBox(height: 14),
                      Container(
                        padding: const EdgeInsets.all(14),
                        decoration: BoxDecoration(
                          color: AppColors.emerald.withValues(alpha: 0.12),
                          borderRadius: BorderRadius.circular(12),
                          border: Border.all(
                            color: AppColors.emerald.withValues(alpha: 0.4),
                          ),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            const Text(
                              'Pesanan Selesai & Masuk Laporan',
                              style: TextStyle(
                                fontWeight: FontWeight.w800,
                                color: AppColors.emeraldDark,
                                fontSize: 15,
                              ),
                            ),
                            const SizedBox(height: 4),
                            Text('Order: ${completedResult!.orderNumber}'),
                            if (completedResult!.receiptNumber != null)
                              Text(
                                'No. Struk: ${completedResult!.receiptNumber}',
                              ),
                            if (completedResult!.queueNumber != null)
                              Text('Antrean: ${completedResult!.queueNumber}'),
                            Text(
                              'Total: ${AppFormatters.rupiah(completedResult!.totalMinor)} '
                              '(${completedResult!.paymentMethod.toUpperCase()})',
                              style: const TextStyle(
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ] else if (scannedOrder != null) ...[
                      const SizedBox(height: 14),
                      Container(
                        padding: const EdgeInsets.all(14),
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
                                    '${scannedOrder!.orderNumber} • ${scannedOrder!.customerName ?? 'Pelanggan'}',
                                    style: const TextStyle(
                                      fontWeight: FontWeight.w800,
                                      fontSize: 14,
                                    ),
                                  ),
                                ),
                                AppStatusBadge(
                                  label: scannedOrder!.isQrisOrder
                                      ? (scannedOrder!.isPaymentSettled
                                            ? 'QRIS • TERVERIFIKASI'
                                            : 'QRIS • BELUM TERVERIFIKASI')
                                      : 'COD • BAYAR DI TEMPAT',
                                  color: scannedOrder!.isQrisOrder
                                      ? (scannedOrder!.isPaymentSettled
                                            ? AppColors.emerald
                                            : AppColors.amber)
                                      : AppColors.skyDark,
                                ),
                              ],
                            ),
                            const Divider(height: 14),
                            ...scannedOrder!.items.map((item) {
                              final qty = item.quantity % 1 == 0
                                  ? item.quantity.toInt().toString()
                                  : item.quantity.toString();
                              return Padding(
                                padding: const EdgeInsets.only(bottom: 6),
                                child: Row(
                                  mainAxisAlignment:
                                      MainAxisAlignment.spaceBetween,
                                  children: [
                                    Expanded(
                                      child: Text(
                                        '${qty}x ${item.productName}${item.variantName != null ? ' (${item.variantName})' : ''}',
                                        style: const TextStyle(
                                          fontWeight: FontWeight.w600,
                                        ),
                                      ),
                                    ),
                                    Text(
                                      AppFormatters.rupiah(item.subtotalMinor),
                                    ),
                                  ],
                                ),
                              );
                            }),
                            const Divider(height: 14),
                            Row(
                              mainAxisAlignment: MainAxisAlignment.spaceBetween,
                              children: [
                                const Text(
                                  'Total Tagihan',
                                  style: TextStyle(fontWeight: FontWeight.w700),
                                ),
                                Text(
                                  AppFormatters.rupiah(
                                    scannedOrder!.totalMinor,
                                  ),
                                  style: const TextStyle(
                                    fontWeight: FontWeight.w900,
                                    fontSize: 16,
                                    color: AppColors.primary,
                                  ),
                                ),
                              ],
                            ),
                            if (!scannedOrder!.isQrisOrder &&
                                scannedOrder!.status != 'completed') ...[
                              const SizedBox(height: 12),
                              TextField(
                                controller: cashCtrl,
                                keyboardType: TextInputType.number,
                                decoration: const InputDecoration(
                                  labelText: 'Uang Tunai COD Diterima (Rp)',
                                  prefixText: 'Rp ',
                                ),
                              ),
                            ],
                            if (scannedOrder!.isQrisUnverified) ...[
                              const SizedBox(height: 10),
                              Container(
                                key: const Key(
                                  'qris_unverified_warning_banner',
                                ),
                                padding: const EdgeInsets.all(10),
                                decoration: BoxDecoration(
                                  color: AppColors.amber.withValues(
                                    alpha: 0.12,
                                  ),
                                  borderRadius: BorderRadius.circular(10),
                                  border: Border.all(
                                    color: AppColors.amber.withValues(
                                      alpha: 0.45,
                                    ),
                                  ),
                                ),
                                child: Text(
                                  scannedOrder!.verificationMessage ??
                                      'Pembayaran perlu diperiksa oleh merchant. Jangan bayar ulang.',
                                  style: const TextStyle(
                                    fontSize: 12,
                                    color: AppColors.textPrimary,
                                    fontWeight: FontWeight.w500,
                                  ),
                                ),
                              ),
                            ] else if (scannedOrder!.isQrisOrder &&
                                scannedOrder!.status != 'completed') ...[
                              const SizedBox(height: 10),
                              const Text(
                                'Pembayaran QRIS telah terverifikasi secara resmi. Silakan serahkan pesanan lalu konfirmasi pengakhiran.',
                                style: TextStyle(
                                  fontSize: 12,
                                  color: AppColors.textSecondary,
                                ),
                              ),
                            ],
                          ],
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(ctx),
                child: const Text('Tutup'),
              ),
              if (completedResult != null)
                ElevatedButton.icon(
                  onPressed: () {
                    final sid = completedResult!.saleId;
                    Navigator.pop(ctx);
                    _openReceiptScreen(sid);
                  },
                  icon: const Icon(Icons.print, size: 18),
                  label: const Text('Cetak Struk'),
                )
              else if (scannedOrder != null &&
                  !scannedOrder!.isQrisUnverified &&
                  scannedOrder!.status == 'completed' &&
                  scannedOrder!.saleId != null)
                ElevatedButton.icon(
                  onPressed: () {
                    final sid = scannedOrder!.saleId!;
                    Navigator.pop(ctx);
                    _openReceiptScreen(sid);
                  },
                  icon: const Icon(Icons.print, size: 18),
                  label: const Text('Cetak Struk'),
                )
              else if (scannedOrder != null &&
                  scannedOrder!.status != 'completed' &&
                  scannedOrder!.status != 'cancelled')
                if (scannedOrder!.isQrisOrder)
                  ElevatedButton.icon(
                    style: ElevatedButton.styleFrom(
                      backgroundColor: AppColors.emerald,
                      foregroundColor: Colors.white,
                    ),
                    onPressed: (submitting || !scannedOrder!.isPaymentSettled)
                        ? null
                        : () async {
                            final confirmed = await showDialog<bool>(
                              context: ctx,
                              builder: (confirmCtx) => AlertDialog(
                                title: const Text(
                                  'Konfirmasi Pengakhiran Pesanan',
                                ),
                                content: Text(
                                  'Pesanan ${scannedOrder!.orderNumber} sudah dibayar via QRIS. Akhiri pesanan & catat ke laporan usaha?',
                                ),
                                actions: [
                                  TextButton(
                                    onPressed: () =>
                                        Navigator.pop(confirmCtx, false),
                                    child: const Text('Batal'),
                                  ),
                                  ElevatedButton(
                                    onPressed: () =>
                                        Navigator.pop(confirmCtx, true),
                                    child: const Text('Ya, Akhiri Pesanan'),
                                  ),
                                ],
                              ),
                            );
                            if (confirmed != true) return;
                            setModalState(() {
                              submitting = true;
                              dialogError = null;
                            });
                            final res = await widget.orderService
                                .completePickupOrder(
                                  scannedOrder!.id,
                                  outletId: _selectedOutletId,
                                );
                            if (!mounted) return;
                            setModalState(() {
                              submitting = false;
                              completedResult = res;
                              if (res == null) {
                                dialogError =
                                    widget.orderService.errorMessage ??
                                    'Gagal mengakhiri pesanan.';
                              }
                            });
                          },
                    icon: const Icon(Icons.check_circle_outline, size: 18),
                    label: const Text('Konfirmasi Pengakhiran'),
                  )
                else
                  ElevatedButton.icon(
                    style: ElevatedButton.styleFrom(
                      backgroundColor: AppColors.primary,
                      foregroundColor: Colors.white,
                    ),
                    onPressed: submitting
                        ? null
                        : () async {
                            final cashIn = int.tryParse(
                              cashCtrl.text.replaceAll(RegExp(r'[^0-9]'), ''),
                            );
                            setModalState(() {
                              submitting = true;
                              dialogError = null;
                            });
                            final res = await widget.orderService
                                .completePickupOrder(
                                  scannedOrder!.id,
                                  cashReceivedMinor: cashIn,
                                  outletId: _selectedOutletId,
                                );
                            if (!mounted) return;
                            setModalState(() {
                              submitting = false;
                              completedResult = res;
                              if (res == null) {
                                dialogError =
                                    widget.orderService.errorMessage ??
                                    'Gagal menyelesaikan pembayaran COD.';
                              }
                            });
                          },
                    icon: const Icon(Icons.payments_outlined, size: 18),
                    label: const Text('Selesaikan Pembayaran (COD)'),
                  ),
            ],
          );
        },
      ),
    );
  }
}
