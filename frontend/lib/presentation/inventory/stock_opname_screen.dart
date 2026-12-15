import 'package:flutter/material.dart';
import '../../core/inventory/inventory_models.dart';
import '../../core/inventory/inventory_service.dart';
import '../../core/theme/app_theme.dart';

class StockOpnameScreen extends StatefulWidget {
  final InventoryService inventoryService;

  const StockOpnameScreen({super.key, required this.inventoryService});

  @override
  State<StockOpnameScreen> createState() => _StockOpnameScreenState();
}

class _StockOpnameScreenState extends State<StockOpnameScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      widget.inventoryService.fetchOpnames();
      if (widget.inventoryService.locations.isEmpty) {
        widget.inventoryService.fetchLocations();
      }
      if (widget.inventoryService.items.isEmpty) {
        widget.inventoryService.fetchItems();
      }
    });
  }

  void _openCreateOpnameDialog() {
    showDialog(
      context: context,
      builder: (ctx) =>
          _CreateOpnameDialog(inventoryService: widget.inventoryService),
    );
  }

  void _showApproveConfirmation(StockOpnameModel opname) {
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Setujui Stock Opname'),
        content: Text(
          'Apakah Anda yakin ingin menyetujui sesi opname ${opname.opnameNumber}?\n\n'
          'Sistem akan secara otomatis mencatat pergerakan mutasi stok untuk menyesuaikan fisik dan sistem.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(ctx).pop(),
            child: const Text('Batal'),
          ),
          ElevatedButton(
            onPressed: () async {
              Navigator.of(ctx).pop();
              final success = await widget.inventoryService.approveOpname(
                opname.id,
              );
              if (mounted) {
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(
                    content: Text(
                      success
                          ? 'Stock Opname berhasil disetujui.'
                          : (widget.inventoryService.errorMessage ??
                                'Gagal menyetujui opname.'),
                    ),
                    backgroundColor: success ? Colors.green : Colors.red,
                  ),
                );
              }
            },
            style: ElevatedButton.styleFrom(backgroundColor: Colors.green),
            child: const Text('Setujui & Perbarui Stok'),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: const Text('Stock Opname (Audit Fisik)'),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: () => widget.inventoryService.fetchOpnames(),
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        onPressed: _openCreateOpnameDialog,
        icon: const Icon(Icons.add_task),
        label: const Text('Mulai Hitung Opname'),
        backgroundColor: AppColors.primary,
        foregroundColor: Colors.white,
      ),
      body: ListenableBuilder(
        listenable: widget.inventoryService,
        builder: (context, _) {
          if (widget.inventoryService.isLoading &&
              widget.inventoryService.opnames.isEmpty) {
            return const Center(child: CircularProgressIndicator());
          }

          if (widget.inventoryService.opnames.isEmpty) {
            return Center(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Icon(
                    Icons.fact_check_outlined,
                    size: 64,
                    color: Colors.grey.shade400,
                  ),
                  const SizedBox(height: 16),
                  Text(
                    'Belum ada sesi stock opname',
                    style: theme.textTheme.titleMedium?.copyWith(
                      color: Colors.grey.shade600,
                    ),
                  ),
                  const SizedBox(height: 8),
                  const Text(
                    'Klik tombol di bawah untuk memulai penghitungan fisik.',
                  ),
                ],
              ),
            );
          }

          return ListView.builder(
            padding: const EdgeInsets.all(16),
            itemCount: widget.inventoryService.opnames.length,
            itemBuilder: (context, index) {
              final op = widget.inventoryService.opnames[index];
              final isApproved = op.isApproved;

              return Card(
                elevation: 1,
                margin: const EdgeInsets.only(bottom: 12),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Text(
                            op.opnameNumber,
                            style: const TextStyle(
                              fontWeight: FontWeight.bold,
                              fontSize: 16,
                            ),
                          ),
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 10,
                              vertical: 4,
                            ),
                            decoration: BoxDecoration(
                              color: isApproved
                                  ? Colors.green.shade50
                                  : Colors.orange.shade50,
                              borderRadius: BorderRadius.circular(16),
                              border: Border.all(
                                color: isApproved
                                    ? Colors.green.shade200
                                    : Colors.orange.shade200,
                              ),
                            ),
                            child: Text(
                              isApproved ? 'DISETUJUI' : 'DRAFT / MENUNGGU',
                              style: TextStyle(
                                fontSize: 12,
                                fontWeight: FontWeight.bold,
                                color: isApproved
                                    ? Colors.green.shade800
                                    : Colors.orange.shade900,
                              ),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 8),
                      Row(
                        children: [
                          Icon(
                            Icons.location_on_outlined,
                            size: 16,
                            color: Colors.grey.shade600,
                          ),
                          const SizedBox(width: 4),
                          Text(
                            op.locationName ?? 'Lokasi',
                            style: TextStyle(color: Colors.grey.shade700),
                          ),
                          const SizedBox(width: 16),
                          Icon(
                            Icons.calendar_today_outlined,
                            size: 16,
                            color: Colors.grey.shade600,
                          ),
                          const SizedBox(width: 4),
                          Text(
                            op.createdAt != null
                                ? '${op.createdAt!.day}/${op.createdAt!.month}/${op.createdAt!.year}'
                                : '-',
                            style: TextStyle(color: Colors.grey.shade700),
                          ),
                        ],
                      ),
                      if (op.notes != null && op.notes!.isNotEmpty) ...[
                        const SizedBox(height: 8),
                        Text(
                          'Catatan: ${op.notes}',
                          style: TextStyle(
                            fontSize: 13,
                            color: Colors.grey.shade600,
                            fontStyle: FontStyle.italic,
                          ),
                        ),
                      ],
                      if (!isApproved) ...[
                        const SizedBox(height: 12),
                        const Divider(),
                        Row(
                          mainAxisAlignment: MainAxisAlignment.end,
                          children: [
                            ElevatedButton.icon(
                              onPressed: () => _showApproveConfirmation(op),
                              icon: const Icon(
                                Icons.check_circle_outline,
                                size: 18,
                              ),
                              label: const Text('Review & Setujui Opname'),
                              style: ElevatedButton.styleFrom(
                                backgroundColor: Colors.green,
                                foregroundColor: Colors.white,
                              ),
                            ),
                          ],
                        ),
                      ],
                    ],
                  ),
                ),
              );
            },
          );
        },
      ),
    );
  }
}

class _CreateOpnameDialog extends StatefulWidget {
  final InventoryService inventoryService;

  const _CreateOpnameDialog({required this.inventoryService});

  @override
  State<_CreateOpnameDialog> createState() => _CreateOpnameDialogState();
}

class _CreateOpnameDialogState extends State<_CreateOpnameDialog> {
  late InventoryLocationModel? _selectedLocation;
  final _notesController = TextEditingController();
  final _searchController = TextEditingController();
  final Map<String, TextEditingController> _countControllers = {};
  final Map<String, TextEditingController> _bulkControllers = {};
  final Map<String, TextEditingController> _packSizeControllers = {};
  final Map<String, TextEditingController> _retailControllers = {};
  bool _useBulkRetailMode = false;
  String _searchQuery = '';
  bool _isSubmitting = false;

  @override
  void initState() {
    super.initState();
    _selectedLocation = widget.inventoryService.selectedLocation ??
        (widget.inventoryService.locations.isNotEmpty
            ? widget.inventoryService.locations.first
            : null);
    _ensureControllers();
  }

  void _ensureControllers() {
    for (final item in widget.inventoryService.items) {
      _countControllers.putIfAbsent(item.id, () => TextEditingController());
      _bulkControllers.putIfAbsent(item.id, () => TextEditingController());
      _packSizeControllers.putIfAbsent(
        item.id,
        () => TextEditingController(
          text: item.retailConversion % 1 == 0
              ? item.retailConversion.toInt().toString()
              : item.retailConversion.toString(),
        ),
      );
      _retailControllers.putIfAbsent(item.id, () => TextEditingController());
    }
  }

  @override
  void dispose() {
    _notesController.dispose();
    _searchController.dispose();
    for (final c in _countControllers.values) {
      c.dispose();
    }
    for (final c in _bulkControllers.values) {
      c.dispose();
    }
    for (final c in _packSizeControllers.values) {
      c.dispose();
    }
    for (final c in _retailControllers.values) {
      c.dispose();
    }
    super.dispose();
  }

  double? _computePhysicalQty(InventoryItemModel item) {
    if (!_useBulkRetailMode) {
      final text = _countControllers[item.id]?.text.trim() ?? '';
      if (text.isEmpty) return null;
      return double.tryParse(text);
    }
    final bulkText = _bulkControllers[item.id]?.text.trim() ?? '';
    final retailText = _retailControllers[item.id]?.text.trim() ?? '';
    if (bulkText.isEmpty && retailText.isEmpty) return null;
    final bulk = double.tryParse(bulkText.isEmpty ? '0' : bulkText) ?? 0;
    final pack =
        double.tryParse(_packSizeControllers[item.id]?.text.trim() ?? '1') ?? 1;
    final retail =
        double.tryParse(retailText.isEmpty ? '0' : retailText) ?? 0;
    return (bulk * (pack > 0 ? pack : 1)) + retail;
  }

  Future<void> _submitOpname() async {
    if (_selectedLocation == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Pilih lokasi terlebih dahulu.')),
      );
      return;
    }

    final items = <Map<String, dynamic>>[];
    for (final item in widget.inventoryService.items) {
      final parsed = _computePhysicalQty(item);
      if (parsed != null && parsed >= 0) {
        String reason = 'Penghitungan fisik berkala';
        if (_useBulkRetailMode) {
          final bulkText = _bulkControllers[item.id]?.text.trim() ?? '0';
          final packText = _packSizeControllers[item.id]?.text.trim() ?? '1';
          final retailText = _retailControllers[item.id]?.text.trim() ?? '0';
          reason =
              'Opname inti+eceran: ${bulkText.isEmpty ? '0' : bulkText} x $packText + ${retailText.isEmpty ? '0' : retailText} ${item.baseUnit}';
        }
        items.add({
          'inventory_item_id': item.id,
          'physical_quantity': parsed,
          'reason': reason,
        });
      }
    }

    if (items.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Masukkan minimal 1 jumlah fisik barang.'),
        ),
      );
      return;
    }

    setState(() => _isSubmitting = true);

    final opname = await widget.inventoryService.createOpname(
      locationId: _selectedLocation!.id,
      items: items,
      notes: _notesController.text.trim().isNotEmpty
          ? _notesController.text.trim()
          : null,
    );

    if (mounted) {
      setState(() => _isSubmitting = false);
      if (opname != null) {
        Navigator.of(context).pop();
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              'Sesi opname ${opname.opnameNumber} berhasil dibuat.',
            ),
            backgroundColor: Colors.green,
          ),
        );
      } else {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              widget.inventoryService.errorMessage ??
                  'Gagal membuat stock opname.',
            ),
            backgroundColor: Colors.red,
          ),
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    _ensureControllers();
    final filteredItems = widget.inventoryService.items.where((item) {
      if (_searchQuery.isEmpty) return true;
      final q = _searchQuery.toLowerCase();
      return item.name.toLowerCase().contains(q) ||
          (item.sku?.toLowerCase().contains(q) ?? false);
    }).toList();

    return Dialog(
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: Container(
        constraints: const BoxConstraints(maxWidth: 640, maxHeight: 680),
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                const Icon(Icons.add_task, color: AppColors.primary),
                const SizedBox(width: 12),
                const Expanded(
                  child: Text(
                    'Buat Sesi Stock Opname',
                    style: TextStyle(fontSize: 18, fontWeight: FontWeight.bold),
                  ),
                ),
                IconButton(
                  icon: const Icon(Icons.close),
                  onPressed: () => Navigator.of(context).pop(),
                ),
              ],
            ),
            const SizedBox(height: 12),
            DropdownButtonFormField<InventoryLocationModel>(
              initialValue: _selectedLocation,
              decoration: const InputDecoration(
                labelText: 'Lokasi Penghitungan',
                border: OutlineInputBorder(),
              ),
              items: widget.inventoryService.locations.map((l) {
                return DropdownMenuItem(value: l, child: Text(l.name));
              }).toList(),
              onChanged: (val) => setState(() => _selectedLocation = val),
            ),
            const SizedBox(height: 10),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: _notesController,
                    decoration: const InputDecoration(
                      labelText: 'Catatan Audit',
                      border: OutlineInputBorder(),
                      isDense: true,
                    ),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: TextField(
                    controller: _searchController,
                    onChanged: (v) => setState(() => _searchQuery = v),
                    decoration: const InputDecoration(
                      labelText: 'Cari Barang / SKU...',
                      prefixIcon: Icon(Icons.search, size: 18),
                      border: OutlineInputBorder(),
                      isDense: true,
                    ),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 10),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
              decoration: BoxDecoration(
                color: AppColors.pastelSky,
                borderRadius: BorderRadius.circular(10),
                border: Border.all(color: AppColors.pastelSkyBorder),
              ),
              child: Row(
                children: [
                  const Icon(
                    Icons.inventory_rounded,
                    size: 18,
                    color: AppColors.primary,
                  ),
                  const SizedBox(width: 8),
                  const Expanded(
                    child: Text(
                      'Mode Hitung Inti (Dus/Sak) + Eceran',
                      style: TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                        color: AppColors.textPrimary,
                      ),
                    ),
                  ),
                  Switch.adaptive(
                    value: _useBulkRetailMode,
                    activeTrackColor: AppColors.primary,
                    onChanged: (v) => setState(() => _useBulkRetailMode = v),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 12),
            const Text(
              'Input Hasil Fisik Barang:',
              style: TextStyle(fontWeight: FontWeight.bold),
            ),
            const SizedBox(height: 6),
            Expanded(
              child: filteredItems.isEmpty
                  ? const Center(
                      child: Text(
                        'Tidak ada barang yang cocok.',
                        style: TextStyle(color: AppColors.textMuted),
                      ),
                    )
                  : ListView.builder(
                      itemCount: filteredItems.length,
                      itemBuilder: (ctx, idx) {
                        final item = filteredItems[idx];
                        final sysQty = item.locationBalance?.onHand ?? item.totalOnHand;
                        final physQty = _computePhysicalQty(item);
                        final diff = physQty != null ? physQty - sysQty : null;

                        return Container(
                          margin: const EdgeInsets.only(bottom: 8),
                          padding: const EdgeInsets.all(10),
                          decoration: BoxDecoration(
                            color: AppColors.surfaceElevated,
                            borderRadius: BorderRadius.circular(10),
                            border: Border.all(color: AppColors.border),
                          ),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                children: [
                                  Expanded(
                                    child: Column(
                                      crossAxisAlignment:
                                          CrossAxisAlignment.start,
                                      children: [
                                        Text(
                                          item.name,
                                          style: const TextStyle(
                                            fontWeight: FontWeight.w700,
                                          ),
                                        ),
                                        Text(
                                          'Sistem: ${item.effectiveOnHand} ${item.baseUnit}${item.sku != null ? ' • SKU: ${item.sku}' : ''}',
                                          style: TextStyle(
                                            fontSize: 12,
                                            color: Colors.grey.shade600,
                                          ),
                                        ),
                                      ],
                                    ),
                                  ),
                                  if (diff != null)
                                    Container(
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 8,
                                        vertical: 4,
                                      ),
                                      decoration: BoxDecoration(
                                        color: diff == 0
                                            ? AppColors.pastelMint
                                            : (diff > 0
                                                ? AppColors.pastelSky
                                                : AppColors.pastelCoral),
                                        borderRadius: BorderRadius.circular(999),
                                      ),
                                      child: Text(
                                        diff == 0
                                            ? 'Sesuai'
                                            : '${diff > 0 ? '+' : ''}${diff.toStringAsFixed(2)} ${item.baseUnit}',
                                        style: TextStyle(
                                          fontSize: 11.5,
                                          fontWeight: FontWeight.w700,
                                          color: diff == 0
                                              ? AppColors.successDark
                                              : (diff > 0
                                                  ? AppColors.primary
                                                  : AppColors.roseDark),
                                        ),
                                      ),
                                    ),
                                ],
                              ),
                              const SizedBox(height: 8),
                              if (!_useBulkRetailMode)
                                TextField(
                                  controller: _countControllers[item.id],
                                  onChanged: (_) => setState(() {}),
                                  keyboardType:
                                      const TextInputType.numberWithOptions(
                                    decimal: true,
                                  ),
                                  decoration: InputDecoration(
                                    labelText: 'Jumlah Fisik (${item.baseUnit})',
                                    border: const OutlineInputBorder(),
                                    isDense: true,
                                  ),
                                )
                              else
                                Row(
                                  children: [
                                    Expanded(
                                      child: TextField(
                                        controller: _bulkControllers[item.id],
                                        onChanged: (_) => setState(() {}),
                                        keyboardType:
                                            const TextInputType.numberWithOptions(
                                          decimal: true,
                                        ),
                                        decoration: InputDecoration(
                                          labelText: 'Jml ${item.bulkUnit ?? 'Inti'}',
                                          hintText: item.bulkUnit ?? 'Dus/Sak',
                                          border: const OutlineInputBorder(),
                                          isDense: true,
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: 6),
                                    Expanded(
                                      child: TextField(
                                        controller:
                                            _packSizeControllers[item.id],
                                        onChanged: (_) => setState(() {}),
                                        keyboardType:
                                            const TextInputType.numberWithOptions(
                                          decimal: true,
                                        ),
                                        decoration: InputDecoration(
                                          labelText: 'Isi/${item.baseUnit}',
                                          border: const OutlineInputBorder(),
                                          isDense: true,
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: 6),
                                    Expanded(
                                      child: TextField(
                                        controller: _retailControllers[item.id],
                                        onChanged: (_) => setState(() {}),
                                        keyboardType:
                                            const TextInputType.numberWithOptions(
                                          decimal: true,
                                        ),
                                        decoration: InputDecoration(
                                          labelText: 'Eceran (${item.baseUnit})',
                                          border: const OutlineInputBorder(),
                                          isDense: true,
                                        ),
                                      ),
                                    ),
                                  ],
                                ),
                            ],
                          ),
                        );
                      },
                    ),
            ),
            const SizedBox(height: 16),
            ElevatedButton(
              onPressed: _isSubmitting ? null : _submitOpname,
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.primary,
                foregroundColor: Colors.white,
                padding: const EdgeInsets.symmetric(vertical: 14),
              ),
              child: _isSubmitting
                  ? const SizedBox(
                      height: 20,
                      width: 20,
                      child: CircularProgressIndicator(
                        strokeWidth: 2,
                        color: Colors.white,
                      ),
                    )
                  : const Text(
                      'Simpan Sesi Opname',
                      style: TextStyle(fontWeight: FontWeight.bold),
                    ),
            ),
          ],
        ),
      ),
    );
  }
}
