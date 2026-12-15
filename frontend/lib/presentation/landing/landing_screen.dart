import 'package:flutter/material.dart';
import '../../core/auth/auth_service.dart';
import '../../core/routing/app_routes.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import '../../core/theme/app_visuals.dart';

/// Public landing page (`/`) designed with intentional enterprise hierarchy:
/// warm alabaster & crisp white surfaces, 1px architectural hairlines,
/// asymmetrical hero with structured live POS ledger preview, hairline feature
/// matrix (no card-soup), transparent starter section, and smooth multi-open FAQ.
class LandingScreen extends StatefulWidget {
  final AuthService? authService;
  final VoidCallback? onOpenLogin;
  final VoidCallback? onOpenRegister;
  final VoidCallback? onOpenDashboard;

  const LandingScreen({
    super.key,
    this.authService,
    this.onOpenLogin,
    this.onOpenRegister,
    this.onOpenDashboard,
  });

  @override
  State<LandingScreen> createState() => _LandingScreenState();
}

class _LandingScreenState extends State<LandingScreen> {
  final _scrollController = ScrollController();
  final _heroKey = GlobalKey();
  final _featuresKey = GlobalKey();
  final _workflowKey = GlobalKey();
  final _pricingKey = GlobalKey();
  final _faqKey = GlobalKey();

  bool _isScrolled = false;
  final Set<int> _openFaqIndices = <int>{};

  @override
  void initState() {
    super.initState();
    _scrollController.addListener(_onScroll);
  }

  void _onScroll() {
    if (!_scrollController.hasClients) return;
    final next = _scrollController.offset > 8;
    if (next != _isScrolled && mounted) {
      setState(() => _isScrolled = next);
    }
  }

  @override
  void dispose() {
    _scrollController.removeListener(_onScroll);
    _scrollController.dispose();
    super.dispose();
  }

  Future<void> _scrollTo(GlobalKey key) async {
    final ctx = key.currentContext;
    if (ctx == null) return;
    await Scrollable.ensureVisible(
      ctx,
      duration: const Duration(milliseconds: 520),
      curve: Curves.easeInOutCubic,
      alignment: 0.04,
    );
  }

  void _goLogin() {
    if (widget.onOpenLogin != null) {
      widget.onOpenLogin!();
      return;
    }
    Navigator.of(context).pushNamed(AppRoutes.login);
  }

  void _goRegister() {
    if (widget.onOpenRegister != null) {
      widget.onOpenRegister!();
      return;
    }
    Navigator.of(context).pushNamed(AppRoutes.register);
  }

  void _goDashboard() {
    if (widget.onOpenDashboard != null) {
      widget.onOpenDashboard!();
      return;
    }
    Navigator.of(context).pushNamed(AppRoutes.dashboard);
  }

  @override
  Widget build(BuildContext context) {
    final isAuthenticated = widget.authService?.state.isAuthenticated ?? false;

    return Scaffold(
      backgroundColor: AppColors.surface,
      body: SafeArea(
        child: LayoutBuilder(
          builder: (context, constraints) {
            final isDesktop = constraints.maxWidth >= 960;
            final isTablet = constraints.maxWidth >= 600;

            return Column(
              children: [
                _buildStickyNavbar(
                  isDesktop: isDesktop,
                  isTablet: isTablet,
                  isAuthenticated: isAuthenticated,
                ),
                Expanded(
                  child: AppSmoothWheelScroll(
                    controller: _scrollController,
                    child: SingleChildScrollView(
                      controller: _scrollController,
                      physics: const ClampingScrollPhysics(
                        parent: AlwaysScrollableScrollPhysics(),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          _buildHeroSection(
                            isDesktop: isDesktop,
                            isTablet: isTablet,
                            isAuthenticated: isAuthenticated,
                          ),
                          _buildCapabilityMatrixSection(isDesktop: isDesktop),
                          AppScrollReveal(
                            scrollController: _scrollController,
                            child: _buildWorkflowAndProofSection(
                              isDesktop: isDesktop,
                              isAuthenticated: isAuthenticated,
                            ),
                          ),
                          AppScrollReveal(
                            scrollController: _scrollController,
                            child: _buildStarterSection(
                              isDesktop: isDesktop,
                              isAuthenticated: isAuthenticated,
                            ),
                          ),
                          AppScrollReveal(
                            scrollController: _scrollController,
                            child: _buildFaqSection(isDesktop: isDesktop),
                          ),
                          _buildFooter(isDesktop: isDesktop),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            );
          },
        ),
      ),
    );
  }

  Widget _buildStickyNavbar({
    required bool isDesktop,
    required bool isTablet,
    required bool isAuthenticated,
  }) {
    return Container(
      height: 64,
      padding: EdgeInsets.symmetric(horizontal: isDesktop ? 40 : 16),
      decoration: BoxDecoration(
        color: AppColors.surface,
        border: Border(
          bottom: BorderSide(
            color: _isScrolled ? AppColors.border : AppColors.border,
            width: 1,
          ),
        ),
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1160),
          child: Row(
            children: [
              const AppBrandMark(size: 30),
              const SizedBox(width: 10),
              const Text(
                'SeWaroeng',
                style: TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 16,
                  fontWeight: FontWeight.w700,
                  letterSpacing: -0.35,
                ),
              ),
              if (isDesktop) ...[
                const SizedBox(width: 28),
                Expanded(
                  child: SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        _buildNavLink('Fitur', () => _scrollTo(_featuresKey)),
                        _buildNavLink(
                          'Alur Kerja',
                          () => _scrollTo(_workflowKey),
                        ),
                        _buildNavLink('Mulai', () => _scrollTo(_pricingKey)),
                        _buildNavLink(
                          'Tanya Jawab',
                          () => _scrollTo(_faqKey),
                        ),
                      ],
                    ),
                  ),
                ),
              ] else
                const Spacer(),
              const SizedBox(width: 12),
              if (isAuthenticated)
                ElevatedButton(
                  key: const Key('landing_open_dashboard_button'),
                  onPressed: _goDashboard,
                  child: const Text('Buka Dashboard'),
                )
              else ...[
                TextButton(
                  key: const Key('landing_login_button'),
                  onPressed: _goLogin,
                  style: TextButton.styleFrom(
                    foregroundColor: AppColors.textPrimary,
                  ),
                  child: const Text('Masuk'),
                ),
                if (isTablet) ...[
                  const SizedBox(width: 8),
                  ElevatedButton(
                    key: const Key('landing_register_button'),
                    onPressed: _goRegister,
                    child: const Text('Daftar Gratis'),
                  ),
                ],
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildNavLink(String label, VoidCallback onTap) {
    return Padding(
      padding: const EdgeInsets.only(right: 4),
      child: TextButton(
        onPressed: onTap,
        style: TextButton.styleFrom(
          foregroundColor: AppColors.textSecondary,
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        ),
        child: Text(
          label,
          style: const TextStyle(
            fontSize: 13.5,
            fontWeight: FontWeight.w500,
          ),
        ),
      ),
    );
  }

  Widget _buildHeroSection({
    required bool isDesktop,
    required bool isTablet,
    required bool isAuthenticated,
  }) {
    final copyColumn = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        AppTextReveal(
          child: Text(
            'Sistem kasir & operasional usaha kuliner',
            style: AppTextStyles.friendlyLead(fontSize: 13),
          ),
        ),
        const SizedBox(height: 12),
        AppTextReveal(
          delay: const Duration(milliseconds: 60),
          child: Text(
            'Kasir cepat, stok dapur terpantau, dan pembukuan rapi dalam satu tempat.',
            style: AppTextStyles.editorialDisplay(
              fontSize: isDesktop ? 38 : (isTablet ? 32 : 26),
            ),
          ),
        ),
        const SizedBox(height: 16),
        AppFadeSlideIn(
          delay: const Duration(milliseconds: 120),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 480),
            child: const Text(
              'Dirancang untuk warung makan, kedai kopi, hingga restoran multi-cabang. Mudah dipahami pemilik usaha maupun kasir baru sejak hari pertama.',
              style: TextStyle(
                color: AppColors.textSecondary,
                fontSize: 15,
                height: 1.6,
              ),
            ),
          ),
        ),
        const SizedBox(height: 24),
        AppFadeSlideIn(
          delay: const Duration(milliseconds: 170),
          child: Wrap(
            spacing: 12,
            runSpacing: 10,
            children: [
              ElevatedButton(
                key: const Key('landing_hero_primary_cta'),
                onPressed: isAuthenticated ? _goDashboard : _goRegister,
                style: ElevatedButton.styleFrom(
                  minimumSize: const Size(0, 44),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 22,
                    vertical: 12,
                  ),
                ),
                child: Text(
                  isAuthenticated
                      ? 'Buka Dashboard Usaha'
                      : 'Daftar Usaha Gratis',
                ),
              ),
              OutlinedButton(
                key: const Key('landing_hero_secondary_cta'),
                onPressed: isAuthenticated
                    ? () => _scrollTo(_featuresKey)
                    : _goLogin,
                style: OutlinedButton.styleFrom(
                  minimumSize: const Size(0, 44),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 20,
                    vertical: 12,
                  ),
                ),
                child: Text(
                  isAuthenticated ? 'Lihat Fitur' : 'Masuk ke Panel',
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 32),
        // Inline typographic metric strip separated by full-width 1px hairline (no cards)
        Container(
          width: double.infinity,
          padding: const EdgeInsets.only(top: 20),
          decoration: const BoxDecoration(
            border: Border(top: BorderSide(color: AppColors.border)),
          ),
          child: Wrap(
            spacing: 28,
            runSpacing: 12,
            children: [
              _buildInlineMetric('2.000+', 'Usaha kuliner aktif'),
              _buildInlineMetric('Offline', 'Tetap jalan saat internet mati'),
              _buildInlineMetric('Rp 0', 'Gratis untuk memulai'),
            ],
          ),
        ),
      ],
    );

    final workspacePreview = AppFadeSlideIn(
      delay: const Duration(milliseconds: 120),
      child: _buildLiveWorkspacePreview(),
    );

    return Container(
      key: _heroKey,
      color: AppColors.surface,
      padding: EdgeInsets.fromLTRB(
        isDesktop ? 40 : 16,
        isDesktop ? 56 : 28,
        isDesktop ? 40 : 16,
        isDesktop ? 64 : 36,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1160),
          child: isDesktop
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.center,
                  children: [
                    Expanded(
                      flex: 10,
                      child: Padding(
                        padding: const EdgeInsets.only(right: 44),
                        child: copyColumn,
                      ),
                    ),
                    Expanded(flex: 11, child: workspacePreview),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    copyColumn,
                    const SizedBox(height: 32),
                    workspacePreview,
                  ],
                ),
        ),
      ),
    );
  }

  Widget _buildInlineMetric(String value, String label) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          value,
          style: const TextStyle(
            color: AppColors.textPrimary,
            fontSize: 17,
            fontWeight: FontWeight.w700,
            letterSpacing: -0.3,
            fontFeatures: [FontFeature.tabularFigures()],
          ),
        ),
        const SizedBox(height: 2),
        Text(
          label,
          style: const TextStyle(
            color: AppColors.textMuted,
            fontSize: 12.2,
            fontWeight: FontWeight.w500,
          ),
        ),
      ],
    );
  }

  /// Structured, realistic enterprise POS workspace preview (zero floating blobs).
  Widget _buildLiveWorkspacePreview() {
    return Container(
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: AppColors.border),
        boxShadow: AppCardShadows.elevated,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // Quiet header bar
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 13),
            decoration: const BoxDecoration(
              color: AppColors.canvas,
              borderRadius: BorderRadius.vertical(top: Radius.circular(11)),
              border: Border(bottom: BorderSide(color: AppColors.border)),
            ),
            child: Row(
              children: [
                const Icon(
                  Icons.storefront_outlined,
                  size: 16,
                  color: AppColors.textSecondary,
                ),
                const SizedBox(width: 8),
                const Expanded(
                  child: Text(
                    'Kedai Kopi & Makan Berkah — Cabang Pusat',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Container(
                  width: 7,
                  height: 7,
                  decoration: const BoxDecoration(
                    color: AppColors.success,
                    shape: BoxShape.circle,
                  ),
                ),
                const SizedBox(width: 6),
                const Text(
                  'Kasir Aktif',
                  style: TextStyle(
                    color: AppColors.success,
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ],
            ),
          ),

          // Unified KPI strip separated by vertical hairlines
          Padding(
            padding: const EdgeInsets.all(18),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          const Text(
                            'Penjualan Bersih Bulan Ini',
                            style: TextStyle(
                              color: AppColors.textMuted,
                              fontSize: 12,
                              fontWeight: FontWeight.w500,
                            ),
                          ),
                          const SizedBox(height: 4),
                          AppCountUpText(
                            targetValue: 28750000,
                            formatter: (v) => AppFormatters.rupiah(v.round()),
                            style: const TextStyle(
                              color: AppColors.textPrimary,
                              fontSize: 24,
                              fontWeight: FontWeight.w700,
                              letterSpacing: -0.5,
                              fontFeatures: [FontFeature.tabularFigures()],
                            ),
                          ),
                        ],
                      ),
                    ),
                    const AppStatusBadge(
                      label: '+28% dari bulan lalu',
                      color: AppColors.success,
                    ),
                  ],
                ),
                const SizedBox(height: 12),
                const AppSparklineChart(
                  points: [12, 16, 14, 21, 19, 26, 24, 32],
                  color: AppColors.primary,
                  height: 44,
                ),
              ],
            ),
          ),

          const Divider(height: 1),

          // Hairline-divided ledger rows (no nested cards inside cards)
          _buildPreviewLedgerRow(
            title: 'Meja 04 — 2 Kopi Susu, Nasi Ayam',
            meta: 'QRIS • 14:22',
            amount: 'Rp 84.000',
            status: 'Lunas',
            statusColor: AppColors.success,
          ),
          const Divider(height: 1, indent: 18, endIndent: 18),
          _buildPreviewLedgerRow(
            title: 'Bungkus #142 — Mie Goreng Spesial',
            meta: 'Tunai • 14:15',
            amount: 'Rp 35.000',
            status: 'Lunas',
            statusColor: AppColors.success,
          ),
          const Divider(height: 1, indent: 18, endIndent: 18),
          _buildPreviewLedgerRow(
            title: 'Stok Dapur — Susu Segar & Biji Kopi',
            meta: 'Persediaan harian',
            amount: '18 liter',
            status: 'Aman',
            statusColor: AppColors.primary,
          ),
        ],
      ),
    );
  }

  Widget _buildPreviewLedgerRow({
    required String title,
    required String meta,
    required String amount,
    required String status,
    required Color statusColor,
  }) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 12),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 13.2,
                    fontWeight: FontWeight.w600,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  meta,
                  style: const TextStyle(
                    color: AppColors.textMuted,
                    fontSize: 11.8,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 12),
          Column(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Text(
                amount,
                style: const TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 13.2,
                  fontWeight: FontWeight.w700,
                  fontFeatures: [FontFeature.tabularFigures()],
                ),
              ),
              const SizedBox(height: 2),
              Text(
                status,
                style: TextStyle(
                  color: statusColor,
                  fontSize: 11.5,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  /// Architectural 3x2 hairline-divided capability matrix (no separate card-soup).
  Widget _buildCapabilityMatrixSection({required bool isDesktop}) {
    const capabilities = [
      (
        Icons.point_of_sale_outlined,
        'Kasir cepat & multi-pembayaran',
        'Layani makan di tempat, bungkus, atau antar dengan Tunai, QRIS, maupun kartu dalam hitungan detik.',
      ),
      (
        Icons.inventory_2_outlined,
        'Stok bahan dapur otomatis',
        'Setiap menu terjual otomatis mengurangi takaran resep dan memberi peringatan sebelum bahan habis.',
      ),
      (
        Icons.receipt_long_outlined,
        'Meja & antrean pesanan dapur',
        'Pantau meja kosong, pesanan baru masuk, hingga status hidangan siap saji tanpa kertas tercecer.',
      ),
      (
        Icons.account_balance_wallet_outlined,
        'Uang laci & tutup kasir cocok',
        'Catat modal awal tiap jadwal jaga dan bandingkan uang tunai di laci secara otomatis di akhir hari.',
      ),
      (
        Icons.bar_chart_outlined,
        'Laporan laba & pengeluaran jelas',
        'Lihat omzet kotor, biaya belanja bahan, dan laba bersih per hari atau per bulan dari HP pemilik.',
      ),
      (
        Icons.storefront_outlined,
        'Pantau beberapa cabang sekaligus',
        'Kelola satu warung hingga banyak cabang dengan hak akses terpisah untuk pemilik, manajer, dan kasir.',
      ),
    ];

    return Container(
      key: _featuresKey,
      decoration: const BoxDecoration(
        color: AppColors.canvas,
        border: Border.symmetric(
          horizontal: BorderSide(color: AppColors.border),
        ),
      ),
      padding: EdgeInsets.symmetric(
        horizontal: isDesktop ? 40 : 16,
        vertical: isDesktop ? 64 : 40,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1160),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Cakupan operasional',
                style: AppTextStyles.friendlyLead(fontSize: 13),
              ),
              const SizedBox(height: 8),
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 620),
                child: Text(
                  'Seluruh kebutuhan kasir, dapur, dan pembukuan tanpa berpindah aplikasi.',
                  style: AppTextStyles.editorialHeading(
                    fontSize: isDesktop ? 26 : 21,
                  ),
                ),
              ),
              const SizedBox(height: 32),
              Container(
                decoration: BoxDecoration(
                  color: AppColors.surface,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(color: AppColors.border),
                ),
                child: LayoutBuilder(
                  builder: (context, constraints) {
                    final cols = constraints.maxWidth >= 820
                        ? 3
                        : (constraints.maxWidth >= 520 ? 2 : 1);
                    final cellWidth = constraints.maxWidth / cols;
                    final totalRows = (capabilities.length / cols).ceil();

                    return Wrap(
                      children: List.generate(capabilities.length, (i) {
                        final item = capabilities[i];
                        final colIndex = i % cols;
                        final rowIndex = i ~/ cols;
                        final hasRightBorder = colIndex < cols - 1;
                        final hasBottomBorder = rowIndex < totalRows - 1;

                        return Container(
                          width: cellWidth,
                          padding: const EdgeInsets.all(24),
                          decoration: BoxDecoration(
                            border: Border(
                              right: hasRightBorder
                                  ? const BorderSide(color: AppColors.border)
                                  : BorderSide.none,
                              bottom: hasBottomBorder
                                  ? const BorderSide(color: AppColors.border)
                                  : BorderSide.none,
                            ),
                          ),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Icon(
                                item.$1,
                                size: 22,
                                color: AppColors.primary,
                              ),
                              const SizedBox(height: 14),
                              Text(
                                item.$2,
                                style: const TextStyle(
                                  color: AppColors.textPrimary,
                                  fontSize: 15,
                                  fontWeight: FontWeight.w700,
                                  letterSpacing: -0.2,
                                ),
                              ),
                              const SizedBox(height: 6),
                              Text(
                                item.$3,
                                style: const TextStyle(
                                  color: AppColors.textSecondary,
                                  fontSize: 13.5,
                                  height: 1.55,
                                ),
                              ),
                            ],
                          ),
                        );
                      }),
                    );
                  },
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  /// Asymmetrical workflow + dark charcoal editorial statement panel.
  Widget _buildWorkflowAndProofSection({
    required bool isDesktop,
    required bool isAuthenticated,
  }) {
    const steps = [
      (
        '1. Siapkan usaha & daftar menu',
        'Masukkan nama usaha, cabang pertama, dan harga makanan atau minuman dalam hitungan menit.',
      ),
      (
        '2. Layani transaksi tanpa terputus',
        'Terima pembayaran tunai maupun QRIS. Saat koneksi internet mati, kasir tetap mencatat dan menyimpan data otomatis.',
      ),
      (
        '3. Pantau hasil harian dengan tenang',
        'Cek uang laci, bahan dapur yang menipis, serta laba bersih kapan saja dari ponsel atau komputer.',
      ),
    ];

    final leftWorkflow = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          'Alur kerja harian',
          style: AppTextStyles.friendlyLead(fontSize: 13),
        ),
        const SizedBox(height: 8),
        Text(
          'Dibuat mengikuti cara kerja warung yang sebenarnya.',
          style: AppTextStyles.editorialHeading(fontSize: isDesktop ? 26 : 21),
        ),
        const SizedBox(height: 24),
        ...List.generate(steps.length, (i) {
          final step = steps[i];
          return Container(
            padding: const EdgeInsets.symmetric(vertical: 16),
            decoration: BoxDecoration(
              border: Border(
                top: const BorderSide(color: AppColors.border),
                bottom: i == steps.length - 1
                    ? const BorderSide(color: AppColors.border)
                    : BorderSide.none,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  step.$1,
                  style: const TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 14.8,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: 5),
                Text(
                  step.$2,
                  style: const TextStyle(
                    color: AppColors.textSecondary,
                    fontSize: 13.8,
                    height: 1.55,
                  ),
                ),
              ],
            ),
          );
        }),
      ],
    );

    final rightEditorialPanel = Container(
      padding: EdgeInsets.all(isDesktop ? 32 : 24),
      decoration: BoxDecoration(
        color: AppColors.textPrimary,
        borderRadius: BorderRadius.circular(12),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            'Halo, Pemilik Usaha!',
            style: TextStyle(
              color: Color(0xFFD4D4D8),
              fontSize: 13,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: 12),
          const Text(
            '“Sejak memakai SeWaroeng, uang laci dan stok bahan dapur selalu cocok setiap malam—bahkan ketika saya memantau dari rumah.”',
            style: TextStyle(
              color: Colors.white,
              fontSize: 18,
              fontWeight: FontWeight.w600,
              height: 1.48,
              letterSpacing: -0.25,
            ),
          ),
          const SizedBox(height: 16),
          const Text(
            'Bu Sari — Pemilik Warung Sederhana, Bekasi',
            style: TextStyle(
              color: Color(0xFFE4E4E7),
              fontSize: 13,
              fontWeight: FontWeight.w500,
            ),
          ),
          const SizedBox(height: 24),
          const Divider(color: Color(0xFF2E2E32), height: 1),
          const SizedBox(height: 20),
          _buildDarkCheckRow('Bahasa sehari-hari yang mudah dipakai semua usia'),
          const SizedBox(height: 10),
          _buildDarkCheckRow('Hak akses terpisah antara pemilik, manajer & kasir'),
          const SizedBox(height: 10),
          _buildDarkCheckRow('Tetap berjalan lancar saat jaringan internet mati'),
          const SizedBox(height: 24),
          ElevatedButton(
            onPressed: isAuthenticated ? _goDashboard : _goRegister,
            style: ElevatedButton.styleFrom(
              backgroundColor: Colors.white,
              foregroundColor: AppColors.textPrimary,
              minimumSize: const Size(0, 42),
            ),
            child: Text(
              isAuthenticated ? 'Buka Panel Usaha' : 'Mulai Pakai Gratis',
            ),
          ),
        ],
      ),
    );

    return Container(
      key: _workflowKey,
      color: AppColors.surface,
      padding: EdgeInsets.symmetric(
        horizontal: isDesktop ? 40 : 16,
        vertical: isDesktop ? 64 : 40,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1160),
          child: isDesktop
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(
                      flex: 10,
                      child: Padding(
                        padding: const EdgeInsets.only(right: 40),
                        child: leftWorkflow,
                      ),
                    ),
                    Expanded(flex: 10, child: rightEditorialPanel),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    leftWorkflow,
                    const SizedBox(height: 28),
                    rightEditorialPanel,
                  ],
                ),
        ),
      ),
    );
  }

  Widget _buildDarkCheckRow(String label) {
    return Row(
      children: [
        const Icon(
          Icons.check_rounded,
          color: Color(0xFF60A5FA),
          size: 18,
        ),
        const SizedBox(width: 10),
        Expanded(
          child: Text(
            label,
            style: const TextStyle(
              color: Color(0xFFE4E4E7),
              fontSize: 13.5,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildStarterSection({
    required bool isDesktop,
    required bool isAuthenticated,
  }) {
    const includes = [
      'Kasir tunai, QRIS, dan cetak struk tanpa batas',
      'Pencatatan resep, stok bahan, dan belanja pemasok',
      'Laporan penjualan harian, biaya operasional & laba bersih',
      'Data tersimpan aman dengan pembaruan fitur rutin',
    ];

    final leftCopy = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          'Mulai hari ini',
          style: AppTextStyles.friendlyLead(fontSize: 13),
        ),
        const SizedBox(height: 8),
        Text(
          'Rapikan operasional usaha Anda tanpa biaya pendaftaran.',
          style: AppTextStyles.editorialHeading(fontSize: isDesktop ? 26 : 21),
        ),
        const SizedBox(height: 16),
        ...includes.map(
          (item) => Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Row(
              children: [
                const Icon(
                  Icons.check_rounded,
                  color: AppColors.primary,
                  size: 18,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    item,
                    style: const TextStyle(
                      color: AppColors.textBody,
                      fontSize: 14,
                      fontWeight: FontWeight.w500,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );

    final rightBox = Container(
      padding: const EdgeInsets.all(28),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: AppColors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const Text(
            'Paket Mulai Usaha',
            style: TextStyle(
              color: AppColors.textMuted,
              fontSize: 13,
              fontWeight: FontWeight.w600,
            ),
          ),
          const SizedBox(height: 6),
          const Wrap(
            crossAxisAlignment: WrapCrossAlignment.end,
            spacing: 8,
            runSpacing: 4,
            children: [
              Text(
                'Rp 0',
                style: TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 34,
                  fontWeight: FontWeight.w700,
                  letterSpacing: -0.8,
                ),
              ),
              Padding(
                padding: EdgeInsets.only(bottom: 5),
                child: Text(
                  'untuk mendaftar & mencoba',
                  style: TextStyle(
                    color: AppColors.textMuted,
                    fontSize: 13.5,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 18),
          SizedBox(
            width: double.infinity,
            height: 44,
            child: ElevatedButton(
              onPressed: isAuthenticated ? _goDashboard : _goRegister,
              child: Text(
                isAuthenticated
                    ? 'Buka Dashboard Usaha'
                    : 'Daftar Usaha Gratis',
              ),
            ),
          ),
          const SizedBox(height: 12),
          const Row(
            children: [
              Icon(
                Icons.verified_user_outlined,
                size: 15,
                color: AppColors.textMuted,
              ),
              SizedBox(width: 6),
              Expanded(
                child: Text(
                  'Tanpa kartu kredit • Langsung aktif dalam 1 menit',
                  style: TextStyle(
                    color: AppColors.textMuted,
                    fontSize: 12.2,
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );

    return Container(
      key: _pricingKey,
      decoration: const BoxDecoration(
        color: AppColors.canvas,
        border: Border.symmetric(
          horizontal: BorderSide(color: AppColors.border),
        ),
      ),
      padding: EdgeInsets.symmetric(
        horizontal: isDesktop ? 40 : 16,
        vertical: isDesktop ? 60 : 38,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1160),
          child: isDesktop
              ? Row(
                  crossAxisAlignment: CrossAxisAlignment.center,
                  children: [
                    Expanded(
                      flex: 11,
                      child: Padding(
                        padding: const EdgeInsets.only(right: 40),
                        child: leftCopy,
                      ),
                    ),
                    Expanded(flex: 9, child: rightBox),
                  ],
                )
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    leftCopy,
                    const SizedBox(height: 24),
                    rightBox,
                  ],
                ),
        ),
      ),
    );
  }

  /// Hairline-divided editorial FAQ list (starts fully closed, smooth multi-open).
  Widget _buildFaqSection({required bool isDesktop}) {
    const faqs = [
      (
        'Apakah tetap bisa mencatat jualan kalau internet sedang mati?',
        'Bisa. Kasir tetap berjalan lancar untuk mencatat pesanan dan mencetak struk, lalu data otomatis tersimpan kembali saat internet menyala.',
      ),
      (
        'Apakah orang tua atau pegawai baru mudah memakainya?',
        'Sangat mudah. Seluruh menu menggunakan bahasa Indonesia sehari-hari yang jelas tanpa istilah rumit.',
      ),
      (
        'Bisakah pemilik memantau beberapa cabang dari rumah?',
        'Bisa. Anda cukup membuka halaman Dashboard dari HP atau laptop untuk melihat penjualan, uang laci, dan sisa stok tiap cabang.',
      ),
    ];

    return Container(
      key: _faqKey,
      color: AppColors.surface,
      padding: EdgeInsets.symmetric(
        horizontal: isDesktop ? 40 : 16,
        vertical: isDesktop ? 60 : 38,
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 820),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                'Tanya jawab',
                style: AppTextStyles.friendlyLead(fontSize: 13),
              ),
              const SizedBox(height: 8),
              Text(
                'Hal yang sering ditanyakan pemilik usaha',
                style: AppTextStyles.editorialHeading(
                  fontSize: isDesktop ? 24 : 20,
                ),
              ),
              const SizedBox(height: 24),
              Container(
                decoration: const BoxDecoration(
                  border: Border(top: BorderSide(color: AppColors.border)),
                ),
                child: Column(
                  children: List.generate(faqs.length, (i) {
                    final item = faqs[i];
                    final isOpen = _openFaqIndices.contains(i);
                    return Container(
                      decoration: const BoxDecoration(
                        border: Border(
                          bottom: BorderSide(color: AppColors.border),
                        ),
                      ),
                      child: Material(
                        color: Colors.transparent,
                        child: InkWell(
                          key: Key('landing_faq_item_$i'),
                          hoverColor: AppColors.surfaceHover,
                          onTap: () {
                            setState(() {
                              if (isOpen) {
                                _openFaqIndices.remove(i);
                              } else {
                                _openFaqIndices.add(i);
                              }
                            });
                          },
                          child: Padding(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 4,
                              vertical: 18,
                            ),
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Row(
                                  children: [
                                    Expanded(
                                      child: Text(
                                        item.$1,
                                        style: const TextStyle(
                                          color: AppColors.textPrimary,
                                          fontSize: 15,
                                          fontWeight: FontWeight.w600,
                                        ),
                                      ),
                                    ),
                                    const SizedBox(width: 12),
                                    AnimatedRotation(
                                      turns: isOpen ? 0.5 : 0.0,
                                      duration: const Duration(
                                        milliseconds: 260,
                                      ),
                                      curve: Curves.easeOutCubic,
                                      child: const Icon(
                                        Icons.keyboard_arrow_down_rounded,
                                        color: AppColors.textSecondary,
                                        size: 20,
                                      ),
                                    ),
                                  ],
                                ),
                                ClipRect(
                                  child: AnimatedSize(
                                    duration: const Duration(milliseconds: 280),
                                    curve: Curves.easeOutCubic,
                                    alignment: Alignment.topCenter,
                                    child: AnimatedOpacity(
                                      opacity: isOpen ? 1.0 : 0.0,
                                      duration: const Duration(
                                        milliseconds: 200,
                                      ),
                                      curve: Curves.easeOut,
                                      child: isOpen
                                          ? Padding(
                                              padding: const EdgeInsets.only(
                                                top: 10,
                                                right: 28,
                                              ),
                                              child: Text(
                                                item.$2,
                                                style: const TextStyle(
                                                  color:
                                                      AppColors.textSecondary,
                                                  fontSize: 14,
                                                  height: 1.55,
                                                ),
                                              ),
                                            )
                                          : const SizedBox(
                                              width: double.infinity,
                                              height: 0,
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
                  }),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildFooter({required bool isDesktop}) {
    return Container(
      padding: EdgeInsets.symmetric(
        horizontal: isDesktop ? 40 : 16,
        vertical: 22,
      ),
      decoration: const BoxDecoration(
        color: AppColors.canvas,
        border: Border(top: BorderSide(color: AppColors.border)),
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1160),
          child: Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: 16,
            runSpacing: 10,
            children: [
              const Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  AppBrandMark(size: 24),
                  SizedBox(width: 8),
                  Flexible(
                    child: Text(
                      '© 2026 SeWaroeng — Aplikasi Kasir & Manajemen Usaha',
                      style: TextStyle(
                        color: AppColors.textMuted,
                        fontSize: 12.8,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                  ),
                ],
              ),
              TextButton(
                onPressed: _goLogin,
                style: TextButton.styleFrom(
                  foregroundColor: AppColors.textSecondary,
                ),
                child: const Text('Masuk ke Panel Usaha'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
