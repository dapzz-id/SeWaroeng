import 'package:flutter/material.dart';
import '../../core/tenant/outlet_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';

class OutletManagementScreen extends StatefulWidget {
  final TenantService tenantService;

  const OutletManagementScreen({super.key, required this.tenantService});

  @override
  State<OutletManagementScreen> createState() => _OutletManagementScreenState();
}

class _OutletManagementScreenState extends State<OutletManagementScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final tenantId = widget.tenantService.activeTenant?.id;
      if (tenantId != null && tenantId.isNotEmpty) {
        widget.tenantService.fetchOutlets(tenantId);
      }
    });
  }

  static const List<String> _weekdayKeys = [
    'monday',
    'tuesday',
    'wednesday',
    'thursday',
    'friday',
    'saturday',
    'sunday',
  ];

  static const Map<String, String> _weekdayLabels = {
    'monday': 'Senin',
    'tuesday': 'Selasa',
    'wednesday': 'Rabu',
    'thursday': 'Kamis',
    'friday': 'Jumat',
    'saturday': 'Sabtu',
    'sunday': 'Minggu',
  };

  Widget _buildTodayHoursRow(Map<String, dynamic>? operatingHours) {
    final dayKey = _weekdayKeys[(DateTime.now().weekday - 1).clamp(0, 6)];
    final dayLabel = _weekdayLabels[dayKey] ?? 'Hari Ini';
    final dayData = operatingHours?[dayKey];
    String summaryText = 'Jam Buka ($dayLabel): Belum diatur (klik Edit)';
    Color summaryColor = AppColors.textSecondary;

    if (dayData is Map) {
      final isClosed = dayData['closed'] == true;
      if (isClosed) {
        summaryText = 'Jam Buka ($dayLabel): Tutup / Libur';
        summaryColor = AppColors.rose;
      } else {
        final open = dayData['open']?.toString() ?? '08:00';
        final close = dayData['close']?.toString() ?? '22:00';
        summaryText = 'Jam Buka ($dayLabel): $open - $close';
        summaryColor = AppColors.emerald;
      }
    }

    return Row(
      children: [
        Icon(Icons.schedule_rounded, color: summaryColor, size: 18),
        const SizedBox(width: 6),
        Expanded(
          child: Text(
            summaryText,
            style: TextStyle(
              color: summaryColor,
              fontSize: 13.5,
              fontWeight: FontWeight.w600,
            ),
          ),
        ),
      ],
    );
  }

  void _openOutletForm([OutletModel? outlet]) {
    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: AppColors.surface,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(24)),
      ),
      builder: (_) =>
          _OutletFormSheet(tenantService: widget.tenantService, outlet: outlet),
    );
  }

  Future<void> _toggleStatus(OutletModel outlet) async {
    final newStatus = outlet.isActive ? 'inactive' : 'active';
    final success = await widget.tenantService.toggleOutletStatus(
      outletId: outlet.id,
      status: newStatus,
    );
    if (success && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            newStatus == 'active'
                ? 'Outlet "${outlet.name}" berhasil diaktifkan.'
                : 'Outlet "${outlet.name}" telah dinonaktifkan.',
          ),
          backgroundColor:
              newStatus == 'active' ? AppColors.emerald : AppColors.amber,
        ),
      );
    }
  }

  Future<void> _selectActiveOutlet(OutletModel outlet) async {
    if (!outlet.isActive) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text(
            'Outlet nonaktif tidak dapat dijadikan outlet operasional.',
          ),
          backgroundColor: AppColors.rose,
        ),
      );
      return;
    }

    final success = await widget.tenantService.setActiveOutlet(outlet);
    if (success && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text('Outlet aktif diubah ke "${outlet.name}".'),
          backgroundColor: AppColors.emerald,
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        title: const Text(
          'Kelola Outlet',
          style: TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
        foregroundColor: AppColors.textPrimary,
        elevation: 0,
        actions: [
          IconButton(
            key: const Key('refresh_outlets_button'),
            icon: const Icon(Icons.refresh_rounded, color: AppColors.emerald),
            tooltip: 'Segarkan',
            onPressed: () {
              final tenantId = widget.tenantService.activeTenant?.id;
              if (tenantId != null) {
                widget.tenantService.fetchOutlets(tenantId);
              }
            },
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        key: const Key('add_outlet_fab'),
        backgroundColor: AppColors.emerald,
        foregroundColor: Colors.white,
        icon: const Icon(Icons.add_rounded),
        label: const Text(
          'Tambah Outlet',
          style: TextStyle(fontWeight: FontWeight.w800),
        ),
        onPressed: () => _openOutletForm(),
      ),
      body: SafeArea(
        child: AnimatedBuilder(
          animation: widget.tenantService,
          builder: (context, _) {
            final isLoading = widget.tenantService.isLoading;
            final errorMessage = widget.tenantService.errorMessage;
            final outlets = widget.tenantService.outlets;
            final activeOutlet = widget.tenantService.activeOutlet;

            if (isLoading && outlets.isEmpty) {
              return const AppSkeletonList(itemCount: 3);
            }

            return RefreshIndicator(
              color: AppColors.emerald,
              onRefresh: () async {
                final tenantId = widget.tenantService.activeTenant?.id;
                if (tenantId != null) {
                  await widget.tenantService.fetchOutlets(tenantId);
                }
              },
              child: ListView(
                padding: const EdgeInsets.fromLTRB(16, 16, 16, 90),
                children: [
                  if (errorMessage != null) ...[
                    Container(
                      key: const Key('outlets_error_banner'),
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
                            size: 22,
                          ),
                          const SizedBox(width: 10),
                          Expanded(
                            child: Text(
                              errorMessage,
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

                  if (outlets.isEmpty)
                    Center(
                      child: Padding(
                        padding: const EdgeInsets.symmetric(vertical: 48),
                        child: Container(
                          padding: const EdgeInsets.all(28),
                          decoration: BoxDecoration(
                            color: AppColors.surface,
                            borderRadius: BorderRadius.circular(20),
                            border: Border.all(color: AppColors.border),
                          ),
                          child: Column(
                            children: [
                              const Icon(
                                Icons.store_mall_directory_outlined,
                                size: 64,
                                color: AppColors.emerald,
                              ),
                              const SizedBox(height: 16),
                              const Text(
                                'Belum ada outlet terdaftar.',
                                style: TextStyle(
                                  color: AppColors.textPrimary,
                                  fontSize: 18,
                                  fontWeight: FontWeight.w800,
                                ),
                              ),
                              const SizedBox(height: 8),
                              const Text(
                                'Tambahkan outlet untuk mulai mengatur operasional warung / toko Anda.',
                                textAlign: TextAlign.center,
                                style: TextStyle(
                                  color: AppColors.textSecondary,
                                  fontSize: 14,
                                ),
                              ),
                              const SizedBox(height: 20),
                              ElevatedButton.icon(
                                key: const Key('empty_add_outlet_button'),
                                onPressed: () => _openOutletForm(),
                                icon: const Icon(Icons.add_rounded),
                                label: const Text('Tambah Outlet Pertama'),
                                style: ElevatedButton.styleFrom(
                                  backgroundColor: AppColors.emerald,
                                  foregroundColor: Colors.white,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    )
                  else
                    ...outlets.map((outlet) {
                      final isCurrentActive = activeOutlet?.id == outlet.id;

                      return AppFadeSlideIn(
                        child: Container(
                          key: Key('outlet_card_${outlet.id}'),
                        margin: const EdgeInsets.only(bottom: 14),
                        decoration: BoxDecoration(
                          color: AppColors.surface,
                          borderRadius: BorderRadius.circular(18),
                          border: Border.all(
                            color: isCurrentActive
                                ? AppColors.emerald
                                : AppColors.border,
                            width: isCurrentActive ? 2 : 1,
                          ),
                          boxShadow: AppCardShadows.soft,
                        ),
                        child: Padding(
                          padding: const EdgeInsets.all(18.0),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Row(
                                children: [
                                  CircleAvatar(
                                    radius: 22,
                                    backgroundColor: outlet.isActive
                                        ? AppColors.emeraldSoft
                                        : AppColors.surfaceElevated,
                                    child: Icon(
                                      Icons.storefront_rounded,
                                      color: outlet.isActive
                                          ? AppColors.emerald
                                          : AppColors.textMuted,
                                      size: 22,
                                    ),
                                  ),
                                  const SizedBox(width: 12),
                                  Expanded(
                                    child: Column(
                                      crossAxisAlignment:
                                          CrossAxisAlignment.start,
                                      children: [
                                        Row(
                                          children: [
                                            Flexible(
                                              child: Text(
                                                outlet.name,
                                                style: const TextStyle(
                                                  color: AppColors.textPrimary,
                                                  fontSize: 17,
                                                  fontWeight: FontWeight.w800,
                                                ),
                                              ),
                                            ),
                                            const SizedBox(width: 8),
                                            Container(
                                              padding:
                                                  const EdgeInsets.symmetric(
                                                    horizontal: 8,
                                                    vertical: 3,
                                                  ),
                                              decoration: BoxDecoration(
                                                color: AppColors.skySoft,
                                                borderRadius:
                                                    BorderRadius.circular(6),
                                              ),
                                              child: Text(
                                                outlet.code,
                                                style: const TextStyle(
                                                  color: AppColors.sky,
                                                  fontSize: 12,
                                                  fontWeight: FontWeight.w800,
                                                ),
                                              ),
                                            ),
                                          ],
                                        ),
                                        const SizedBox(height: 3),
                                        Text(
                                          outlet.timezone != null
                                              ? 'Zona: ${outlet.timezone}'
                                              : 'Zona: Mengikuti Bisnis',
                                          style: const TextStyle(
                                            color: AppColors.textSecondary,
                                            fontSize: 13,
                                          ),
                                        ),
                                      ],
                                    ),
                                  ),
                                  AppStatusBadge(
                                    label: outlet.isActive ? 'AKTIF' : 'NONAKTIF',
                                    color: outlet.isActive
                                        ? AppColors.emerald
                                        : AppColors.rose,
                                  ),
                                ],
                              ),

                              if (outlet.addressLine != null ||
                                  outlet.city != null) ...[
                                const SizedBox(height: 12),
                                Row(
                                  children: [
                                    const Icon(
                                      Icons.place_outlined,
                                      color: AppColors.textMuted,
                                      size: 18,
                                    ),
                                    const SizedBox(width: 6),
                                    Expanded(
                                      child: Text(
                                        [
                                              outlet.addressLine,
                                              outlet.city,
                                              outlet.province,
                                            ]
                                            .where(
                                              (e) => e != null && e.isNotEmpty,
                                            )
                                            .join(', '),
                                        style: const TextStyle(
                                          color: AppColors.textSecondary,
                                          fontSize: 14,
                                        ),
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                      ),
                                    ),
                                  ],
                                ),
                              ],

                              if (outlet.phone != null) ...[
                                const SizedBox(height: 6),
                                Row(
                                  children: [
                                    const Icon(
                                      Icons.phone_outlined,
                                      color: AppColors.textMuted,
                                      size: 18,
                                    ),
                                    const SizedBox(width: 6),
                                    Text(
                                      outlet.phone!,
                                      style: const TextStyle(
                                        color: AppColors.textSecondary,
                                        fontSize: 13.5,
                                      ),
                                    ),
                                  ],
                                ),
                              ],

                              const SizedBox(height: 6),
                              _buildTodayHoursRow(outlet.operatingHours),

                              const SizedBox(height: 14),
                              const Divider(color: AppColors.border, height: 1),
                              const SizedBox(height: 10),

                              Row(
                                mainAxisAlignment:
                                    MainAxisAlignment.spaceBetween,
                                children: [
                                  if (isCurrentActive)
                                    const Row(
                                      children: [
                                        Icon(
                                          Icons.check_circle_rounded,
                                          color: AppColors.emerald,
                                          size: 20,
                                        ),
                                        SizedBox(width: 6),
                                        Text(
                                          'Outlet Aktif Saat Ini',
                                          style: TextStyle(
                                            color: AppColors.emerald,
                                            fontSize: 13.5,
                                            fontWeight: FontWeight.w800,
                                          ),
                                        ),
                                      ],
                                    )
                                  else
                                    TextButton.icon(
                                      key: Key(
                                        'select_active_outlet_${outlet.id}',
                                      ),
                                      onPressed: outlet.isActive
                                          ? () => _selectActiveOutlet(outlet)
                                          : null,
                                      icon: const Icon(
                                        Icons.radio_button_unchecked_rounded,
                                        size: 18,
                                      ),
                                      label: const Text('Pilih Sebagai Aktif'),
                                      style: TextButton.styleFrom(
                                        foregroundColor: AppColors.emerald,
                                      ),
                                    ),
                                  Row(
                                    children: [
                                      IconButton(
                                        key: Key('toggle_status_${outlet.id}'),
                                        tooltip: outlet.isActive
                                            ? 'Nonaktifkan'
                                            : 'Aktifkan',
                                        icon: Icon(
                                          outlet.isActive
                                              ? Icons.power_settings_new_rounded
                                              : Icons.play_arrow_rounded,
                                          color: outlet.isActive
                                              ? AppColors.rose
                                              : AppColors.emerald,
                                          size: 22,
                                        ),
                                        onPressed: () => _toggleStatus(outlet),
                                      ),
                                      IconButton(
                                        key: Key('edit_outlet_${outlet.id}'),
                                        tooltip: 'Edit Outlet',
                                        icon: const Icon(
                                          Icons.edit_outlined,
                                          color: AppColors.textSecondary,
                                          size: 22,
                                        ),
                                        onPressed: () =>
                                            _openOutletForm(outlet),
                                      ),
                                    ],
                                  ),
                                ],
                              ),
                            ],
                          ),
                        ),
                      ),
                      );
                    }),
                ],
              ),
            );
          },
        ),
      ),
    );
  }
}

class _OutletFormSheet extends StatefulWidget {
  final TenantService tenantService;
  final OutletModel? outlet;

  const _OutletFormSheet({required this.tenantService, this.outlet});

  @override
  State<_OutletFormSheet> createState() => _OutletFormSheetState();
}

class _OutletFormSheetState extends State<_OutletFormSheet> {
  final _formKey = GlobalKey<FormState>();

  late TextEditingController _nameController;
  late TextEditingController _codeController;
  late TextEditingController _phoneController;
  late TextEditingController _addressLineController;
  late TextEditingController _cityController;
  late TextEditingController _provinceController;
  late TextEditingController _postalCodeController;
  late TextEditingController _taxRateController;
  late TextEditingController _serviceChargeController;
  late TextEditingController _printerIpController;
  late TextEditingController _printerPortController;
  late TextEditingController _receiptFooterController;

  String? _timezone;
  bool _isActive = true;
  bool _isSubmitting = false;

  final Map<String, Map<String, dynamic>> _schedule = {
    'monday': {'closed': false, 'open': '08:00', 'close': '22:00'},
    'tuesday': {'closed': false, 'open': '08:00', 'close': '22:00'},
    'wednesday': {'closed': false, 'open': '08:00', 'close': '22:00'},
    'thursday': {'closed': false, 'open': '08:00', 'close': '22:00'},
    'friday': {'closed': false, 'open': '08:00', 'close': '22:00'},
    'saturday': {'closed': false, 'open': '08:00', 'close': '22:00'},
    'sunday': {'closed': false, 'open': '08:00', 'close': '22:00'},
  };

  @override
  void initState() {
    super.initState();
    final o = widget.outlet;
    _nameController = TextEditingController(text: o?.name ?? '');
    _codeController = TextEditingController(text: o?.code ?? '');
    _phoneController = TextEditingController(text: o?.phone ?? '');
    _addressLineController = TextEditingController(text: o?.addressLine ?? '');
    _cityController = TextEditingController(text: o?.city ?? '');
    _provinceController = TextEditingController(text: o?.province ?? '');
    _postalCodeController = TextEditingController(text: o?.postalCode ?? '');
    _taxRateController = TextEditingController(
      text: o != null && o.taxRatePercent > 0 ? o.taxRatePercent.toString() : '',
    );
    _serviceChargeController = TextEditingController(
      text: o != null && o.serviceChargePercent > 0
          ? o.serviceChargePercent.toString()
          : '',
    );
    _printerIpController = TextEditingController(text: o?.printerIp ?? '');
    _printerPortController = TextEditingController(
      text: o != null ? o.printerPort.toString() : '9100',
    );
    _receiptFooterController = TextEditingController(
      text: o?.receiptFooter ?? '',
    );
    _timezone = o?.timezone;
    _isActive = o?.isActive ?? true;

    if (o?.operatingHours != null && o!.operatingHours!.isNotEmpty) {
      for (final entry in o.operatingHours!.entries) {
        if (_schedule.containsKey(entry.key)) {
          final val = entry.value;
          if (val is Map) {
            _schedule[entry.key] = {
              'closed': val['closed'] == true,
              'open': val['open']?.toString() ?? '08:00',
              'close': val['close']?.toString() ?? '22:00',
            };
          }
        }
      }
    }
  }

  @override
  void dispose() {
    _nameController.dispose();
    _codeController.dispose();
    _phoneController.dispose();
    _addressLineController.dispose();
    _cityController.dispose();
    _provinceController.dispose();
    _postalCodeController.dispose();
    _taxRateController.dispose();
    _serviceChargeController.dispose();
    _printerIpController.dispose();
    _printerPortController.dispose();
    _receiptFooterController.dispose();
    super.dispose();
  }

  Future<void> _submit() async {
    if (!_formKey.currentState!.validate()) return;

    setState(() => _isSubmitting = true);

    try {
      final payload = <String, dynamic>{
        'name': _nameController.text.trim(),
        'code': _codeController.text.trim().toUpperCase(),
        'phone': _phoneController.text.trim().isNotEmpty
            ? _phoneController.text.trim()
            : null,
        'address_line': _addressLineController.text.trim().isNotEmpty
            ? _addressLineController.text.trim()
            : null,
        'city': _cityController.text.trim().isNotEmpty
            ? _cityController.text.trim()
            : null,
        'province': _provinceController.text.trim().isNotEmpty
            ? _provinceController.text.trim()
            : null,
        'postal_code': _postalCodeController.text.trim().isNotEmpty
            ? _postalCodeController.text.trim()
            : null,
        'timezone': _timezone,
        'operating_hours': _schedule,
        'settings': {
          if (widget.outlet?.settings != null) ...widget.outlet!.settings!,
          'tax_rate_percent':
              double.tryParse(_taxRateController.text.trim()) ?? 0.0,
          'service_charge_percent':
              double.tryParse(_serviceChargeController.text.trim()) ?? 0.0,
          'printer_ip': _printerIpController.text.trim().isNotEmpty
              ? _printerIpController.text.trim()
              : null,
          'printer_port':
              int.tryParse(_printerPortController.text.trim()) ?? 9100,
          'receipt_footer': _receiptFooterController.text.trim().isNotEmpty
              ? _receiptFooterController.text.trim()
              : null,
        },
      };

      bool ok;
      if (widget.outlet == null) {
        final tenantId = widget.tenantService.activeTenant?.id;
        if (tenantId == null) {
          setState(() => _isSubmitting = false);
          return;
        }
        ok = await widget.tenantService.createOutlet(
          tenantId: tenantId,
          name: payload['name'] as String,
          code: payload['code'] as String,
          phone: payload['phone'] as String?,
          addressLine: payload['address_line'] as String?,
          city: payload['city'] as String?,
          province: payload['province'] as String?,
          postalCode: payload['postal_code'] as String?,
          timezone: payload['timezone'] as String?,
          operatingHours: payload['operating_hours'] as Map<String, dynamic>?,
          settings: payload['settings'] as Map<String, dynamic>?,
        );
      } else {
        payload['status'] = _isActive ? 'active' : 'inactive';
        ok = await widget.tenantService.updateOutlet(
          outletId: widget.outlet!.id,
          data: payload,
        );
      }

      if (ok && mounted) {
        Navigator.of(context).pop();
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(
              widget.outlet == null
                  ? 'Outlet baru berhasil ditambahkan.'
                  : 'Outlet berhasil diperbarui.',
            ),
            backgroundColor: AppColors.emerald,
          ),
        );
      }
    } finally {
      if (mounted) {
        setState(() => _isSubmitting = false);
      }
    }
  }

  TimeOfDay _parseTimeOfDay(String raw, TimeOfDay fallback) {
    final parts = raw.split(':');
    if (parts.length != 2) return fallback;
    final h = int.tryParse(parts[0]);
    final m = int.tryParse(parts[1]);
    if (h == null || m == null || h < 0 || h > 23 || m < 0 || m > 59) {
      return fallback;
    }
    return TimeOfDay(hour: h, minute: m);
  }

  String _formatTimeOfDay(TimeOfDay t) {
    final hh = t.hour.toString().padLeft(2, '0');
    final mm = t.minute.toString().padLeft(2, '0');
    return '$hh:$mm';
  }

  Future<void> _pickOperatingTime(String dayKey, String field) async {
    final dayData = _schedule[dayKey];
    if (dayData == null) return;
    final fallback = field == 'open'
        ? const TimeOfDay(hour: 8, minute: 0)
        : const TimeOfDay(hour: 22, minute: 0);
    final initial = _parseTimeOfDay(dayData[field]?.toString() ?? '', fallback);

    final picked = await showTimePicker(
      context: context,
      initialTime: initial,
      builder: (context, child) => MediaQuery(
        data: MediaQuery.of(context).copyWith(alwaysUse24HourFormat: true),
        child: child ?? const SizedBox.shrink(),
      ),
    );
    if (picked == null || !mounted) return;
    setState(() {
      dayData[field] = _formatTimeOfDay(picked);
    });
  }

  void _applyMondayHoursToAllOpenDays() {
    final monday = _schedule['monday'];
    if (monday == null) return;
    final open = monday['open']?.toString() ?? '08:00';
    final close = monday['close']?.toString() ?? '22:00';
    setState(() {
      for (final entry in _schedule.entries) {
        if (entry.value['closed'] != true) {
          entry.value['open'] = open;
          entry.value['close'] = close;
        }
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final isEdit = widget.outlet != null;

    return Padding(
      padding: EdgeInsets.only(
        bottom: MediaQuery.of(context).viewInsets.bottom,
      ),
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxHeight: MediaQuery.of(context).size.height * 0.88,
        ),
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: Form(
            key: _formKey,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              mainAxisSize: MainAxisSize.min,
              children: [
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text(
                      isEdit ? 'Edit Outlet' : 'Tambah Outlet Baru',
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontSize: 20,
                        fontWeight: FontWeight.w800,
                      ),
                    ),
                    IconButton(
                      icon: const Icon(
                        Icons.close_rounded,
                        color: AppColors.textSecondary,
                      ),
                      onPressed: () => Navigator.of(context).pop(),
                    ),
                  ],
                ),
                const Divider(color: AppColors.border),
                const SizedBox(height: 16),

                TextFormField(
                  key: const Key('outlet_form_name_input'),
                  controller: _nameController,
                  style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                  decoration: _inputDecoration('Nama Outlet *', Icons.store_rounded),
                  validator: (val) => val == null || val.trim().isEmpty
                      ? 'Nama outlet wajib diisi.'
                      : null,
                ),
                const SizedBox(height: 14),
                TextFormField(
                  key: const Key('outlet_form_code_input'),
                  controller: _codeController,
                  style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                  decoration: _inputDecoration(
                    'Kode Outlet (Contoh: PUSAT, CABANG01) *',
                    Icons.tag_rounded,
                  ),
                  validator: (val) => val == null || val.trim().isEmpty
                      ? 'Kode outlet wajib diisi.'
                      : null,
                ),
                const SizedBox(height: 14),

                TextFormField(
                  key: const Key('outlet_form_phone_input'),
                  controller: _phoneController,
                  keyboardType: TextInputType.phone,
                  style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                  decoration: _inputDecoration(
                    'Nomor Telepon Outlet',
                    Icons.phone_outlined,
                  ),
                ),
                const SizedBox(height: 14),

                TextFormField(
                  key: const Key('outlet_form_address_input'),
                  controller: _addressLineController,
                  style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                  decoration: _inputDecoration('Alamat Lengkap', Icons.place_outlined),
                ),
                const SizedBox(height: 14),
                Row(
                  children: [
                    Expanded(
                      child: TextFormField(
                        key: const Key('outlet_form_city_input'),
                        controller: _cityController,
                        style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                        decoration: _inputDecoration(
                          'Kota',
                          Icons.location_city_outlined,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: TextFormField(
                        key: const Key('outlet_form_province_input'),
                        controller: _provinceController,
                        style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                        decoration: _inputDecoration('Provinsi', Icons.map_outlined),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 14),

                DropdownButtonFormField<String?>(
                  key: const Key('outlet_form_timezone_dropdown'),
                  initialValue: _timezone,
                  isExpanded: true,
                  dropdownColor: AppColors.surface,
                  style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                  decoration: _inputDecoration(
                    'Zona Waktu (Opsional)',
                    Icons.access_time_rounded,
                  ),
                  items: const [
                    DropdownMenuItem(
                      value: null,
                      child: Text('Mengikuti Bisnis (Default)'),
                    ),
                    DropdownMenuItem(
                      value: 'Asia/Jakarta',
                      child: Text('WIB (Asia/Jakarta)'),
                    ),
                    DropdownMenuItem(
                      value: 'Asia/Makassar',
                      child: Text('WITA (Asia/Makassar)'),
                    ),
                    DropdownMenuItem(
                      value: 'Asia/Jayapura',
                      child: Text('WIT (Asia/Jayapura)'),
                    ),
                  ],
                  onChanged: (val) => setState(() => _timezone = val),
                ),
                const SizedBox(height: 22),

                const Text(
                  'Pengaturan Pajak PB1, Service & Printer Thermal',
                  style: TextStyle(
                    color: AppColors.emerald,
                    fontSize: 15,
                    fontWeight: FontWeight.w800,
                  ),
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(
                      child: TextFormField(
                        key: const Key('outlet_form_tax_input'),
                        controller: _taxRateController,
                        keyboardType: const TextInputType.numberWithOptions(
                          decimal: true,
                        ),
                        style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                        decoration: _inputDecoration(
                          'PB1 Pajak (%)',
                          Icons.percent_rounded,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: TextFormField(
                        key: const Key('outlet_form_service_charge_input'),
                        controller: _serviceChargeController,
                        keyboardType: const TextInputType.numberWithOptions(
                          decimal: true,
                        ),
                        style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                        decoration: _inputDecoration(
                          'Service Charge (%)',
                          Icons.room_service_outlined,
                        ),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    Expanded(
                      flex: 2,
                      child: TextFormField(
                        key: const Key('outlet_form_printer_ip_input'),
                        controller: _printerIpController,
                        style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                        decoration: _inputDecoration(
                          'IP Thermal Printer (LAN)',
                          Icons.print_outlined,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: TextFormField(
                        key: const Key('outlet_form_printer_port_input'),
                        controller: _printerPortController,
                        keyboardType: TextInputType.number,
                        style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                        decoration: _inputDecoration('Port', Icons.numbers),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                TextFormField(
                  key: const Key('outlet_form_receipt_footer_input'),
                  controller: _receiptFooterController,
                  maxLines: 2,
                  style: const TextStyle(color: AppColors.textPrimary, fontSize: 15.5),
                  decoration: _inputDecoration(
                    'Footer Struk Kasir (Opsional)',
                    Icons.receipt_long_outlined,
                  ),
                ),
                const SizedBox(height: 22),

                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    const Text(
                      'Jam Operasional Mingguan',
                      style: TextStyle(
                        color: AppColors.emerald,
                        fontSize: 15,
                        fontWeight: FontWeight.w800,
                      ),
                    ),
                    TextButton.icon(
                      key: const Key('outlet_hours_apply_all_button'),
                      onPressed: _applyMondayHoursToAllOpenDays,
                      icon: const Icon(Icons.copy_all_rounded, size: 16),
                      label: const Text(
                        'Samakan Senin',
                        style: TextStyle(fontSize: 12.5),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 6),
                Container(
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: AppColors.surfaceElevated,
                    borderRadius: BorderRadius.circular(14),
                    border: Border.all(color: AppColors.border),
                  ),
                  child: Column(
                    children: _schedule.entries.map((entry) {
                      final dayKey = entry.key;
                      final dayData = entry.value;
                      final isClosed = dayData['closed'] == true;

                      final dayLabels = {
                        'monday': 'Senin',
                        'tuesday': 'Selasa',
                        'wednesday': 'Rabu',
                        'thursday': 'Kamis',
                        'friday': 'Jumat',
                        'saturday': 'Sabtu',
                        'sunday': 'Minggu',
                      };

                      return Padding(
                        padding: const EdgeInsets.symmetric(vertical: 4.0),
                        child: Row(
                          children: [
                            SizedBox(
                              width: 68,
                              child: Text(
                                dayLabels[dayKey] ?? dayKey,
                                style: const TextStyle(
                                  color: AppColors.textPrimary,
                                  fontSize: 14,
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                            ),
                            Checkbox(
                              value: isClosed,
                              activeColor: AppColors.rose,
                              onChanged: (val) {
                                setState(() {
                                  dayData['closed'] = val ?? false;
                                });
                              },
                            ),
                            const Text(
                              'Tutup',
                              style: TextStyle(
                                color: AppColors.textSecondary,
                                fontSize: 13,
                              ),
                            ),
                            const Spacer(),
                            if (!isClosed)
                              Row(
                                mainAxisSize: MainAxisSize.min,
                                children: [
                                  OutlinedButton(
                                    key: Key('outlet_open_time_$dayKey'),
                                    onPressed: () =>
                                        _pickOperatingTime(dayKey, 'open'),
                                    style: OutlinedButton.styleFrom(
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 10,
                                        vertical: 6,
                                      ),
                                      minimumSize: Size.zero,
                                      tapTargetSize:
                                          MaterialTapTargetSize.shrinkWrap,
                                      side: const BorderSide(
                                        color: AppColors.emerald,
                                      ),
                                    ),
                                    child: Text(
                                      dayData['open']?.toString() ?? '08:00',
                                      style: const TextStyle(
                                        color: AppColors.emerald,
                                        fontSize: 13,
                                        fontWeight: FontWeight.w700,
                                      ),
                                    ),
                                  ),
                                  const Padding(
                                    padding: EdgeInsets.symmetric(
                                      horizontal: 4,
                                    ),
                                    child: Text(
                                      '-',
                                      style: TextStyle(
                                        color: AppColors.textSecondary,
                                        fontWeight: FontWeight.w700,
                                      ),
                                    ),
                                  ),
                                  OutlinedButton(
                                    key: Key('outlet_close_time_$dayKey'),
                                    onPressed: () =>
                                        _pickOperatingTime(dayKey, 'close'),
                                    style: OutlinedButton.styleFrom(
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 10,
                                        vertical: 6,
                                      ),
                                      minimumSize: Size.zero,
                                      tapTargetSize:
                                          MaterialTapTargetSize.shrinkWrap,
                                      side: const BorderSide(
                                        color: AppColors.emerald,
                                      ),
                                    ),
                                    child: Text(
                                      dayData['close']?.toString() ?? '22:00',
                                      style: const TextStyle(
                                        color: AppColors.emerald,
                                        fontSize: 13,
                                        fontWeight: FontWeight.w700,
                                      ),
                                    ),
                                  ),
                                ],
                              )
                            else
                              const Text(
                                'Libur',
                                style: TextStyle(
                                  color: AppColors.rose,
                                  fontSize: 13.5,
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                          ],
                        ),
                      );
                    }).toList(),
                  ),
                ),
                const SizedBox(height: 24),

                SizedBox(
                  height: 54,
                  child: ElevatedButton(
                    key: const Key('outlet_form_submit_button'),
                    onPressed: _isSubmitting ? null : _submit,
                    style: ElevatedButton.styleFrom(
                      backgroundColor: AppColors.emerald,
                      foregroundColor: Colors.white,
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(14),
                      ),
                    ),
                    child: _isSubmitting
                        ? const SizedBox(
                            height: 22,
                            width: 22,
                            child: CircularProgressIndicator(
                              strokeWidth: 2.5,
                              valueColor: AlwaysStoppedAnimation<Color>(
                                Colors.white,
                              ),
                            ),
                          )
                        : Text(
                            isEdit ? 'Perbarui Outlet' : 'Simpan Outlet',
                            style: const TextStyle(
                              fontSize: 16.5,
                              fontWeight: FontWeight.w800,
                            ),
                          ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  InputDecoration _inputDecoration(String label, IconData icon) {
    return InputDecoration(
      labelText: label,
      labelStyle: const TextStyle(
        color: AppColors.textSecondary,
        fontSize: 14.5,
        fontWeight: FontWeight.w600,
      ),
      prefixIcon: Icon(icon, color: AppColors.emerald, size: 21),
      filled: true,
      fillColor: AppColors.surfaceElevated,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(14),
        borderSide: const BorderSide(color: AppColors.borderStrong, width: 1.5),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(14),
        borderSide: const BorderSide(color: AppColors.borderStrong, width: 1.5),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(14),
        borderSide: const BorderSide(color: AppColors.emerald, width: 2),
      ),
    );
  }
}
