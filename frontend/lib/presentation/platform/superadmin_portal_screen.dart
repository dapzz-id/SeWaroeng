import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../core/auth/auth_service.dart';
import '../../core/payment/payment_service.dart';
import '../../core/platform/superadmin_service.dart';
import '../../core/routing/app_routes.dart';
import '../../core/tenant/tenant_model.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import 'payment_gateway_settings_screen.dart';

enum _ConsoleSection {
  dashboard,
  tenants,
  plans,
  upgrades,
  merchantKyc,
}

enum _TenantStatusFilter {
  all,
  active,
  inactive,
}

/// Platform Superadmin SaaS Console for managing F&B tenants,
/// subscription plan assignments, and global payment gateway providers.
class SuperadminPortalScreen extends StatefulWidget {
  final SuperadminService superadminService;
  final PaymentGatewayService paymentGatewayService;
  final AuthService? authService;

  const SuperadminPortalScreen({
    super.key,
    required this.superadminService,
    required this.paymentGatewayService,
    this.authService,
  });

  @override
  State<SuperadminPortalScreen> createState() => _SuperadminPortalScreenState();
}

class _SuperadminPortalScreenState extends State<SuperadminPortalScreen> {
  final GlobalKey<ScaffoldState> _scaffoldKey = GlobalKey<ScaffoldState>();
  final ScrollController _scrollController = ScrollController();
  final TextEditingController _searchController = TextEditingController();
  final FocusNode _searchFocusNode = FocusNode();

  _ConsoleSection _activeSection = _ConsoleSection.dashboard;
  _TenantStatusFilter _statusFilter = _TenantStatusFilter.all;
  String _searchQuery = '';
  String? _upgradeStatusFilter;
  String? _kycStatusFilter = 'pending_verification';
  final TextEditingController _staticQrisCtrl = TextEditingController();
  final TextEditingController _merchantLabelCtrl = TextEditingController();
  bool _qrisFieldsInitialized = false;

  @override
  void initState() {
    super.initState();
    widget.superadminService.addListener(_onChanged);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) {
        widget.superadminService.loadDashboard();
      }
    });
  }

  @override
  void dispose() {
    widget.superadminService.removeListener(_onChanged);
    _scrollController.dispose();
    _searchController.dispose();
    _searchFocusNode.dispose();
    _staticQrisCtrl.dispose();
    _merchantLabelCtrl.dispose();
    super.dispose();
  }

  void _onChanged() {
    final qs = widget.superadminService.qrisSettings;
    if (qs != null && !_qrisFieldsInitialized) {
      _staticQrisCtrl.text = qs.staticQris;
      _merchantLabelCtrl.text = qs.merchantLabel;
      _qrisFieldsInitialized = true;
    }
    if (mounted) setState(() {});
  }

  void _openPaymentSettings({String? initialTenantId}) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => PaymentGatewaySettingsScreen(
          paymentService: widget.paymentGatewayService,
          initialTenantId: initialTenantId,
        ),
      ),
    );
  }

  Future<void> _handleLogout() async {
    final auth = widget.authService;
    if (auth == null) return;
    await auth.logout();
    if (!mounted) return;
    Navigator.of(context).pushNamedAndRemoveUntil(
      AppRoutes.login,
      (route) => false,
    );
  }

  Future<void> _showHelpDialog() async {
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Bantuan Superadmin Console'),
        content: const Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              'Gunakan panel ini untuk mengelola usaha terdaftar, mengatur paket langganan, dan mengonfigurasi pembayaran pusat.',
              style: TextStyle(height: 1.5, color: AppColors.textSecondary),
            ),
            SizedBox(height: 12),
            Text(
              '• Tekan Ctrl + K untuk langsung mencari usaha.\n'
              '• Klik Ubah Paket pada usaha untuk upgrade atau perpanjangan.\n'
              '• Klik Pembayaran untuk mengatur metode pembayaran usaha.',
              style: TextStyle(fontSize: 13, height: 1.55),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Tutup'),
          ),
          ElevatedButton(
            onPressed: () {
              Navigator.pop(ctx);
              _openPaymentSettings();
            },
            child: const Text('Pembayaran Pusat'),
          ),
        ],
      ),
    );
  }

  Future<void> _showAssignPlanDialog(PlatformTenantItem tenant) async {
    final plans = widget.superadminService.plans;
    if (plans.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Belum ada daftar paket langganan tersedia.'),
        ),
      );
      return;
    }

    String selectedPlanId = plans.first.id;
    String transition = 'upgrade';

    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) => AlertDialog(
          title: Text('Atur Paket: ${tenant.name}'),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              DropdownButtonFormField<String>(
                initialValue: selectedPlanId,
                dropdownColor: AppColors.surface,
                decoration:
                    const InputDecoration(labelText: 'Pilih Paket Langganan'),
                items: plans
                    .map(
                      (p) => DropdownMenuItem(
                        value: p.id,
                        child: Text(
                          '${p.name} (${AppFormatters.rupiah(p.priceMinor)}/${p.billingInterval})',
                        ),
                      ),
                    )
                    .toList(),
                onChanged: (v) {
                  if (v != null) setDialogState(() => selectedPlanId = v);
                },
              ),
              const SizedBox(height: 12),
              DropdownButtonFormField<String>(
                initialValue: transition,
                dropdownColor: AppColors.surface,
                decoration: const InputDecoration(labelText: 'Jenis Transisi'),
                items: const [
                  DropdownMenuItem(
                    value: 'upgrade',
                    child: Text('Upgrade Paket'),
                  ),
                  DropdownMenuItem(
                    value: 'downgrade',
                    child: Text('Downgrade Paket'),
                  ),
                  DropdownMenuItem(
                    value: 'renewal',
                    child: Text('Perpanjangan'),
                  ),
                ],
                onChanged: (v) {
                  if (v != null) setDialogState(() => transition = v);
                },
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx, false),
              child: const Text('Batal'),
            ),
            ElevatedButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: const Text('Simpan Paket'),
            ),
          ],
        ),
      ),
    );

    if (confirmed != true || !mounted) return;
    final ok = await widget.superadminService.assignPlanToTenant(
      tenantId: tenant.id,
      planId: selectedPlanId,
      transitionType: transition,
    );
    if (!mounted) return;

    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          ok
              ? 'Paket untuk ${tenant.name} berhasil diperbarui.'
              : (widget.superadminService.errorMessage ??
                  'Gagal mengubah paket.'),
        ),
        backgroundColor: ok ? AppColors.successDark : AppColors.rose,
      ),
    );
  }

  List<PlatformTenantItem> _filteredTenants(SuperadminService s) {
    return s.tenants.where((t) {
      if (_statusFilter == _TenantStatusFilter.active &&
          t.status.toLowerCase() != 'active') {
        return false;
      }
      if (_statusFilter == _TenantStatusFilter.inactive &&
          t.status.toLowerCase() == 'active') {
        return false;
      }
      if (_searchQuery.isEmpty) return true;
      final q = _searchQuery.toLowerCase();
      return t.name.toLowerCase().contains(q) ||
          t.slug.toLowerCase().contains(q) ||
          (t.activePlanName?.toLowerCase().contains(q) ?? false);
    }).toList();
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.superadminService;
    final filtered = _filteredTenants(s);

    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.keyK, control: true): () {
          _searchFocusNode.requestFocus();
        },
      },
      child: Focus(
        autofocus: false,
        child: LayoutBuilder(
          builder: (context, constraints) {
            final isDesktop = constraints.maxWidth >= 980;
            final isWide = constraints.maxWidth >= 720;

            return Scaffold(
              key: _scaffoldKey,
              backgroundColor: const Color(0xFFF3F6FB),
              drawer: isDesktop
                  ? null
                  : Drawer(
                      width: 264,
                      backgroundColor: AppColors.surface,
                      child: SafeArea(
                        child: _buildSidebar(
                          onItemSelected: () => Navigator.pop(context),
                        ),
                      ),
                    ),
              body: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (isDesktop)
                    Container(
                      width: 248,
                      decoration: const BoxDecoration(
                        color: AppColors.surface,
                        border: Border(
                          right: BorderSide(color: Color(0xFFE5EAF2)),
                        ),
                      ),
                      child: _buildSidebar(),
                    ),
                  Expanded(
                    child: Column(
                      children: [
                        _buildTopBar(
                          isDesktop: isDesktop,
                          isWide: isWide,
                          service: s,
                        ),
                        Expanded(
                          child: RefreshIndicator(
                            onRefresh: () => s.loadDashboard(),
                            child: AppSmoothWheelScroll(
                              controller: _scrollController,
                              child: ListView(
                                controller: _scrollController,
                                physics: const AlwaysScrollableScrollPhysics(),
                                padding: EdgeInsets.symmetric(
                                  horizontal: isWide ? 28 : 16,
                                  vertical: 22,
                                ),
                                children: [
                                  if (s.errorMessage != null)
                                    _buildErrorBanner(s.errorMessage!),
                                  if (_activeSection ==
                                      _ConsoleSection.dashboard) ...[
                                    _buildHeroBanner(isWide: isWide),
                                    const SizedBox(height: 18),
                                    _buildKpiGrid(s, isWide: isWide),
                                    const SizedBox(height: 20),
                                    _buildTenantsSectionCard(
                                      s: s,
                                      filtered: filtered,
                                      isWide: isWide,
                                    ),
                                  ] else if (_activeSection ==
                                      _ConsoleSection.tenants) ...[
                                    _buildTenantsSectionCard(
                                      s: s,
                                      filtered: filtered,
                                      isWide: isWide,
                                    ),
                                  ] else if (_activeSection ==
                                      _ConsoleSection.plans) ...[
                                    _buildPlansSectionCard(
                                      s: s,
                                      isWide: isWide,
                                    ),
                                  ] else if (_activeSection ==
                                      _ConsoleSection.upgrades) ...[
                                    _buildUpgradesAndQueuesSection(
                                      s: s,
                                      isWide: isWide,
                                    ),
                                  ] else ...[
                                    _buildMerchantKycSection(
                                      s: s,
                                      isWide: isWide,
                                    ),
                                  ],
                                  const SizedBox(height: 24),
                                ],
                              ),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            );
          },
        ),
      ),
    );
  }

  Widget _buildSidebar({VoidCallback? onItemSelected}) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 22, 20, 18),
          child: Row(
            children: [
              const AppBrandMark(size: 36, filledBlue: true),
              const SizedBox(width: 11),
              const Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'SeWaroeng',
                      style: TextStyle(
                        fontSize: 16.5,
                        fontWeight: FontWeight.w800,
                        color: AppColors.textPrimary,
                        letterSpacing: -0.3,
                      ),
                    ),
                    Text(
                      'Superadmin Console',
                      style: TextStyle(
                        fontSize: 11.5,
                        fontWeight: FontWeight.w500,
                        color: AppColors.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 4),
        Expanded(
          child: ListView(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            children: [
              _SidebarNavItem(
                icon: Icons.home_rounded,
                label: 'Dashboard',
                isActive: _activeSection == _ConsoleSection.dashboard,
                onTap: () {
                  setState(() => _activeSection = _ConsoleSection.dashboard);
                  onItemSelected?.call();
                },
              ),
              const SizedBox(height: 4),
              _SidebarNavItem(
                icon: Icons.storefront_rounded,
                label: 'Daftar Usaha',
                isActive: _activeSection == _ConsoleSection.tenants,
                onTap: () {
                  setState(() => _activeSection = _ConsoleSection.tenants);
                  onItemSelected?.call();
                },
              ),
              const SizedBox(height: 4),
              _SidebarNavItem(
                icon: Icons.layers_outlined,
                label: 'Paket & Layanan',
                isActive: _activeSection == _ConsoleSection.plans,
                onTap: () {
                  setState(() => _activeSection = _ConsoleSection.plans);
                  onItemSelected?.call();
                },
              ),
              const SizedBox(height: 4),
              _SidebarNavItem(
                icon: Icons.qr_code_2_rounded,
                label: 'Verifikasi QRIS & Queue',
                isActive: _activeSection == _ConsoleSection.upgrades,
                onTap: () {
                  setState(() => _activeSection = _ConsoleSection.upgrades);
                  widget.superadminService.loadOperationsData(
                    upgradeStatus: _upgradeStatusFilter,
                  );
                  onItemSelected?.call();
                },
              ),
              const SizedBox(height: 4),
              _SidebarNavItem(
                icon: Icons.verified_user_outlined,
                label: 'Verifikasi Merchant (KYC)',
                isActive: _activeSection == _ConsoleSection.merchantKyc,
                onTap: () {
                  setState(() => _activeSection = _ConsoleSection.merchantKyc);
                  widget.superadminService.fetchMerchantVerifications(
                    status: _kycStatusFilter,
                  );
                  onItemSelected?.call();
                },
              ),
              const SizedBox(height: 4),
              _SidebarNavItem(
                icon: Icons.credit_card_rounded,
                label: 'Pembayaran Pusat',
                isActive: false,
                onTap: () {
                  onItemSelected?.call();
                  _openPaymentSettings();
                },
              ),
              const SizedBox(height: 4),
              _SidebarNavItem(
                icon: Icons.help_outline_rounded,
                label: 'Bantuan',
                isActive: false,
                onTap: () {
                  onItemSelected?.call();
                  _showHelpDialog();
                },
              ),
            ],
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(14, 8, 14, 14),
          child: Container(
            padding: const EdgeInsets.all(14),
            decoration: BoxDecoration(
              color: const Color(0xFFF0F6FF),
              borderRadius: BorderRadius.circular(14),
              border: Border.all(color: const Color(0xFFDBEAFE)),
            ),
            child: Column(
              children: [
                Container(
                  width: 34,
                  height: 34,
                  decoration: BoxDecoration(
                    color: Colors.white,
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: const Color(0xFFDBEAFE)),
                  ),
                  child: const Icon(
                    Icons.headset_mic_rounded,
                    size: 18,
                    color: AppColors.primary,
                  ),
                ),
                const SizedBox(height: 10),
                const Text(
                  'Butuh bantuan?',
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w700,
                    color: AppColors.textPrimary,
                  ),
                ),
                const SizedBox(height: 3),
                const Text(
                  'Atur pembayaran pusat atau lihat panduan konsol.',
                  textAlign: TextAlign.center,
                  style: TextStyle(
                    fontSize: 11.5,
                    color: AppColors.textSecondary,
                    height: 1.4,
                  ),
                ),
                const SizedBox(height: 10),
                SizedBox(
                  width: double.infinity,
                  child: OutlinedButton.icon(
                    onPressed: () {
                      onItemSelected?.call();
                      _showHelpDialog();
                    },
                    style: OutlinedButton.styleFrom(
                      backgroundColor: Colors.white,
                      foregroundColor: AppColors.primary,
                      side: const BorderSide(color: Color(0xFFBFDBFE)),
                      padding: const EdgeInsets.symmetric(vertical: 8),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(10),
                      ),
                    ),
                    icon: const Icon(Icons.chat_bubble_outline_rounded, size: 15),
                    label: const Text(
                      'Panduan Konsol',
                      style: TextStyle(
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
        const Divider(height: 1, color: Color(0xFFE5EAF2)),
        Padding(
          padding: const EdgeInsets.fromLTRB(18, 12, 18, 16),
          child: Row(
            children: [
              const AppBrandMark(size: 24, filledBlue: true),
              const SizedBox(width: 9),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text(
                      'SeWaroeng Platform',
                      style: TextStyle(
                        fontSize: 11.5,
                        fontWeight: FontWeight.w700,
                        color: AppColors.textPrimary,
                      ),
                    ),
                    Text(
                      '© ${DateTime.now().year} Semua hak dilindungi.',
                      style: const TextStyle(
                        fontSize: 10.5,
                        color: AppColors.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildTopBar({
    required bool isDesktop,
    required bool isWide,
    required SuperadminService service,
  }) {
    final userName = widget.authService?.state.user?.name ?? 'Superadmin';
    final initials = userName.trim().isNotEmpty
        ? userName
            .trim()
            .split(RegExp(r'\s+'))
            .take(2)
            .map((e) => e[0].toUpperCase())
            .join()
        : 'SA';

    return Container(
      height: 68,
      padding: EdgeInsets.symmetric(horizontal: isWide ? 28 : 14),
      decoration: const BoxDecoration(
        color: Color(0xFFF8FAFE),
        border: Border(bottom: BorderSide(color: Color(0xFFE5EAF2))),
      ),
      child: Row(
        children: [
          if (!isDesktop) ...[
            IconButton(
              tooltip: 'Menu',
              onPressed: () => _scaffoldKey.currentState?.openDrawer(),
              icon: const Icon(Icons.menu_rounded, color: AppColors.textPrimary),
            ),
            const SizedBox(width: 6),
          ],
          Expanded(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 460),
              child: Container(
                height: 42,
                decoration: BoxDecoration(
                  color: Colors.white,
                  borderRadius: BorderRadius.circular(12),
                  border: Border.all(color: const Color(0xFFE2E8F0)),
                  boxShadow: const [
                    BoxShadow(
                      color: Color(0x0A0F172A),
                      blurRadius: 8,
                      offset: Offset(0, 2),
                    ),
                  ],
                ),
                child: Row(
                  children: [
                    const SizedBox(width: 12),
                    const Icon(
                      Icons.search_rounded,
                      size: 19,
                      color: AppColors.textMuted,
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: TextField(
                        controller: _searchController,
                        focusNode: _searchFocusNode,
                        onChanged: (v) => setState(() => _searchQuery = v),
                        style: const TextStyle(
                          fontSize: 13.5,
                          color: AppColors.textPrimary,
                        ),
                        decoration: const InputDecoration(
                          hintText: 'Cari nama usaha atau kode paket...',
                          hintStyle: TextStyle(
                            fontSize: 13.5,
                            color: AppColors.textMuted,
                          ),
                          border: InputBorder.none,
                          enabledBorder: InputBorder.none,
                          focusedBorder: InputBorder.none,
                          isDense: true,
                          contentPadding: EdgeInsets.symmetric(vertical: 10),
                          filled: false,
                        ),
                      ),
                    ),
                    if (_searchQuery.isNotEmpty)
                      IconButton(
                        tooltip: 'Hapus pencarian',
                        icon: const Icon(Icons.close_rounded, size: 17),
                        onPressed: () {
                          _searchController.clear();
                          setState(() => _searchQuery = '');
                        },
                      )
                    else if (isWide)
                      Container(
                        margin: const EdgeInsets.only(right: 8),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 8,
                          vertical: 4,
                        ),
                        decoration: BoxDecoration(
                          color: const Color(0xFFF1F5F9),
                          borderRadius: BorderRadius.circular(7),
                          border: Border.all(color: const Color(0xFFE2E8F0)),
                        ),
                        child: const Text(
                          'Ctrl + K',
                          style: TextStyle(
                            fontSize: 11,
                            fontWeight: FontWeight.w600,
                            color: AppColors.textSecondary,
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
          const SizedBox(width: 12),
          IconButton(
            tooltip: 'Muat Ulang',
            onPressed: () => service.loadDashboard(),
            style: IconButton.styleFrom(
              backgroundColor: Colors.white,
              side: const BorderSide(color: Color(0xFFE2E8F0)),
              shape: const CircleBorder(),
            ),
            icon: service.isLoading
                ? const SizedBox(
                    width: 17,
                    height: 17,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  )
                : const Icon(
                    Icons.refresh_rounded,
                    size: 19,
                    color: AppColors.textSecondary,
                  ),
          ),
          const SizedBox(width: 8),
          Stack(
            clipBehavior: Clip.none,
            children: [
              IconButton(
                tooltip: 'Pengaturan Pembayaran Pusat',
                onPressed: () => _openPaymentSettings(),
                style: IconButton.styleFrom(
                  backgroundColor: Colors.white,
                  side: const BorderSide(color: Color(0xFFE2E8F0)),
                  shape: const CircleBorder(),
                ),
                icon: const Icon(
                  Icons.notifications_none_rounded,
                  size: 20,
                  color: AppColors.textPrimary,
                ),
              ),
              if (service.tenants.isNotEmpty)
                Positioned(
                  right: 2,
                  top: 2,
                  child: Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 5,
                      vertical: 1,
                    ),
                    decoration: BoxDecoration(
                      color: AppColors.rose,
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: Text(
                      '${service.tenants.length}',
                      style: const TextStyle(
                        fontSize: 10,
                        fontWeight: FontWeight.w700,
                        color: Colors.white,
                      ),
                    ),
                  ),
                ),
            ],
          ),
          const SizedBox(width: 10),
          PopupMenuButton<String>(
            tooltip: 'Menu Akun',
            offset: const Offset(0, 48),
            onSelected: (value) {
              if (value == 'payment') {
                _openPaymentSettings();
              } else if (value == 'refresh') {
                service.loadDashboard();
              } else if (value == 'logout') {
                _handleLogout();
              }
            },
            itemBuilder: (ctx) => [
              const PopupMenuItem(
                value: 'payment',
                child: Row(
                  children: [
                    Icon(Icons.credit_card_rounded, size: 18),
                    SizedBox(width: 10),
                    Text('Pembayaran Pusat'),
                  ],
                ),
              ),
              const PopupMenuItem(
                value: 'refresh',
                child: Row(
                  children: [
                    Icon(Icons.refresh_rounded, size: 18),
                    SizedBox(width: 10),
                    Text('Muat Ulang Data'),
                  ],
                ),
              ),
              if (widget.authService != null) ...[
                const PopupMenuDivider(),
                const PopupMenuItem(
                  value: 'logout',
                  child: Row(
                    children: [
                      Icon(Icons.logout_rounded,
                          size: 18, color: AppColors.rose),
                      SizedBox(width: 10),
                      Text(
                        'Keluar',
                        style: TextStyle(color: AppColors.rose),
                      ),
                    ],
                  ),
                ),
              ],
            ],
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 5),
              decoration: BoxDecoration(
                color: Colors.white,
                borderRadius: BorderRadius.circular(999),
                border: Border.all(color: const Color(0xFFE2E8F0)),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  CircleAvatar(
                    radius: 15,
                    backgroundColor: AppColors.primary,
                    child: Text(
                      initials,
                      style: const TextStyle(
                        fontSize: 11.5,
                        fontWeight: FontWeight.w700,
                        color: Colors.white,
                      ),
                    ),
                  ),
                  if (isWide) ...[
                    const SizedBox(width: 9),
                    Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        const Text(
                          'Halo,',
                          style: TextStyle(
                            fontSize: 10.5,
                            color: AppColors.textMuted,
                            height: 1.1,
                          ),
                        ),
                        ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 120),
                          child: Text(
                            userName,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(
                              fontSize: 12.5,
                              fontWeight: FontWeight.w700,
                              color: AppColors.textPrimary,
                              height: 1.15,
                            ),
                          ),
                        ),
                      ],
                    ),
                    const SizedBox(width: 4),
                    const Icon(
                      Icons.keyboard_arrow_down_rounded,
                      size: 18,
                      color: AppColors.textSecondary,
                    ),
                  ],
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildHeroBanner({required bool isWide}) {
    return Container(
      padding: EdgeInsets.symmetric(
        horizontal: isWide ? 28 : 20,
        vertical: isWide ? 24 : 20,
      ),
      decoration: BoxDecoration(
        gradient: const LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            Color(0xFFEEF5FF),
            Color(0xFFF8FAFF),
            Color(0xFFE6F0FF),
          ],
        ),
        borderRadius: BorderRadius.circular(20),
        border: Border.all(color: const Color(0xFFDBEAFE)),
      ),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 11, vertical: 5),
                  decoration: BoxDecoration(
                    color: Colors.white.withValues(alpha: 0.9),
                    borderRadius: BorderRadius.circular(999),
                    border: Border.all(color: const Color(0xFFDBEAFE)),
                  ),
                  child: const Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(
                        Icons.auto_awesome_rounded,
                        size: 14,
                        color: AppColors.amber,
                      ),
                      SizedBox(width: 6),
                      Text(
                        'Selamat datang di',
                        style: TextStyle(
                          fontSize: 12,
                          fontWeight: FontWeight.w600,
                          color: AppColors.textSecondary,
                        ),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 12),
                Text.rich(
                  const TextSpan(
                    children: [
                      TextSpan(
                        text: 'Superadmin ',
                        style: TextStyle(
                          color: Color(0xFF0F172A),
                        ),
                      ),
                      TextSpan(
                        text: 'SaaS Console',
                        style: TextStyle(
                          color: AppColors.primary,
                        ),
                      ),
                    ],
                  ),
                  style: TextStyle(
                    fontSize: isWide ? 28 : 22,
                    fontWeight: FontWeight.w800,
                    letterSpacing: -0.6,
                    height: 1.15,
                  ),
                ),
                const SizedBox(height: 8),
                const Text(
                  'Kelola data usaha, paket langganan, dan layanan pembayaran dengan mudah dan efisien.',
                  style: TextStyle(
                    fontSize: 13.5,
                    color: AppColors.textSecondary,
                    height: 1.5,
                  ),
                ),
              ],
            ),
          ),
          if (isWide) ...[
            const SizedBox(width: 24),
            _buildHeroMiniPreview(),
          ],
        ],
      ),
    );
  }

  Widget _buildHeroMiniPreview() {
    return SizedBox(
      width: 210,
      height: 122,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned(
            left: 0,
            top: 8,
            child: Transform.rotate(
              angle: -0.05,
              child: Container(
                width: 158,
                height: 102,
                padding: const EdgeInsets.all(10),
                decoration: BoxDecoration(
                  color: Colors.white,
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(
                    color: const Color(0xFF1E293B),
                    width: 2.5,
                  ),
                  boxShadow: const [
                    BoxShadow(
                      color: Color(0x1F1D4ED8),
                      blurRadius: 18,
                      offset: Offset(0, 10),
                    ),
                  ],
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Container(
                          width: 34,
                          height: 6,
                          decoration: BoxDecoration(
                            color: const Color(0xFFDBEAFE),
                            borderRadius: BorderRadius.circular(99),
                          ),
                        ),
                        const Spacer(),
                        for (final c in const [
                          Color(0xFF93C5FD),
                          Color(0xFF60A5FA),
                          Color(0xFF2563EB),
                        ])
                          Container(
                            width: 5,
                            height: 5,
                            margin: const EdgeInsets.only(left: 3),
                            decoration: BoxDecoration(
                              color: c,
                              shape: BoxShape.circle,
                            ),
                          ),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Expanded(
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.end,
                        children: [
                          for (final h in const [0.45, 0.72, 0.55, 0.92, 0.68])
                            Expanded(
                              child: Padding(
                                padding:
                                    const EdgeInsets.symmetric(horizontal: 2.5),
                                child: FractionallySizedBox(
                                  heightFactor: h,
                                  alignment: Alignment.bottomCenter,
                                  child: Container(
                                    decoration: BoxDecoration(
                                      color: h > 0.8
                                          ? AppColors.primary
                                          : const Color(0xFFBFDBFE),
                                      borderRadius: BorderRadius.circular(4),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          Positioned(
            right: 4,
            bottom: 8,
            child: Transform.rotate(
              angle: 0.08,
              child: Container(
                width: 62,
                height: 62,
                decoration: BoxDecoration(
                  gradient: const LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: [Color(0xFF3B82F6), AppColors.primary],
                  ),
                  borderRadius: BorderRadius.circular(16),
                  boxShadow: const [
                    BoxShadow(
                      color: Color(0x331D4ED8),
                      blurRadius: 16,
                      offset: Offset(0, 8),
                    ),
                  ],
                ),
                child: const Icon(
                  Icons.storefront_rounded,
                  color: Colors.white,
                  size: 30,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildKpiGrid(SuperadminService s, {required bool isWide}) {
    final activeTenants =
        s.tenants.where((t) => t.status.toLowerCase() == 'active').length;
    final activePlans = s.plans.where((p) => p.isActive).length;

    final card1 = _buildKpiCard(
      label: 'Total Usaha',
      value: '${s.tenants.length}',
      badgeText: '↑ $activeTenants Aktif',
      icon: Icons.domain_rounded,
      gradientColors: const [Color(0xFFF3F8FF), Color(0xFFEAF2FF)],
      borderColor: const Color(0xFFDBEAFE),
      iconBg: const Color(0xFFDBEAFE),
      iconColor: AppColors.primary,
      badgeBg: const Color(0xFFDCFCE7),
      badgeColor: const Color(0xFF15803D),
    );

    final card2 = _buildKpiCard(
      label: 'Paket Aktif',
      value: '${s.plans.length}',
      badgeText: '↑ $activePlans Tersedia',
      icon: Icons.inventory_2_outlined,
      gradientColors: const [Color(0xFFF2FCF6), Color(0xFFE7F9EE)],
      borderColor: const Color(0xFFBBF7D0),
      iconBg: const Color(0xFFDCFCE7),
      iconColor: const Color(0xFF16A34A),
      badgeBg: const Color(0xFFDCFCE7),
      badgeColor: const Color(0xFF15803D),
    );

    if (!isWide) {
      return Column(
        children: [
          card1,
          const SizedBox(height: 12),
          card2,
        ],
      );
    }

    return Row(
      children: [
        Expanded(child: card1),
        const SizedBox(width: 16),
        Expanded(child: card2),
      ],
    );
  }

  Widget _buildKpiCard({
    required String label,
    required String value,
    required String badgeText,
    required IconData icon,
    required List<Color> gradientColors,
    required Color borderColor,
    required Color iconBg,
    required Color iconColor,
    required Color badgeBg,
    required Color badgeColor,
  }) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 20),
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: gradientColors,
        ),
        borderRadius: BorderRadius.circular(18),
        border: Border.all(color: borderColor),
        boxShadow: const [
          BoxShadow(
            color: Color(0x0A0F172A),
            blurRadius: 12,
            offset: Offset(0, 4),
          ),
        ],
      ),
      child: Row(
        children: [
          Container(
            width: 54,
            height: 54,
            decoration: BoxDecoration(
              color: iconBg,
              shape: BoxShape.circle,
            ),
            child: Icon(icon, color: iconColor, size: 26),
          ),
          const SizedBox(width: 18),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  label,
                  style: const TextStyle(
                    fontSize: 13.5,
                    fontWeight: FontWeight.w600,
                    color: AppColors.textSecondary,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  value,
                  style: const TextStyle(
                    fontSize: 30,
                    fontWeight: FontWeight.w800,
                    color: Color(0xFF0F172A),
                    letterSpacing: -0.8,
                    height: 1.15,
                  ),
                ),
              ],
            ),
          ),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 6),
            decoration: BoxDecoration(
              color: badgeBg,
              borderRadius: BorderRadius.circular(999),
            ),
            child: Text(
              badgeText,
              style: TextStyle(
                fontSize: 12,
                fontWeight: FontWeight.w700,
                color: badgeColor,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildErrorBanner(String message) {
    return Container(
      margin: const EdgeInsets.only(bottom: 14),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: AppColors.pastelCoral,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: AppColors.pastelCoralBorder),
      ),
      child: Row(
        children: [
          const Icon(Icons.error_outline_rounded, color: AppColors.roseDark),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              message,
              style: const TextStyle(
                color: AppColors.roseDark,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildTenantsSectionCard({
    required SuperadminService s,
    required List<PlatformTenantItem> filtered,
    required bool isWide,
  }) {
    return Container(
      padding: EdgeInsets.all(isWide ? 22 : 16),
      decoration: BoxDecoration(
        color: Colors.white,
        borderRadius: BorderRadius.circular(18),
        border: Border.all(color: const Color(0xFFE2E8F0)),
        boxShadow: const [
          BoxShadow(
            color: Color(0x0A0F172A),
            blurRadius: 14,
            offset: Offset(0, 4),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: const Color(0xFFEFF6FF),
                  borderRadius: BorderRadius.circular(12),
                ),
                child: const Icon(
                  Icons.groups_rounded,
                  color: AppColors.primary,
                  size: 22,
                ),
              ),
              const SizedBox(width: 12),
              const Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Daftar Usaha',
                      style: TextStyle(
                        fontSize: 16,
                        fontWeight: FontWeight.w800,
                        color: Color(0xFF0F172A),
                      ),
                    ),
                    SizedBox(height: 1),
                    Text(
                      'Kelola usaha yang terdaftar di sistem.',
                      style: TextStyle(
                        fontSize: 12.5,
                        color: AppColors.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
              PopupMenuButton<_TenantStatusFilter>(
                initialValue: _statusFilter,
                onSelected: (value) => setState(() => _statusFilter = value),
                itemBuilder: (ctx) => const [
                  PopupMenuItem(
                    value: _TenantStatusFilter.all,
                    child: Text('Semua Status'),
                  ),
                  PopupMenuItem(
                    value: _TenantStatusFilter.active,
                    child: Text('Hanya Aktif'),
                  ),
                  PopupMenuItem(
                    value: _TenantStatusFilter.inactive,
                    child: Text('Nonaktif'),
                  ),
                ],
                child: Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 13, vertical: 8),
                  decoration: BoxDecoration(
                    color: Colors.white,
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: const Color(0xFFE2E8F0)),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      const Icon(
                        Icons.filter_alt_outlined,
                        size: 16,
                        color: AppColors.textSecondary,
                      ),
                      const SizedBox(width: 6),
                      Text(
                        _statusFilter == _TenantStatusFilter.all
                            ? 'Filter'
                            : (_statusFilter == _TenantStatusFilter.active
                                ? 'Aktif'
                                : 'Nonaktif'),
                        style: const TextStyle(
                          fontSize: 13,
                          fontWeight: FontWeight.w600,
                          color: AppColors.textPrimary,
                        ),
                      ),
                      const SizedBox(width: 4),
                      const Icon(
                        Icons.keyboard_arrow_down_rounded,
                        size: 17,
                        color: AppColors.textSecondary,
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 16),
          if (s.isLoading && s.tenants.isEmpty)
            const Padding(
              padding: EdgeInsets.all(40),
              child: Center(child: CircularProgressIndicator()),
            )
          else if (filtered.isEmpty)
            const Padding(
              padding: EdgeInsets.all(32),
              child: Center(
                child: Text(
                  'Belum ada usaha terdaftar.',
                  style: TextStyle(color: AppColors.textMuted),
                ),
              ),
            )
          else
            Column(
              children: [
                for (var i = 0; i < filtered.length; i++) ...[
                  if (i > 0) const SizedBox(height: 12),
                  _buildTenantRowCard(filtered[i], isWide: isWide),
                ],
              ],
            ),
        ],
      ),
    );
  }

  Widget _buildTenantRowCard(
    PlatformTenantItem tenant, {
    required bool isWide,
  }) {
    final isActive = tenant.status.toLowerCase() == 'active';

    final infoBlock = Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          width: isWide ? 84 : 58,
          height: isWide ? 66 : 54,
          decoration: BoxDecoration(
            gradient: const LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [Color(0xFFEFF6FF), Color(0xFFDBEAFE)],
            ),
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: const Color(0xFFBFDBFE)),
          ),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              const Icon(
                Icons.storefront_rounded,
                color: AppColors.primary,
                size: 24,
              ),
              const SizedBox(height: 2),
              Text(
                tenant.businessType.toUpperCase(),
                style: const TextStyle(
                  fontSize: 9.5,
                  fontWeight: FontWeight.w800,
                  color: AppColors.primary,
                  letterSpacing: 0.4,
                ),
              ),
            ],
          ),
        ),
        const SizedBox(width: 14),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                tenant.name,
                style: const TextStyle(
                  fontSize: 15.5,
                  fontWeight: FontWeight.w800,
                  color: Color(0xFF0F172A),
                ),
              ),
              const SizedBox(height: 4),
              Row(
                children: [
                  const Icon(
                    Icons.qr_code_2_rounded,
                    size: 14,
                    color: AppColors.textMuted,
                  ),
                  const SizedBox(width: 5),
                  Flexible(
                    child: Text(
                      'Kode: ${tenant.slug} • ${tenant.businessType.toUpperCase()}',
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: 12.5,
                        color: AppColors.textSecondary,
                      ),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 6,
                children: [
                  Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                    decoration: BoxDecoration(
                      color: const Color(0xFFEFF6FF),
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        const Icon(
                          Icons.check_circle_rounded,
                          size: 13.5,
                          color: AppColors.primary,
                        ),
                        const SizedBox(width: 5),
                        Text(
                          'Paket: ${tenant.activePlanName ?? 'Belum Ada'}',
                          style: const TextStyle(
                            fontSize: 11.5,
                            fontWeight: FontWeight.w700,
                            color: AppColors.primary,
                          ),
                        ),
                      ],
                    ),
                  ),
                  if (tenant.subscriptionStatus != null)
                    Container(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 10,
                        vertical: 4,
                      ),
                      decoration: BoxDecoration(
                        color: const Color(0xFFFEF3C7),
                        borderRadius: BorderRadius.circular(999),
                      ),
                      child: Text(
                        tenant.subscriptionStatus!.toUpperCase(),
                        style: const TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.w700,
                          color: Color(0xFFB45309),
                        ),
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ],
    );

    final statusPill = Container(
      padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 6),
      decoration: BoxDecoration(
        color: isActive ? const Color(0xFFDCFCE7) : const Color(0xFFFEE2E2),
        borderRadius: BorderRadius.circular(999),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 7,
            height: 7,
            decoration: BoxDecoration(
              color:
                  isActive ? const Color(0xFF16A34A) : const Color(0xFFDC2626),
              shape: BoxShape.circle,
            ),
          ),
          const SizedBox(width: 6),
          Text(
            tenant.status.toUpperCase(),
            style: TextStyle(
              fontSize: 11.5,
              fontWeight: FontWeight.w800,
              color:
                  isActive ? const Color(0xFF15803D) : const Color(0xFFB91C1C),
            ),
          ),
        ],
      ),
    );

    final paymentButton = OutlinedButton.icon(
      style: OutlinedButton.styleFrom(
        foregroundColor: AppColors.textPrimary,
        side: const BorderSide(color: Color(0xFFE2E8F0)),
        shape: const StadiumBorder(),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      ),
      onPressed: () => _openPaymentSettings(initialTenantId: tenant.id),
      icon: const Icon(Icons.credit_card_rounded, size: 16),
      label: const Text(
        'Pembayaran',
        style: TextStyle(fontSize: 13, fontWeight: FontWeight.w600),
      ),
    );

    final planButton = ElevatedButton.icon(
      style: ElevatedButton.styleFrom(
        backgroundColor: AppColors.primary,
        foregroundColor: Colors.white,
        elevation: 0,
        shape: const StadiumBorder(),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
      ),
      onPressed: () => _showAssignPlanDialog(tenant),
      icon: const Icon(Icons.rocket_launch_rounded, size: 15),
      label: const Text(
        'Ubah Paket',
        style: TextStyle(fontSize: 13, fontWeight: FontWeight.w700),
      ),
    );

    return AppInteractiveCard(
      padding: EdgeInsets.all(isWide ? 16 : 14),
      borderRadius: BorderRadius.circular(14),
      backgroundColor: const Color(0xFFFAFBFD),
      borderColor: const Color(0xFFE5EAF2),
      child: isWide
          ? Row(
              children: [
                Expanded(child: infoBlock),
                const SizedBox(width: 16),
                Wrap(
                  spacing: 10,
                  runSpacing: 8,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    statusPill,
                    paymentButton,
                    planButton,
                  ],
                ),
              ],
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                infoBlock,
                const SizedBox(height: 12),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    statusPill,
                    paymentButton,
                    planButton,
                  ],
                ),
              ],
            ),
    );
  }

  Widget _buildPlansSectionCard({
    required SuperadminService s,
    required bool isWide,
  }) {
    return Container(
      padding: EdgeInsets.all(isWide ? 22 : 16),
      decoration: BoxDecoration(
        color: Colors.white,
        borderRadius: BorderRadius.circular(18),
        border: Border.all(color: const Color(0xFFE2E8F0)),
        boxShadow: const [
          BoxShadow(
            color: Color(0x0A0F172A),
            blurRadius: 14,
            offset: Offset(0, 4),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: const Color(0xFFECFDF5),
                  borderRadius: BorderRadius.circular(12),
                ),
                child: const Icon(
                  Icons.layers_outlined,
                  color: Color(0xFF16A34A),
                  size: 22,
                ),
              ),
              const SizedBox(width: 12),
              const Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Paket & Layanan Langganan',
                      style: TextStyle(
                        fontSize: 16,
                        fontWeight: FontWeight.w800,
                        color: Color(0xFF0F172A),
                      ),
                    ),
                    Text(
                      'Daftar paket langganan aktif yang tersedia untuk usaha.',
                      style: TextStyle(
                        fontSize: 12.5,
                        color: AppColors.textMuted,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 16),
          if (s.plans.isEmpty)
            const Padding(
              padding: EdgeInsets.all(28),
              child: Center(
                child: Text(
                  'Belum ada paket langganan tersedia.',
                  style: TextStyle(color: AppColors.textMuted),
                ),
              ),
            )
          else
            Wrap(
              spacing: 14,
              runSpacing: 14,
              children: s.plans.map((plan) {
                return SizedBox(
                  width: isWide ? 310 : double.infinity,
                  child: Container(
                    padding: const EdgeInsets.all(16),
                    decoration: BoxDecoration(
                      color: const Color(0xFFFAFBFD),
                      borderRadius: BorderRadius.circular(14),
                      border: Border.all(color: const Color(0xFFE5EAF2)),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                plan.name,
                                style: const TextStyle(
                                  fontSize: 15.5,
                                  fontWeight: FontWeight.w800,
                                  color: Color(0xFF0F172A),
                                ),
                              ),
                            ),
                            Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 9,
                                vertical: 4,
                              ),
                              decoration: BoxDecoration(
                                color: plan.isActive
                                    ? const Color(0xFFDCFCE7)
                                    : const Color(0xFFFEE2E2),
                                borderRadius: BorderRadius.circular(999),
                              ),
                              child: Text(
                                plan.isActive ? 'AKTIF' : 'NONAKTIF',
                                style: TextStyle(
                                  fontSize: 10.5,
                                  fontWeight: FontWeight.w700,
                                  color: plan.isActive
                                      ? const Color(0xFF15803D)
                                      : const Color(0xFFB91C1C),
                                ),
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        Text(
                          '${AppFormatters.rupiah(plan.priceMinor)} / ${plan.billingInterval}',
                          style: const TextStyle(
                            fontSize: 16,
                            fontWeight: FontWeight.w800,
                            color: AppColors.primary,
                          ),
                        ),
                        if (plan.description != null &&
                            plan.description!.trim().isNotEmpty) ...[
                          const SizedBox(height: 6),
                          Text(
                            plan.description!,
                            style: const TextStyle(
                              fontSize: 12.5,
                              color: AppColors.textSecondary,
                              height: 1.45,
                            ),
                          ),
                        ],
                      ],
                    ),
                  ),
                );
              }).toList(),
            ),
        ],
      ),
    );
  }

  Widget _buildUpgradesAndQueuesSection({
    required SuperadminService s,
    required bool isWide,
  }) {
    final summary = s.upgradeSummary;
    final txs = s.upgradeTransactions;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // 1. Pengaturan QRIS Statis Pusat
        Container(
          padding: EdgeInsets.all(isWide ? 22 : 16),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(18),
            border: Border.all(color: const Color(0xFFE5EAF2)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  const Icon(Icons.qr_code_2_rounded, color: AppColors.primary),
                  const SizedBox(width: 10),
                  const Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'QRIS Statis Pusat (Static-to-Dynamic Upgrade)',
                          style: TextStyle(
                            fontSize: 16.5,
                            fontWeight: FontWeight.w800,
                            color: Color(0xFF0F172A),
                          ),
                        ),
                        Text(
                          'Payload QRIS statis master milik platform yang dikonversi otomatis ke QRIS dinamis setiap tenant melakukan upgrade paket.',
                          style: TextStyle(
                            fontSize: 12.5,
                            color: AppColors.textSecondary,
                          ),
                        ),
                      ],
                    ),
                  ),
                  IconButton(
                    tooltip: 'Muat Ulang Data Operasi',
                    onPressed: () => s.loadOperationsData(
                      upgradeStatus: _upgradeStatusFilter,
                    ),
                    icon: const Icon(Icons.refresh),
                  ),
                ],
              ),
              const SizedBox(height: 14),
              TextField(
                controller: _merchantLabelCtrl,
                decoration: const InputDecoration(
                  labelText: 'Nama Merchant Penerima',
                  hintText: 'SeWaroeng Platform / PT Neura Cakrawira',
                ),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: _staticQrisCtrl,
                maxLines: 3,
                style: const TextStyle(fontFamily: 'monospace', fontSize: 12),
                decoration: const InputDecoration(
                  labelText: 'String Payload QRIS Statis EMVCo',
                  hintText: '000201010211...6304XXXX',
                ),
              ),
              const SizedBox(height: 12),
              Align(
                alignment: Alignment.centerRight,
                child: ElevatedButton.icon(
                  onPressed: s.isSavingOps
                      ? null
                      : () async {
                          final ok = await s.saveQrisSettings(
                            staticQris: _staticQrisCtrl.text,
                            merchantLabel: _merchantLabelCtrl.text,
                          );
                          if (!mounted) return;
                          ScaffoldMessenger.of(context).showSnackBar(
                            SnackBar(
                              content: Text(
                                ok
                                    ? 'QRIS Statis pusat berhasil disimpan & divalidasi.'
                                    : (s.errorMessage ?? 'Gagal menyimpan QRIS Statis.'),
                              ),
                              backgroundColor:
                                  ok ? AppColors.successDark : AppColors.rose,
                            ),
                          );
                        },
                  icon: const Icon(Icons.save_outlined, size: 18),
                  label: Text(
                    s.isSavingOps ? 'Menyimpan...' : 'Simpan QRIS Statis',
                  ),
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 18),

        // 2. Ledger Transaksi Upgrade QRIS
        Container(
          padding: EdgeInsets.all(isWide ? 22 : 16),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(18),
            border: Border.all(color: const Color(0xFFE5EAF2)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                'Ledger Transaksi Upgrade Paket (Non-Webhook Audit)',
                style: TextStyle(
                  fontSize: 16.5,
                  fontWeight: FontWeight.w800,
                  color: Color(0xFF0F172A),
                ),
              ),
              const SizedBox(height: 4),
              const Text(
                'Pantau transaksi QRIS Dinamis termasuk pembayaran yang sudah berhasil secara uang namun belum tersinkronisasi otomatis ke sistem.',
                style: TextStyle(fontSize: 12.5, color: AppColors.textSecondary),
              ),
              const SizedBox(height: 12),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  _upgradeFilterChip(s, null, 'Semua (${summary['total'] ?? txs.length})'),
                  _upgradeFilterChip(
                    s,
                    'user_confirmed',
                    'Perlu Cek Admin (${summary['user_confirmed'] ?? 0})',
                  ),
                  _upgradeFilterChip(
                    s,
                    'paid_unreconciled',
                    'Terbayar Belum Sinkron (${summary['paid_unreconciled'] ?? 0})',
                  ),
                  _upgradeFilterChip(
                    s,
                    'pending_payment',
                    'Menunggu Bayar (${summary['pending_payment'] ?? 0})',
                  ),
                  _upgradeFilterChip(
                    s,
                    'verified_paid',
                    'Terverifikasi (${summary['verified_paid'] ?? 0})',
                  ),
                ],
              ),
              const SizedBox(height: 14),
              if (txs.isEmpty)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 24),
                  child: Center(
                    child: Text(
                      'Belum ada transaksi upgrade QRIS pada filter ini.',
                      style: TextStyle(color: AppColors.textSecondary),
                    ),
                  ),
                )
              else
                ...txs.map((tx) {
                  return Container(
                    margin: const EdgeInsets.only(bottom: 10),
                    padding: const EdgeInsets.all(14),
                    decoration: BoxDecoration(
                      color: const Color(0xFFFAFBFD),
                      borderRadius: BorderRadius.circular(14),
                      border: Border.all(color: const Color(0xFFE5EAF2)),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                '${tx.referenceCode} • ${tx.tenantName ?? tx.tenantId} -> ${tx.planName}',
                                style: const TextStyle(
                                  fontWeight: FontWeight.w800,
                                  fontSize: 14,
                                ),
                              ),
                            ),
                            Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 9,
                                vertical: 4,
                              ),
                              decoration: BoxDecoration(
                                color: (tx.isVerifiedPaid
                                        ? AppColors.emerald
                                        : tx.isUnreconciled
                                            ? AppColors.brandOrange
                                            : tx.isUserConfirmed
                                                ? AppColors.sky
                                                : AppColors.amber)
                                    .withValues(alpha: 0.14),
                                borderRadius: BorderRadius.circular(999),
                              ),
                              child: Text(
                                tx.statusLabel,
                                style: TextStyle(
                                  fontSize: 11,
                                  fontWeight: FontWeight.w700,
                                  color: tx.isVerifiedPaid
                                      ? AppColors.emeraldDark
                                      : tx.isUnreconciled
                                          ? AppColors.brandOrange
                                          : tx.isUserConfirmed
                                              ? AppColors.skyDark
                                              : AppColors.amber,
                                ),
                              ),
                            ),
                          ],
                        ),
                        const SizedBox(height: 6),
                        Text(
                          'Nominal QRIS: ${AppFormatters.rupiah(tx.totalAmountMinor)} '
                          '(Paket ${AppFormatters.rupiah(tx.baseAmountMinor)} + Kode Unik ${tx.uniqueCode})',
                          style: const TextStyle(
                            fontSize: 12.5,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                        if (tx.senderName != null && tx.senderName!.isNotEmpty)
                          Text(
                            'Pengirim: ${tx.senderName}'
                            '${tx.paymentProofNote != null ? ' • ${tx.paymentProofNote}' : ''}',
                            style: const TextStyle(
                              fontSize: 12,
                              color: AppColors.textSecondary,
                            ),
                          ),
                        if (tx.adminNotes != null && tx.adminNotes!.isNotEmpty)
                          Text(
                            'Catatan Audit: ${tx.adminNotes}',
                            style: const TextStyle(
                              fontSize: 12,
                              color: AppColors.textSecondary,
                            ),
                          ),
                        if (!tx.isVerifiedPaid && tx.status != 'rejected') ...[
                          const SizedBox(height: 10),
                          Wrap(
                            spacing: 8,
                            runSpacing: 8,
                            children: [
                              ElevatedButton.icon(
                                style: ElevatedButton.styleFrom(
                                  backgroundColor: AppColors.emerald,
                                  foregroundColor: Colors.white,
                                ),
                                onPressed: s.isSavingOps
                                    ? null
                                    : () => _verifyUpgradeAction(
                                          s,
                                          tx.id,
                                          'approve',
                                          'Verifikasi & Aktifkan Paket',
                                        ),
                                icon: const Icon(Icons.verified, size: 16),
                                label: const Text('Verifikasi & Aktifkan'),
                              ),
                              if (!tx.isUnreconciled)
                                OutlinedButton.icon(
                                  onPressed: s.isSavingOps
                                      ? null
                                      : () => _verifyUpgradeAction(
                                            s,
                                            tx.id,
                                            'mark_unreconciled',
                                            'Tandai Terbayar (Belum Sinkron)',
                                          ),
                                  icon: const Icon(Icons.sync_problem, size: 16),
                                  label: const Text(
                                    'Tandai Terbayar (Belum Sinkron)',
                                  ),
                                ),
                              OutlinedButton.icon(
                                style: OutlinedButton.styleFrom(
                                  foregroundColor: AppColors.rose,
                                ),
                                onPressed: s.isSavingOps
                                    ? null
                                    : () => _verifyUpgradeAction(
                                          s,
                                          tx.id,
                                          'reject',
                                          'Tolak / Dana Tidak Masuk',
                                        ),
                                icon: const Icon(Icons.close, size: 16),
                                label: const Text('Tolak'),
                              ),
                            ],
                          ),
                        ],
                      ],
                    ),
                  );
                }),
            ],
          ),
        ),
        const SizedBox(height: 18),

        // 3. Monitor Antrean Sistem (Queue)
        Container(
          padding: EdgeInsets.all(isWide ? 22 : 16),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(18),
            border: Border.all(color: const Color(0xFFE5EAF2)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Text(
                'Monitor Antrean Pekerjaan (POS / Booking / Billing Queue)',
                style: TextStyle(
                  fontSize: 16.5,
                  fontWeight: FontWeight.w800,
                  color: Color(0xFF0F172A),
                ),
              ),
              const SizedBox(height: 12),
              if (s.queueSummaries.isEmpty)
                const Text(
                  'Belum ada aktivitas antrean tercatat.',
                  style: TextStyle(color: AppColors.textSecondary),
                )
              else
                Wrap(
                  spacing: 12,
                  runSpacing: 12,
                  children: s.queueSummaries.map((q) {
                    return Container(
                      width: isWide ? 220 : double.infinity,
                      padding: const EdgeInsets.all(14),
                      decoration: BoxDecoration(
                        color: const Color(0xFFFAFBFD),
                        borderRadius: BorderRadius.circular(12),
                        border: Border.all(color: const Color(0xFFE5EAF2)),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            'Queue: ${q.queueName.toUpperCase()}',
                            style: const TextStyle(fontWeight: FontWeight.w800),
                          ),
                          const SizedBox(height: 6),
                          Text(
                            'Antre: ${q.pending} • Proses: ${q.processing}',
                            style: const TextStyle(fontSize: 12),
                          ),
                          Text(
                            'Selesai: ${q.completed} • Gagal: ${q.failed + q.dead}',
                            style: const TextStyle(
                              fontSize: 12,
                              color: AppColors.textSecondary,
                            ),
                          ),
                        ],
                      ),
                    );
                  }).toList(),
                ),
              if (s.recentQueueJobs.isNotEmpty) ...[
                const SizedBox(height: 14),
                const Text(
                  'Pekerjaan Terbaru',
                  style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13),
                ),
                const SizedBox(height: 6),
                ...s.recentQueueJobs.take(8).map((job) {
                  return ListTile(
                    dense: true,
                    contentPadding: EdgeInsets.zero,
                    leading: Icon(
                      job.status == 'completed'
                          ? Icons.check_circle_outline
                          : job.status == 'failed' || job.status == 'dead'
                              ? Icons.error_outline
                              : Icons.schedule,
                      size: 18,
                      color: job.status == 'completed'
                          ? AppColors.emerald
                          : job.status == 'failed' || job.status == 'dead'
                              ? AppColors.rose
                              : AppColors.sky,
                    ),
                    title: Text(
                      '${job.queueName} • ${job.jobType}',
                      style: const TextStyle(
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    subtitle: job.lastError != null
                        ? Text(
                            job.lastError!,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(
                              fontSize: 11,
                              color: AppColors.rose,
                            ),
                          )
                        : null,
                    trailing: Text(
                      '${job.status} (${job.attempts}/${job.maxAttempts})',
                      style: const TextStyle(fontSize: 11.5),
                    ),
                  );
                }),
              ],
            ],
          ),
        ),
      ],
    );
  }

  Widget _upgradeFilterChip(
    SuperadminService s,
    String? statusValue,
    String label,
  ) {
    return ChoiceChip(
      label: Text(label),
      selected: _upgradeStatusFilter == statusValue,
      onSelected: (_) {
        setState(() => _upgradeStatusFilter = statusValue);
        s.fetchUpgradeTransactions(status: statusValue);
      },
    );
  }

  Future<void> _verifyUpgradeAction(
    SuperadminService s,
    String id,
    String action,
    String title,
  ) async {
    final notesCtrl = TextEditingController();
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(title),
        content: TextField(
          controller: notesCtrl,
          maxLines: 2,
          decoration: const InputDecoration(
            labelText: 'Catatan Audit Mutasi / Admin',
            hintText: 'Contoh: Dana masuk Rp199.312 pada mutasi BCA pukul 14:25',
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Batal'),
          ),
          ElevatedButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Konfirmasi'),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    final ok = await s.verifyUpgradeTransaction(
      id,
      action: action,
      adminNotes: notesCtrl.text,
    );
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          ok
              ? 'Status transaksi QRIS berhasil diperbarui.'
              : (s.errorMessage ?? 'Gagal memperbarui status.'),
        ),
        backgroundColor: ok ? AppColors.successDark : AppColors.rose,
      ),
    );
  }

  Widget _buildMerchantKycSection({
    required SuperadminService s,
    required bool isWide,
  }) {
    final items = s.merchantVerifications;
    return Container(
      padding: EdgeInsets.all(isWide ? 22 : 16),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(18),
        border: Border.all(color: const Color(0xFFE5EAF2)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const Icon(Icons.verified_user_outlined, color: AppColors.primary),
              const SizedBox(width: 10),
              const Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Verifikasi Merchant Baru (KYC & UU PDP No. 27/2022)',
                      style: TextStyle(
                        fontSize: 16.5,
                        fontWeight: FontWeight.w800,
                        color: Color(0xFF0F172A),
                      ),
                    ),
                    Text(
                      'Tinjau NIK, NIB, foto lokasi usaha, dan kelayakan tipe bisnis sebelum usaha diaktifkan.',
                      style: TextStyle(fontSize: 12.5, color: AppColors.textSecondary),
                    ),
                  ],
                ),
              ),
              IconButton(
                onPressed: () =>
                    s.fetchMerchantVerifications(status: _kycStatusFilter),
                icon: const Icon(Icons.refresh),
              ),
            ],
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              for (final opt in [
                ('pending_verification', 'Menunggu Verifikasi'),
                ('approved', 'Disetujui'),
                ('rejected', 'Ditolak'),
                (null, 'Semua'),
              ])
                ChoiceChip(
                  label: Text(opt.$2),
                  selected: _kycStatusFilter == opt.$1,
                  onSelected: (_) {
                    setState(() => _kycStatusFilter = opt.$1);
                    s.fetchMerchantVerifications(status: opt.$1);
                  },
                ),
            ],
          ),
          const SizedBox(height: 14),
          if (items.isEmpty)
            const Padding(
              padding: EdgeInsets.symmetric(vertical: 28),
              child: Center(
                child: Text(
                  'Belum ada pengajuan merchant pada filter ini.',
                  style: TextStyle(color: AppColors.textSecondary),
                ),
              ),
            )
          else
            ...items.map((item) {
              final spec = TenantModel.businessTypeSpec(item.businessType);
              return Container(
                margin: const EdgeInsets.only(bottom: 10),
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: const Color(0xFFFAFBFD),
                  borderRadius: BorderRadius.circular(14),
                  border: Border.all(color: const Color(0xFFE5EAF2)),
                ),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            '${item.tenantName} (${spec.label})',
                            style: const TextStyle(
                              fontWeight: FontWeight.w800,
                              fontSize: 14.5,
                            ),
                          ),
                          const SizedBox(height: 4),
                          Text(
                            'Pemilik: ${item.ownerFullName} • NIK: ${item.nikMasked}'
                            '${item.nib != null ? ' • NIB: ${item.nib}' : ''}',
                            style: const TextStyle(fontSize: 12.5),
                          ),
                          Text(
                            '${item.fullAddress} (${item.photoCount} foto lokasi'
                            '${item.hasQrisImage ? ' + gambar QRIS' : ''})',
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(
                              fontSize: 12,
                              color: AppColors.textSecondary,
                            ),
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 12),
                    ElevatedButton.icon(
                      onPressed: () => _openMerchantKycDetailDialog(s, item.id),
                      icon: const Icon(Icons.visibility_outlined, size: 16),
                      label: const Text('Tinjau'),
                    ),
                  ],
                ),
              );
            }),
        ],
      ),
    );
  }

  Uint8List? _decodeDataUrl(String? dataUrl) {
    if (dataUrl == null || dataUrl.isEmpty) return null;
    final idx = dataUrl.indexOf('base64,');
    if (idx < 0) return null;
    try {
      return base64Decode(dataUrl.substring(idx + 7));
    } catch (_) {
      return null;
    }
  }

  Future<void> _openMerchantKycDetailDialog(
    SuperadminService s,
    String submissionId,
  ) async {
    final detail = await s.fetchMerchantVerificationDetail(submissionId);
    if (!mounted) return;
    if (detail == null) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Gagal memuat detail verifikasi merchant.')),
      );
      return;
    }

    final qrisPayloadCtrl = TextEditingController(
      text: (detail.tenantSettings['merchant_qris_static'] as String?) ?? '',
    );
    final reasonCtrl = TextEditingController();
    final spec = TenantModel.businessTypeSpec(detail.businessType);

    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text('Tinjauan KYC: ${detail.tenantName}'),
        content: SingleChildScrollView(
          child: SizedBox(
            width: 500,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: [
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: AppColors.primarySoft,
                    borderRadius: BorderRadius.circular(10),
                  ),
                  child: const Text(
                    'UU PDP No. 27/2022: Pembukaan NIK lengkap dicatat otomatis di audit log sistem untuk tujuan verifikasi.',
                    style: TextStyle(fontSize: 11.5, color: AppColors.primaryDark),
                  ),
                ),
                const SizedBox(height: 12),
                Text('Kelompok Bisnis: ${spec.label}', style: const TextStyle(fontWeight: FontWeight.w700)),
                Text('Pemilik (KTP): ${detail.ownerFullName}'),
                Text('NIK KTP: ${detail.nikDecrypted ?? detail.nikMasked}'),
                Text('NIB: ${detail.nib ?? 'Tidak dilampirkan (Opsional)'}'),
                Text('Persetujuan UU PDP: ${detail.pdpConsentAccepted ? 'Ya (${detail.pdpConsentVersion ?? ''})' : 'Tidak'}'),
                const SizedBox(height: 8),
                Text('Alamat: ${detail.fullAddress}'),
                const SizedBox(height: 4),
                Text('Deskripsi: ${detail.businessDescription}'),
                const SizedBox(height: 12),
                const Text(
                  'Foto Lokasi Usaha:',
                  style: TextStyle(fontWeight: FontWeight.w700, fontSize: 12.5),
                ),
                const SizedBox(height: 6),
                Wrap(
                  spacing: 10,
                  runSpacing: 10,
                  children: detail.locationPhotos.map((p) {
                    final bytes = _decodeDataUrl(p);
                    if (bytes == null) return const SizedBox.shrink();
                    return ClipRRect(
                      borderRadius: BorderRadius.circular(10),
                      child: Image.memory(bytes, width: 220, height: 150, fit: BoxFit.cover),
                    );
                  }).toList(),
                ),
                if (detail.qrisStaticImage != null) ...[
                  const SizedBox(height: 12),
                  const Text(
                    'Gambar QRIS Statis Merchant:',
                    style: TextStyle(fontWeight: FontWeight.w700, fontSize: 12.5),
                  ),
                  const SizedBox(height: 6),
                  if (_decodeDataUrl(detail.qrisStaticImage) != null)
                    ClipRRect(
                      borderRadius: BorderRadius.circular(10),
                      child: Image.memory(
                        _decodeDataUrl(detail.qrisStaticImage)!,
                        width: 180,
                        height: 180,
                        fit: BoxFit.contain,
                      ),
                    ),
                ],
                if (detail.verificationStatus == 'pending_verification') ...[
                  const SizedBox(height: 12),
                  TextField(
                    controller: qrisPayloadCtrl,
                    decoration: const InputDecoration(
                      labelText: 'String QRIS Statis EMVCo Merchant (Opsional / Jika disalin)',
                      hintText: '000201010211...',
                    ),
                  ),
                  const SizedBox(height: 8),
                  TextField(
                    controller: reasonCtrl,
                    decoration: const InputDecoration(
                      labelText: 'Alasan Penolakan (Wajib jika klik Tolak)',
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Tutup'),
          ),
          if (detail.verificationStatus == 'pending_verification') ...[
            OutlinedButton(
              style: OutlinedButton.styleFrom(foregroundColor: AppColors.rose),
              onPressed: () async {
                if (reasonCtrl.text.trim().isEmpty) {
                  ScaffoldMessenger.of(context).showSnackBar(
                    const SnackBar(
                      content: Text('Isi alasan penolakan terlebih dahulu.'),
                      backgroundColor: AppColors.rose,
                    ),
                  );
                  return;
                }
                Navigator.pop(ctx);
                await s.reviewMerchantVerification(
                  detail.id,
                  action: 'reject',
                  rejectionReason: reasonCtrl.text,
                );
              },
              child: const Text('Tolak Pengajuan'),
            ),
            ElevatedButton.icon(
              style: ElevatedButton.styleFrom(
                backgroundColor: AppColors.emerald,
                foregroundColor: Colors.white,
              ),
              onPressed: () async {
                Navigator.pop(ctx);
                final ok = await s.reviewMerchantVerification(
                  detail.id,
                  action: 'approve',
                  merchantQrisStatic: qrisPayloadCtrl.text,
                );
                if (mounted) {
                  ScaffoldMessenger.of(context).showSnackBar(
                    SnackBar(
                      content: Text(
                        ok
                            ? 'Merchant ${detail.tenantName} berhasil diverifikasi dan diaktifkan.'
                            : (s.errorMessage ?? 'Gagal menyetujui merchant.'),
                      ),
                      backgroundColor:
                          ok ? AppColors.successDark : AppColors.rose,
                    ),
                  );
                }
              },
              icon: const Icon(Icons.verified, size: 17),
              label: const Text('Setujui & Aktifkan'),
            ),
          ],
        ],
      ),
    );
  }
}

class _SidebarNavItem extends StatelessWidget {
  final IconData icon;
  final String label;
  final bool isActive;
  final VoidCallback onTap;

  const _SidebarNavItem({
    required this.icon,
    required this.label,
    required this.isActive,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Material(
      color: isActive ? AppColors.primary : Colors.transparent,
      borderRadius: BorderRadius.circular(12),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(12),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 11),
          child: Row(
            children: [
              Icon(
                icon,
                size: 19,
                color: isActive ? Colors.white : AppColors.textSecondary,
              ),
              const SizedBox(width: 11),
              Expanded(
                child: Text(
                  label,
                  style: TextStyle(
                    fontSize: 13.5,
                    fontWeight: isActive ? FontWeight.w700 : FontWeight.w600,
                    color: isActive ? Colors.white : AppColors.textSecondary,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
