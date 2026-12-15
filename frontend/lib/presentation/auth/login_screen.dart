import 'package:flutter/material.dart';
import '../../core/auth/auth_service.dart';
import '../../core/auth/auth_state.dart';
import '../../core/routing/app_routes.dart';
import '../../core/security/security_validator.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import '../../core/theme/app_visuals.dart';

/// Split-screen Authentication page (`/login`) styled in the SeWaroeng
/// warm-neutral enterprise system: flat charcoal editorial panel + crisp white form.
class LoginScreen extends StatefulWidget {
  final AuthService authService;
  final VoidCallback? onLoginSuccess;
  final VoidCallback? onNavigateRegister;
  final VoidCallback? onNavigateLanding;

  const LoginScreen({
    super.key,
    required this.authService,
    this.onLoginSuccess,
    this.onNavigateRegister,
    this.onNavigateLanding,
  });

  @override
  State<LoginScreen> createState() => _LoginScreenState();
}

class _LoginScreenState extends State<LoginScreen> {
  final _formKey = GlobalKey<FormState>();
  final _identityController = TextEditingController();
  final _passwordController = TextEditingController();
  bool _obscurePassword = true;
  bool _rememberMe = false;

  @override
  void dispose() {
    _identityController.dispose();
    _passwordController.dispose();
    super.dispose();
  }

  Future<void> _handleLogin() async {
    if (!_formKey.currentState!.validate()) return;

    final success = await widget.authService.login(
      identity: _identityController.text,
      password: _passwordController.text,
    );

    if (success && mounted) {
      widget.onLoginSuccess?.call();
    }
  }

  void _goToRegister() {
    widget.authService.clearError();
    if (widget.onNavigateRegister != null) {
      widget.onNavigateRegister!();
      return;
    }
    Navigator.of(context).pushReplacementNamed(AppRoutes.register);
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
            final isCompactHeight = constraints.maxHeight < 680;
            final isDesktop = constraints.maxWidth >= 900 && !isCompactHeight;

            return Center(
              child: SingleChildScrollView(
                padding: EdgeInsets.all(isCompactHeight ? 12 : 24),
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: isDesktop ? 880 : 440,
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
                                      child: _buildFormPanel(
                                        isCompactHeight: false,
                                        showMobileHeader: false,
                                      ),
                                    ),
                                  ],
                                ),
                              )
                            : _buildFormPanel(
                                isCompactHeight: isCompactHeight,
                                showMobileHeader: !isCompactHeight,
                              ),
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
                    'Panel Usaha',
                    style: TextStyle(
                      color: Colors.white,
                      fontSize: 15.5,
                      fontWeight: FontWeight.w700,
                      letterSpacing: -0.25,
                    ),
                  ),
                ],
              ),
              SizedBox(height: 28),
              Text(
                'Pantau kasir, stok dapur, dan catatan keuangan dalam satu layar.',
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
                'Gunakan akun terdaftar Anda untuk membuka kasir, melihat pesanan masuk, dan memantau laporan cabang.',
                style: TextStyle(
                  color: Color(0xFFA1A1AA),
                  fontSize: 13.5,
                  height: 1.55,
                ),
              ),
            ],
          ),
          const SizedBox(height: 24),
          Container(
            padding: const EdgeInsets.all(14),
            decoration: BoxDecoration(
              color: const Color(0xFF232327),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF323238)),
            ),
            child: const Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Ringkasan Operasional',
                  style: TextStyle(
                    color: Color(0xFFA1A1AA),
                    fontSize: 11.5,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                SizedBox(height: 4),
                Text(
                  'Kasir, Meja & Pembukuan',
                  style: TextStyle(
                    color: Colors.white,
                    fontSize: 14,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                SizedBox(height: 10),
                AppSparklineChart(
                  points: [10, 14, 13, 19, 18, 24, 29],
                  color: Color(0xFF60A5FA),
                  height: 28,
                ),
              ],
            ),
          ),
          const SizedBox(height: 20),
          const Text(
            'Tersimpan otomatis dan tetap bekerja saat internet sedang terputus.',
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

  Widget _buildFormPanel({
    required bool isCompactHeight,
    required bool showMobileHeader,
  }) {
    final padding = isCompactHeight
        ? const EdgeInsets.symmetric(horizontal: 24, vertical: 16)
        : const EdgeInsets.all(34);

    return AnimatedBuilder(
      animation: widget.authService,
      builder: (context, _) {
        final state = widget.authService.state;
        final isLoading = state.status == AuthStatus.authenticating;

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
                        'Panel Usaha & Kasir',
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
              padding: padding,
              child: Form(
                key: _formKey,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Align(
                      alignment: Alignment.centerLeft,
                      child: InkWell(
                        key: const Key('login_back_to_landing_button'),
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
                    SizedBox(height: isCompactHeight ? 10 : 18),

                    AppTextReveal(
                      duration: const Duration(milliseconds: 300),
                      child: Text(
                        'Selamat datang!',
                        style: TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: isCompactHeight ? 22 : 26,
                          fontWeight: FontWeight.w700,
                          letterSpacing: -0.55,
                          height: 1.2,
                        ),
                      ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      'Masuk ke panel admin & kasir usaha Anda',
                      style: TextStyle(
                        color: AppColors.textMuted,
                        fontSize: isCompactHeight ? 13.5 : 14,
                      ),
                    ),
                    SizedBox(height: isCompactHeight ? 14 : 22),

                    if (state.status == AuthStatus.error &&
                        state.errorMessage != null)
                      Container(
                        padding: const EdgeInsets.all(12),
                        margin: EdgeInsets.only(
                          bottom: isCompactHeight ? 10 : 16,
                        ),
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
                                key: const Key('login_error_message'),
                                style: const TextStyle(
                                  color: AppColors.roseDark,
                                  fontSize: 13,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                          ],
                        ),
                      )
                    else if (state.status == AuthStatus.sessionExpired)
                      Container(
                        padding: const EdgeInsets.all(12),
                        margin: EdgeInsets.only(
                          bottom: isCompactHeight ? 10 : 16,
                        ),
                        decoration: BoxDecoration(
                          color: AppColors.pastelCream,
                          borderRadius: BorderRadius.circular(8),
                          border: Border.all(
                            color: AppColors.pastelCreamBorder,
                          ),
                        ),
                        child: Row(
                          children: [
                            const Icon(
                              Icons.info_outline_rounded,
                              color: AppColors.amber,
                              size: 18,
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                state.errorMessage ??
                                    'Sesi sudah berakhir. Silakan masuk kembali.',
                                key: const Key('login_session_expired_message'),
                                style: const TextStyle(
                                  color: AppColors.amber,
                                  fontSize: 13,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),

                    _buildRequiredLabel('Email atau Nomor HP'),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('login_identity_input'),
                      controller: _identityController,
                      keyboardType: TextInputType.emailAddress,
                      textInputAction: TextInputAction.next,
                      autofillHints: const [AutofillHints.username],
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontSize: 14,
                      ),
                      decoration: InputDecoration(
                        isDense: isCompactHeight,
                        hintText: 'email@contoh.com atau 0812...',
                        prefixIcon: const Icon(
                          Icons.mail_outline_rounded,
                          size: 18,
                          color: AppColors.textPlaceholder,
                        ),
                      ),
                      validator: SecurityValidator.validateLoginIdentity,
                    ),
                    SizedBox(height: isCompactHeight ? 12 : 16),

                    _buildRequiredLabel('Kata sandi'),
                    const SizedBox(height: 6),
                    TextFormField(
                      key: const Key('login_password_input'),
                      controller: _passwordController,
                      obscureText: _obscurePassword,
                      textInputAction: TextInputAction.done,
                      autofillHints: const [AutofillHints.password],
                      onFieldSubmitted: (_) => _handleLogin(),
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontSize: 14,
                      ),
                      decoration: InputDecoration(
                        isDense: isCompactHeight,
                        hintText: 'Kata sandi Anda',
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
                      validator: SecurityValidator.validateLoginPassword,
                    ),
                    SizedBox(height: isCompactHeight ? 8 : 12),

                    Row(
                      children: [
                        SizedBox(
                          width: 20,
                          height: 20,
                          child: Checkbox(
                            value: _rememberMe,
                            onChanged: (v) =>
                                setState(() => _rememberMe = v ?? false),
                          ),
                        ),
                        const SizedBox(width: 8),
                        const Text(
                          'Ingat saya',
                          style: TextStyle(
                            color: AppColors.textSecondary,
                            fontSize: 13.2,
                          ),
                        ),
                        const Spacer(),
                        TextButton(
                          key: const Key('login_go_to_register_button'),
                          onPressed: isLoading ? null : _goToRegister,
                          style: TextButton.styleFrom(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 4,
                              vertical: 4,
                            ),
                            minimumSize: const Size(0, 30),
                          ),
                          child: const Text(
                            'Daftar akun baru',
                            style: TextStyle(fontSize: 13.2),
                          ),
                        ),
                      ],
                    ),
                    SizedBox(height: isCompactHeight ? 12 : 18),

                    SizedBox(
                      height: isCompactHeight ? 42 : 46,
                      child: ElevatedButton(
                        key: const Key('login_submit_button'),
                        onPressed: isLoading ? null : _handleLogin,
                        child: isLoading
                            ? const SizedBox(
                                height: 18,
                                width: 18,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                  color: Colors.white,
                                ),
                              )
                            : const Text('Masuk'),
                      ),
                    ),
                    if (!isCompactHeight) ...[
                      const SizedBox(height: 16),
                      const Text(
                        'Hanya akun terdaftar dan aktif yang dapat mengakses panel ini.',
                        textAlign: TextAlign.center,
                        style: TextStyle(
                          color: AppColors.textMuted,
                          fontSize: 12,
                          height: 1.5,
                        ),
                      ),
                    ],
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
}
