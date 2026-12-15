import 'package:flutter/material.dart';
import '../../core/auth/auth_service.dart';
import '../../core/payment/payment_service.dart';
import '../../core/platform/superadmin_service.dart';
import '../../core/routing/app_router.dart';
import '../../core/routing/app_routes.dart';
import '../../core/tenant/tenant_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_theme.dart';
import '../platform/superadmin_portal_screen.dart';
import 'onboarding_screen.dart';

class TenantSelectionScreen extends StatelessWidget {
  final TenantService tenantService;
  final AuthService authService;
  final SuperadminService? superadminService;
  final PaymentGatewayService? paymentGatewayService;
  final void Function(TenantModel tenant)? onTenantSelected;

  const TenantSelectionScreen({
    super.key,
    required this.tenantService,
    required this.authService,
    this.superadminService,
    this.paymentGatewayService,
    this.onTenantSelected,
  });

  String _humanRoleLabel(String? role) {
    switch ((role ?? 'owner').toLowerCase()) {
      case 'owner':
        return 'Pemilik Usaha';
      case 'manager':
        return 'Manajer';
      case 'cashier':
        return 'Kasir';
      case 'accountant':
        return 'Bagian Keuangan';
      case 'staff':
        return 'Staf';
      default:
        return role ?? 'Pemilik Usaha';
    }
  }

  Widget _buildSuperadminStrip(BuildContext context) {
    return Container(
      margin: const EdgeInsets.only(bottom: 18),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppColors.border),
      ),
      child: Row(
        children: [
          const Icon(
            Icons.admin_panel_settings_outlined,
            color: AppColors.textPrimary,
            size: 22,
          ),
          const SizedBox(width: 12),
          const Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Panel Pengelola Pusat',
                  style: TextStyle(
                    fontWeight: FontWeight.w700,
                    fontSize: 14.5,
                    color: AppColors.textPrimary,
                  ),
                ),
                Text(
                  'Kelola usaha terdaftar, paket langganan, dan pembayaran.',
                  style: TextStyle(
                    fontSize: 12.8,
                    color: AppColors.textSecondary,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 12),
          OutlinedButton(
            key: const Key('tenant_selection_superadmin_button'),
            onPressed: () {
              AppRouter.pushOrFallback(
                context,
                AppRoutes.admin,
                fallbackBuilder: () => SuperadminPortalScreen(
                  superadminService: superadminService ??
                      SuperadminService(apiClient: tenantService.apiClient),
                  paymentGatewayService: paymentGatewayService ??
                      PaymentGatewayService(apiClient: tenantService.apiClient),
                  authService: authService,
                ),
              );
            },
            child: const Text('Buka Pengaturan Pusat'),
          ),
        ],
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
            AppBrandMark(size: 30),
            SizedBox(width: 10),
            Text('SeWaroeng'),
          ],
        ),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 16),
            child: Center(
              child: OutlinedButton(
                key: const Key('tenant_selection_logout_button'),
                onPressed: () async {
                  await tenantService.clearContext();
                  await authService.logout();
                },
                style: OutlinedButton.styleFrom(
                  foregroundColor: AppColors.textSecondary,
                  minimumSize: const Size(0, 34),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 6,
                  ),
                ),
                child: const Text('Keluar', style: TextStyle(fontSize: 13)),
              ),
            ),
          ),
        ],
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 820),
            child: AnimatedBuilder(
              animation: tenantService,
              builder: (context, _) {
                final businesses = tenantService.businesses;
                final activeTenant = tenantService.activeTenant;

                if (businesses.isEmpty) {
                  return SingleChildScrollView(
                    padding: const EdgeInsets.all(24),
                    child: Column(
                      children: [
                        if (authService.state.user?.isSuperadmin == true)
                          _buildSuperadminStrip(context),
                        Container(
                          width: double.infinity,
                          constraints: const BoxConstraints(maxWidth: 480),
                          padding: const EdgeInsets.all(32),
                          decoration: BoxDecoration(
                            color: AppColors.surface,
                            borderRadius: BorderRadius.circular(12),
                            border: Border.all(color: AppColors.border),
                          ),
                          child: Column(
                            children: [
                              const Icon(
                                Icons.storefront_outlined,
                                size: 36,
                                color: AppColors.textSecondary,
                              ),
                              const SizedBox(height: 14),
                              const Text(
                                'Mulai Usaha Pertama Anda',
                                textAlign: TextAlign.center,
                                style: TextStyle(
                                  color: AppColors.textPrimary,
                                  fontSize: 19,
                                  fontWeight: FontWeight.w700,
                                ),
                              ),
                              const SizedBox(height: 6),
                              const Text(
                                'Anda belum memiliki tempat usaha terdaftar. Daftarkan nama warung atau restoran Anda sekarang.',
                                textAlign: TextAlign.center,
                                style: TextStyle(
                                  color: AppColors.textSecondary,
                                  fontSize: 13.8,
                                  height: 1.5,
                                ),
                              ),
                              const SizedBox(height: 22),
                              ElevatedButton.icon(
                                key: const Key(
                                  'empty_state_create_business_button',
                                ),
                                onPressed: () {
                                  AppRouter.pushOrFallback(
                                    context,
                                    AppRoutes.businessCreate,
                                    fallbackBuilder: () => OnboardingScreen(
                                      tenantService: tenantService,
                                      onSuccess: () =>
                                          Navigator.of(context).pop(),
                                    ),
                                  );
                                },
                                icon: const Icon(Icons.add_rounded, size: 18),
                                label: const Text('Daftarkan Usaha Baru'),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  );
                }

                return ListView(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 24,
                    vertical: 28,
                  ),
                  children: [
                    if (authService.state.user?.isSuperadmin == true)
                      _buildSuperadminStrip(context),
                    Row(
                      children: [
                        const Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                'Pilih Tempat Usaha',
                                style: TextStyle(
                                  color: AppColors.textPrimary,
                                  fontSize: 22,
                                  fontWeight: FontWeight.w700,
                                  letterSpacing: -0.45,
                                ),
                              ),
                              SizedBox(height: 2),
                              Text(
                                'Pilih usaha di bawah ini untuk membuka dashboard operasional.',
                                style: TextStyle(
                                  color: AppColors.textMuted,
                                  fontSize: 13.5,
                                ),
                              ),
                            ],
                          ),
                        ),
                        const SizedBox(width: 12),
                        ElevatedButton.icon(
                          key: const Key('add_new_business_button'),
                          onPressed: () {
                            AppRouter.pushOrFallback(
                              context,
                              AppRoutes.businessCreate,
                              fallbackBuilder: () => OnboardingScreen(
                                tenantService: tenantService,
                                onSuccess: () => Navigator.of(context).pop(),
                              ),
                            );
                          },
                          icon: const Icon(Icons.add_rounded, size: 17),
                          label: const Text('Tambah Usaha'),
                        ),
                      ],
                    ),
                    const SizedBox(height: 20),
                    // Unified hairline-divided business directory list (no separate cards)
                    Container(
                      decoration: BoxDecoration(
                        color: AppColors.surface,
                        borderRadius: BorderRadius.circular(10),
                        border: Border.all(color: AppColors.border),
                      ),
                      child: Column(
                        children: businesses.asMap().entries.map((entry) {
                          final idx = entry.key;
                          final b = entry.value;
                          final isActive = activeTenant?.id == b.id;
                          return Container(
                            decoration: BoxDecoration(
                              border: idx < businesses.length - 1
                                  ? const Border(
                                      bottom: BorderSide(
                                        color: AppColors.border,
                                      ),
                                    )
                                  : null,
                            ),
                            child: Material(
                              color: isActive
                                  ? AppColors.primarySoft
                                  : Colors.transparent,
                              child: InkWell(
                                key: Key('tenant_card_${b.id}'),
                                hoverColor: AppColors.surfaceHover,
                                onTap: () async {
                                  if (!b.isApprovedActive) {
                                    await _showVerificationStatusDialog(context, b);
                                    return;
                                  }
                                  await tenantService.setActiveTenant(b);
                                  onTenantSelected?.call(b);
                                },
                                child: Padding(
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 18,
                                    vertical: 15,
                                  ),
                                  child: Row(
                                    children: [
                                      Icon(
                                        Icons.storefront_outlined,
                                        color: isActive
                                            ? AppColors.primary
                                            : AppColors.textSecondary,
                                        size: 20,
                                      ),
                                      const SizedBox(width: 14),
                                      Expanded(
                                        child: Column(
                                          crossAxisAlignment:
                                              CrossAxisAlignment.start,
                                          children: [
                                            Text(
                                              b.name,
                                              style: const TextStyle(
                                                color: AppColors.textPrimary,
                                                fontWeight: FontWeight.w600,
                                                fontSize: 15,
                                              ),
                                            ),
                                            const SizedBox(height: 2),
                                            Text(
                                              '${_humanRoleLabel(b.role)} • ${b.slug}',
                                              style: const TextStyle(
                                                color: AppColors.textMuted,
                                                fontSize: 12.5,
                                              ),
                                            ),
                                          ],
                                        ),
                                      ),
                                      if (b.isPendingVerification)
                                        const AppStatusBadge(
                                          label: 'Menunggu Verifikasi Admin',
                                          color: AppColors.amber,
                                        )
                                      else if (b.isVerificationRejected)
                                        const AppStatusBadge(
                                          label: 'Ditolak / Perlu Perbaikan',
                                          color: AppColors.rose,
                                        )
                                      else if (isActive)
                                        const AppStatusBadge(
                                          label: 'Aktif',
                                          color: AppColors.primary,
                                        )
                                      else
                                        const Icon(
                                          Icons.chevron_right_rounded,
                                          color: AppColors.textPlaceholder,
                                          size: 19,
                                        ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                          );
                        }).toList(),
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }

  Future<void> _showVerificationStatusDialog(
    BuildContext context,
    TenantModel tenant,
  ) async {
    final ver = tenant.verification;
    final isRejected = tenant.isVerificationRejected;
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Row(
          children: [
            Icon(
              isRejected ? Icons.error_outline : Icons.verified_user_outlined,
              color: isRejected ? AppColors.rose : AppColors.amber,
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                isRejected
                    ? 'Pengajuan Verifikasi Ditolak'
                    : 'Menunggu Verifikasi Admin',
              ),
            ),
          ],
        ),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              tenant.name,
              style: const TextStyle(fontWeight: FontWeight.w800, fontSize: 15),
            ),
            const SizedBox(height: 6),
            Text(
              isRejected
                  ? 'Alasan penolakan: ${ver?.rejectionReason ?? 'Data belum sesuai ketentuan. Silakan ajukan ulang atau hubungi admin.'}'
                  : 'Pengajuan merchant Anda telah kami terima dan sedang diperiksa oleh tim Admin Pusat sesuai ketentuan verifikasi & UU PDP No. 27 Tahun 2022.',
              style: const TextStyle(fontSize: 13, height: 1.45),
            ),
            if (ver?.nikMasked != null) ...[
              const SizedBox(height: 10),
              Text(
                'NIK Terenkripsi: ${ver!.nikMasked}',
                style: const TextStyle(
                  fontSize: 12,
                  color: AppColors.textSecondary,
                ),
              ),
            ],
            if (ver?.nib != null && ver!.nib!.isNotEmpty)
              Text(
                'NIB: ${ver.nib}',
                style: const TextStyle(
                  fontSize: 12,
                  color: AppColors.textSecondary,
                ),
              ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Tutup'),
          ),
        ],
      ),
    );
  }
}
