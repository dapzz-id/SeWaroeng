import 'package:flutter/material.dart';
import '../../core/routing/app_routes.dart';
import '../../core/theme/app_theme.dart';

/// OWASP A01 — Clean, non-leaky 403 Forbidden screen displayed whenever a user
/// attempts to navigate directly to a protected route without sufficient permissions.
class ForbiddenScreen extends StatelessWidget {
  final String? attemptedRoute;
  final VoidCallback? onGoHome;

  const ForbiddenScreen({
    super.key,
    this.attemptedRoute,
    this.onGoHome,
  });

  @override
  Widget build(BuildContext context) {
    return _ErrorScaffold(
      code: '403',
      badge: 'Akses Dibatasi',
      icon: Icons.lock_outline_rounded,
      accentColor: AppColors.rose,
      title: 'Anda Tidak Memiliki Izin Membuka Halaman Ini',
      description:
          'Akun atau peran Anda saat ini tidak memiliki hak akses untuk fitur tersebut. Hubungi pemilik usaha apabila Anda membutuhkan akses tambahan.',
      primaryActionLabel: 'Kembali ke Halaman Utama',
      onPrimaryAction: onGoHome ??
          () => Navigator.of(context).pushNamedAndRemoveUntil(
                AppRoutes.dashboard,
                (route) => false,
              ),
    );
  }
}

/// Clean 404 Not Found screen for unrecognized URL routes (never exposes stack traces).
class NotFoundScreen extends StatelessWidget {
  final String? attemptedRoute;
  final VoidCallback? onGoHome;

  const NotFoundScreen({
    super.key,
    this.attemptedRoute,
    this.onGoHome,
  });

  @override
  Widget build(BuildContext context) {
    return _ErrorScaffold(
      code: '404',
      badge: 'Halaman Tidak Ditemukan',
      icon: Icons.explore_off_outlined,
      accentColor: AppColors.primary,
      title: 'Alamat Halaman Tidak Ditemukan',
      description:
          'Tautan yang Anda buka mungkin sudah berubah atau tidak tersedia. Silakan kembali ke beranda SeWaroeng.',
      primaryActionLabel: 'Kembali ke Beranda',
      onPrimaryAction: onGoHome ??
          () => Navigator.of(context).pushNamedAndRemoveUntil(
                AppRoutes.landing,
                (route) => false,
              ),
    );
  }
}

class _ErrorScaffold extends StatelessWidget {
  final String code;
  final String badge;
  final IconData icon;
  final Color accentColor;
  final String title;
  final String description;
  final String primaryActionLabel;
  final VoidCallback onPrimaryAction;

  const _ErrorScaffold({
    required this.code,
    required this.badge,
    required this.icon,
    required this.accentColor,
    required this.title,
    required this.description,
    required this.primaryActionLabel,
    required this.onPrimaryAction,
  });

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
            Text('SeWaroeng'),
          ],
        ),
      ),
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 440),
              child: Container(
                padding: const EdgeInsets.all(30),
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(color: AppColors.border),
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Wrap(
                      crossAxisAlignment: WrapCrossAlignment.center,
                      spacing: 8,
                      runSpacing: 6,
                      children: [
                        Icon(icon, color: accentColor, size: 22),
                        AppStatusBadge(
                          label: '$code • $badge',
                          color: accentColor,
                        ),
                      ],
                    ),
                    const SizedBox(height: 16),
                    Text(
                      title,
                      style: AppTextStyles.editorialHeading(fontSize: 20),
                    ),
                    const SizedBox(height: 8),
                    Text(
                      description,
                      style: const TextStyle(
                        color: AppColors.textSecondary,
                        fontSize: 13.8,
                        height: 1.55,
                      ),
                    ),
                    const SizedBox(height: 24),
                    SizedBox(
                      width: double.infinity,
                      height: 44,
                      child: ElevatedButton(
                        onPressed: onPrimaryAction,
                        child: Text(primaryActionLabel),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
