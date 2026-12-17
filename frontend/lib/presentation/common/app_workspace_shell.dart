import 'package:flutter/material.dart';
import '../../core/auth/auth_service.dart';
import '../../core/notification/notification_service.dart';
import '../../core/routing/app_router.dart';
import '../../core/routing/app_routes.dart';
import '../../core/storage/sidebar_scroll_storage.dart';
import '../../core/tenant/outlet_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_theme.dart';

class AppWorkspaceShellScope extends InheritedWidget {
  final String currentRoute;

  const AppWorkspaceShellScope({
    super.key,
    required this.currentRoute,
    required super.child,
  });

  static AppWorkspaceShellScope? maybeOf(BuildContext context) {
    return context.dependOnInheritedWidgetOfExactType<AppWorkspaceShellScope>();
  }

  @override
  bool updateShouldNotify(AppWorkspaceShellScope oldWidget) =>
      currentRoute != oldWidget.currentRoute;
}

class _ShellNavEntry {
  final String route;
  final String title;
  final String subtitle;
  final IconData icon;
  final Object? arguments;

  const _ShellNavEntry({
    required this.route,
    required this.title,
    required this.subtitle,
    required this.icon,
    this.arguments,
  });
}

/// Persistent Navbar + Left Sidebar shell wrapping all tenant-scoped feature screens
/// so users can jump between Kasir, Meja, Reservasi, Stok, Karyawan, Laporan, dan
/// Pengaturan Usaha at any time without losing navigation context.
class AppWorkspaceShell extends StatefulWidget {
  final String currentRoute;
  final TenantService tenantService;
  final AuthService authService;
  final NotificationService notificationService;
  final Widget child;

  const AppWorkspaceShell({
    super.key,
    required this.currentRoute,
    required this.tenantService,
    required this.authService,
    required this.notificationService,
    required this.child,
  });

  @override
  State<AppWorkspaceShell> createState() => _AppWorkspaceShellState();
}

class _AppWorkspaceShellState extends State<AppWorkspaceShell> {
  final GlobalKey<ScaffoldState> _scaffoldKey = GlobalKey<ScaffoldState>();
  late final ScrollController _desktopSidebarScrollController;
  late final ScrollController _drawerSidebarScrollController;

  @override
  void initState() {
    super.initState();
    final savedOffset = SidebarScrollStorage.readOffset();
    _desktopSidebarScrollController = ScrollController(
      initialScrollOffset: savedOffset,
    )..addListener(_onDesktopSidebarScroll);
    _drawerSidebarScrollController = ScrollController(
      initialScrollOffset: savedOffset,
    )..addListener(_onDrawerSidebarScroll);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      widget.notificationService.fetchUnreadCount();
      _clampSidebarOffset(_desktopSidebarScrollController);
      _clampSidebarOffset(_drawerSidebarScrollController);
    });
  }

  void _onDesktopSidebarScroll() {
    if (_desktopSidebarScrollController.hasClients) {
      SidebarScrollStorage.saveOffset(_desktopSidebarScrollController.offset);
    }
  }

  void _onDrawerSidebarScroll() {
    if (_drawerSidebarScrollController.hasClients) {
      SidebarScrollStorage.saveOffset(_drawerSidebarScrollController.offset);
    }
  }

  void _clampSidebarOffset(ScrollController controller) {
    if (!controller.hasClients) return;
    final maxExtent = controller.position.maxScrollExtent;
    if (controller.offset > maxExtent) {
      controller.jumpTo(maxExtent);
    }
  }

  @override
  void dispose() {
    _desktopSidebarScrollController
      ..removeListener(_onDesktopSidebarScroll)
      ..dispose();
    _drawerSidebarScrollController
      ..removeListener(_onDrawerSidebarScroll)
      ..dispose();
    super.dispose();
  }

  void _goToRoute(String routeName, {Object? arguments, bool closeDrawer = false}) {
    if (closeDrawer && (_scaffoldKey.currentState?.isDrawerOpen ?? false)) {
      Navigator.of(context).pop();
    }
    if (routeName == widget.currentRoute && arguments == null) {
      return;
    }
    Navigator.of(context).pushReplacementNamed(routeName, arguments: arguments);
  }

  List<_ShellNavEntry> _collectVisibleEntries({
    required dynamic activeTenant,
    required String role,
    required bool isSuperadmin,
    required bool Function(List<String>) hasAnyPerm,
  }) {
    bool featureOn(String key) => activeTenant?.isFeatureEnabled(key) ?? true;
    final canPos = hasAnyPerm(['pos.sell', 'pos.view', 'pos.create']);
    final canOrders = hasAnyPerm(['order.view', 'order.manage']);
    final canTables = hasAnyPerm(['table.view', 'table.manage', 'booking.view', 'booking.manage']);
    final canShifts = hasAnyPerm(['shift.view', 'shift.open', 'shift.close']);
    final canCatalog = hasAnyPerm(['catalog.view', 'catalog.create', 'catalog.update']);
    final canRecipes = hasAnyPerm(['recipe.view', 'recipe.cost.view', 'recipe.create']);
    final canInventory = hasAnyPerm(['inventory.view', 'inventory.adjust']);
    final canStockOpname = hasAnyPerm(['inventory.view', 'inventory.opname.create', 'inventory.adjust']);
    final canPurchasing = hasAnyPerm(['purchasing.view', 'purchasing.create']);
    final canCustomers = hasAnyPerm(['customer.view', 'customer.create']);
    final canLoyalty = hasAnyPerm(['loyalty.view', 'loyalty.manage', 'loyalty.redeem']);
    final canFinance = hasAnyPerm(['finance.view', 'finance.report.view', 'finance.expense.view']);
    final canReconcile = hasAnyPerm(['payment.reconcile']);
    final canAi = hasAnyPerm(['dashboard.view', 'report.view', 'finance.report.view']);
    final canEmployees = hasAnyPerm(['employee.view', 'employee.manage']);
    final canOutlets = hasAnyPerm(['outlet.view', 'outlet.create', 'outlet.update']);
    final canBusinessProfile = hasAnyPerm(['tenant.update', 'business.update']) || role == 'owner';
    final canWhatsapp = hasAnyPerm(['whatsapp.manage']);
    final canSubscription = hasAnyPerm(['subscription.view']) || role == 'owner';

    return [
      const _ShellNavEntry(
        route: AppRoutes.dashboard,
        title: 'Dashboard',
        subtitle: 'Ringkasan penjualan, stok & laporan usaha',
        icon: Icons.dashboard_outlined,
      ),
      if (canPos)
        const _ShellNavEntry(
          route: AppRoutes.pos,
          title: 'Buka Kasir',
          subtitle: 'Catat penjualan & cetak struk pelanggan',
          icon: Icons.point_of_sale_outlined,
        ),
      if (canOrders && featureOn('orders_kds'))
        const _ShellNavEntry(
          route: AppRoutes.orders,
          title: 'Pesanan Masuk & Dapur',
          subtitle: 'Antrean pesanan masuk dan status siap',
          icon: Icons.receipt_long_outlined,
        ),
      if (canTables && featureOn('tables'))
        const _ShellNavEntry(
          route: AppRoutes.tables,
          title: 'Daftar Meja',
          subtitle: 'Atur meja, kode QR, dan status dine-in',
          icon: Icons.table_restaurant_outlined,
        ),
      if (canTables && featureOn('bookings'))
        const _ShellNavEntry(
          route: AppRoutes.bookings,
          title: 'Reservasi Meja',
          subtitle: 'Denah meja interaktif & jadwal reservasi tamu',
          icon: Icons.event_seat_outlined,
        ),
      if (canShifts && featureOn('shifts'))
        const _ShellNavEntry(
          route: AppRoutes.shifts,
          title: 'Buka / Tutup Kasir',
          subtitle: 'Modal awal laci, kas masuk/keluar, dan serah terima',
          icon: Icons.schedule_outlined,
        ),
      if (canCatalog)
        const _ShellNavEntry(
          route: AppRoutes.catalog,
          title: 'Produk, Menu & Harga',
          subtitle: 'Kelola daftar barang, varian, satuan, dan harga jual',
          icon: Icons.restaurant_menu_outlined,
        ),
      if (canRecipes && featureOn('recipes'))
        const _ShellNavEntry(
          route: AppRoutes.recipes,
          title: 'Resep & Modal Masak',
          subtitle: 'Takaran bahan baku dan hitung modal per porsi',
          icon: Icons.menu_book_outlined,
        ),
      if (canInventory)
        const _ShellNavEntry(
          route: AppRoutes.inventory,
          title: 'Stok Barang & Bahan',
          subtitle: 'Pantau sisa stok gudang dan riwayat mutasi',
          icon: Icons.inventory_2_outlined,
        ),
      if (canStockOpname && featureOn('stock_opname'))
        const _ShellNavEntry(
          route: AppRoutes.stockOpname,
          title: 'Stock Opname',
          subtitle: 'Hitung fisik stok barang inti/grosir & eceran',
          icon: Icons.fact_check_outlined,
        ),
      if (canPurchasing && featureOn('purchasing'))
        const _ShellNavEntry(
          route: AppRoutes.purchasing,
          title: 'Belanja Stok & Pemasok',
          subtitle: 'Daftar pemasok, PO kulakan, dan terima barang',
          icon: Icons.shopping_bag_outlined,
        ),
      if (canCustomers && featureOn('customers_loyalty'))
        const _ShellNavEntry(
          route: AppRoutes.customers,
          title: 'Daftar Pelanggan',
          subtitle: 'Data pelanggan tetap dan riwayat transaksi',
          icon: Icons.people_outline_rounded,
        ),
      if (canLoyalty && featureOn('customers_loyalty'))
        const _ShellNavEntry(
          route: AppRoutes.loyalty,
          title: 'Poin & Hadiah',
          subtitle: 'Program poin, tingkatan member, dan voucher',
          icon: Icons.card_giftcard_outlined,
        ),
      if (canFinance && featureOn('finance'))
        const _ShellNavEntry(
          route: AppRoutes.finance,
          title: 'Catatan Keuangan',
          subtitle: 'Biaya operasional, laba rugi, arus kas & neraca',
          icon: Icons.account_balance_wallet_outlined,
        ),
      if (canReconcile && featureOn('finance'))
        const _ShellNavEntry(
          route: AppRoutes.financeReconciliation,
          title: 'Cocokkan Pembayaran',
          subtitle: 'Rekonsiliasi pembayaran non-tunai / QRIS',
          icon: Icons.compare_arrows_rounded,
        ),
      if (canAi && featureOn('ai_copilot'))
        const _ShellNavEntry(
          route: AppRoutes.aiCopilot,
          title: 'Asisten Usaha Pintar',
          subtitle: 'Tanya omzet hari ini, produk terlaris & stok menipis',
          icon: Icons.auto_awesome_outlined,
        ),
      if (canEmployees && featureOn('employees'))
        const _ShellNavEntry(
          route: AppRoutes.employees,
          title: 'Karyawan & Divisi',
          subtitle: 'Tambah user, atur divisi, dan hak akses fitur',
          icon: Icons.badge_outlined,
        ),
      if (canOutlets && featureOn('outlets'))
        const _ShellNavEntry(
          route: AppRoutes.outlets,
          title: 'Daftar Cabang / Outlet',
          subtitle: 'Tambah cabang, pajak struk, dan printer kasir',
          icon: Icons.storefront_outlined,
        ),
      if (canBusinessProfile)
        const _ShellNavEntry(
          route: AppRoutes.businessProfile,
          title: 'Pengaturan Usaha & Fitur',
          subtitle: 'Profil toko & aktifkan/nonaktifkan modul fitur',
          icon: Icons.tune_rounded,
        ),
      if (canWhatsapp && featureOn('whatsapp'))
        const _ShellNavEntry(
          route: AppRoutes.whatsappSettings,
          title: 'Hubungkan WhatsApp',
          subtitle: 'Kirim struk & info pesanan otomatis via WhatsApp',
          icon: Icons.chat_outlined,
        ),
      if (canSubscription)
        const _ShellNavEntry(
          route: AppRoutes.subscription,
          title: 'Paket Langganan',
          subtitle: 'Lihat status paket dan batas pemakaian fitur',
          icon: Icons.verified_user_outlined,
        ),
      if (isSuperadmin) ...[
        const _ShellNavEntry(
          route: AppRoutes.admin,
          title: 'Pengaturan Pusat',
          subtitle: 'Kelola seluruh usaha dan paket langganan',
          icon: Icons.admin_panel_settings_outlined,
        ),
        _ShellNavEntry(
          route: AppRoutes.adminPaymentGateways,
          title: 'Pengaturan Pembayaran',
          subtitle: 'Koneksi gateway pembayaran & QRIS pusat',
          icon: Icons.account_balance_outlined,
          arguments: PaymentGatewayRouteArgs(initialTenantId: activeTenant?.id),
        ),
      ],
    ];
  }

  Future<void> _showQuickSearchDialog(List<_ShellNavEntry> entries) async {
    var query = '';
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModalState) {
          final q = query.trim().toLowerCase();
          final filtered = entries
              .where(
                (m) =>
                    q.isEmpty ||
                    m.title.toLowerCase().contains(q) ||
                    m.subtitle.toLowerCase().contains(q),
              )
              .toList();

          return AlertDialog(
            titlePadding: const EdgeInsets.fromLTRB(20, 16, 20, 8),
            contentPadding: const EdgeInsets.fromLTRB(12, 0, 12, 14),
            title: TextField(
              autofocus: true,
              decoration: const InputDecoration(
                hintText: 'Cari fitur, menu, stok, atau laporan...',
                prefixIcon: Icon(Icons.search_rounded, size: 19),
                isDense: true,
              ),
              onChanged: (val) => setModalState(() => query = val),
            ),
            content: SizedBox(
              width: 440,
              height: 340,
              child: filtered.isEmpty
                  ? const Center(
                      child: Text(
                        'Tidak ada menu yang cocok.',
                        style: TextStyle(color: AppColors.textMuted),
                      ),
                    )
                  : ListView.separated(
                      itemCount: filtered.length,
                      separatorBuilder: (_, _) => const Divider(height: 1),
                      itemBuilder: (_, index) {
                        final item = filtered[index];
                        return ListTile(
                          dense: true,
                          leading: Icon(
                            item.icon,
                            size: 19,
                            color: AppColors.textSecondary,
                          ),
                          title: Text(
                            item.title,
                            style: const TextStyle(
                              fontWeight: FontWeight.w600,
                              fontSize: 13.8,
                              color: AppColors.textPrimary,
                            ),
                          ),
                          subtitle: Text(
                            item.subtitle,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(
                              fontSize: 12,
                              color: AppColors.textMuted,
                            ),
                          ),
                          trailing: const Icon(
                            Icons.chevron_right_rounded,
                            size: 17,
                            color: AppColors.textPlaceholder,
                          ),
                          onTap: () {
                            Navigator.pop(ctx);
                            _goToRoute(item.route, arguments: item.arguments);
                          },
                        );
                      },
                    ),
            ),
          );
        },
      ),
    );
  }

  Future<void> _showOutletSwitcherDialog(OutletModel? current) async {
    final outlets = widget.tenantService.outlets;
    if (outlets.isEmpty) {
      await widget.tenantService.loadOutlets();
      if (!mounted) return;
      if (widget.tenantService.outlets.isEmpty) {
        _goToRoute(AppRoutes.outlets);
        return;
      }
    }

    final currentOutlets = widget.tenantService.outlets;
    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Pilih Cabang Aktif'),
        content: SizedBox(
          width: 360,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: currentOutlets.map((o) {
              final selected = current?.id == o.id;
              return Container(
                margin: const EdgeInsets.only(bottom: 6),
                decoration: BoxDecoration(
                  color: selected ? AppColors.primarySoft : AppColors.surface,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(
                    color: selected ? AppColors.primary : AppColors.border,
                  ),
                ),
                child: ListTile(
                  dense: true,
                  leading: Icon(
                    Icons.storefront_outlined,
                    size: 19,
                    color: selected ? AppColors.primary : AppColors.textSecondary,
                  ),
                  title: Text(
                    o.name,
                    style: const TextStyle(
                      fontWeight: FontWeight.w600,
                      color: AppColors.textPrimary,
                    ),
                  ),
                  subtitle: Text(
                    o.code,
                    style: const TextStyle(color: AppColors.textMuted),
                  ),
                  trailing: selected
                      ? const Icon(Icons.check_rounded, color: AppColors.primary, size: 18)
                      : null,
                  onTap: () async {
                    await widget.tenantService.setActiveOutlet(o);
                    if (ctx.mounted) Navigator.pop(ctx);
                  },
                ),
              );
            }).toList(),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: Listenable.merge([
        widget.tenantService,
        widget.authService,
        widget.notificationService,
      ]),
      builder: (context, _) {
        final activeTenant = widget.tenantService.activeTenant;
        final activeOutlet = widget.tenantService.activeOutlet;
        final user = widget.authService.state.user;
        final role = (activeTenant?.role ?? 'owner').toLowerCase();
        final isSuperadmin = user?.isSuperadmin == true;

        bool hasAnyPerm(List<String> perms) =>
            activeTenant?.hasAnyPermission(perms) ?? (role == 'owner');

        final entries = _collectVisibleEntries(
          activeTenant: activeTenant,
          role: role,
          isSuperadmin: isSuperadmin,
          hasAnyPerm: hasAnyPerm,
        );

        return AppWorkspaceShellScope(
          currentRoute: widget.currentRoute,
          child: LayoutBuilder(
            builder: (context, viewport) {
              final showDesktopSidebar = viewport.maxWidth >= 1080;

              return Scaffold(
                key: _scaffoldKey,
                backgroundColor: AppColors.canvas,
                drawer: Drawer(
                  backgroundColor: AppColors.surface,
                  child: SafeArea(
                    child: _buildSidebar(
                      activeTenant: activeTenant,
                      activeOutlet: activeOutlet,
                      hasAnyPerm: hasAnyPerm,
                      role: role,
                      isSuperadmin: isSuperadmin,
                      isDrawer: true,
                    ),
                  ),
                ),
                appBar: _buildNavbar(
                  user: user,
                  activeTenant: activeTenant,
                  activeOutlet: activeOutlet,
                  showDesktopSidebar: showDesktopSidebar,
                  viewportWidth: viewport.maxWidth,
                  quickSearchEntries: entries,
                ),
                body: showDesktopSidebar
                    ? Row(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          Container(
                            width: 248,
                            decoration: const BoxDecoration(
                              color: AppColors.surface,
                              border: Border(
                                right: BorderSide(color: AppColors.border, width: 1),
                              ),
                            ),
                            child: _buildSidebar(
                              activeTenant: activeTenant,
                              activeOutlet: activeOutlet,
                              hasAnyPerm: hasAnyPerm,
                              role: role,
                              isSuperadmin: isSuperadmin,
                              isDrawer: false,
                            ),
                          ),
                          Expanded(child: widget.child),
                        ],
                      )
                    : widget.child,
              );
            },
          ),
        );
      },
    );
  }

  PreferredSizeWidget _buildNavbar({
    required dynamic user,
    required dynamic activeTenant,
    required OutletModel? activeOutlet,
    required bool showDesktopSidebar,
    required double viewportWidth,
    required List<_ShellNavEntry> quickSearchEntries,
  }) {
    final showSearchTrigger = viewportWidth >= 980;
    final showUserInfo = viewportWidth >= 880;
    final showLogoutLabel = viewportWidth >= 640;
    final userName = (user?.name ?? 'Pengelola').toString();
    final initial = userName.isNotEmpty ? userName[0].toUpperCase() : 'P';
    final roleDisplay =
        activeTenant?.roleOrDivisionDisplay ?? 'Pemilik Usaha';

    return PreferredSize(
      preferredSize: const Size.fromHeight(60),
      child: Container(
        decoration: const BoxDecoration(
          color: AppColors.surface,
          border: Border(bottom: BorderSide(color: AppColors.border)),
        ),
        child: SafeArea(
          bottom: false,
          child: Padding(
            padding: EdgeInsets.symmetric(
              horizontal: viewportWidth >= 760 ? 20 : 12,
            ),
            child: Row(
              children: [
                if (!showDesktopSidebar) ...[
                  IconButton(
                    icon: const Icon(
                      Icons.menu_rounded,
                      color: AppColors.textSecondary,
                      size: 20,
                    ),
                    tooltip: 'Buka Menu',
                    onPressed: () => _scaffoldKey.currentState?.openDrawer(),
                  ),
                  const SizedBox(width: 4),
                ],
                InkWell(
                  borderRadius: BorderRadius.circular(8),
                  onTap: () => _goToRoute(AppRoutes.dashboard),
                  child: const Padding(
                    padding: EdgeInsets.symmetric(horizontal: 4, vertical: 4),
                    child: Row(
                      children: [
                        AppBrandMark(size: 30),
                        SizedBox(width: 10),
                        Text(
                          'SeWaroeng',
                          style: TextStyle(
                            color: AppColors.textPrimary,
                            fontWeight: FontWeight.w700,
                            fontSize: 15.5,
                            letterSpacing: -0.3,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
                if (showSearchTrigger) ...[
                  const SizedBox(width: 22),
                  Expanded(
                    child: Align(
                      alignment: Alignment.centerLeft,
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 360),
                        child: InkWell(
                          borderRadius: BorderRadius.circular(8),
                          onTap: () => _showQuickSearchDialog(quickSearchEntries),
                          child: Container(
                            height: 36,
                            padding: const EdgeInsets.symmetric(horizontal: 12),
                            decoration: BoxDecoration(
                              color: AppColors.canvas,
                              borderRadius: BorderRadius.circular(8),
                              border: Border.all(color: AppColors.border),
                            ),
                            child: const Row(
                              children: [
                                Icon(
                                  Icons.search_rounded,
                                  size: 16,
                                  color: AppColors.textMuted,
                                ),
                                SizedBox(width: 8),
                                Expanded(
                                  child: Text(
                                    'Cari fitur, menu, stok, atau laporan...',
                                    maxLines: 1,
                                    overflow: TextOverflow.ellipsis,
                                    style: TextStyle(
                                      color: AppColors.textMuted,
                                      fontSize: 12.8,
                                    ),
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ] else ...[
                  const Spacer(),
                  IconButton(
                    icon: const Icon(
                      Icons.search_rounded,
                      color: AppColors.textSecondary,
                      size: 20,
                    ),
                    tooltip: 'Cari Fitur',
                    onPressed: () => _showQuickSearchDialog(quickSearchEntries),
                  ),
                ],
                if (viewportWidth >= 720) ...[
                  const SizedBox(width: 8),
                  InkWell(
                    borderRadius: BorderRadius.circular(8),
                    onTap: () => _showOutletSwitcherDialog(activeOutlet),
                    child: Container(
                      height: 34,
                      padding: const EdgeInsets.symmetric(horizontal: 10),
                      decoration: BoxDecoration(
                        color: AppColors.canvas,
                        borderRadius: BorderRadius.circular(8),
                        border: Border.all(color: AppColors.border),
                      ),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          const Icon(
                            Icons.storefront_outlined,
                            size: 15,
                            color: AppColors.primary,
                          ),
                          const SizedBox(width: 6),
                          ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 140),
                            child: Text(
                              activeOutlet?.name ?? 'Pilih Cabang',
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 12.2,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                          const SizedBox(width: 4),
                          const Icon(
                            Icons.keyboard_arrow_down_rounded,
                            size: 16,
                            color: AppColors.textMuted,
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
                const SizedBox(width: 4),
                IconButton(
                  key: const Key('dashboard_notification_bell_button'),
                  icon: Badge(
                    isLabelVisible: widget.notificationService.unreadCount > 0,
                    label: Text('${widget.notificationService.unreadCount}'),
                    backgroundColor: AppColors.rose,
                    child: const Icon(
                      Icons.notifications_none_rounded,
                      color: AppColors.textSecondary,
                      size: 20,
                    ),
                  ),
                  tooltip: 'Pemberitahuan',
                  onPressed: () => _goToRoute(AppRoutes.notifications),
                ),
                IconButton(
                  key: const Key('dashboard_switch_business_button'),
                  icon: const Icon(
                    Icons.swap_horiz_rounded,
                    color: AppColors.textSecondary,
                    size: 20,
                  ),
                  tooltip: 'Ganti Usaha',
                  onPressed: () => Navigator.of(context).pushNamed(AppRoutes.businesses),
                ),
                if (showUserInfo) ...[
                  const SizedBox(width: 8),
                  Container(width: 1, height: 22, color: AppColors.border),
                  const SizedBox(width: 12),
                  Container(
                    width: 28,
                    height: 28,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(
                      color: AppColors.surfaceElevated,
                      borderRadius: BorderRadius.circular(6),
                      border: Border.all(color: AppColors.border),
                    ),
                    child: Text(
                      initial,
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontWeight: FontWeight.w700,
                        fontSize: 12,
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        userName,
                        style: const TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 12.8,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        roleDisplay,
                        style: const TextStyle(
                          color: AppColors.textMuted,
                          fontSize: 11,
                        ),
                      ),
                    ],
                  ),
                ],
                const SizedBox(width: 10),
                if (showLogoutLabel)
                  OutlinedButton(
                    key: const Key('dashboard_logout_button'),
                    onPressed: () async {
                      SidebarScrollStorage.clearOffset();
                      await widget.tenantService.clearContext();
                      await widget.authService.logout();
                    },
                    style: OutlinedButton.styleFrom(
                      foregroundColor: AppColors.textSecondary,
                      side: const BorderSide(color: AppColors.borderStrong),
                      minimumSize: const Size(0, 34),
                      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                    ),
                    child: const Text('Keluar', style: TextStyle(fontSize: 12.8)),
                  )
                else
                  IconButton(
                    key: const Key('dashboard_logout_button'),
                    icon: const Icon(
                      Icons.logout_rounded,
                      color: AppColors.textSecondary,
                      size: 19,
                    ),
                    tooltip: 'Keluar',
                    onPressed: () async {
                      SidebarScrollStorage.clearOffset();
                      await widget.tenantService.clearContext();
                      await widget.authService.logout();
                    },
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _buildSidebar({
    required dynamic activeTenant,
    required OutletModel? activeOutlet,
    required bool Function(List<String>) hasAnyPerm,
    required String role,
    required bool isSuperadmin,
    required bool isDrawer,
  }) {
    bool featureOn(String key) => activeTenant?.isFeatureEnabled(key) ?? true;
    final canPos = hasAnyPerm(['pos.sell', 'pos.view', 'pos.create']);
    final canOrders = hasAnyPerm(['order.view', 'order.manage']) && featureOn('orders_kds');
    final canTables =
        hasAnyPerm(['table.view', 'table.manage', 'booking.view', 'booking.manage']) &&
        featureOn('tables');
    final canBookings =
        hasAnyPerm(['table.view', 'table.manage', 'booking.view', 'booking.manage']) &&
        featureOn('bookings');
    final canShifts = hasAnyPerm(['shift.view', 'shift.open', 'shift.close']) && featureOn('shifts');
    final canCatalog = hasAnyPerm(['catalog.view', 'catalog.create', 'catalog.update']);
    final canRecipes =
        hasAnyPerm(['recipe.view', 'recipe.cost.view', 'recipe.create']) && featureOn('recipes');
    final canInventory = hasAnyPerm(['inventory.view', 'inventory.adjust']);
    final canStockOpname =
        hasAnyPerm(['inventory.view', 'inventory.opname.create', 'inventory.adjust']) &&
        featureOn('stock_opname');
    final canPurchasing =
        hasAnyPerm(['purchasing.view', 'purchasing.create']) && featureOn('purchasing');
    final canCustomers =
        hasAnyPerm(['customer.view', 'customer.create']) && featureOn('customers_loyalty');
    final canLoyalty =
        hasAnyPerm(['loyalty.view', 'loyalty.manage', 'loyalty.redeem']) &&
        featureOn('customers_loyalty');
    final canFinance =
        hasAnyPerm(['finance.view', 'finance.report.view', 'finance.expense.view']) &&
        featureOn('finance');
    final canReconcile = hasAnyPerm(['payment.reconcile']) && featureOn('finance');
    final canAi =
        hasAnyPerm(['dashboard.view', 'report.view', 'finance.report.view']) &&
        featureOn('ai_copilot');
    final canEmployees =
        hasAnyPerm(['employee.view', 'employee.manage']) && featureOn('employees');
    final canOutlets =
        hasAnyPerm(['outlet.view', 'outlet.create', 'outlet.update']) && featureOn('outlets');
    final canBusinessProfile = hasAnyPerm(['tenant.update', 'business.update']) || role == 'owner';
    final canWhatsappSettings = hasAnyPerm(['whatsapp.manage']) && featureOn('whatsapp');
    final canSubscription = hasAnyPerm(['subscription.view']) || role == 'owner';

    Key? itemKey(String name) => isDrawer ? Key(name) : null;

    return Column(
      children: [
        Expanded(
          child: ListView(
            controller: isDrawer
                ? _drawerSidebarScrollController
                : _desktopSidebarScrollController,
            padding: const EdgeInsets.all(12),
            children: [
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                margin: const EdgeInsets.only(bottom: 10),
                decoration: BoxDecoration(
                  color: AppColors.canvas,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(color: AppColors.border),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      activeTenant?.name ?? 'SeWaroeng',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: AppColors.textPrimary,
                        fontWeight: FontWeight.w700,
                        fontSize: 13,
                      ),
                    ),
                    const SizedBox(height: 1),
                    Text(
                      activeOutlet?.name ?? activeTenant?.roleOrDivisionDisplay ?? 'Pemilik Usaha',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(color: AppColors.textMuted, fontSize: 11.5),
                    ),
                  ],
                ),
              ),
              _buildNavTile(
                key: itemKey('drawer_dashboard_button'),
                icon: Icons.dashboard_outlined,
                title: 'Dashboard',
                isActive: widget.currentRoute == AppRoutes.dashboard,
                onTap: () => _goToRoute(AppRoutes.dashboard, closeDrawer: isDrawer),
              ),
              if (canPos || canOrders || canTables || canBookings || canShifts) ...[
                _buildNavSectionHeader('Kasir & Penjualan'),
                if (canPos)
                  _buildNavTile(
                    key: itemKey('drawer_pos_button'),
                    icon: Icons.point_of_sale_outlined,
                    title: 'Buka Kasir',
                    isActive: widget.currentRoute == AppRoutes.pos,
                    onTap: () => _goToRoute(AppRoutes.pos, closeDrawer: isDrawer),
                  ),
                if (canOrders)
                  _buildNavTile(
                    key: itemKey('drawer_orders_button'),
                    icon: Icons.receipt_long_outlined,
                    title: 'Pesanan Masuk & Dapur',
                    isActive: widget.currentRoute == AppRoutes.orders,
                    onTap: () => _goToRoute(AppRoutes.orders, closeDrawer: isDrawer),
                  ),
                if (canTables)
                  _buildNavTile(
                    key: itemKey('drawer_tables_button'),
                    icon: Icons.table_restaurant_outlined,
                    title: 'Daftar & Denah Meja',
                    isActive: widget.currentRoute == AppRoutes.tables,
                    onTap: () => _goToRoute(AppRoutes.tables, closeDrawer: isDrawer),
                  ),
                if (canBookings)
                  _buildNavTile(
                    key: itemKey('drawer_bookings_button'),
                    icon: Icons.event_seat_outlined,
                    title: 'Reservasi Meja',
                    isActive: widget.currentRoute == AppRoutes.bookings,
                    onTap: () => _goToRoute(AppRoutes.bookings, closeDrawer: isDrawer),
                  ),
                if (canShifts)
                  _buildNavTile(
                    key: itemKey('drawer_shifts_button'),
                    icon: Icons.schedule_outlined,
                    title: 'Buka / Tutup Kasir',
                    isActive: widget.currentRoute == AppRoutes.shifts,
                    onTap: () => _goToRoute(AppRoutes.shifts, closeDrawer: isDrawer),
                  ),
              ],
              if (canCatalog || canRecipes || canInventory || canStockOpname || canPurchasing) ...[
                _buildNavSectionHeader('Produk & Stok'),
                if (canCatalog)
                  _buildNavTile(
                    key: itemKey('drawer_catalog_button'),
                    icon: Icons.restaurant_menu_outlined,
                    title: 'Produk, Menu & Harga',
                    isActive: widget.currentRoute == AppRoutes.catalog,
                    onTap: () => _goToRoute(AppRoutes.catalog, closeDrawer: isDrawer),
                  ),
                if (canRecipes)
                  _buildNavTile(
                    key: itemKey('drawer_recipes_button'),
                    icon: Icons.menu_book_outlined,
                    title: 'Resep & Modal Masak',
                    isActive: widget.currentRoute == AppRoutes.recipes,
                    onTap: () => _goToRoute(AppRoutes.recipes, closeDrawer: isDrawer),
                  ),
                if (canInventory)
                  _buildNavTile(
                    key: itemKey('drawer_inventory_button'),
                    icon: Icons.inventory_2_outlined,
                    title: 'Stok Barang & Bahan',
                    isActive: widget.currentRoute == AppRoutes.inventory,
                    onTap: () => _goToRoute(AppRoutes.inventory, closeDrawer: isDrawer),
                  ),
                if (canStockOpname)
                  _buildNavTile(
                    key: itemKey('drawer_stock_opname_button'),
                    icon: Icons.fact_check_outlined,
                    title: 'Stock Opname',
                    isActive: widget.currentRoute == AppRoutes.stockOpname,
                    onTap: () => _goToRoute(AppRoutes.stockOpname, closeDrawer: isDrawer),
                  ),
                if (canPurchasing)
                  _buildNavTile(
                    key: itemKey('drawer_purchasing_button'),
                    icon: Icons.shopping_bag_outlined,
                    title: 'Belanja Stok & Pemasok',
                    isActive: widget.currentRoute == AppRoutes.purchasing,
                    onTap: () => _goToRoute(AppRoutes.purchasing, closeDrawer: isDrawer),
                  ),
              ],
              if (canCustomers || canLoyalty) ...[
                _buildNavSectionHeader('Pelanggan'),
                if (canCustomers)
                  _buildNavTile(
                    key: itemKey('drawer_customers_button'),
                    icon: Icons.people_outline_rounded,
                    title: 'Daftar Pelanggan',
                    isActive: widget.currentRoute == AppRoutes.customers,
                    onTap: () => _goToRoute(AppRoutes.customers, closeDrawer: isDrawer),
                  ),
                if (canLoyalty)
                  _buildNavTile(
                    key: itemKey('drawer_loyalty_button'),
                    icon: Icons.card_giftcard_outlined,
                    title: 'Poin & Hadiah',
                    isActive: widget.currentRoute == AppRoutes.loyalty,
                    onTap: () => _goToRoute(AppRoutes.loyalty, closeDrawer: isDrawer),
                  ),
              ],
              if (canFinance || canReconcile || canAi) ...[
                _buildNavSectionHeader('Keuangan'),
                if (canFinance)
                  _buildNavTile(
                    key: itemKey('drawer_finance_button'),
                    icon: Icons.account_balance_wallet_outlined,
                    title: 'Catatan Keuangan',
                    isActive: widget.currentRoute == AppRoutes.finance,
                    onTap: () => _goToRoute(AppRoutes.finance, closeDrawer: isDrawer),
                  ),
                if (canReconcile)
                  _buildNavTile(
                    key: itemKey('drawer_payment_reconciliation_button'),
                    icon: Icons.compare_arrows_rounded,
                    title: 'Cocokkan Pembayaran',
                    isActive: widget.currentRoute == AppRoutes.financeReconciliation,
                    onTap: () => _goToRoute(AppRoutes.financeReconciliation, closeDrawer: isDrawer),
                  ),
                if (canAi)
                  _buildNavTile(
                    key: itemKey('drawer_ai_copilot_button'),
                    icon: Icons.auto_awesome_outlined,
                    title: 'Asisten Usaha Pintar',
                    isActive: widget.currentRoute == AppRoutes.aiCopilot,
                    onTap: () => _goToRoute(AppRoutes.aiCopilot, closeDrawer: isDrawer),
                  ),
              ],
              if (canEmployees ||
                  canOutlets ||
                  canBusinessProfile ||
                  canWhatsappSettings ||
                  canSubscription ||
                  isSuperadmin) ...[
                _buildNavSectionHeader('Pengaturan'),
                if (canEmployees)
                  _buildNavTile(
                    key: itemKey('drawer_employees_button'),
                    icon: Icons.badge_outlined,
                    title: 'Karyawan & Divisi',
                    isActive: widget.currentRoute == AppRoutes.employees,
                    onTap: () => _goToRoute(AppRoutes.employees, closeDrawer: isDrawer),
                  ),
                if (canOutlets)
                  _buildNavTile(
                    key: itemKey('drawer_outlets_button'),
                    icon: Icons.storefront_outlined,
                    title: 'Cabang / Outlet',
                    isActive: widget.currentRoute == AppRoutes.outlets,
                    onTap: () => _goToRoute(AppRoutes.outlets, closeDrawer: isDrawer),
                  ),
                if (canBusinessProfile)
                  _buildNavTile(
                    key: itemKey('drawer_business_profile_button'),
                    icon: Icons.tune_rounded,
                    title: 'Pengaturan Usaha & Fitur',
                    isActive: widget.currentRoute == AppRoutes.businessProfile,
                    onTap: () => _goToRoute(AppRoutes.businessProfile, closeDrawer: isDrawer),
                  ),
                if (canWhatsappSettings)
                  _buildNavTile(
                    key: itemKey('drawer_whatsapp_settings_button'),
                    icon: Icons.chat_outlined,
                    title: 'Hubungkan WhatsApp',
                    isActive: widget.currentRoute == AppRoutes.whatsappSettings,
                    onTap: () => _goToRoute(AppRoutes.whatsappSettings, closeDrawer: isDrawer),
                  ),
                if (canSubscription)
                  _buildNavTile(
                    key: itemKey('drawer_subscription_button'),
                    icon: Icons.verified_user_outlined,
                    title: 'Paket Langganan',
                    isActive: widget.currentRoute == AppRoutes.subscription,
                    onTap: () => _goToRoute(AppRoutes.subscription, closeDrawer: isDrawer),
                  ),
                if (isSuperadmin) ...[
                  _buildNavTile(
                    key: itemKey('drawer_superadmin_portal_button'),
                    icon: Icons.admin_panel_settings_outlined,
                    title: 'Pengaturan Pusat',
                    isActive: widget.currentRoute == AppRoutes.admin,
                    onTap: () => _goToRoute(AppRoutes.admin, closeDrawer: isDrawer),
                  ),
                  _buildNavTile(
                    key: itemKey('drawer_payment_gateway_button'),
                    icon: Icons.account_balance_outlined,
                    title: 'Pengaturan Pembayaran',
                    isActive: widget.currentRoute == AppRoutes.adminPaymentGateways,
                    onTap: () => _goToRoute(
                      AppRoutes.adminPaymentGateways,
                      arguments: PaymentGatewayRouteArgs(initialTenantId: activeTenant?.id),
                      closeDrawer: isDrawer,
                    ),
                  ),
                ],
              ],
            ],
          ),
        ),
        if (canAi && !isDrawer)
          Container(
            padding: const EdgeInsets.all(12),
            decoration: const BoxDecoration(
              border: Border(top: BorderSide(color: AppColors.border)),
            ),
            child: OutlinedButton.icon(
              onPressed: () => _goToRoute(AppRoutes.aiCopilot),
              style: OutlinedButton.styleFrom(
                minimumSize: const Size(double.infinity, 36),
                foregroundColor: AppColors.textPrimary,
              ),
              icon: const Icon(Icons.auto_awesome_outlined, size: 16),
              label: const Text('Tanya Asisten', style: TextStyle(fontSize: 12.8)),
            ),
          ),
      ],
    );
  }

  Widget _buildNavSectionHeader(String title) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(10, 14, 10, 4),
      child: Text(
        title,
        style: const TextStyle(
          color: AppColors.textMuted,
          fontSize: 11,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }

  Widget _buildNavTile({
    Key? key,
    required IconData icon,
    required String title,
    required VoidCallback onTap,
    bool isActive = false,
  }) {
    return Container(
      margin: const EdgeInsets.only(bottom: 2),
      decoration: BoxDecoration(
        color: isActive ? AppColors.primarySoft : Colors.transparent,
        borderRadius: BorderRadius.circular(8),
      ),
      child: ListTile(
        key: key,
        dense: true,
        visualDensity: const VisualDensity(vertical: -2),
        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
        hoverColor: AppColors.surfaceHover,
        contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 0),
        leading: Icon(
          icon,
          color: isActive ? AppColors.primary : AppColors.textSecondary,
          size: 18,
        ),
        title: Text(
          title,
          style: TextStyle(
            color: isActive ? AppColors.primary : AppColors.textLabel,
            fontSize: 13.2,
            fontWeight: isActive ? FontWeight.w600 : FontWeight.w500,
          ),
        ),
        onTap: onTap,
      ),
    );
  }
}
