import 'dart:convert';
import 'dart:typed_data';
import 'package:flutter/material.dart';
import '../../core/tenant/tenant_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import '../../core/upload/image_picker_helper.dart';

class OnboardingScreen extends StatefulWidget {
  final TenantService tenantService;
  final VoidCallback? onSuccess;

  const OnboardingScreen({
    super.key,
    required this.tenantService,
    this.onSuccess,
  });

  @override
  State<OnboardingScreen> createState() => _OnboardingScreenState();
}

class _OnboardingScreenState extends State<OnboardingScreen> {
  final _formKey = GlobalKey<FormState>();
  final _businessNameController = TextEditingController();
  final _slugController = TextEditingController();
  final _outletNameController = TextEditingController();
  final _outletCodeController = TextEditingController(text: 'PUSAT');
  final _ownerNameController = TextEditingController();
  final _nikController = TextEditingController();
  final _nibController = TextEditingController();
  final _addressController = TextEditingController();
  final _descriptionController = TextEditingController();

  String _selectedBusinessType = TenantModel.businessTypeCatalog.first.id;
  late Map<String, bool> _enabledModules;
  final List<PickedImageData> _locationPhotos = [];
  PickedImageData? _qrisStaticPhoto;
  bool _pdpConsentAccepted = false;
  bool _isAutoSlug = true;
  String? _localValidationError;

  @override
  void initState() {
    super.initState();
    _enabledModules = TenantModel.defaultModulesForBusinessType(
      _selectedBusinessType,
    );
  }

  @override
  void dispose() {
    _businessNameController.dispose();
    _slugController.dispose();
    _outletNameController.dispose();
    _outletCodeController.dispose();
    _ownerNameController.dispose();
    _nikController.dispose();
    _nibController.dispose();
    _addressController.dispose();
    _descriptionController.dispose();
    super.dispose();
  }

  BusinessTypeSpec get _activeSpec =>
      TenantModel.businessTypeSpec(_selectedBusinessType);

  void _selectBusinessType(String typeId) {
    setState(() {
      _selectedBusinessType = typeId;
      _enabledModules = TenantModel.defaultModulesForBusinessType(typeId);
    });
  }

  void _onBusinessNameChanged(String val) {
    if (_isAutoSlug) {
      final generated = val
          .toLowerCase()
          .replaceAll(RegExp(r'[^a-z0-9\s-]'), '')
          .replaceAll(RegExp(r'\s+'), '-');
      _slugController.text = generated;
    }
    if (_outletNameController.text.isEmpty ||
        _outletNameController.text.endsWith(' - Pusat')) {
      _outletNameController.text = val.isNotEmpty ? '$val - Pusat' : '';
    }
  }

  Future<void> _pickLocationPhoto() async {
    if (_locationPhotos.length >= 2) {
      setState(() {
        _localValidationError = 'Foto lokasi usaha maksimal 2 gambar.';
      });
      return;
    }
    try {
      final picked = await ImagePickerHelper.pickImage();
      if (picked != null && mounted) {
        setState(() {
          _locationPhotos.add(picked);
          _localValidationError = null;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _localValidationError = e.toString().replaceFirst('Exception: ', '');
        });
      }
    }
  }

  Future<void> _pickQrisStaticPhoto() async {
    try {
      final picked = await ImagePickerHelper.pickImage();
      if (picked != null && mounted) {
        setState(() {
          _qrisStaticPhoto = picked;
          _localValidationError = null;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _localValidationError = e.toString().replaceFirst('Exception: ', '');
        });
      }
    }
  }

  Uint8List? _decodeDataUrlBytes(String dataUrl) {
    final idx = dataUrl.indexOf('base64,');
    if (idx < 0) return null;
    try {
      return base64Decode(dataUrl.substring(idx + 7));
    } catch (_) {
      return null;
    }
  }

  void _showPdpRightsDialog() {
    showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Row(
          children: [
            Icon(Icons.shield_outlined, color: AppColors.primary),
            SizedBox(width: 8),
            Expanded(
              child: Text('Kepatuhan UU PDP No. 27 Tahun 2022'),
            ),
          ],
        ),
        content: const SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                'SeWaroeng memproses Data Pribadi Anda berdasarkan Undang-Undang Nomor 27 Tahun 2022 tentang Pelindungan Data Pribadi (UU PDP):',
                style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13.5),
              ),
              SizedBox(height: 10),
              Text(
                '1. Tujuan Terbatas (Purpose Limitation): Nama lengkap, NIK, NIB (jika ada), alamat, dan foto lokasi usaha hanya digunakan untuk verifikasi kebenaran identitas pemilik usaha (KYC) serta pencegahan penipuan transaksi.\n\n'
                '2. Keamanan Kriptografi & Masking: NIK disimpan menggunakan enkripsi terotentikasi serta blind-index hash; tampilan normal hanya menunjukkan format tersamar (contoh: 3201********0001).\n\n'
                '3. Audit Akses Ketat: Setiap pembukaan data NIK lengkap oleh Admin Pusat untuk tinjauan verifikasi dicatat otomatis pada log audit sistem beserta waktu dan identitas petugas.\n\n'
                '4. Hak Subjek Data: Anda berhak mengajukan perbaikan, penarikan persetujuan, atau penghapusan akun setelah kewajiban verifikasi selesai.',
                style: TextStyle(fontSize: 12.8, height: 1.5),
              ),
            ],
          ),
        ),
        actions: [
          ElevatedButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Saya Mengerti'),
          ),
        ],
      ),
    );
  }

  Future<void> _submit() async {
    setState(() => _localValidationError = null);
    if (!_formKey.currentState!.validate()) return;

    if (_locationPhotos.isEmpty) {
      setState(() {
        _localValidationError =
            'Foto lokasi usaha wajib diunggah (minimal 1 gambar, maksimal 2 gambar).';
      });
      return;
    }

    if (!_pdpConsentAccepted) {
      setState(() {
        _localValidationError =
            'Harap centang persetujuan pembagian data pribadi sesuai UU PDP No. 27 Tahun 2022 sebelum mengirim.';
      });
      return;
    }

    final success = await widget.tenantService.createBusiness(
      name: _businessNameController.text,
      slug: _slugController.text.isNotEmpty ? _slugController.text : null,
      businessType: _selectedBusinessType,
      outletName: _outletNameController.text.isNotEmpty
          ? _outletNameController.text
          : null,
      outletCode: _outletCodeController.text.isNotEmpty
          ? _outletCodeController.text
          : null,
      submitForVerification: true,
      ownerFullName: _ownerNameController.text,
      nik: _nikController.text,
      nib: _nibController.text.trim().isNotEmpty ? _nibController.text.trim() : null,
      fullAddress: _addressController.text,
      description: _descriptionController.text,
      locationPhotos: _locationPhotos.map((p) => p.dataUrl).toList(),
      qrisStaticImage: _qrisStaticPhoto?.dataUrl,
      enabledModules: _enabledModules,
      pdpConsentAccepted: _pdpConsentAccepted,
    );

    if (success && mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text(
            'Pengajuan merchant berhasil dikirim! Status: Menunggu Verifikasi Admin.',
          ),
          backgroundColor: AppColors.emeraldDark,
        ),
      );
      widget.onSuccess?.call();
    }
  }

  InputDecoration _fieldDecoration({
    required String hint,
    required IconData icon,
    String? helper,
  }) {
    return InputDecoration(
      hintText: hint,
      helperText: helper,
      helperStyle: const TextStyle(color: AppColors.textMuted, fontSize: 12),
      prefixIcon: Icon(icon, color: AppColors.textPlaceholder, size: 18),
    );
  }

  Widget _fieldLabel(String text) {
    return Text(
      text,
      style: const TextStyle(
        color: AppColors.textLabel,
        fontSize: 13.2,
        fontWeight: FontWeight.w600,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        toolbarHeight: 60,
        title: const Row(
          children: [
            AppBrandMark(size: 28),
            SizedBox(width: 10),
            Text('Buat Bisnis Baru'),
          ],
        ),
      ),
      body: SafeArea(
        child: LayoutBuilder(
          builder: (context, constraints) {
            final isDesktop = constraints.maxWidth >= 860;
            return Align(
              alignment: Alignment.topCenter,
              child: SingleChildScrollView(
                padding: EdgeInsets.symmetric(
                  horizontal: isDesktop ? 32 : 16,
                  vertical: isDesktop ? 24 : 16,
                ),
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: isDesktop ? 1200 : 600,
                  ),
                  child: AppFadeSlideIn(
                    child: _buildFormPanel(isDesktop: isDesktop),
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }

  Widget _buildFormPanel({required bool isDesktop}) {
    final spec = _activeSpec;

    return AnimatedBuilder(
      animation: widget.tenantService,
      builder: (context, _) {
        final isLoading = widget.tenantService.isLoading;
        final combinedError =
            _localValidationError ?? widget.tenantService.errorMessage;

        return Material(
          color: AppColors.surface,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(14),
            side: const BorderSide(color: AppColors.border),
          ),
          clipBehavior: Clip.antiAlias,
          child: Padding(
            padding: EdgeInsets.all(isDesktop ? 28 : 20),
            child: Form(
              key: _formKey,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text(
                            'Pendaftaran Usaha Baru',
                            style: TextStyle(
                              color: AppColors.textPrimary,
                              fontSize: 18,
                              fontWeight: FontWeight.w800,
                            ),
                          ),
                          const SizedBox(height: 2),
                          const Text(
                            'Pilih tipe usaha, atur modul fitur, lalu lengkapi data verifikasi.',
                            style: TextStyle(
                              color: AppColors.textMuted,
                              fontSize: 12.8,
                            ),
                          ),
                        ],
                      ),
                    ),
                    if (isDesktop)
                      Container(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 10,
                          vertical: 6,
                        ),
                        decoration: BoxDecoration(
                          color: AppColors.pastelSky,
                          borderRadius: BorderRadius.circular(8),
                          border: Border.all(color: AppColors.pastelSkyBorder),
                        ),
                        child: const Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Icon(
                              Icons.verified_user_outlined,
                              size: 15,
                              color: AppColors.primaryDark,
                            ),
                            SizedBox(width: 6),
                            Text(
                              'Terenkripsi UU PDP 27/2022',
                              style: TextStyle(
                                fontSize: 12,
                                fontWeight: FontWeight.w600,
                                color: AppColors.primaryDark,
                              ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
                const Divider(height: 24),

                if (combinedError != null) ...[
                  Container(
                    key: const Key('onboarding_error_banner'),
                    padding: const EdgeInsets.all(12),
                    decoration: BoxDecoration(
                      color: AppColors.pastelCoral,
                      borderRadius: BorderRadius.circular(8),
                      border: Border.all(color: AppColors.pastelCoralBorder),
                    ),
                    child: Row(
                      children: [
                        const Icon(
                          Icons.error_outline_rounded,
                          color: AppColors.rose,
                          size: 18,
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            combinedError,
                            style: const TextStyle(
                              color: AppColors.roseDark,
                              fontSize: 13,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(height: 16),
                ],

                // 1. Business Type Grouping
                _fieldLabel('1. Tipe Bisnis *'),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: TenantModel.businessTypeCatalog.map((item) {
                    final selected = item.id == _selectedBusinessType;
                    return ChoiceChip(
                      key: Key('business_type_${item.id}'),
                      label: Text(item.label),
                      selected: selected,
                      onSelected: (_) => _selectBusinessType(item.id),
                    );
                  }).toList(),
                ),
                const SizedBox(height: 10),
                AnimatedSwitcher(
                  duration: const Duration(milliseconds: 220),
                  switchInCurve: Curves.easeOutCubic,
                  child: Container(
                    key: ValueKey<String>(spec.id),
                    padding: const EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: 10,
                    ),
                    decoration: BoxDecoration(
                      color: AppColors.pastelSky,
                      borderRadius: BorderRadius.circular(10),
                      border: Border.all(color: AppColors.pastelSkyBorder),
                    ),
                    child: Row(
                      children: [
                        const Icon(
                          Icons.inventory_2_outlined,
                          size: 18,
                          color: AppColors.primaryDark,
                        ),
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            '${spec.label}: ${spec.subtitle} Satuan: ${spec.recommendedUnits.join(', ')}.',
                            style: const TextStyle(
                              fontSize: 12.4,
                              color: AppColors.textSecondary,
                              height: 1.35,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                const SizedBox(height: 12),

                // 2. Adaptive Modules Preview & Customization
                ExpansionTile(
                  tilePadding: EdgeInsets.zero,
                  childrenPadding: const EdgeInsets.only(top: 6, bottom: 8),
                  title: const Text(
                    '2. Modul Fitur (Bisa Disesuaikan)',
                    style: TextStyle(
                      fontSize: 13.5,
                      fontWeight: FontWeight.w700,
                      color: AppColors.textLabel,
                    ),
                  ),
                  subtitle: Text(
                    '${_enabledModules.values.where((v) => v).length} dari ${TenantModel.configurableFeatures.length} modul aktif',
                    style: const TextStyle(fontSize: 12, color: AppColors.textMuted),
                  ),
                  children: [
                    LayoutBuilder(
                      builder: (context, box) {
                        final cols = box.maxWidth >= 680 ? 2 : 1;
                        const spacing = 10.0;
                        final itemWidth =
                            (box.maxWidth - (spacing * (cols - 1))) / cols;
                        return Wrap(
                          spacing: spacing,
                          runSpacing: 8,
                          children: TenantModel.configurableFeatures.map((feat) {
                            final key = feat['key']!;
                            final enabled = _enabledModules[key] ?? true;
                            return SizedBox(
                              width: itemWidth,
                              child: InkWell(
                                borderRadius: BorderRadius.circular(10),
                                onTap: () => setState(
                                  () => _enabledModules[key] = !enabled,
                                ),
                                child: AnimatedContainer(
                                  duration: const Duration(milliseconds: 160),
                                  curve: Curves.easeOutCubic,
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 12,
                                    vertical: 8,
                                  ),
                                  decoration: BoxDecoration(
                                    color: enabled
                                        ? AppColors.canvas
                                        : AppColors.surface,
                                    borderRadius: BorderRadius.circular(10),
                                    border: Border.all(
                                      color: enabled
                                          ? AppColors.primary.withValues(alpha: 0.35)
                                          : AppColors.border,
                                    ),
                                  ),
                                  child: Row(
                                    children: [
                                      Expanded(
                                        child: Column(
                                          crossAxisAlignment:
                                              CrossAxisAlignment.start,
                                          children: [
                                            Text(
                                              feat['label']!,
                                              style: const TextStyle(
                                                fontSize: 13,
                                                fontWeight: FontWeight.w600,
                                                color: AppColors.textPrimary,
                                              ),
                                            ),
                                            const SizedBox(height: 2),
                                            Text(
                                              feat['subtitle']!,
                                              style: const TextStyle(
                                                fontSize: 11.8,
                                                color: AppColors.textMuted,
                                                height: 1.3,
                                              ),
                                            ),
                                          ],
                                        ),
                                      ),
                                      const SizedBox(width: 8),
                                      Switch.adaptive(
                                        value: enabled,
                                        onChanged: (v) => setState(
                                          () => _enabledModules[key] = v,
                                        ),
                                      ),
                                    ],
                                  ),
                                ),
                              ),
                            );
                          }).toList(),
                        );
                      },
                    ),
                  ],
                ),
                const Divider(height: 22),

                // 3 & 4. Identitas Pemilik & Lokasi Usaha (2 kolom di desktop)
                if (isDesktop)
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Expanded(child: _buildIdentityFields(spec)),
                      const SizedBox(width: 24),
                      Expanded(child: _buildLocationAndMediaFields()),
                    ],
                  )
                else ...[
                  _buildIdentityFields(spec),
                  const Divider(height: 22),
                  _buildLocationAndMediaFields(),
                ],
                const SizedBox(height: 18),

                // Persetujuan UU PDP No. 27 Tahun 2022
                Material(
                  color: AppColors.canvas,
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(10),
                    side: BorderSide(
                      color: _pdpConsentAccepted ? AppColors.primary : AppColors.border,
                    ),
                  ),
                  clipBehavior: Clip.antiAlias,
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      CheckboxListTile(
                        key: const Key('onboarding_pdp_consent_checkbox'),
                        contentPadding: EdgeInsets.zero,
                        controlAffinity: ListTileControlAffinity.leading,
                        value: _pdpConsentAccepted,
                        onChanged: (v) => setState(() {
                          _pdpConsentAccepted = v ?? false;
                          if (_pdpConsentAccepted) _localValidationError = null;
                        }),
                        title: const Text(
                          'Saya setuju membagikan data pribadi (NIK, NIB, alamat & foto usaha) untuk keperluan verifikasi kebenaran data sesuai UU PDP No. 27 Tahun 2022.',
                          style: TextStyle(fontSize: 12.5, fontWeight: FontWeight.w600),
                        ),
                      ),
                      Align(
                        alignment: Alignment.centerRight,
                        child: TextButton.icon(
                          onPressed: _showPdpRightsDialog,
                          icon: const Icon(Icons.shield_outlined, size: 15),
                          label: const Text(
                            'Baca Hak Subjek Data (UU PDP No. 27/2022)',
                            style: TextStyle(fontSize: 12),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
                ),
                const SizedBox(height: 20),

                SizedBox(
                  height: 48,
                  child: ElevatedButton(
                    key: const Key('onboarding_submit_button'),
                    onPressed: isLoading ? null : _submit,
                    child: isLoading
                        ? const SizedBox(
                            height: 18,
                            width: 18,
                            child: CircularProgressIndicator(
                              strokeWidth: 2,
                              color: Colors.white,
                            ),
                          )
                        : const Text('Ajukan Verifikasi Merchant'),
                  ),
                ),
              ],
            ),
          ),
          ),
        );
      },
    );
  }

  Widget _buildIdentityFields(BusinessTypeSpec spec) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _fieldLabel('3. Nama Lengkap Pemilik (Sesuai KTP) *'),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_owner_name_input'),
          controller: _ownerNameController,
          decoration: _fieldDecoration(
            hint: 'Contoh: Budi Santoso',
            icon: Icons.badge_outlined,
          ),
          validator: (val) {
            if (val == null || val.trim().length < 3) {
              return 'Nama lengkap pemilik wajib diisi minimal 3 karakter.';
            }
            return null;
          },
        ),
        const SizedBox(height: 12),
        _fieldLabel('NIK KTP (16 Digit) *'),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_nik_input'),
          controller: _nikController,
          keyboardType: TextInputType.number,
          maxLength: 16,
          decoration: _fieldDecoration(
            hint: '16 digit NIK KTP',
            icon: Icons.credit_card_outlined,
          ),
          validator: (val) {
            final digits = (val ?? '').replaceAll(RegExp(r'\D'), '');
            if (digits.length != 16) {
              return 'NIK wajib berupa tepat 16 digit angka.';
            }
            return null;
          },
        ),
        const SizedBox(height: 8),
        _fieldLabel(
          spec.nibRequired
              ? 'Nomor Induk Berusaha / NIB (13 Digit) *'
              : 'NIB (Opsional / Jika Ada)',
        ),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_nib_input'),
          controller: _nibController,
          keyboardType: TextInputType.number,
          maxLength: 13,
          decoration: _fieldDecoration(
            hint: '13 digit NIB OSS RBA',
            icon: Icons.verified_outlined,
            helper: spec.nibHint,
          ),
          validator: (val) {
            final trimmed = (val ?? '').trim();
            if (trimmed.isEmpty) {
              if (spec.nibRequired) {
                return 'NIB wajib diisi untuk tipe ${spec.label}.';
              }
              return null;
            }
            final digits = trimmed.replaceAll(RegExp(r'\D'), '');
            if (digits.length != 13) {
              return 'Jika diisi, NIB harus berupa 13 digit angka.';
            }
            return null;
          },
        ),
        const SizedBox(height: 8),
        _fieldLabel('Nama Usaha / Toko *'),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_business_name_input'),
          controller: _businessNameController,
          onChanged: _onBusinessNameChanged,
          decoration: _fieldDecoration(
            hint: 'Contoh: Toko Bangunan Sumber Jaya',
            icon: Icons.business_outlined,
          ),
          validator: (val) {
            if (val == null || val.trim().isEmpty) {
              return 'Nama bisnis wajib diisi.';
            }
            return null;
          },
        ),
        const SizedBox(height: 12),
        _fieldLabel('Slug Usaha *'),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_business_slug_input'),
          controller: _slugController,
          onChanged: (val) => setState(() => _isAutoSlug = val.isEmpty),
          decoration: _fieldDecoration(
            hint: 'toko-bangunan-sumber-jaya',
            icon: Icons.link_rounded,
          ),
          validator: (val) {
            if (val == null || val.trim().isEmpty) {
              return 'Slug bisnis wajib diisi.';
            }
            if (!RegExp(r'^[a-z0-9]+(?:-[a-z0-9]+)*$').hasMatch(val.trim())) {
              return 'Format slug tidak valid.';
            }
            return null;
          },
        ),
      ],
    );
  }

  Widget _buildLocationAndMediaFields() {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(
              flex: 2,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _fieldLabel('4. Nama Cabang Pertama *'),
                  const SizedBox(height: 6),
                  TextFormField(
                    key: const Key('onboarding_outlet_name_input'),
                    controller: _outletNameController,
                    decoration: _fieldDecoration(
                      hint: 'Cabang Pusat',
                      icon: Icons.storefront_outlined,
                    ),
                    validator: (val) {
                      if (val == null || val.trim().isEmpty) {
                        return 'Nama outlet wajib diisi.';
                      }
                      return null;
                    },
                  ),
                ],
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  _fieldLabel('Singkatan *'),
                  const SizedBox(height: 6),
                  TextFormField(
                    key: const Key('onboarding_outlet_code_input'),
                    controller: _outletCodeController,
                    textCapitalization: TextCapitalization.characters,
                    decoration: _fieldDecoration(
                      hint: 'PUSAT',
                      icon: Icons.tag,
                    ),
                    validator: (val) {
                      if (val == null || val.trim().isEmpty) {
                        return 'Kode outlet wajib diisi.';
                      }
                      return null;
                    },
                  ),
                ],
              ),
            ),
          ],
        ),
        const SizedBox(height: 12),
        _fieldLabel('Alamat Lengkap Lokasi Usaha *'),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_full_address_input'),
          controller: _addressController,
          maxLines: 2,
          decoration: _fieldDecoration(
            hint: 'Jl. Raya Pendidikan No. 12, Bekasi 17510',
            icon: Icons.location_on_outlined,
          ),
          validator: (val) {
            if (val == null || val.trim().length < 10) {
              return 'Alamat lengkap lokasi usaha wajib diisi minimal 10 karakter.';
            }
            return null;
          },
        ),
        const SizedBox(height: 12),
        _fieldLabel('Deskripsi Usaha & Produk Utama *'),
        const SizedBox(height: 6),
        TextFormField(
          key: const Key('onboarding_description_input'),
          controller: _descriptionController,
          maxLines: 2,
          decoration: _fieldDecoration(
            hint: 'Menjual semen zak/eceran, besi, cat, dan alat bangunan.',
            icon: Icons.description_outlined,
          ),
          validator: (val) {
            if (val == null || val.trim().length < 10) {
              return 'Deskripsi usaha wajib diisi minimal 10 karakter.';
            }
            return null;
          },
        ),
        const SizedBox(height: 14),
        _fieldLabel('Foto Lokasi Usaha * (1–2 gambar)'),
        const SizedBox(height: 8),
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [
            ..._locationPhotos.asMap().entries.map((entry) {
              final idx = entry.key;
              final photo = entry.value;
              final bytes = _decodeDataUrlBytes(photo.dataUrl);
              return Stack(
                children: [
                  Container(
                    width: 112,
                    height: 86,
                    decoration: BoxDecoration(
                      borderRadius: BorderRadius.circular(10),
                      border: Border.all(color: AppColors.border),
                      color: AppColors.canvas,
                    ),
                    clipBehavior: Clip.antiAlias,
                    child: bytes != null
                        ? Image.memory(bytes, fit: BoxFit.cover)
                        : Center(
                            child: Text(
                              photo.filename,
                              style: const TextStyle(fontSize: 10.5),
                              textAlign: TextAlign.center,
                            ),
                          ),
                  ),
                  Positioned(
                    top: 2,
                    right: 2,
                    child: InkWell(
                      onTap: () => setState(() => _locationPhotos.removeAt(idx)),
                      child: const CircleAvatar(
                        radius: 11,
                        backgroundColor: AppColors.rose,
                        child: Icon(Icons.close, size: 13, color: Colors.white),
                      ),
                    ),
                  ),
                ],
              );
            }),
            if (_locationPhotos.length < 2)
              OutlinedButton.icon(
                key: const Key('onboarding_pick_location_photo_button'),
                onPressed: _pickLocationPhoto,
                icon: const Icon(Icons.add_a_photo_outlined, size: 18),
                label: Text('Tambah Foto (${_locationPhotos.length}/2)'),
              ),
          ],
        ),
        const SizedBox(height: 12),
        _fieldLabel('QRIS Statis Toko (Opsional)'),
        const SizedBox(height: 8),
        Wrap(
          spacing: 10,
          runSpacing: 10,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            OutlinedButton.icon(
              key: const Key('onboarding_pick_qris_photo_button'),
              onPressed: _pickQrisStaticPhoto,
              icon: const Icon(Icons.qr_code_2_outlined, size: 18),
              label: Text(
                _qrisStaticPhoto == null
                    ? 'Unggah Gambar QRIS Statis'
                    : 'Ganti Gambar QRIS (${_qrisStaticPhoto!.filename})',
              ),
            ),
            if (_qrisStaticPhoto != null)
              TextButton.icon(
                onPressed: () => setState(() => _qrisStaticPhoto = null),
                icon: const Icon(
                  Icons.delete_outline,
                  size: 16,
                  color: AppColors.rose,
                ),
                label: const Text('Hapus', style: TextStyle(color: AppColors.rose)),
              ),
          ],
        ),
      ],
    );
  }
}
