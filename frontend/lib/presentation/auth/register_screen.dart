import 'package:flutter/material.dart';
import '../../core/auth/auth_service.dart';
import '../../core/auth/auth_state.dart';
import '../../core/routing/app_routes.dart';
import '../../core/security/security_validator.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';

/// Split-screen Self-Service Registration page (`/register`) matching the
/// SeWaroeng warm-neutral enterprise design system.
class RegisterScreen extends StatefulWidget {
  final AuthService authService;
  final VoidCallback? onRegisterSuccess;
  final VoidCallback? onNavigateLogin;
  final VoidCallback? onNavigateLanding;

  const RegisterScreen({
    super.key,
    required this.authService,
    this.onRegisterSuccess,
    this.onNavigateLogin,
    this.onNavigateLanding,
  });

  @override
  State<RegisterScreen> createState() => _RegisterScreenState();
}

class _RegisterScreenState extends State<RegisterScreen> {
  final _formKey = GlobalKey<FormState>();
  final _nameController = TextEditingController();
  final _emailController = TextEditingController();
  final _phoneController = TextEditingController();
  final _passwordController = TextEditingController();
  final _confirmPasswordController = TextEditingController();

  bool _obscurePassword = true;
  bool _obscureConfirm = true;

  @override
  void dispose() {
    _nameController.dispose();
    _emailController.dispose();
    _phoneController.dispose();
    _passwordController.dispose();
    _confirmPasswordController.dispose();
    super.dispose();
  }

  Future<void> _handleRegister() async {
    if (!_formKey.currentState!.validate()) return;

    final success = await widget.authService.register(
      name: _nameController.text,
      email: _emailController.text,
      phoneNumber: _phoneController.text.trim().isEmpty
          ? null
          : _phoneController.text,
      password: _passwordController.text,
    );

    if (success && mounted) {
      widget.onRegisterSuccess?.call();
    }
  }

  void _goToLogin() {
    widget.authService.clearError();
    if (widget.onNavigateLogin != null) {
      widget.onNavigateLogin!();
      return;
    }
    Navigator.of(context).pushReplacementNamed(AppRoutes.login);
  }

  void _goToLanding() {
    widget.authService.clearError();
    if (widget.onNavigateLanding != null) {
      widget.onNavigateLanding!();
      return;
    }
    Navigator.of(context).pushNamedAndRemoveUntil(
      AppRoutes.landing,
      (route) => false,
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: AppColors.canvas,
      body: SafeArea(
        child: LayoutBuilder(
          builder: (context, constraints) {
            final isDesktop = constraints.maxWidth >= 920;

            return Center(
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(20),
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: isDesktop ? 900 : 480,
                  ),
                  child: AppFadeSlideIn(
                    child: Container(
                      decoration: BoxDecoration(
                        color: AppColors.surface,
                        borderRadius: BorderRadius.circular(12),
                        border: Border.all(color: AppColors.border),
                        boxShadow: AppCardShadows.elevated,
                      ),
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(11),
                        child: isDesktop
                            ? IntrinsicHeight(
                                child: Row(
                                  crossAxisAlignment:
                                      CrossAxisAlignment.stretch,
                                  children: [
                                    SizedBox(
                                      width: 340,
                                      child: _buildEditorialSidePanel(),
                                    ),
                                    Expanded(
                                      child: _buildRegisterForm(
                                        showMobileHeader: false,
                                      ),
                                    ),
                                  ],
                                ),
                              )
                            : _buildRegisterForm(showMobileHeader: true),
                      ),
                    ),
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }

  Widget _buildEditorialSidePanel() {
    const perks = [
      'Kasir cepat untuk Tunai & QRIS',
      'Stok bahan dapur terpantau otomatis',
      'Laporan pemasukan & laba harian rapi',
    ];

    return Container(
      color: AppColors.textPrimary,
      padding: const EdgeInsets.all(32),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: [
          const Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  AppBrandMark(size: 32, filledBlue: true),
                  SizedBox(width: 10),
                  Text(
                    'SeWaroeng',
                    style: TextStyle(
                      color: Colors.white,
                      fontSize: 15.5,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ],
              ),
              SizedBox(height: 28),
              Text(
                'Buka akun pemilik usaha dalam 1 menit.',
                style: TextStyle(
                  color: Colors.white,
                  fontSize: 21,
                  fontWeight: FontWeight.w700,
                  letterSpacing: -0.45,
                  height: 1.28,
                ),
              ),
              SizedBox(height: 10),
              Text(
                'Daftarkan akun pemilik untuk langsung menyiapkan cabang, daftar menu, kasir, dan laporan keuangan.',
                style: TextStyle(
                  color: Color(0xFFA1A1AA),
                  fontSize: 13.5,
                  height: 1.55,
                ),
              ),
            ],
          ),
          const SizedBox(height: 24),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: perks
                .map(
                  (p) => Padding(
                    padding: const EdgeInsets.only(bottom: 10),
                    child: Row(
                      children: [
                        const Icon(
                          Icons.check_rounded,
                          color: Color(0xFF60A5FA),
                          size: 17,
                        ),
                        const SizedBox(width: 9),
                        Expanded(
                          child: Text(
                            p,
                            style: const TextStyle(
                              color: Color(0xFFE4E4E7),
                              fontSize: 13,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                )
                .toList(),
          ),
          const SizedBox(height: 20),
          const Text(
            'Data usaha dan akun Anda tersimpan aman dan terlindungi setiap saat.',
            style: TextStyle(
              color: Color(0xFFB4B4BC),
              fontSize: 12.2,
              height: 1.5,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildRegisterForm({required bool showMobileHeader}) {
    return AnimatedBuilder(
      animation: widget.authService,
      builder: (context, _) {
        final state = widget.authService.state;
        final isLoading = state.status == AuthStatus.authenticating;
        final passwordCheck = SecurityValidator.assessPassword(
          _passwordController.text,
        );

        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (showMobileHeader)
              Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 24,
                  vertical: 14,
                ),
                decoration: const BoxDecoration(
                  color: AppColors.canvas,
                  border: Border(
                    bottom: BorderSide(color: AppColors.border),
                  ),
                ),
                child: const Row(
                  children: [
                    AppBrandMark(size: 30),
                    SizedBox(width: 10),
                    Expanded(
                      child: Text(
                        'SeWaroeng — Pendaftaran Akun',
                        style: TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 14.5,
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            Padding(
              padding: const EdgeInsets.all(32),
              child: Form(
                key: _formKey,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Align(
                      alignment: Alignment.centerLeft,
                      child: InkWell(
                        key: const Key('register_back_to_landing_button'),
                        borderRadius: BorderRadius.circular(6),
                        onTap: _goToLanding,
                        child: const Padding(
                          padding: EdgeInsets.symmetric(
                            horizontal: 2,
                            vertical: 4,
                          ),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Icon(
                                Icons.arrow_back_rounded,
                                size: 15,
                                color: AppColors.textMuted,
                              ),
                              SizedBox(width: 5),
                              Text(
                                'Beranda',
                                style: TextStyle(
                                  color: AppColors.textMuted,
                                  fontSize: 12.8,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                    const SizedBox(height: 14),
                    const Text(
                      'Buat akun baru',
                      style: TextStyle(
                        color: AppColors.textPrimary,
                        fontSize: 25,
                        fontWeight: FontWeight.w700,
                        letterSpacing: -0.55,
                      ),
                    ),
                    const SizedBox(height: 4),
                    const Text(
                      'Lengkapi data pemilik atau pengelola usaha Anda',
                      style: TextStyle(
                        color: AppColors.textMuted,
                        fontSize: 13.8,
                      ),
                    ),
                    const SizedBox(height: 18),

                    if (state.status == AuthStatus.error &&
                        state.errorMessage != null)
                      Container(
                        key: const Key('register_error_message'),
                        padding: const EdgeInsets.all(12),
                        margin: const EdgeInsets.only(bottom: 16),
                        decoration: BoxDecoration(
                          color: AppColors.pastelCoral,
                          borderRadius: BorderRadius.circular(8),
                          border: Border.all(
                            color: AppColors.pastelCoralBorder,
                          ),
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
                                state.errorMessage!,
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

                    _buildRequiredLabel('Nama Lengkap'),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('register_name_input'),
                      controller: _nameController,
                      textInputAction: TextInputAction.next,
                      autofillHints: const [AutofillHints.name],
                      decoration: const InputDecoration(
                        hintText: 'Contoh: Budi Santoso',
                        prefixIcon: Icon(
                          Icons.person_outline_rounded,
                          size: 18,
                          color: AppColors.textPlaceholder,
                        ),
                      ),
                      validator: SecurityValidator.validateName,
                    ),
                    const SizedBox(height: 14),

                    _buildRequiredLabel('Email'),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('register_email_input'),
                      controller: _emailController,
                      keyboardType: TextInputType.emailAddress,
                      textInputAction: TextInputAction.next,
                      autofillHints: const [AutofillHints.email],
                      decoration: const InputDecoration(
                        hintText: 'email@contoh.com',
                        prefixIcon: Icon(
                          Icons.mail_outline_rounded,
                          size: 18,
                          color: AppColors.textPlaceholder,
                        ),
                      ),
                      validator: SecurityValidator.validateEmail,
                    ),
                    const SizedBox(height: 14),

                    const Text(
                      'Nomor HP (Opsional)',
                      style: TextStyle(
                        color: AppColors.textLabel,
                        fontSize: 13.2,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('register_phone_input'),
                      controller: _phoneController,
                      keyboardType: TextInputType.phone,
                      textInputAction: TextInputAction.next,
                      autofillHints: const [AutofillHints.telephoneNumber],
                      decoration: const InputDecoration(
                        hintText: '081234567890',
                        prefixIcon: Icon(
                          Icons.phone_outlined,
                          size: 18,
                          color: AppColors.textPlaceholder,
                        ),
                      ),
                      validator:
                          SecurityValidator.validateOptionalIndonesianPhone,
                    ),
                    const SizedBox(height: 14),

                    _buildRequiredLabel('Kata sandi'),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('register_password_input'),
                      controller: _passwordController,
                      obscureText: _obscurePassword,
                      textInputAction: TextInputAction.next,
                      autofillHints: const [AutofillHints.newPassword],
                      onChanged: (_) => setState(() {}),
                      decoration: InputDecoration(
                        hintText:
                            'Minimal 8 karakter (huruf besar, kecil, angka)',
                        prefixIcon: const Icon(
                          Icons.lock_outline_rounded,
                          size: 18,
                          color: AppColors.textPlaceholder,
                        ),
                        suffixIcon: IconButton(
                          tooltip: _obscurePassword
                              ? 'Tampilkan kata sandi'
                              : 'Sembunyikan kata sandi',
                          icon: Icon(
                            _obscurePassword
                                ? Icons.visibility_outlined
                                : Icons.visibility_off_outlined,
                            size: 18,
                            color: AppColors.textPlaceholder,
                          ),
                          onPressed: () {
                            setState(() {
                              _obscurePassword = !_obscurePassword;
                            });
                          },
                        ),
                      ),
                      validator: SecurityValidator.validateRegistrationPassword,
                    ),
                    const SizedBox(height: 8),
                    _buildPasswordPolicyIndicator(passwordCheck),
                    const SizedBox(height: 14),

                    _buildRequiredLabel('Ulangi kata sandi'),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('register_confirm_password_input'),
                      controller: _confirmPasswordController,
                      obscureText: _obscureConfirm,
                      textInputAction: TextInputAction.done,
                      onFieldSubmitted: (_) => _handleRegister(),
                      decoration: InputDecoration(
                        hintText: 'Ketik ulang kata sandi Anda',
                        prefixIcon: const Icon(
                          Icons.lock_reset_rounded,
                          size: 18,
                          color: AppColors.textPlaceholder,
                        ),
                        suffixIcon: IconButton(
                          tooltip: _obscureConfirm
                              ? 'Tampilkan konfirmasi'
                              : 'Sembunyikan konfirmasi',
                          icon: Icon(
                            _obscureConfirm
                                ? Icons.visibility_outlined
                                : Icons.visibility_off_outlined,
                            size: 18,
                            color: AppColors.textPlaceholder,
                          ),
                          onPressed: () {
                            setState(() {
                              _obscureConfirm = !_obscureConfirm;
                            });
                          },
                        ),
                      ),
                      validator: (value) {
                        if (value == null || value.isEmpty) {
                          return 'Harap ketik ulang kata sandi Anda.';
                        }
                        if (value != _passwordController.text) {
                          return 'Konfirmasi kata sandi tidak cocok.';
                        }
                        return null;
                      },
                    ),
                    const SizedBox(height: 20),

                    SizedBox(
                      height: 46,
                      child: ElevatedButton(
                        key: const Key('register_submit_button'),
                        onPressed: isLoading ? null : _handleRegister,
                        child: isLoading
                            ? const SizedBox(
                                height: 18,
                                width: 18,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                  color: Colors.white,
                                ),
                              )
                            : const Text('Daftar Sekarang'),
                      ),
                    ),
                    const SizedBox(height: 14),
                    Wrap(
                      alignment: WrapAlignment.center,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        const Text(
                          'Sudah memiliki akun? ',
                          style: TextStyle(
                            color: AppColors.textMuted,
                            fontSize: 13.2,
                          ),
                        ),
                        TextButton(
                          key: const Key('register_go_to_login_button'),
                          onPressed: isLoading ? null : _goToLogin,
                          style: TextButton.styleFrom(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 4,
                              vertical: 4,
                            ),
                            minimumSize: const Size(0, 30),
                          ),
                          child: const Text(
                            'Masuk di sini',
                            style: TextStyle(fontSize: 13.2),
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          ],
        );
      },
    );
  }

  Widget _buildRequiredLabel(String label) {
    return Text.rich(
      TextSpan(
        text: '$label ',
        style: const TextStyle(
          color: AppColors.textLabel,
          fontSize: 13.2,
          fontWeight: FontWeight.w600,
        ),
        children: const [
          TextSpan(
            text: '*',
            style: TextStyle(color: AppColors.roseAsterisk),
          ),
        ],
      ),
    );
  }

  Widget _buildPasswordPolicyIndicator(PasswordAssessment check) {
    final hasTyped = _passwordController.text.isNotEmpty;
    final barColor = !hasTyped
        ? AppColors.borderStrong
        : (check.score <= 1
            ? AppColors.rose
            : (check.score == 2 ? AppColors.amber : AppColors.success));

    return Container(
      padding: const EdgeInsets.all(10),
      decoration: BoxDecoration(
        color: AppColors.canvas,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: AppColors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: ClipRRect(
                  borderRadius: BorderRadius.circular(2),
                  child: LinearProgressIndicator(
                    value: hasTyped ? (check.score / 4).clamp(0.15, 1.0) : 0,
                    minHeight: 4,
                    backgroundColor: AppColors.border,
                    valueColor: AlwaysStoppedAnimation<Color>(barColor),
                  ),
                ),
              ),
              const SizedBox(width: 10),
              Text(
                hasTyped ? check.strengthLabel : 'Keamanan Sandi',
                style: TextStyle(
                  color: hasTyped ? barColor : AppColors.textMuted,
                  fontSize: 11.8,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
          ),
          const SizedBox(height: 6),
          Wrap(
            spacing: 12,
            runSpacing: 4,
            children: [
              _policyChip('Min. 8 karakter', check.hasMinLength),
              _policyChip(
                'Huruf besar & kecil',
                check.hasUpper && check.hasLower,
              ),
              _policyChip('Angka (0-9)', check.hasDigit),
            ],
          ),
        ],
      ),
    );
  }

  Widget _policyChip(String label, bool satisfied) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(
          satisfied
              ? Icons.check_circle_rounded
              : Icons.radio_button_unchecked_rounded,
          size: 13,
          color: satisfied ? AppColors.success : AppColors.textPlaceholder,
        ),
        const SizedBox(width: 4),
        Text(
          label,
          style: TextStyle(
            color: satisfied ? AppColors.textPrimary : AppColors.textMuted,
            fontSize: 11.8,
            fontWeight: satisfied ? FontWeight.w600 : FontWeight.w400,
          ),
        ),
      ],
    );
  }
}
