import 'package:flutter/material.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';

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

  bool _isAutoSlug = true;

  @override
  void dispose() {
    _businessNameController.dispose();
    _slugController.dispose();
    _outletNameController.dispose();
    _outletCodeController.dispose();
    super.dispose();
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

  Future<void> _submit() async {
    if (!_formKey.currentState!.validate()) return;

    final success = await widget.tenantService.createBusiness(
      name: _businessNameController.text,
      slug: _slugController.text.isNotEmpty ? _slugController.text : null,
      outletName: _outletNameController.text.isNotEmpty
          ? _outletNameController.text
          : null,
      outletCode: _outletCodeController.text.isNotEmpty
          ? _outletCodeController.text
          : null,
    );

    if (success && mounted) {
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
            final isDesktop = constraints.maxWidth >= 880;
            return Center(
              child: SingleChildScrollView(
                padding: EdgeInsets.symmetric(
                  horizontal: isDesktop ? 40 : 16,
                  vertical: 28,
                ),
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: isDesktop ? 920 : 500,
                  ),
                  child: AppFadeSlideIn(
                    child: isDesktop
                        ? Row(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Expanded(
                                flex: 9,
                                child: Padding(
                                  padding: const EdgeInsets.only(
                                    right: 36,
                                    top: 8,
                                  ),
                                  child: _buildGuideColumn(),
                                ),
                              ),
                              Expanded(flex: 11, child: _buildFormPanel()),
                            ],
                          )
                        : _buildFormPanel(),
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }

  Widget _buildGuideColumn() {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          'Pengaturan awal',
          style: AppTextStyles.friendlyLead(fontSize: 13),
        ),
        const SizedBox(height: 8),
        Text(
          'Siapkan kasir & cabang pertama usaha Anda.',
          style: AppTextStyles.editorialHeading(fontSize: 24),
        ),
        const SizedBox(height: 12),
        const Text(
          'Isi nama warung atau restoran Anda. Kode cabang dan alamat singkat akan dibuatkan otomatis agar Anda bisa langsung mulai berjualan.',
          style: TextStyle(
            color: AppColors.textSecondary,
            fontSize: 14,
            height: 1.58,
          ),
        ),
        const SizedBox(height: 22),
        _buildCheckRow('Bisa menambah cabang lain kapan saja'),
        const SizedBox(height: 10),
        _buildCheckRow('Pengaturan struk & pajak bisa diubah belakangan'),
        const SizedBox(height: 10),
        _buildCheckRow('Data transaksi langsung tersimpan aman'),
      ],
    );
  }

  Widget _buildCheckRow(String label) {
    return Row(
      children: [
        const Icon(Icons.check_rounded, color: AppColors.primary, size: 18),
        const SizedBox(width: 9),
        Expanded(
          child: Text(
            label,
            style: const TextStyle(
              color: AppColors.textBody,
              fontSize: 13.5,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildFormPanel() {
    return AnimatedBuilder(
      animation: widget.tenantService,
      builder: (context, _) {
        final isLoading = widget.tenantService.isLoading;
        final errorMessage = widget.tenantService.errorMessage;

        return Container(
          padding: const EdgeInsets.all(28),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: AppColors.border),
          ),
          child: Form(
            key: _formKey,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const Text(
                  'Identitas Usaha & Cabang',
                  style: TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 17,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: 2),
                const Text(
                  'Lengkapi informasi dasar di bawah ini',
                  style: TextStyle(
                    color: AppColors.textMuted,
                    fontSize: 13,
                  ),
                ),
                const SizedBox(height: 20),

                if (errorMessage != null) ...[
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
                            errorMessage,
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

                const Text(
                  'Nama Usaha / Warung *',
                  style: TextStyle(
                    color: AppColors.textLabel,
                    fontSize: 13.2,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 6),
                TextFormField(
                  key: const Key('onboarding_business_name_input'),
                  controller: _businessNameController,
                  onChanged: _onBusinessNameChanged,
                  decoration: _fieldDecoration(
                    hint: 'Contoh: Warung Kopi Berkah',
                    icon: Icons.business_outlined,
                  ),
                  validator: (val) {
                    if (val == null || val.trim().isEmpty) {
                      return 'Nama bisnis wajib diisi.';
                    }
                    return null;
                  },
                ),
                const SizedBox(height: 16),

                const Text(
                  'Kode Alamat Usaha (Otomatis) *',
                  style: TextStyle(
                    color: AppColors.textLabel,
                    fontSize: 13.2,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 6),
                TextFormField(
                  key: const Key('onboarding_business_slug_input'),
                  controller: _slugController,
                  onChanged: (val) => setState(() => _isAutoSlug = val.isEmpty),
                  decoration: _fieldDecoration(
                    hint: 'warung-kopi-berkah',
                    icon: Icons.link_rounded,
                    helper:
                        'Huruf kecil, angka, dan tanda hubung (contoh: warung-kopi)',
                  ),
                  validator: (val) {
                    if (val == null || val.trim().isEmpty) {
                      return 'Slug bisnis wajib diisi.';
                    }
                    if (!RegExp(
                      r'^[a-z0-9]+(?:-[a-z0-9]+)*$',
                    ).hasMatch(val.trim())) {
                      return 'Format slug tidak valid.';
                    }
                    return null;
                  },
                ),
                const SizedBox(height: 18),
                const Divider(height: 1),
                const SizedBox(height: 16),

                const Text(
                  'Nama Cabang Pertama *',
                  style: TextStyle(
                    color: AppColors.textLabel,
                    fontSize: 13.2,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 6),
                TextFormField(
                  key: const Key('onboarding_outlet_name_input'),
                  controller: _outletNameController,
                  decoration: _fieldDecoration(
                    hint: 'Contoh: Cabang Pusat',
                    icon: Icons.storefront_outlined,
                  ),
                  validator: (val) {
                    if (val == null || val.trim().isEmpty) {
                      return 'Nama outlet wajib diisi.';
                    }
                    return null;
                  },
                ),
                const SizedBox(height: 16),

                const Text(
                  'Singkatan Cabang *',
                  style: TextStyle(
                    color: AppColors.textLabel,
                    fontSize: 13.2,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 6),
                TextFormField(
                  key: const Key('onboarding_outlet_code_input'),
                  controller: _outletCodeController,
                  textCapitalization: TextCapitalization.characters,
                  decoration: _fieldDecoration(
                    hint: 'PUSAT',
                    icon: Icons.qr_code_rounded,
                    helper: 'Singkatan unik pada struk (contoh: PUSAT, CAB1)',
                  ),
                  validator: (val) {
                    if (val == null || val.trim().isEmpty) {
                      return 'Kode outlet wajib diisi.';
                    }
                    return null;
                  },
                ),
                const SizedBox(height: 24),

                SizedBox(
                  height: 46,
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
                        : const Text('Simpan & Buka Usaha'),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
