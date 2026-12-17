import 'package:flutter/material.dart';
import '../../core/tenant/tenant_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_theme.dart';

class BusinessProfileScreen extends StatefulWidget {
  final TenantService tenantService;

  const BusinessProfileScreen({super.key, required this.tenantService});

  @override
  State<BusinessProfileScreen> createState() => _BusinessProfileScreenState();
}

class _BusinessProfileScreenState extends State<BusinessProfileScreen> {
  final _formKey = GlobalKey<FormState>();

  late TextEditingController _nameController;
  late TextEditingController _slugController;
  late TextEditingController _phoneController;
  late TextEditingController _emailController;
  late TextEditingController _descriptionController;
  late TextEditingController _addressLineController;
  late TextEditingController _cityController;
  late TextEditingController _provinceController;
  late TextEditingController _postalCodeController;
  late TextEditingController _latController;
  late TextEditingController _lngController;
  late TextEditingController _merchantQrisCtrl;
  late TextEditingController _merchantQrisLabelCtrl;

  String _businessType = 'fnb';
  String _currency = 'IDR';
  String _timezone = 'Asia/Jakarta';
  late Map<String, bool> _enabledModules;

  @override
  void initState() {
    super.initState();
    final tenant =
        widget.tenantService.activeTenant ??
        const TenantModel(id: '', name: '', slug: '');

    _nameController = TextEditingController(text: tenant.name);
    _slugController = TextEditingController(text: tenant.slug);
    _phoneController = TextEditingController(text: tenant.phone ?? '');
    _emailController = TextEditingController(text: tenant.email ?? '');
    _descriptionController = TextEditingController(
      text: tenant.description ?? '',
    );
    _addressLineController = TextEditingController(
      text: tenant.addressLine ?? '',
    );
    _cityController = TextEditingController(text: tenant.city ?? '');
    _provinceController = TextEditingController(text: tenant.province ?? '');
    _postalCodeController = TextEditingController(
      text: tenant.postalCode ?? '',
    );
    _latController = TextEditingController(
      text: tenant.latitude?.toString() ?? '',
    );
    _lngController = TextEditingController(
      text: tenant.longitude?.toString() ?? '',
    );
    _merchantQrisCtrl = TextEditingController(
      text: tenant.merchantQrisStatic,
    );
    _merchantQrisLabelCtrl = TextEditingController(
      text: tenant.merchantQrisLabel,
    );

    _businessType = tenant.businessType;
    _currency = tenant.currency;
    _timezone = tenant.timezone;
    _enabledModules = Map<String, bool>.from(tenant.enabledModules);
  }

  void _applyModulePreset(String presetBusinessType, {bool allOn = false}) {
    setState(() {
      if (allOn) {
        _enabledModules = {
          for (final f in TenantModel.configurableFeatures) f['key']!: true,
        };
      } else {
        _enabledModules = TenantModel.defaultModulesForBusinessType(
          presetBusinessType,
        );
      }
    });
  }

  @override
  void dispose() {
    _nameController.dispose();
    _slugController.dispose();
    _phoneController.dispose();
    _emailController.dispose();
    _descriptionController.dispose();
    _addressLineController.dispose();
    _cityController.dispose();
    _provinceController.dispose();
    _postalCodeController.dispose();
    _latController.dispose();
    _lngController.dispose();
    _merchantQrisCtrl.dispose();
    _merchantQrisLabelCtrl.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    if (!_formKey.currentState!.validate()) return;

    final tenant = widget.tenantService.activeTenant;
    if (tenant == null) return;

    final data = <String, dynamic>{
      'name': _nameController.text.trim(),
      'slug': _slugController.text.trim(),
      'business_type': _businessType,
      'phone': _phoneController.text.trim().isNotEmpty
          ? _phoneController.text.trim()
          : null,
      'email': _emailController.text.trim().isNotEmpty
          ? _emailController.text.trim()
          : null,
      'description': _descriptionController.text.trim().isNotEmpty
          ? _descriptionController.text.trim()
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
      'currency': _currency,
      'timezone': _timezone,
      'settings': {
        'enabled_modules': _enabledModules,
        'merchant_qris_static': _merchantQrisCtrl.text.trim(),
        'merchant_qris_label': _merchantQrisLabelCtrl.text.trim(),
      },
      if (_latController.text.isNotEmpty)
        'latitude': double.tryParse(_latController.text),
      if (_lngController.text.isNotEmpty)
        'longitude': double.tryParse(_lngController.text),
    };

    final success = await widget.tenantService.updateBusiness(
      tenantId: tenant.id,
      data: data,
    );

    if (success && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Profil bisnis berhasil diperbarui.'),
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
          'Profil Bisnis',
          style: TextStyle(
            color: AppColors.textPrimary,
            fontWeight: FontWeight.w800,
          ),
        ),
        backgroundColor: AppColors.surface,
        foregroundColor: AppColors.textPrimary,
        elevation: 0,
      ),
      body: SafeArea(
        child: AnimatedBuilder(
          animation: widget.tenantService,
          builder: (context, _) {
            final isLoading = widget.tenantService.isLoading;
            final errorMessage = widget.tenantService.errorMessage;
            final tenant = widget.tenantService.activeTenant;

            return LayoutBuilder(
              builder: (context, constraints) {
                final isDesktop = constraints.maxWidth >= 900;
                return Align(
                  alignment: Alignment.topCenter,
                  child: SingleChildScrollView(
                    padding: EdgeInsets.symmetric(
                      horizontal: isDesktop ? 28.0 : 16.0,
                      vertical: 20.0,
                    ),
                    child: ConstrainedBox(
                      constraints: BoxConstraints(
                        maxWidth: isDesktop ? 1140 : 640,
                      ),
                      child: Form(
                        key: _formKey,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                        if (errorMessage != null) ...[
                          Container(
                            key: const Key('business_profile_error_banner'),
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
                          const SizedBox(height: 18),
                        ],

                        // Status Card
                        Container(
                          padding: const EdgeInsets.all(18),
                          decoration: BoxDecoration(
                            color: AppColors.surface,
                            borderRadius: BorderRadius.circular(18),
                            border: Border.all(color: AppColors.border),
                            boxShadow: AppCardShadows.soft,
                          ),
                          child: Row(
                            mainAxisAlignment: MainAxisAlignment.spaceBetween,
                            children: [
                              Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  const Text(
                                    'Status Bisnis',
                                    style: TextStyle(
                                      color: AppColors.textSecondary,
                                      fontSize: 13,
                                      fontWeight: FontWeight.w600,
                                    ),
                                  ),
                                  const SizedBox(height: 4),
                                  Text(
                                    tenant?.status == 'active'
                                        ? 'AKTIF'
                                        : (tenant?.status == 'suspended'
                                              ? 'DITANGGUHKAN'
                                              : 'DIARSIPKAN'),
                                    key: const Key('business_status_badge'),
                                    style: TextStyle(
                                      color: tenant?.status == 'active'
                                          ? AppColors.emerald
                                          : AppColors.rose,
                                      fontSize: 18,
                                      fontWeight: FontWeight.w800,
                                    ),
                                  ),
                                ],
                              ),
                              AppStatusBadge(
                                label: tenant?.role?.toUpperCase() ?? 'OWNER',
                                color: AppColors.emerald,
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(height: 20),

                        _buildSectionCard(
                          title: 'Identitas Bisnis',
                          children: [
                            TextFormField(
                              key: const Key('profile_business_name_input'),
                              controller: _nameController,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Nama Bisnis *',
                                Icons.business_rounded,
                              ),
                              validator: (val) => val == null || val.trim().isEmpty
                                  ? 'Nama bisnis wajib diisi.'
                                  : null,
                            ),
                            const SizedBox(height: 14),
                            TextFormField(
                              key: const Key('profile_business_slug_input'),
                              controller: _slugController,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Slug / URL Bisnis *',
                                Icons.link_rounded,
                              ),
                              validator: (val) => val == null || val.trim().isEmpty
                                  ? 'Slug wajib diisi.'
                                  : null,
                            ),
                            const SizedBox(height: 14),
                            DropdownButtonFormField<String>(
                              key: const Key('profile_business_type_dropdown'),
                              initialValue: _businessType,
                              dropdownColor: AppColors.surface,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Jenis Usaha',
                                Icons.category_rounded,
                              ),
                              items: const [
                                DropdownMenuItem(
                                  value: 'fnb',
                                  child: Text('F&B (Makanan & Minuman)'),
                                ),
                                DropdownMenuItem(
                                  value: 'retail',
                                  child: Text('Retail & Toko'),
                                ),
                                DropdownMenuItem(
                                  value: 'service',
                                  child: Text('Jasa & Layanan'),
                                ),
                                DropdownMenuItem(
                                  value: 'production',
                                  child: Text('Produksi & Manufaktur'),
                                ),
                                DropdownMenuItem(
                                  value: 'online_seller',
                                  child: Text('Penjual Online'),
                                ),
                              ],
                              onChanged: (val) {
                                if (val != null) {
                                  setState(() => _businessType = val);
                                }
                              },
                            ),
                            const SizedBox(height: 14),
                            TextFormField(
                              key: const Key('profile_business_description_input'),
                              controller: _descriptionController,
                              maxLines: 3,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Deskripsi Singkat',
                                Icons.description_outlined,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 16),

                        _buildSectionCard(
                          title: 'Kontak Bisnis',
                          children: [
                            TextFormField(
                              key: const Key('profile_business_phone_input'),
                              controller: _phoneController,
                              keyboardType: TextInputType.phone,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Nomor Telepon / WhatsApp',
                                Icons.phone_outlined,
                              ),
                            ),
                            const SizedBox(height: 14),
                            TextFormField(
                              key: const Key('profile_business_email_input'),
                              controller: _emailController,
                              keyboardType: TextInputType.emailAddress,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Email Bisnis',
                                Icons.email_outlined,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 16),

                        _buildSectionCard(
                          title: 'Alamat Operasional',
                          children: [
                            TextFormField(
                              key: const Key('profile_address_line_input'),
                              controller: _addressLineController,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Alamat Lengkap',
                                Icons.place_outlined,
                              ),
                            ),
                            const SizedBox(height: 14),
                            Row(
                              children: [
                                Expanded(
                                  child: TextFormField(
                                    key: const Key('profile_city_input'),
                                    controller: _cityController,
                                    style: const TextStyle(
                                      color: AppColors.textPrimary,
                                      fontSize: 15.5,
                                    ),
                                    decoration: _inputDecoration(
                                      'Kota / Kab',
                                      Icons.location_city_outlined,
                                    ),
                                  ),
                                ),
                                const SizedBox(width: 12),
                                Expanded(
                                  child: TextFormField(
                                    key: const Key('profile_province_input'),
                                    controller: _provinceController,
                                    style: const TextStyle(
                                      color: AppColors.textPrimary,
                                      fontSize: 15.5,
                                    ),
                                    decoration: _inputDecoration(
                                      'Provinsi',
                                      Icons.map_outlined,
                                    ),
                                  ),
                                ),
                              ],
                            ),
                            const SizedBox(height: 14),
                            TextFormField(
                              key: const Key('profile_postal_code_input'),
                              controller: _postalCodeController,
                              keyboardType: TextInputType.number,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Kode Pos',
                                Icons.markunread_mailbox_outlined,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 16),

                        _buildSectionCard(
                          title: 'Lokalisasi & Zona Waktu',
                          children: [
                            DropdownButtonFormField<String>(
                              key: const Key('profile_currency_dropdown'),
                              initialValue: _currency,
                              isExpanded: true,
                              dropdownColor: AppColors.surface,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Mata Uang',
                                Icons.attach_money_rounded,
                              ),
                              items: const [
                                DropdownMenuItem(
                                  value: 'IDR',
                                  child: Text('IDR (Rupiah)'),
                                ),
                                DropdownMenuItem(
                                  value: 'USD',
                                  child: Text('USD (US Dollar)'),
                                ),
                                DropdownMenuItem(
                                  value: 'SGD',
                                  child: Text('SGD (Singapore Dollar)'),
                                ),
                              ],
                              onChanged: (val) {
                                if (val != null) setState(() => _currency = val);
                              },
                            ),
                            const SizedBox(height: 14),
                            DropdownButtonFormField<String>(
                              key: const Key('profile_timezone_dropdown'),
                              initialValue: _timezone,
                              isExpanded: true,
                              dropdownColor: AppColors.surface,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15.5,
                              ),
                              decoration: _inputDecoration(
                                'Zona Waktu',
                                Icons.access_time_rounded,
                              ),
                              items: const [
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
                              onChanged: (val) {
                                if (val != null) setState(() => _timezone = val);
                              },
                            ),
                          ],
                        ),
                        const SizedBox(height: 18),

                        _buildSectionCard(
                          title: 'Modul & Fitur Usaha',
                          children: [
                            const Text(
                              'Aktifkan fitur sesuai kebutuhan operasional usaha Anda.',
                              style: TextStyle(
                                fontSize: 12.8,
                                color: AppColors.textSecondary,
                              ),
                            ),
                            const SizedBox(height: 10),
                            Wrap(
                              spacing: 8,
                              runSpacing: 8,
                              children: [
                                ActionChip(
                                  avatar: const Icon(
                                    Icons.store_rounded,
                                    size: 16,
                                    color: AppColors.primary,
                                  ),
                                  label: const Text('Preset Toko / Bangunan'),
                                  onPressed: () => _applyModulePreset('retail'),
                                ),
                                ActionChip(
                                  avatar: const Icon(
                                    Icons.restaurant_rounded,
                                    size: 16,
                                    color: AppColors.emerald,
                                  ),
                                  label: const Text('Preset Restoran / Kafe'),
                                  onPressed: () => _applyModulePreset('fnb'),
                                ),
                                ActionChip(
                                  avatar: const Icon(
                                    Icons.done_all_rounded,
                                    size: 16,
                                    color: AppColors.textPrimary,
                                  ),
                                  label: const Text('Aktifkan Semua'),
                                  onPressed: () =>
                                      _applyModulePreset('fnb', allOn: true),
                                ),
                              ],
                            ),
                            const SizedBox(height: 12),
                            LayoutBuilder(
                              builder: (context, box) {
                                final cols = box.maxWidth >= 680 ? 2 : 1;
                                const spacing = 10.0;
                                final itemWidth =
                                    (box.maxWidth - (spacing * (cols - 1))) /
                                    cols;
                                return Wrap(
                                  spacing: spacing,
                                  runSpacing: 8,
                                  children: TenantModel.configurableFeatures.map((
                                    feature,
                                  ) {
                                    final key = feature['key']!;
                                    final enabled = _enabledModules[key] ?? true;
                                    return SizedBox(
                                      width: itemWidth,
                                      child: Material(
                                        color: enabled
                                            ? AppColors.canvas
                                            : AppColors.surface,
                                        shape: RoundedRectangleBorder(
                                          borderRadius: BorderRadius.circular(
                                            10,
                                          ),
                                          side: BorderSide(
                                            color: enabled
                                                ? AppColors.primary
                                                      .withValues(alpha: 0.3)
                                                : AppColors.border,
                                          ),
                                        ),
                                        clipBehavior: Clip.antiAlias,
                                        child: SwitchListTile.adaptive(
                                          key: Key('module_toggle_$key'),
                                          dense: true,
                                          contentPadding:
                                              const EdgeInsets.symmetric(
                                                horizontal: 12,
                                                vertical: 2,
                                              ),
                                          activeTrackColor: AppColors.primary,
                                          title: Text(
                                            feature['label']!,
                                            style: const TextStyle(
                                              fontSize: 13.5,
                                              fontWeight: FontWeight.w700,
                                              color: AppColors.textPrimary,
                                            ),
                                          ),
                                          subtitle: Text(
                                            feature['subtitle']!,
                                            style: const TextStyle(
                                              fontSize: 12,
                                              color: AppColors.textMuted,
                                            ),
                                          ),
                                          value: enabled,
                                          onChanged: (val) {
                                            setState(
                                              () => _enabledModules[key] = val,
                                            );
                                          },
                                        ),
                                      ),
                                    );
                                  }).toList(),
                                );
                              },
                            ),
                          ],
                        ),
                        const SizedBox(height: 18),

                        _buildSectionCard(
                          title: 'QRIS Statis Toko',
                          children: [
                            const Text(
                              'Digunakan untuk pembayaran QRIS pelanggan langsung ke merchant Anda.',
                              style: TextStyle(
                                fontSize: 12.5,
                                color: AppColors.textSecondary,
                              ),
                            ),
                            const SizedBox(height: 12),
                            TextFormField(
                              controller: _merchantQrisLabelCtrl,
                              decoration: _inputDecoration(
                                'Nama Merchant QRIS Toko (Opsional)',
                                Icons.store_outlined,
                              ),
                            ),
                            const SizedBox(height: 12),
                            TextFormField(
                              controller: _merchantQrisCtrl,
                              maxLines: 3,
                              style: const TextStyle(
                                fontFamily: 'monospace',
                                fontSize: 12.5,
                              ),
                              decoration: _inputDecoration(
                                'Payload QRIS Statis EMVCo (000201010211...)',
                                Icons.qr_code_2_rounded,
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 24),

                        SizedBox(
                          height: 54,
                          child: ElevatedButton(
                            key: const Key('profile_save_button'),
                            onPressed: isLoading ? null : _save,
                            style: ElevatedButton.styleFrom(
                              backgroundColor: AppColors.emerald,
                              foregroundColor: Colors.white,
                              shape: RoundedRectangleBorder(
                                borderRadius: BorderRadius.circular(14),
                              ),
                            ),
                            child: isLoading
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
                                : const Text(
                                    'Simpan Perubahan',
                                    style: TextStyle(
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
              },
            );
          },
        ),
      ),
    );
  }

  Widget _buildSectionCard({
    required String title,
    required List<Widget> children,
  }) {
    return Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(18),
        border: Border.all(color: AppColors.border),
        boxShadow: AppCardShadows.soft,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            title,
            style: const TextStyle(
              color: AppColors.emerald,
              fontSize: 15,
              fontWeight: FontWeight.w800,
            ),
          ),
          const SizedBox(height: 14),
          ...children,
        ],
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
