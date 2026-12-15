import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../../core/ai/ai_copilot_service.dart';
import '../../core/auth/auth_service.dart';
import '../../core/catalog/catalog_service.dart';
import '../../core/customer/customer_service.dart';
import '../../core/dashboard/dashboard_models.dart';
import '../../core/dashboard/dashboard_service.dart';
import '../../core/employee/employee_service.dart';
import '../../core/finance/finance_service.dart';
import '../../core/inventory/inventory_service.dart';
import '../../core/loyalty/loyalty_service.dart';
import '../../core/notification/notification_service.dart';
import '../../core/order/order_service.dart';
import '../../core/payment/payment_reconciliation_service.dart';
import '../../core/payment/payment_service.dart';
import '../../core/platform/superadmin_service.dart';
import '../../core/pos/pos_service.dart';
import '../../core/purchasing/purchasing_service.dart';
import '../../core/recipe/recipe_service.dart';
import '../../core/routing/app_router.dart';
import '../../core/routing/app_routes.dart';
import '../../core/shift/shift_service.dart';
import '../../core/subscription/subscription_service.dart';
import '../../core/table/table_service.dart';
import '../../core/tenant/outlet_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_motion.dart';
import '../../core/theme/app_theme.dart';
import '../../core/theme/app_visuals.dart';
import '../../core/whatsapp/whatsapp_service.dart';
import '../ai/ai_copilot_screen.dart';
import '../catalog/catalog_screen.dart';
import '../common/app_workspace_shell.dart';
import '../customer/customer_list_screen.dart';
import '../employee/employee_management_screen.dart';
import '../finance/finance_overview_screen.dart';
import '../finance/payment_reconciliation_screen.dart';
import '../inventory/inventory_dashboard_screen.dart';
import '../inventory/stock_opname_screen.dart';
import '../loyalty/loyalty_overview_screen.dart';
import '../notification/notification_list_screen.dart';
import '../order/order_management_screen.dart';
import '../outlet/outlet_management_screen.dart';
import '../platform/payment_gateway_settings_screen.dart';
import '../platform/superadmin_portal_screen.dart';
import '../platform/whatsapp_settings_screen.dart';
import '../pos/pos_screen.dart';
import '../purchasing/purchase_order_list_screen.dart';
import '../recipe/recipe_list_screen.dart';
import '../shift/shift_management_screen.dart';
import '../subscription/subscription_overview_screen.dart';
import '../table/booking_management_screen.dart';
import '../table/table_management_screen.dart';
import '../tenant/business_profile_screen.dart';
import '../tenant/tenant_selection_screen.dart';

class DashboardPlaceholderScreen extends StatefulWidget {
  final TenantService tenantService;
  final AuthService authService;
  final CatalogService? catalogService;
  final InventoryService? inventoryService;
  final PurchasingService? purchasingService;
  final ShiftService? shiftService;
  final DashboardService? dashboardService;
  final NotificationService? notificationService;
  final EmployeeService? employeeService;
  final CustomerService? customerService;
  final TableService? tableService;
  final OrderService? orderService;
  final RecipeService? recipeService;
  final AiCopilotService? copilotService;
  final PosService? posService;
  final FinanceService? financeService;
  final LoyaltyService? loyaltyService;
  final SubscriptionService? subscriptionService;
  final WhatsAppService? whatsAppService;
  final PaymentGatewayService? paymentGatewayService;
  final PaymentReconciliationService? paymentReconciliationService;
  final PosPaymentService? posPaymentService;
  final SuperadminService? superadminService;

  const DashboardPlaceholderScreen({
    super.key,
    required this.tenantService,
    required this.authService,
    this.catalogService,
    this.inventoryService,
    this.purchasingService,
    this.shiftService,
    this.dashboardService,
    this.notificationService,
    this.employeeService,
    this.customerService,
    this.tableService,
    this.orderService,
    this.recipeService,
    this.copilotService,
    this.posService,
    this.financeService,
    this.loyaltyService,
    this.subscriptionService,
    this.whatsAppService,
    this.paymentGatewayService,
    this.paymentReconciliationService,
    this.posPaymentService,
    this.superadminService,
  });

  @override
  State<DashboardPlaceholderScreen> createState() =>
      _DashboardPlaceholderScreenState();
}

class _QuickJumpModule {
  final Key key;
  final IconData icon;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  const _QuickJumpModule({
    required this.key,
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });
}

class _DashboardPlaceholderScreenState
    extends State<DashboardPlaceholderScreen> {
  final GlobalKey<ScaffoldState> _scaffoldKey = GlobalKey<ScaffoldState>();
  final ScrollController _scrollController = ScrollController();

  late final DashboardService _dashboardService;
  late final NotificationService _notificationService;
  String _selectedPeriod = 'today';
  String? _selectedOutletId;
  DateTime _calendarMonth = DateTime(DateTime.now().year, DateTime.now().month);

  EmployeeService get _employeeService =>
      widget.employeeService ??
      EmployeeService(apiClient: widget.tenantService.apiClient);
  CustomerService get _customerService =>
      widget.customerService ??
      CustomerService(apiClient: widget.tenantService.apiClient);
  TableService get _tableService =>
      widget.tableService ??
      TableService(apiClient: widget.tenantService.apiClient);
  OrderService get _orderService =>
      widget.orderService ??
      OrderService(apiClient: widget.tenantService.apiClient);
  RecipeService get _recipeService =>
      widget.recipeService ??
      RecipeService(apiClient: widget.tenantService.apiClient);
  AiCopilotService get _copilotService =>
      widget.copilotService ??
      AiCopilotService(apiClient: widget.tenantService.apiClient);
  PosService get _posService =>
      widget.posService ??
      PosService(apiClient: widget.tenantService.apiClient);
  FinanceService get _financeService =>
      widget.financeService ??
      FinanceService(apiClient: widget.tenantService.apiClient);
  LoyaltyService get _loyaltyService =>
      widget.loyaltyService ??
      LoyaltyService(apiClient: widget.tenantService.apiClient);
  SubscriptionService get _subscriptionService =>
      widget.subscriptionService ??
      SubscriptionService(apiClient: widget.tenantService.apiClient);
  WhatsAppService get _whatsAppService =>
      widget.whatsAppService ??
      WhatsAppService(apiClient: widget.tenantService.apiClient);
  PaymentGatewayService get _paymentGatewayService =>
      widget.paymentGatewayService ??
      PaymentGatewayService(apiClient: widget.tenantService.apiClient);
  PaymentReconciliationService get _paymentReconciliationService =>
      widget.paymentReconciliationService ??
      PaymentReconciliationService(apiClient: widget.tenantService.apiClient);
  PosPaymentService get _posPaymentService =>
      widget.posPaymentService ??
      PosPaymentService(apiClient: widget.tenantService.apiClient);
  SuperadminService get _superadminService =>
      widget.superadminService ??
      SuperadminService(apiClient: widget.tenantService.apiClient);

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

  void _openPos({OutletModel? activeOutlet, String? initialOpenSaleId}) {
    final outlet = activeOutlet ?? widget.tenantService.activeOutlet;
    final outletId = outlet?.id ?? 'default';
    final outletName = outlet?.name ?? 'Cabang Utama';
    AppRouter.pushOrFallback(
      context,
      AppRoutes.pos,
      arguments: PosRouteArgs(
        activeOutlet: outlet,
        initialOpenSaleId: initialOpenSaleId,
      ),
      fallbackBuilder: () => PosScreen(
        posService: _posService,
        customerService: _customerService,
        paymentService: _posPaymentService,
        loyaltyService: _loyaltyService,
        tableService: _tableService,
        whatsAppService: _whatsAppService,
        outletId: outletId,
        outletName: outletName,
        activeShiftId: widget.shiftService?.currentShift?.id,
        cashierUserId: widget.authService.state.user?.id,
        taxRatePercent: outlet?.taxRatePercent ?? 0.0,
        serviceChargePercent: outlet?.serviceChargePercent ?? 0.0,
        defaultPrinterIp: outlet?.printerIp,
        defaultPrinterPort: outlet?.printerPort ?? 9100,
        receiptFooter: outlet?.receiptFooter,
        initialOpenSaleId: initialOpenSaleId,
      ),
    );
  }

  void _openAiCopilot() {
    AppRouter.pushOrFallback(
      context,
      AppRoutes.aiCopilot,
      fallbackBuilder: () => AiCopilotScreen(copilotService: _copilotService),
    );
  }

  void _openCatalog() {
    AppRouter.pushOrFallback(
      context,
      AppRoutes.catalog,
      fallbackBuilder: () => CatalogScreen(
        catalogService: widget.catalogService ??
            CatalogService(apiClient: widget.tenantService.apiClient),
        tenantService: widget.tenantService,
      ),
    );
  }

  Future<void> _showQuickSearchDialog(List<_QuickJumpModule> modules) async {
    String query = '';
    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDlgState) {
          final filtered = modules.where((m) {
            if (query.trim().isEmpty) return true;
            final q = query.toLowerCase();
            return m.title.toLowerCase().contains(q) ||
                m.subtitle.toLowerCase().contains(q);
          }).toList();

          return AlertDialog(
            titlePadding: const EdgeInsets.fromLTRB(18, 16, 18, 8),
            contentPadding: const EdgeInsets.fromLTRB(18, 8, 18, 18),
            title: TextField(
              autofocus: true,
              onChanged: (v) => setDlgState(() => query = v),
              decoration: const InputDecoration(
                hintText: 'Cari halaman kasir, menu, stok, laporan...',
                prefixIcon: Icon(Icons.search_rounded, size: 19),
              ),
            ),
            content: SizedBox(
              width: 440,
              height: 320,
              child: filtered.isEmpty
                  ? const Center(
                      child: Text(
                        'Halaman yang dicari tidak ditemukan.',
                        style: TextStyle(color: AppColors.textMuted),
                      ),
                    )
                  : ListView.separated(
                      itemCount: filtered.length,
                      separatorBuilder: (_, _) => const Divider(height: 1),
                      itemBuilder: (ctx, idx) {
                        final item = filtered[idx];
                        return ListTile(
                          dense: true,
                          contentPadding: const EdgeInsets.symmetric(
                            horizontal: 6,
                            vertical: 2,
                          ),
                          leading: Icon(
                            item.icon,
                            color: AppColors.textSecondary,
                            size: 19,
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
                            item.onTap();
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
    if (outlets.isEmpty) return;

    await showDialog<void>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Pilih Cabang Aktif'),
        content: SizedBox(
          width: 360,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: outlets.map((o) {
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
                    color: selected
                        ? AppColors.primary
                        : AppColors.textSecondary,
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
                      ? const Icon(
                          Icons.check_rounded,
                          color: AppColors.primary,
                          size: 18,
                        )
                      : null,
                  onTap: () async {
                    await widget.tenantService.setActiveOutlet(o);
                    if (ctx.mounted) Navigator.pop(ctx);
                    if (!mounted) return;
                    setState(() => _selectedOutletId = o.id);
                    await _loadDashboardData();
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
  void initState() {
    super.initState();
    _dashboardService =
        widget.dashboardService ??
        DashboardService(apiClient: widget.tenantService.apiClient);
    _notificationService =
        widget.notificationService ??
        NotificationService(apiClient: widget.tenantService.apiClient);

    _dashboardService.addListener(_onServiceUpdate);
    _notificationService.addListener(_onServiceUpdate);

    WidgetsBinding.instance.addPostFrameCallback((_) {
      _loadDashboardData();
      _notificationService.fetchUnreadCount();
    });
  }

  @override
  void dispose() {
    _scrollController.dispose();
    _dashboardService.removeListener(_onServiceUpdate);
    _notificationService.removeListener(_onServiceUpdate);
    super.dispose();
  }

  void _onServiceUpdate() {
    if (mounted) setState(() {});
  }

  Future<void> _loadDashboardData() async {
    await _dashboardService.fetchDashboard(
      period: _selectedPeriod,
      outletId: _selectedOutletId,
    );
  }

  Future<void> _scrollToTop() async {
    if (!_scrollController.hasClients) return;
    await _scrollController.animateTo(
      0,
      duration: const Duration(milliseconds: 340),
      curve: Curves.easeOutCubic,
    );
  }

  String _formatRupiah(int amountMinor) => AppFormatters.rupiah(amountMinor);

  List<_QuickJumpModule> _buildPermittedModules({
    required OutletModel? activeOutlet,
    required String role,
    required bool Function(List<String>) hasAnyPerm,
  }) {
    final activeTenant = widget.tenantService.activeTenant;
    bool featureOn(String key) => activeTenant?.isFeatureEnabled(key) ?? true;

    final canCatalog =
        hasAnyPerm(['catalog.view', 'catalog.create', 'catalog.update']);
    final canInventory = hasAnyPerm(['inventory.view', 'inventory.adjust']);
    final canStockOpname = hasAnyPerm([
      'inventory.view',
      'inventory.opname.create',
      'inventory.adjust',
    ]);
    final canPurchasing = hasAnyPerm(['purchasing.view', 'purchasing.create']);
    final canShifts = hasAnyPerm(['shift.view', 'shift.open', 'shift.close']);
    final canOrders = hasAnyPerm(['order.view', 'order.manage']);
    final canTables = hasAnyPerm([
      'table.view',
      'table.manage',
      'booking.view',
      'booking.manage',
    ]);
    final canRecipes =
        hasAnyPerm(['recipe.view', 'recipe.cost.view', 'recipe.create']);
    final canCustomers = hasAnyPerm(['customer.view', 'customer.create']);
    final canAi = hasAnyPerm([
      'dashboard.view',
      'report.view',
      'finance.report.view',
    ]);
    final canEmployees = hasAnyPerm(['employee.view', 'employee.manage']);
    final canFinance = hasAnyPerm([
      'finance.view',
      'finance.report.view',
      'finance.expense.view',
    ]);
    final canBusinessProfile =
        hasAnyPerm(['tenant.update', 'business.update']);
    final canOutlets =
        hasAnyPerm(['outlet.view', 'outlet.create', 'outlet.update']);

    return [
      if (canCatalog)
        _QuickJumpModule(
          key: const Key('dashboard_catalog_button'),
          icon: Icons.storefront_outlined,
          title: 'Produk & Harga',
          subtitle: 'Atur barang jualan, varian, satuan & harga',
          onTap: _openCatalog,
        ),
      if (canOrders && featureOn('orders_kds'))
        _QuickJumpModule(
          key: const Key('dashboard_orders_button'),
          icon: Icons.receipt_long_outlined,
          title: 'Pesanan Masuk & Dapur',
          subtitle: 'Pantau pesanan baru yang perlu disiapkan',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.orders,
              fallbackBuilder: () => OrderManagementScreen(
                orderService: _orderService,
                tenantService: widget.tenantService,
                onOpenConvertedSale: (saleId) {
                  Navigator.of(context).pop();
                  _openPos(
                    activeOutlet: activeOutlet,
                    initialOpenSaleId: saleId,
                  );
                },
              ),
            );
          },
        ),
      if (canShifts && featureOn('shifts'))
        _QuickJumpModule(
          key: const Key('dashboard_shift_management_button'),
          icon: Icons.schedule_outlined,
          title: 'Buka / Tutup Kasir',
          subtitle: 'Catat modal awal & cocokkan uang di laci',
          onTap: () {
            final sft = widget.shiftService ??
                ShiftService(apiClient: widget.tenantService.apiClient);
            AppRouter.pushOrFallback(
              context,
              AppRoutes.shifts,
              fallbackBuilder: () => ShiftManagementScreen(
                shiftService: sft,
                tenantService: widget.tenantService,
              ),
            );
          },
        ),
      if (canTables && featureOn('tables'))
        _QuickJumpModule(
          key: const Key('dashboard_tables_button'),
          icon: Icons.table_restaurant_outlined,
          title: 'Daftar Meja',
          subtitle: 'Lihat denah meja kosong atau sedang terisi',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.tables,
              fallbackBuilder: () => TableManagementScreen(
                tableService: _tableService,
                tenantService: widget.tenantService,
              ),
            );
          },
        ),
      if (canTables && featureOn('bookings'))
        _QuickJumpModule(
          key: const Key('dashboard_bookings_button'),
          icon: Icons.event_seat_outlined,
          title: 'Reservasi Meja',
          subtitle: 'Denah meja & jadwal kedatangan tamu yang memesan tempat',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.bookings,
              fallbackBuilder: () => BookingManagementScreen(
                tableService: _tableService,
                tenantService: widget.tenantService,
              ),
            );
          },
        ),
      if (canInventory)
        _QuickJumpModule(
          key: const Key('dashboard_inventory_button'),
          icon: Icons.inventory_2_outlined,
          title: 'Stok Barang & Bahan',
          subtitle: 'Cek sisa stok & riwayat keluar-masuk barang',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.inventory,
              fallbackBuilder: () => InventoryDashboardScreen(
                inventoryService: widget.inventoryService ??
                    InventoryService(
                      apiClient: widget.tenantService.apiClient,
                    ),
              ),
            );
          },
        ),
      if (canStockOpname && featureOn('stock_opname'))
        _QuickJumpModule(
          key: const Key('dashboard_stock_opname_button'),
          icon: Icons.fact_check_outlined,
          title: 'Stock Opname',
          subtitle: 'Audit fisik barang inti/grosir & eceran',
          onTap: () {
            final inv = widget.inventoryService ??
                InventoryService(apiClient: widget.tenantService.apiClient);
            AppRouter.pushOrFallback(
              context,
              AppRoutes.stockOpname,
              fallbackBuilder: () => StockOpnameScreen(inventoryService: inv),
            );
          },
        ),
      if (canPurchasing && featureOn('purchasing'))
        _QuickJumpModule(
          key: const Key('dashboard_purchasing_button'),
          icon: Icons.shopping_bag_outlined,
          title: 'Belanja Stok & Pemasok',
          subtitle: 'Catat belanja stok & penerimaan barang',
          onTap: () {
            final inv = widget.inventoryService ??
                InventoryService(apiClient: widget.tenantService.apiClient);
            final pur = widget.purchasingService ??
                PurchasingService(apiClient: widget.tenantService.apiClient);
            AppRouter.pushOrFallback(
              context,
              AppRoutes.purchasing,
              fallbackBuilder: () => PurchaseOrderListScreen(
                purchasingService: pur,
                inventoryService: inv,
              ),
            );
          },
        ),
      if (canRecipes && featureOn('recipes'))
        _QuickJumpModule(
          key: const Key('dashboard_recipes_button'),
          icon: Icons.menu_book_outlined,
          title: 'Resep & Modal Masak',
          subtitle: 'Hitung takaran & biaya bahan tiap porsi',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.recipes,
              fallbackBuilder: () =>
                  RecipeListScreen(recipeService: _recipeService),
            );
          },
        ),
      if (canCustomers && featureOn('customers_loyalty'))
        _QuickJumpModule(
          key: const Key('dashboard_customers_button'),
          icon: Icons.people_outline_rounded,
          title: 'Daftar Pelanggan',
          subtitle: 'Riwayat belanja pelanggan tetap & poin hadiah',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.customers,
              fallbackBuilder: () => CustomerListScreen(
                customerService: _customerService,
              ),
            );
          },
        ),
      if (canFinance && featureOn('finance'))
        _QuickJumpModule(
          key: const Key('dashboard_finance_button'),
          icon: Icons.account_balance_wallet_outlined,
          title: 'Catatan Keuangan',
          subtitle: 'Pemasukan, biaya operasional & laba bersih',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.finance,
              fallbackBuilder: () => FinanceOverviewScreen(
                financeService: _financeService,
                reconciliationService: _paymentReconciliationService,
                userRole: role,
                outletId: activeOutlet?.id,
              ),
            );
          },
        ),
      if (canAi && featureOn('ai_copilot'))
        _QuickJumpModule(
          key: const Key('dashboard_ai_copilot_button'),
          icon: Icons.auto_awesome_outlined,
          title: 'Asisten Usaha Pintar',
          subtitle: 'Tanya ringkasan penjualan & saran harian',
          onTap: _openAiCopilot,
        ),
      if (canEmployees && featureOn('employees'))
        _QuickJumpModule(
          key: const Key('dashboard_employees_button'),
          icon: Icons.badge_outlined,
          title: 'Pegawai & Hak Akses',
          subtitle: 'Atur akun kasir, gudang, dan pengelola',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.employees,
              fallbackBuilder: () => EmployeeManagementScreen(
                employeeService: _employeeService,
                tenantService: widget.tenantService,
              ),
            );
          },
        ),
      if (canBusinessProfile)
        _QuickJumpModule(
          key: const Key('dashboard_business_profile_button'),
          icon: Icons.tune_rounded,
          title: 'Info & Fitur Toko',
          subtitle: 'Profil usaha & aktif/nonaktifkan modul toko',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.businessProfile,
              fallbackBuilder: () => BusinessProfileScreen(
                tenantService: widget.tenantService,
              ),
            );
          },
        ),
      if (canOutlets && featureOn('outlets'))
        _QuickJumpModule(
          key: const Key('dashboard_manage_outlets_button'),
          icon: Icons.storefront_outlined,
          title: 'Daftar Cabang',
          subtitle: 'Atur cabang, pajak struk & printer kasir',
          onTap: () {
            AppRouter.pushOrFallback(
              context,
              AppRoutes.outlets,
              fallbackBuilder: () => OutletManagementScreen(
                tenantService: widget.tenantService,
              ),
            );
          },
        ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: Listenable.merge([widget.tenantService, widget.authService]),
      builder: (context, _) {
        final activeTenant = widget.tenantService.activeTenant;
        final activeOutlet = widget.tenantService.activeOutlet;
        final user = widget.authService.state.user;
        final role = (activeTenant?.role ?? 'owner').toLowerCase();
        bool hasAnyPerm(List<String> perms) =>
            activeTenant?.hasAnyPermission(perms) ?? (role == 'owner');
        final isSuperadmin = user?.isSuperadmin == true;
        final canDashboardKpi = hasAnyPerm([
          'dashboard.view',
          'dashboard.view.finance',
          'report.view',
          'finance.report.view',
        ]);
        final canPos = hasAnyPerm(['pos.sell', 'pos.view', 'pos.create']);
        final canOrders = hasAnyPerm(['order.view', 'order.manage']);
        final canInventory =
            hasAnyPerm(['inventory.view', 'inventory.adjust']);
        final canShifts =
            hasAnyPerm(['shift.view', 'shift.open', 'shift.close']);

        final permittedModules = _buildPermittedModules(
          activeOutlet: activeOutlet,
          role: role,
          hasAnyPerm: hasAnyPerm,
        );

        return LayoutBuilder(
          builder: (context, viewport) {
            final showDesktopSidebar = viewport.maxWidth >= 1160;
            final showRightRail = viewport.maxWidth >= 1340;
            final showMobileBottomBar = viewport.maxWidth < 700;
            final isWideHeader = viewport.maxWidth >= 760;

            final centerColumn = Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                // Crisp Workspace Header (Business Name, Outlet, Period Tabs, Primary CTA)
                _buildWorkspaceHeader(
                  activeTenant: activeTenant,
                  activeOutlet: activeOutlet,
                  role: role,
                  canDashboardKpi: canDashboardKpi,
                  canPos: canPos,
                  isSuperadmin: isSuperadmin,
                  isWide: isWideHeader,
                ),
                const SizedBox(height: 18),

                if (canDashboardKpi) ...[
                  if (_dashboardService.isLoading)
                    const Center(
                      child: Padding(
                        padding: EdgeInsets.all(36.0),
                        child: CircularProgressIndicator(
                          color: AppColors.primary,
                          strokeWidth: 2.2,
                        ),
                      ),
                    )
                  else if (_dashboardService.errorMessage != null)
                    _buildErrorBanner(_dashboardService.errorMessage!)
                  else if (_dashboardService.dashboardData != null)
                    _buildDashboardDataSection(
                      data: _dashboardService.dashboardData!,
                      modules: permittedModules,
                    ),
                ],

                if (!canDashboardKpi ||
                    _dashboardService.dashboardData == null) ...[
                  _buildOperationalDirectoryMatrix(modules: permittedModules),
                ],

                if (!showRightRail) ...[
                  const SizedBox(height: 18),
                  _buildCompactContextRow(
                    activeOutlet: activeOutlet,
                    canInventory: canInventory,
                    canShifts: canShifts,
                  ),
                ],
                const SizedBox(height: 24),
              ],
            );

            final mainContent = SafeArea(
              bottom: !showMobileBottomBar,
              child: RefreshIndicator(
                color: AppColors.primary,
                onRefresh: () async {
                  await _loadDashboardData();
                  await _notificationService.fetchUnreadCount();
                },
                child: AppSmoothWheelScroll(
                  controller: _scrollController,
                  child: SingleChildScrollView(
                    controller: _scrollController,
                    physics: const ClampingScrollPhysics(
                      parent: AlwaysScrollableScrollPhysics(),
                    ),
                    padding: EdgeInsets.fromLTRB(
                      isWideHeader ? 28 : 16,
                      22,
                      isWideHeader ? 28 : 16,
                      showMobileBottomBar ? 20 : 28,
                    ),
                    child: Center(
                      child: ConstrainedBox(
                        constraints: BoxConstraints(
                          maxWidth: showRightRail ? 1420 : 1120,
                        ),
                        child: showRightRail
                            ? Row(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Expanded(child: centerColumn),
                                  const SizedBox(width: 22),
                                  SizedBox(
                                    width: 280,
                                    child: _buildRightContextRail(
                                      activeOutlet: activeOutlet,
                                      canInventory: canInventory,
                                      canShifts: canShifts,
                                    ),
                                  ),
                                ],
                              )
                            : centerColumn,
                      ),
                    ),
                  ),
                ),
              ),
            );

            final insideShell = AppWorkspaceShellScope.maybeOf(context) != null;
            if (insideShell) {
              return Scaffold(
                backgroundColor: AppColors.canvas,
                bottomNavigationBar: showMobileBottomBar
                    ? _buildMobileBottomBar(
                        activeOutlet: activeOutlet,
                        canPos: canPos,
                        canOrders: canOrders,
                      )
                    : null,
                body: mainContent,
              );
            }

            return Scaffold(
              key: _scaffoldKey,
              backgroundColor: AppColors.canvas,
              drawer: Drawer(
                backgroundColor: AppColors.surface,
                child: SafeArea(
                  child: _buildNavigationList(
                    context: context,
                    activeTenant: activeTenant,
                    activeOutlet: activeOutlet,
                    role: role,
                    hasAnyPerm: hasAnyPerm,
                    isSuperadmin: isSuperadmin,
                    isDrawer: true,
                  ),
                ),
              ),
              appBar: _buildTopHeader(
                context: context,
                user: user,
                role: role,
                showDesktopSidebar: showDesktopSidebar,
                viewportWidth: viewport.maxWidth,
                quickJumpModules: permittedModules,
              ),
              bottomNavigationBar: showMobileBottomBar
                  ? _buildMobileBottomBar(
                      activeOutlet: activeOutlet,
                      canPos: canPos,
                      canOrders: canOrders,
                    )
                  : null,
              body: showDesktopSidebar
                  ? Row(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Container(
                          width: 244,
                          decoration: const BoxDecoration(
                            color: AppColors.surface,
                            border: Border(
                              right: BorderSide(
                                color: AppColors.border,
                                width: 1,
                              ),
                            ),
                          ),
                          child: _buildNavigationList(
                            context: context,
                            activeTenant: activeTenant,
                            activeOutlet: activeOutlet,
                            role: role,
                            hasAnyPerm: hasAnyPerm,
                            isSuperadmin: isSuperadmin,
                            isDrawer: false,
                          ),
                        ),
                        Expanded(child: mainContent),
                      ],
                    )
                  : mainContent,
            );
          },
        );
      },
    );
  }

  PreferredSizeWidget _buildTopHeader({
    required BuildContext context,
    required dynamic user,
    required String role,
    required bool showDesktopSidebar,
    required double viewportWidth,
    required List<_QuickJumpModule> quickJumpModules,
  }) {
    final showSearchTrigger = viewportWidth >= 1160;
    final showUserInfo = viewportWidth >= 980;
    final showLogoutLabel = viewportWidth >= 640;
    final userName = (user?.name ?? 'Pengelola').toString();
    final initial = userName.isNotEmpty ? userName[0].toUpperCase() : 'P';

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
              horizontal: viewportWidth >= 760 ? 22 : 12,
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
                const AppBrandMark(size: 30),
                const SizedBox(width: 10),
                const Text(
                  'SeWaroeng',
                  style: TextStyle(
                    color: AppColors.textPrimary,
                    fontWeight: FontWeight.w700,
                    fontSize: 15.5,
                    letterSpacing: -0.3,
                  ),
                ),
                if (showSearchTrigger) ...[
                  const SizedBox(width: 24),
                  Expanded(
                    child: Align(
                      alignment: Alignment.centerLeft,
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 380),
                        child: InkWell(
                          borderRadius: BorderRadius.circular(8),
                          onTap: () => _showQuickSearchDialog(quickJumpModules),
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
                    onPressed: () => _showQuickSearchDialog(quickJumpModules),
                  ),
                ],
                const SizedBox(width: 4),
                IconButton(
                  key: const Key('dashboard_notification_bell_button'),
                  icon: Badge(
                    isLabelVisible: _notificationService.unreadCount > 0,
                    label: Text('${_notificationService.unreadCount}'),
                    backgroundColor: AppColors.rose,
                    child: const Icon(
                      Icons.notifications_none_rounded,
                      color: AppColors.textSecondary,
                      size: 20,
                    ),
                  ),
                  tooltip: 'Pemberitahuan',
                  onPressed: () {
                    AppRouter.pushOrFallback(
                      context,
                      AppRoutes.notifications,
                      fallbackBuilder: () => NotificationListScreen(
                        notificationService: _notificationService,
                        inventoryService: widget.inventoryService,
                        shiftService: widget.shiftService,
                        tenantService: widget.tenantService,
                      ),
                    ).then((_) {
                      _notificationService.fetchUnreadCount();
                    });
                  },
                ),
                IconButton(
                  key: const Key('dashboard_switch_business_button'),
                  icon: const Icon(
                    Icons.swap_horiz_rounded,
                    color: AppColors.textSecondary,
                    size: 20,
                  ),
                  tooltip: 'Ganti Usaha',
                  onPressed: () {
                    AppRouter.pushOrFallback(
                      context,
                      AppRoutes.businesses,
                      fallbackBuilder: () => TenantSelectionScreen(
                        tenantService: widget.tenantService,
                        authService: widget.authService,
                        onTenantSelected: (_) => Navigator.of(context).pop(),
                      ),
                    );
                  },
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
                        _humanRoleLabel(role),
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
                      await widget.tenantService.clearContext();
                      await widget.authService.logout();
                    },
                    style: OutlinedButton.styleFrom(
                      foregroundColor: AppColors.textSecondary,
                      side: const BorderSide(color: AppColors.borderStrong),
                      minimumSize: const Size(0, 34),
                      padding: const EdgeInsets.symmetric(
                        horizontal: 12,
                        vertical: 6,
                      ),
                    ),
                    child: const Text(
                      'Keluar',
                      style: TextStyle(fontSize: 12.8),
                    ),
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

  /// Crisp editorial workspace header (zero decorative banner boxes).
  Widget _buildWorkspaceHeader({
    required dynamic activeTenant,
    required OutletModel? activeOutlet,
    required String role,
    required bool canDashboardKpi,
    required bool canPos,
    required bool isSuperadmin,
    required bool isWide,
  }) {
    final titleBlock = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Wrap(
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 10,
          runSpacing: 6,
          children: [
            Text(
              activeTenant?.name ?? 'Nama Usaha Belum Dipilih',
              key: const Key('dashboard_business_name'),
              style: const TextStyle(
                color: AppColors.textPrimary,
                fontSize: 22,
                fontWeight: FontWeight.w700,
                letterSpacing: -0.45,
              ),
            ),
            AppStatusBadge(
              label: _humanRoleLabel(role),
              color: AppColors.primary,
            ),
          ],
        ),
        const SizedBox(height: 4),
        Wrap(
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 10,
          runSpacing: 4,
          children: [
            Text(
              'Cabang: ${activeOutlet?.name ?? "Belum ada cabang"} (${activeOutlet?.code ?? "-"})',
              key: const Key('dashboard_outlet_name'),
              style: const TextStyle(
                color: AppColors.textSecondary,
                fontSize: 13.2,
                fontWeight: FontWeight.w500,
              ),
            ),
            Text(
              '•  ${activeTenant?.slug ?? "-"}',
              key: const Key('dashboard_business_slug'),
              style: const TextStyle(
                color: AppColors.textMuted,
                fontSize: 12.8,
              ),
            ),
            if (widget.tenantService.outlets.length > 1)
              InkWell(
                borderRadius: BorderRadius.circular(6),
                onTap: () => _showOutletSwitcherDialog(activeOutlet),
                child: const Padding(
                  padding: EdgeInsets.symmetric(horizontal: 4, vertical: 2),
                  child: Text(
                    'Ganti cabang',
                    style: TextStyle(
                      color: AppColors.primary,
                      fontSize: 12.8,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
              ),
          ],
        ),
      ],
    );

    final primaryActions = Wrap(
      spacing: 8,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        if (isSuperadmin)
          OutlinedButton.icon(
            key: const Key('dashboard_superadmin_portal_button'),
            onPressed: () {
              AppRouter.pushOrFallback(
                context,
                AppRoutes.admin,
                fallbackBuilder: () => SuperadminPortalScreen(
                  superadminService: _superadminService,
                  paymentGatewayService: _paymentGatewayService,
                  authService: widget.authService,
                ),
              );
            },
            icon: const Icon(Icons.admin_panel_settings_outlined, size: 17),
            label: const Text('Pengaturan Pusat'),
          ),
        if (canPos)
          ElevatedButton.icon(
            key: const Key('dashboard_pos_button'),
            onPressed: () => _openPos(activeOutlet: activeOutlet),
            icon: const Icon(Icons.point_of_sale_rounded, size: 17),
            label: const Text('Buka Kasir'),
          ),
      ],
    );

    final periodTabs = canDashboardKpi
        ? SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: [
                _buildPeriodChip('Hari Ini', 'today'),
                const SizedBox(width: 6),
                _buildPeriodChip('Kemarin', 'yesterday'),
                const SizedBox(width: 6),
                _buildPeriodChip('7 Hari', '7_days'),
                const SizedBox(width: 6),
                _buildPeriodChip('30 Hari', '30_days'),
              ],
            ),
          )
        : null;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (isWide)
          Row(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: [
              Expanded(child: titleBlock),
              const SizedBox(width: 16),
              primaryActions,
            ],
          )
        else ...[
          titleBlock,
          if (canPos || isSuperadmin) ...[
            const SizedBox(height: 12),
            primaryActions,
          ],
        ],
        if (periodTabs != null) ...[
          const SizedBox(height: 14),
          periodTabs,
        ],
      ],
    );
  }

  Widget _buildPeriodChip(String label, String periodKey) {
    final isSelected = _selectedPeriod == periodKey;
    return ChoiceChip(
      label: Text(label),
      selected: isSelected,
      selectedColor: AppColors.textPrimary,
      backgroundColor: AppColors.surface,
      showCheckmark: false,
      labelStyle: TextStyle(
        color: isSelected ? Colors.white : AppColors.textSecondary,
        fontWeight: FontWeight.w600,
        fontSize: 12.5,
      ),
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
      side: BorderSide(
        color: isSelected ? AppColors.textPrimary : AppColors.border,
      ),
      onSelected: (selected) {
        if (selected && _selectedPeriod != periodKey) {
          setState(() => _selectedPeriod = periodKey);
          _loadDashboardData();
        }
      },
    );
  }

  Widget _buildErrorBanner(String message) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      margin: const EdgeInsets.only(bottom: 16),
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
            size: 19,
          ),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              message,
              style: const TextStyle(
                color: AppColors.roseDark,
                fontSize: 13.5,
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
          TextButton(
            onPressed: _loadDashboardData,
            style: TextButton.styleFrom(foregroundColor: AppColors.rose),
            child: const Text('Coba Lagi'),
          ),
        ],
      ),
    );
  }

  Widget _buildDashboardDataSection({
    required DashboardData data,
    required List<_QuickJumpModule> modules,
  }) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (data.alerts.unreadCount > 0 || data.lowStock.isNotEmpty) ...[
          _buildAlertsStrip(data.alerts, data.lowStock.length),
          const SizedBox(height: 14),
        ],
        // Unified Hairline-Separated KPI Strip (NO separate pastel boxes)
        _buildUnifiedKpiStrip(data.kpi),
        const SizedBox(height: 18),

        // Structured Ledger Tables Row 1: Payment Summary + Top Products
        _buildPaymentAndTopProductsRow(data),
        const SizedBox(height: 18),

        // Structured Ledger Tables Row 2: Low Stock + Top Customers
        _buildLowStockAndCustomersRow(data),
        if (data.outletSummary.isNotEmpty) ...[
          const SizedBox(height: 18),
          _buildOutletSummaryPanel(data.outletSummary),
        ],
        const SizedBox(height: 20),

        // Unified Operational Directory Matrix (NO 14 separate cards)
        _buildOperationalDirectoryMatrix(modules: modules),
      ],
    );
  }

  Widget _buildAlertsStrip(AlertsSummary alerts, int lowStockCount) {
    return InkWell(
      borderRadius: BorderRadius.circular(8),
      onTap: () {
        AppRouter.pushOrFallback(
          context,
          AppRoutes.notifications,
          fallbackBuilder: () => NotificationListScreen(
            notificationService: _notificationService,
            inventoryService: widget.inventoryService,
            shiftService: widget.shiftService,
            tenantService: widget.tenantService,
          ),
        );
      },
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 11),
        decoration: BoxDecoration(
          color: AppColors.pastelCream,
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: AppColors.pastelCreamBorder),
        ),
        child: Row(
          children: [
            const Icon(
              Icons.notifications_active_outlined,
              color: AppColors.amber,
              size: 18,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                'Perlu perhatian: $lowStockCount bahan stok menipis • ${alerts.unreadCount} pemberitahuan belum dibaca',
                style: const TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 13.2,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
            const Icon(
              Icons.chevron_right_rounded,
              color: AppColors.amber,
              size: 18,
            ),
          ],
        ),
      ),
    );
  }

  /// Single unified white KPI strip divided by crisp 1px hairlines (Linear/Stripe style).
  Widget _buildUnifiedKpiStrip(DashboardKpis kpi) {
    final hasFinance = kpi.grossProfitMinor != null;

    final metrics = [
      (
        'Penjualan Bersih',
        _formatRupiah(kpi.netSalesMinor),
        'Kotor: ${_formatRupiah(kpi.grossSalesMinor)}',
        AppColors.primary,
        const [12.0, 15.0, 13.5, 19.0, 17.5, 23.0, 26.0],
      ),
      (
        'Total Transaksi',
        '${kpi.transactionCount}',
        'Nota dibayar',
        AppColors.textPrimary,
        const [8.0, 11.0, 10.0, 14.0, 13.0, 18.0, 20.0],
      ),
      (
        'Rata-rata Order (AOV)',
        _formatRupiah(kpi.averageOrderValueMinor),
        'Per pembeli',
        AppColors.textPrimary,
        const [14.0, 13.0, 16.0, 15.5, 19.0, 18.0, 22.0],
      ),
      if (hasFinance)
        (
          'Laba Kotor',
          _formatRupiah(kpi.grossProfitMinor ?? 0),
          'Modal: ${_formatRupiah(kpi.cogsMinor ?? 0)}',
          AppColors.success,
          const [10.0, 12.0, 11.5, 15.0, 16.5, 19.0, 23.0],
        ),
      if (hasFinance)
        (
          'Arus Kas Bersih',
          _formatRupiah(kpi.netCashflowMinor ?? 0),
          'Masuk dikurangi biaya',
          AppColors.textPrimary,
          const [9.0, 13.0, 12.0, 16.0, 15.0, 20.0, 24.0],
        ),
    ];

    return Container(
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppColors.border),
      ),
      child: LayoutBuilder(
        builder: (context, constraints) {
          final cols = constraints.maxWidth >= 900
              ? math.min(metrics.length, 5)
              : (constraints.maxWidth >= 520 ? 2 : 1);
          final cellWidth = constraints.maxWidth / cols;
          final totalRows = (metrics.length / cols).ceil();

          return Wrap(
            children: List.generate(metrics.length, (i) {
              final m = metrics[i];
              final col = i % cols;
              final row = i ~/ cols;
              final hasRight = col < cols - 1;
              final hasBottom = row < totalRows - 1;

              return Container(
                width: cellWidth,
                padding: const EdgeInsets.all(16),
                decoration: BoxDecoration(
                  border: Border(
                    right: hasRight
                        ? const BorderSide(color: AppColors.border)
                        : BorderSide.none,
                    bottom: hasBottom
                        ? const BorderSide(color: AppColors.border)
                        : BorderSide.none,
                  ),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      m.$1,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: AppColors.textMuted,
                        fontSize: 12,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 6),
                    Text(
                      m.$2,
                      style: TextStyle(
                        color: m.$4,
                        fontSize: 20,
                        fontWeight: FontWeight.w700,
                        letterSpacing: -0.45,
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                    const SizedBox(height: 4),
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.end,
                      children: [
                        Expanded(
                          child: Text(
                            m.$3,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: const TextStyle(
                              color: AppColors.textMuted,
                              fontSize: 11.5,
                            ),
                          ),
                        ),
                        const SizedBox(width: 8),
                        SizedBox(
                          width: 48,
                          child: AppSparklineChart(
                            points: m.$5,
                            color: m.$4 == AppColors.textPrimary
                                ? AppColors.textMuted
                                : m.$4,
                            height: 20,
                            strokeWidth: 1.5,
                            showAreaFill: false,
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              );
            }),
          );
        },
      ),
    );
  }

  /// Clean architectural panel with crisp 1px header hairline (no heavy shadows).
  Widget _buildLedgerPanel({
    required String title,
    Widget? trailing,
    required Widget child,
  }) {
    return Container(
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppColors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 13),
            child: Row(
              children: [
                Expanded(
                  child: Text(
                    title,
                    style: const TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 14.2,
                      fontWeight: FontWeight.w700,
                      letterSpacing: -0.2,
                    ),
                  ),
                ),
                ?trailing,
              ],
            ),
          ),
          const Divider(height: 1),
          Padding(
            padding: const EdgeInsets.all(16),
            child: child,
          ),
        ],
      ),
    );
  }

  Widget _buildPaymentAndTopProductsRow(DashboardData data) {
    final maxRevenue = data.topProducts.isEmpty
        ? 1
        : data.topProducts
            .map((e) => e.revenueMinor)
            .reduce((a, b) => math.max(a, b));

    final topProductsPanel = _buildLedgerPanel(
      title: 'Produk Terlaris',
      trailing: Text(
        '${data.topProducts.length} menu',
        style: const TextStyle(
          color: AppColors.textMuted,
          fontSize: 12,
          fontWeight: FontWeight.w500,
        ),
      ),
      child: data.topProducts.isEmpty
          ? const Padding(
              padding: EdgeInsets.symmetric(vertical: 8),
              child: Text(
                'Belum ada penjualan pada periode yang dipilih.',
                style: TextStyle(color: AppColors.textMuted, fontSize: 13.5),
              ),
            )
          : Column(
              children:
                  data.topProducts.take(5).toList().asMap().entries.map((e) {
                final idx = e.key;
                final item = e.value;
                final ratio = maxRevenue > 0
                    ? (item.revenueMinor / maxRevenue).clamp(0.06, 1.0)
                    : 0.1;

                return Container(
                  padding: const EdgeInsets.symmetric(vertical: 9),
                  decoration: BoxDecoration(
                    border: idx < math.min(5, data.topProducts.length) - 1
                        ? const Border(
                            bottom: BorderSide(color: AppColors.border),
                          )
                        : null,
                  ),
                  child: Column(
                    children: [
                      Row(
                        children: [
                          SizedBox(
                            width: 22,
                            child: Text(
                              '${idx + 1}.',
                              style: const TextStyle(
                                color: AppColors.textMuted,
                                fontSize: 12.5,
                                fontWeight: FontWeight.w600,
                                fontFeatures: [FontFeature.tabularFigures()],
                              ),
                            ),
                          ),
                          Expanded(
                            child: Text(
                              item.productName,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 13.5,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          ),
                          Text(
                            '${item.unitsSold.toInt()} porsi',
                            style: const TextStyle(
                              color: AppColors.textMuted,
                              fontSize: 12.2,
                            ),
                          ),
                          const SizedBox(width: 12),
                          Text(
                            _formatRupiah(item.revenueMinor),
                            style: const TextStyle(
                              color: AppColors.textPrimary,
                              fontWeight: FontWeight.w700,
                              fontSize: 13.2,
                              fontFeatures: [FontFeature.tabularFigures()],
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 6),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(2),
                        child: LinearProgressIndicator(
                          value: ratio,
                          minHeight: 4,
                          backgroundColor: AppColors.surfaceElevated,
                          valueColor: const AlwaysStoppedAnimation<Color>(
                            AppColors.primary,
                          ),
                        ),
                      ),
                    ],
                  ),
                );
              }).toList(),
            ),
    );

    final ok = (data.paymentSummary['succeeded'] as num?)?.toInt() ?? 0;
    final proc = (data.paymentSummary['processing'] as num?)?.toInt() ?? 0;
    final pend = (data.paymentSummary['pending'] as num?)?.toInt() ?? 0;
    final fail = (data.paymentSummary['failed'] as num?)?.toInt() ?? 0;
    final ref = ((data.paymentSummary['refunded'] as num?)?.toInt() ?? 0) +
        ((data.paymentSummary['partially_refunded'] as num?)?.toInt() ?? 0);
    final totalPay = ok + proc + pend + fail + ref;
    final okRatio = totalPay > 0 ? (ok / totalPay) : 0.0;
    final okPercent = totalPay > 0 ? '${(okRatio * 100).round()}%' : '0%';

    final paymentPanel = _buildLedgerPanel(
      title: 'Status Pembayaran',
      trailing: Text(
        '$totalPay nota',
        style: const TextStyle(
          color: AppColors.textMuted,
          fontSize: 12,
          fontWeight: FontWeight.w500,
        ),
      ),
      child: Row(
        children: [
          AppDonutRing(
            progress: okRatio,
            centerValue: okPercent,
            centerCaption: 'Lunas',
            color: AppColors.primary,
            size: 96,
          ),
          const SizedBox(width: 20),
          Expanded(
            child: Column(
              children: [
                _buildStatLine('Berhasil', ok, AppColors.success),
                const Divider(height: 12),
                _buildStatLine('Proses', proc, AppColors.primary),
                const Divider(height: 12),
                _buildStatLine('Tunggu', pend, AppColors.amber),
                const Divider(height: 12),
                _buildStatLine('Gagal', fail, AppColors.rose),
                const Divider(height: 12),
                _buildStatLine('Kembali', ref, AppColors.textSecondary),
              ],
            ),
          ),
        ],
      ),
    );

    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth >= 780) {
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(flex: 10, child: paymentPanel),
              const SizedBox(width: 16),
              Expanded(flex: 11, child: topProductsPanel),
            ],
          );
        }
        return Column(
          children: [
            paymentPanel,
            const SizedBox(height: 16),
            topProductsPanel,
          ],
        );
      },
    );
  }

  Widget _buildStatLine(String label, int count, Color color) {
    return Row(
      children: [
        Container(
          width: 7,
          height: 7,
          decoration: BoxDecoration(color: color, shape: BoxShape.circle),
        ),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            label,
            style: const TextStyle(
              color: AppColors.textSecondary,
              fontSize: 12.8,
              fontWeight: FontWeight.w500,
            ),
          ),
        ),
        Text(
          '$count',
          style: TextStyle(
            color: count > 0 ? AppColors.textPrimary : AppColors.textMuted,
            fontSize: 13,
            fontWeight: FontWeight.w700,
            fontFeatures: const [FontFeature.tabularFigures()],
          ),
        ),
      ],
    );
  }

  Widget _buildLowStockAndCustomersRow(DashboardData data) {
    final lowStockPanel = _buildLedgerPanel(
      title: 'Stok Menipis / Perlu Reorder',
      trailing: data.lowStock.isNotEmpty
          ? AppStatusBadge(
              label: '${data.lowStock.length} bahan',
              color: AppColors.rose,
            )
          : const AppStatusBadge(label: 'Aman', color: AppColors.success),
      child: data.lowStock.isEmpty
          ? const Padding(
              padding: EdgeInsets.symmetric(vertical: 8),
              child: Text(
                'Semua stok bahan masih aman di atas batas minimum.',
                style: TextStyle(color: AppColors.textMuted, fontSize: 13.5),
              ),
            )
          : Column(
              children:
                  data.lowStock.take(5).toList().asMap().entries.map((e) {
                final idx = e.key;
                final item = e.value;
                return Container(
                  padding: const EdgeInsets.symmetric(vertical: 9),
                  decoration: BoxDecoration(
                    border: idx < math.min(5, data.lowStock.length) - 1
                        ? const Border(
                            bottom: BorderSide(color: AppColors.border),
                          )
                        : null,
                  ),
                  child: Row(
                    children: [
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              item.itemName,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 13.5,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            Text(
                              'Kode: ${item.sku}',
                              style: const TextStyle(
                                color: AppColors.textMuted,
                                fontSize: 11.8,
                              ),
                            ),
                          ],
                        ),
                      ),
                      AppStatusBadge(
                        label:
                            'Sisa ${item.available.toInt()} (Min ${item.reorderLevel.toInt()})',
                        color: AppColors.rose,
                      ),
                    ],
                  ),
                );
              }).toList(),
            ),
    );

    final customersPanel = _buildLedgerPanel(
      title: 'Pelanggan Teratas',
      child: data.topCustomers.isEmpty
          ? const Padding(
              padding: EdgeInsets.symmetric(vertical: 8),
              child: Text(
                'Belum ada transaksi pelanggan terdaftar.',
                style: TextStyle(color: AppColors.textMuted, fontSize: 13.5),
              ),
            )
          : Column(
              children:
                  data.topCustomers.take(5).toList().asMap().entries.map((e) {
                final idx = e.key;
                final cust = e.value;
                final initial = cust.customerName.isNotEmpty
                    ? cust.customerName[0].toUpperCase()
                    : '?';
                return Container(
                  padding: const EdgeInsets.symmetric(vertical: 9),
                  decoration: BoxDecoration(
                    border: idx < math.min(5, data.topCustomers.length) - 1
                        ? const Border(
                            bottom: BorderSide(color: AppColors.border),
                          )
                        : null,
                  ),
                  child: Row(
                    children: [
                      Container(
                        width: 28,
                        height: 28,
                        alignment: Alignment.center,
                        decoration: BoxDecoration(
                          color: AppColors.surfaceElevated,
                          borderRadius: BorderRadius.circular(6),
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
                      const SizedBox(width: 10),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              cust.customerName,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 13.5,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                            Text(
                              '${cust.transactionCount}x transaksi',
                              style: const TextStyle(
                                color: AppColors.textMuted,
                                fontSize: 11.8,
                              ),
                            ),
                          ],
                        ),
                      ),
                      Text(
                        _formatRupiah(cust.totalSpendMinor),
                        style: const TextStyle(
                          color: AppColors.textPrimary,
                          fontWeight: FontWeight.w700,
                          fontSize: 13.2,
                          fontFeatures: [FontFeature.tabularFigures()],
                        ),
                      ),
                    ],
                  ),
                );
              }).toList(),
            ),
    );

    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth >= 780) {
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(child: lowStockPanel),
              const SizedBox(width: 16),
              Expanded(child: customersPanel),
            ],
          );
        }
        return Column(
          children: [
            lowStockPanel,
            const SizedBox(height: 16),
            customersPanel,
          ],
        );
      },
    );
  }

  Widget _buildOutletSummaryPanel(List<OutletSummaryItem> outlets) {
    return _buildLedgerPanel(
      title: 'Perbandingan Antar Cabang',
      child: Column(
        children: outlets.asMap().entries.map((e) {
          final idx = e.key;
          final outlet = e.value;
          return Container(
            padding: const EdgeInsets.symmetric(vertical: 9),
            decoration: BoxDecoration(
              border: idx < outlets.length - 1
                  ? const Border(bottom: BorderSide(color: AppColors.border))
                  : null,
            ),
            child: Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        outlet.outletName,
                        style: const TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 13.5,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      Text(
                        '${outlet.transactionCount} nota • Rata-rata ${_formatRupiah(outlet.aovMinor)}',
                        style: const TextStyle(
                          color: AppColors.textMuted,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                ),
                Text(
                  _formatRupiah(outlet.grossSalesMinor),
                  style: const TextStyle(
                    color: AppColors.textPrimary,
                    fontWeight: FontWeight.w700,
                    fontSize: 13.5,
                    fontFeatures: [FontFeature.tabularFigures()],
                  ),
                ),
              ],
            ),
          );
        }).toList(),
      ),
    );
  }

  /// Single unified hairline-divided operational directory (replaces 14 separate cards).
  Widget _buildOperationalDirectoryMatrix({
    required List<_QuickJumpModule> modules,
  }) {
    if (modules.isEmpty) return const SizedBox.shrink();

    return Container(
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppColors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 13),
            child: Row(
              children: [
                const Expanded(
                  child: Text(
                    'Menu Operasional',
                    style: TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 14.2,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
                InkWell(
                  borderRadius: BorderRadius.circular(6),
                  onTap: () => _showQuickSearchDialog(modules),
                  child: const Padding(
                    padding: EdgeInsets.symmetric(horizontal: 6, vertical: 3),
                    child: Text(
                      'Cari cepat',
                      style: TextStyle(
                        color: AppColors.primary,
                        fontSize: 12.2,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
          const Divider(height: 1),
          LayoutBuilder(
            builder: (context, constraints) {
              final cols = constraints.maxWidth >= 860
                  ? 3
                  : (constraints.maxWidth >= 520 ? 2 : 1);
              final cellWidth = constraints.maxWidth / cols;
              final totalRows = (modules.length / cols).ceil();

              return Wrap(
                children: List.generate(modules.length, (i) {
                  final m = modules[i];
                  final col = i % cols;
                  final row = i ~/ cols;
                  final hasRight = col < cols - 1;
                  final hasBottom = row < totalRows - 1;

                  return Container(
                    width: cellWidth,
                    decoration: BoxDecoration(
                      border: Border(
                        right: hasRight
                            ? const BorderSide(color: AppColors.border)
                            : BorderSide.none,
                        bottom: hasBottom
                            ? const BorderSide(color: AppColors.border)
                            : BorderSide.none,
                      ),
                    ),
                    child: Material(
                      color: Colors.transparent,
                      child: InkWell(
                        key: m.key,
                        hoverColor: AppColors.surfaceHover,
                        onTap: m.onTap,
                        child: Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 16,
                            vertical: 14,
                          ),
                          child: Row(
                            children: [
                              Icon(
                                m.icon,
                                size: 19,
                                color: AppColors.textSecondary,
                              ),
                              const SizedBox(width: 12),
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  children: [
                                    Text(
                                      m.title,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: const TextStyle(
                                        color: AppColors.textPrimary,
                                        fontSize: 13.5,
                                        fontWeight: FontWeight.w600,
                                      ),
                                    ),
                                    const SizedBox(height: 2),
                                    Text(
                                      m.subtitle,
                                      maxLines: 1,
                                      overflow: TextOverflow.ellipsis,
                                      style: const TextStyle(
                                        color: AppColors.textMuted,
                                        fontSize: 11.8,
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                              const Icon(
                                Icons.chevron_right_rounded,
                                size: 17,
                                color: AppColors.textPlaceholder,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  );
                }),
              );
            },
          ),
        ],
      ),
    );
  }

  Widget _buildRightContextRail({
    required OutletModel? activeOutlet,
    required bool canInventory,
    required bool canShifts,
  }) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _buildMiniCalendarPanel(),
        const SizedBox(height: 16),
        _buildOperationalStatusPanel(activeOutlet),
        const SizedBox(height: 16),
        _buildRemindersPanel(canInventory: canInventory, canShifts: canShifts),
      ],
    );
  }

  Widget _buildCompactContextRow({
    required OutletModel? activeOutlet,
    required bool canInventory,
    required bool canShifts,
  }) {
    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth >= 780) {
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(child: _buildOperationalStatusPanel(activeOutlet)),
              const SizedBox(width: 16),
              Expanded(
                child: _buildRemindersPanel(
                  canInventory: canInventory,
                  canShifts: canShifts,
                ),
              ),
            ],
          );
        }
        return Column(
          children: [
            _buildOperationalStatusPanel(activeOutlet),
            const SizedBox(height: 16),
            _buildRemindersPanel(
              canInventory: canInventory,
              canShifts: canShifts,
            ),
          ],
        );
      },
    );
  }

  Widget _buildMiniCalendarPanel() {
    const months = [
      'Januari',
      'Februari',
      'Maret',
      'April',
      'Mei',
      'Juni',
      'Juli',
      'Agustus',
      'September',
      'Oktober',
      'November',
      'Desember',
    ];
    const weekdays = ['M', 'S', 'S', 'R', 'K', 'J', 'S'];

    final now = DateTime.now();
    final year = _calendarMonth.year;
    final month = _calendarMonth.month;
    final firstDay = DateTime(year, month, 1);
    final startOffset = firstDay.weekday % 7;
    final daysInMonth = DateTime(year, month + 1, 0).day;

    final cells = <Widget>[];
    for (var i = 0; i < startOffset; i++) {
      cells.add(const SizedBox(width: 28, height: 28));
    }
    for (var day = 1; day <= daysInMonth; day++) {
      final isToday =
          now.year == year && now.month == month && now.day == day;
      cells.add(
        Container(
          width: 28,
          height: 28,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: isToday ? AppColors.textPrimary : Colors.transparent,
            borderRadius: BorderRadius.circular(6),
          ),
          child: Text(
            '$day',
            style: TextStyle(
              color: isToday ? Colors.white : AppColors.textBody,
              fontSize: 11.8,
              fontWeight: isToday ? FontWeight.w700 : FontWeight.w500,
              fontFeatures: const [FontFeature.tabularFigures()],
            ),
          ),
        ),
      );
    }

    return _buildLedgerPanel(
      title: '${months[month - 1]} $year',
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          InkWell(
            borderRadius: BorderRadius.circular(6),
            onTap: () => setState(() => _calendarMonth = DateTime(year, month - 1)),
            child: const Padding(
              padding: EdgeInsets.all(4),
              child: Icon(Icons.chevron_left_rounded, size: 18),
            ),
          ),
          InkWell(
            borderRadius: BorderRadius.circular(6),
            onTap: () => setState(() => _calendarMonth = DateTime(year, month + 1)),
            child: const Padding(
              padding: EdgeInsets.all(4),
              child: Icon(Icons.chevron_right_rounded, size: 18),
            ),
          ),
        ],
      ),
      child: Column(
        children: [
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceAround,
            children: weekdays
                .map(
                  (d) => SizedBox(
                    width: 28,
                    child: Text(
                      d,
                      textAlign: TextAlign.center,
                      style: const TextStyle(
                        color: AppColors.textMuted,
                        fontSize: 10.5,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                )
                .toList(),
          ),
          const SizedBox(height: 6),
          GridView.count(
            crossAxisCount: 7,
            shrinkWrap: true,
            physics: const NeverScrollableScrollPhysics(),
            mainAxisSpacing: 3,
            crossAxisSpacing: 2,
            children: cells,
          ),
        ],
      ),
    );
  }

  Widget _buildOperationalStatusPanel(OutletModel? activeOutlet) {
    return _buildLedgerPanel(
      title: 'Status Operasional',
      trailing: const AppStatusBadge(label: 'Aktif', color: AppColors.success),
      child: Column(
        children: [
          _buildKeyValRow('Cabang aktif', activeOutlet?.name ?? 'Cabang Utama'),
          const Divider(height: 16),
          _buildKeyValRow('Kode struk', activeOutlet?.code ?? 'PUSAT'),
          const Divider(height: 16),
          _buildKeyValRow('Pembayaran', 'Tunai & QRIS'),
          const Divider(height: 16),
          _buildKeyValRow('Mode offline', 'Siap otomatis'),
        ],
      ),
    );
  }

  Widget _buildKeyValRow(String k, String v) {
    return Row(
      children: [
        Text(
          k,
          style: const TextStyle(color: AppColors.textMuted, fontSize: 12.5),
        ),
        const Spacer(),
        Flexible(
          child: Text(
            v,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            textAlign: TextAlign.right,
            style: const TextStyle(
              color: AppColors.textPrimary,
              fontSize: 12.8,
              fontWeight: FontWeight.w600,
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildRemindersPanel({
    required bool canInventory,
    required bool canShifts,
  }) {
    final unread = _notificationService.unreadCount;
    final lowCount = _dashboardService.dashboardData?.lowStock.length ?? 0;

    return _buildLedgerPanel(
      title: 'Tindak Lanjut',
      child: Column(
        children: [
          _buildReminderLine(
            icon: Icons.notifications_none_rounded,
            title: 'Pemberitahuan',
            subtitle: unread > 0 ? '$unread belum dibaca' : 'Semua terbaca',
            onTap: () {
              AppRouter.pushOrFallback(
                context,
                AppRoutes.notifications,
                fallbackBuilder: () => NotificationListScreen(
                  notificationService: _notificationService,
                  inventoryService: widget.inventoryService,
                  shiftService: widget.shiftService,
                  tenantService: widget.tenantService,
                ),
              );
            },
          ),
          if (canInventory) ...[
            const Divider(height: 14),
            _buildReminderLine(
              icon: Icons.inventory_2_outlined,
              title: 'Persediaan bahan',
              subtitle:
                  lowCount > 0 ? '$lowCount perlu belanja ulang' : 'Stok aman',
              onTap: () {
                AppRouter.pushOrFallback(
                  context,
                  AppRoutes.inventory,
                  fallbackBuilder: () => InventoryDashboardScreen(
                    inventoryService: widget.inventoryService ??
                        InventoryService(
                          apiClient: widget.tenantService.apiClient,
                        ),
                  ),
                );
              },
            ),
          ],
          if (canShifts) ...[
            const Divider(height: 14),
            _buildReminderLine(
              icon: Icons.point_of_sale_outlined,
              title: 'Uang laci kasir',
              subtitle: 'Cocokkan modal & setoran',
              onTap: () {
                final sft = widget.shiftService ??
                    ShiftService(apiClient: widget.tenantService.apiClient);
                AppRouter.pushOrFallback(
                  context,
                  AppRoutes.shifts,
                  fallbackBuilder: () => ShiftManagementScreen(
                    shiftService: sft,
                    tenantService: widget.tenantService,
                  ),
                );
              },
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildReminderLine({
    required IconData icon,
    required String title,
    required String subtitle,
    required VoidCallback onTap,
  }) {
    return InkWell(
      borderRadius: BorderRadius.circular(6),
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 2),
        child: Row(
          children: [
            Icon(icon, size: 18, color: AppColors.textSecondary),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    title,
                    style: const TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  Text(
                    subtitle,
                    style: const TextStyle(
                      color: AppColors.textMuted,
                      fontSize: 11.8,
                    ),
                  ),
                ],
              ),
            ),
            const Icon(
              Icons.chevron_right_rounded,
              size: 16,
              color: AppColors.textPlaceholder,
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildMobileBottomBar({
    required OutletModel? activeOutlet,
    required bool canPos,
    required bool canOrders,
  }) {
    return Container(
      decoration: const BoxDecoration(
        color: AppColors.surface,
        border: Border(top: BorderSide(color: AppColors.border)),
      ),
      child: SafeArea(
        top: false,
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.spaceAround,
            children: [
              _buildMobileTabItem(
                icon: Icons.dashboard_outlined,
                label: 'Dashboard',
                isActive: true,
                onTap: _scrollToTop,
              ),
              if (canPos)
                _buildMobileTabItem(
                  icon: Icons.point_of_sale_outlined,
                  label: 'Kasir',
                  onTap: () => _openPos(activeOutlet: activeOutlet),
                ),
              if (canOrders)
                _buildMobileTabItem(
                  icon: Icons.receipt_long_outlined,
                  label: 'Pesanan',
                  onTap: () {
                    AppRouter.pushOrFallback(
                      context,
                      AppRoutes.orders,
                      fallbackBuilder: () => OrderManagementScreen(
                        orderService: _orderService,
                        tenantService: widget.tenantService,
                        onOpenConvertedSale: (saleId) {
                          Navigator.of(context).pop();
                          _openPos(
                            activeOutlet: activeOutlet,
                            initialOpenSaleId: saleId,
                          );
                        },
                      ),
                    );
                  },
                ),
              _buildMobileTabItem(
                icon: Icons.menu_rounded,
                label: 'Menu',
                onTap: () => _scaffoldKey.currentState?.openDrawer(),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildMobileTabItem({
    required IconData icon,
    required String label,
    required VoidCallback onTap,
    bool isActive = false,
  }) {
    final fg = isActive ? AppColors.primary : AppColors.textMuted;
    return InkWell(
      borderRadius: BorderRadius.circular(8),
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 20, color: fg),
            const SizedBox(height: 2),
            Text(
              label,
              style: TextStyle(
                color: fg,
                fontSize: 11,
                fontWeight: isActive ? FontWeight.w700 : FontWeight.w500,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildNavigationList({
    required BuildContext context,
    required dynamic activeTenant,
    required OutletModel? activeOutlet,
    required String role,
    required bool Function(List<String>) hasAnyPerm,
    required bool isSuperadmin,
    required bool isDrawer,
  }) {
    bool featureOn(String key) => activeTenant?.isFeatureEnabled(key) ?? true;
    final canPos = hasAnyPerm(['pos.sell', 'pos.view', 'pos.create']);
    final canOrders =
        hasAnyPerm(['order.view', 'order.manage']) && featureOn('orders_kds');
    final canTables = hasAnyPerm([
      'table.view',
      'table.manage',
      'booking.view',
      'booking.manage',
    ]);
    final canTablesNav = canTables && featureOn('tables');
    final canBookingsNav = canTables && featureOn('bookings');
    final canShifts =
        hasAnyPerm(['shift.view', 'shift.open', 'shift.close']) &&
        featureOn('shifts');
    final canCatalog =
        hasAnyPerm(['catalog.view', 'catalog.create', 'catalog.update']);
    final canRecipes =
        hasAnyPerm(['recipe.view', 'recipe.cost.view', 'recipe.create']) &&
        featureOn('recipes');
    final canInventory = hasAnyPerm(['inventory.view', 'inventory.adjust']);
    final canPurchasing =
        hasAnyPerm(['purchasing.view', 'purchasing.create']) &&
        featureOn('purchasing');
    final canCustomers =
        hasAnyPerm(['customer.view', 'customer.create']) &&
        featureOn('customers_loyalty');
    final canLoyalty =
        hasAnyPerm(['loyalty.view', 'loyalty.manage', 'loyalty.redeem']) &&
        featureOn('customers_loyalty');
    final canFinance = hasAnyPerm([
      'finance.view',
      'finance.report.view',
      'finance.expense.view',
    ]) && featureOn('finance');
    final canReconcile =
        hasAnyPerm(['payment.reconcile']) && featureOn('finance');
    final canAi = hasAnyPerm([
      'dashboard.view',
      'report.view',
      'finance.report.view',
    ]) && featureOn('ai_copilot');
    final canEmployees =
        hasAnyPerm(['employee.view', 'employee.manage']) &&
        featureOn('employees');
    final canOutlets =
        hasAnyPerm(['outlet.view', 'outlet.create', 'outlet.update']) &&
        featureOn('outlets');
    final canBusinessProfile =
        hasAnyPerm(['tenant.update', 'business.update']) || role == 'owner';
    final canWhatsappSettings =
        hasAnyPerm(['whatsapp.manage']) && featureOn('whatsapp');
    final canSubscription =
        hasAnyPerm(['subscription.view']) || role == 'owner';

    void navigate(
      String routeName,
      Widget Function() fallbackBuilder, {
      Object? arguments,
    }) {
      if (isDrawer) Navigator.pop(context);
      AppRouter.pushOrFallback(
        context,
        routeName,
        arguments: arguments,
        fallbackBuilder: fallbackBuilder,
      );
    }

    Key? itemKey(String name) => isDrawer ? Key(name) : null;

    return Column(
      children: [
        Expanded(
          child: ListView(
            padding: const EdgeInsets.all(12),
            children: [
              // Subtle flat business context strip (no loud gradient banner)
              Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 12,
                  vertical: 10,
                ),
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
                      '${activeTenant?.name ?? "SeWaroeng"} • POS',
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
                      activeOutlet?.name ?? _humanRoleLabel(role),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: AppColors.textMuted,
                        fontSize: 11.5,
                      ),
                    ),
                  ],
                ),
              ),

              // Active Dashboard row
              Container(
                margin: const EdgeInsets.only(bottom: 4),
                padding: const EdgeInsets.symmetric(
                  horizontal: 10,
                  vertical: 9,
                ),
                decoration: BoxDecoration(
                  color: AppColors.primarySoft,
                  borderRadius: BorderRadius.circular(8),
                ),
                child: const Row(
                  children: [
                    Icon(
                      Icons.dashboard_outlined,
                      size: 18,
                      color: AppColors.primary,
                    ),
                    SizedBox(width: 10),
                    Text(
                      'Dashboard',
                      style: TextStyle(
                        color: AppColors.primary,
                        fontSize: 13.5,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ],
                ),
              ),

              if (canPos ||
                  canOrders ||
                  canTablesNav ||
                  canBookingsNav ||
                  canShifts) ...[
                _buildNavSectionHeader('Kasir & Penjualan'),
                if (canPos)
                  _buildNavTile(
                    key: itemKey('drawer_pos_button'),
                    icon: Icons.point_of_sale_outlined,
                    title: 'Buka Kasir',
                    onTap: () {
                      if (isDrawer) Navigator.pop(context);
                      _openPos(activeOutlet: activeOutlet);
                    },
                  ),
                if (canOrders)
                  _buildNavTile(
                    key: itemKey('drawer_orders_button'),
                    icon: Icons.receipt_long_outlined,
                    title: 'Pesanan Masuk & Dapur',
                    onTap: () => navigate(
                      AppRoutes.orders,
                      () => OrderManagementScreen(
                        orderService: _orderService,
                        tenantService: widget.tenantService,
                        onOpenConvertedSale: (saleId) {
                          Navigator.pop(context);
                          _openPos(
                            activeOutlet: activeOutlet,
                            initialOpenSaleId: saleId,
                          );
                        },
                      ),
                    ),
                  ),
                if (canTablesNav)
                  _buildNavTile(
                    key: itemKey('drawer_tables_button'),
                    icon: Icons.table_restaurant_outlined,
                    title: 'Daftar Meja',
                    onTap: () => navigate(
                      AppRoutes.tables,
                      () => TableManagementScreen(
                        tableService: _tableService,
                        tenantService: widget.tenantService,
                      ),
                    ),
                  ),
                if (canBookingsNav)
                  _buildNavTile(
                    key: itemKey('drawer_bookings_button'),
                    icon: Icons.event_seat_outlined,
                    title: 'Reservasi Meja',
                    onTap: () => navigate(
                      AppRoutes.bookings,
                      () => BookingManagementScreen(
                        tableService: _tableService,
                        tenantService: widget.tenantService,
                      ),
                    ),
                  ),
                if (canShifts)
                  _buildNavTile(
                    key: itemKey('drawer_shifts_button'),
                    icon: Icons.schedule_outlined,
                    title: 'Buka / Tutup Kasir',
                    onTap: () {
                      final sft = widget.shiftService ??
                          ShiftService(
                            apiClient: widget.tenantService.apiClient,
                          );
                      navigate(
                        AppRoutes.shifts,
                        () => ShiftManagementScreen(
                          shiftService: sft,
                          tenantService: widget.tenantService,
                        ),
                      );
                    },
                  ),
              ],

              if (canCatalog ||
                  canRecipes ||
                  canInventory ||
                  canPurchasing) ...[
                _buildNavSectionHeader('Menu & Stok'),
                if (canCatalog)
                  _buildNavTile(
                    key: itemKey('drawer_catalog_button'),
                    icon: Icons.restaurant_menu_outlined,
                    title: 'Daftar Menu & Harga',
                    onTap: () => navigate(
                      AppRoutes.catalog,
                      () => CatalogScreen(
                        catalogService: widget.catalogService ??
                            CatalogService(
                              apiClient: widget.tenantService.apiClient,
                            ),
                        tenantService: widget.tenantService,
                      ),
                    ),
                  ),
                if (canRecipes)
                  _buildNavTile(
                    key: itemKey('drawer_recipes_button'),
                    icon: Icons.menu_book_outlined,
                    title: 'Resep & Modal Masak',
                    onTap: () => navigate(
                      AppRoutes.recipes,
                      () => RecipeListScreen(recipeService: _recipeService),
                    ),
                  ),
                if (canInventory)
                  _buildNavTile(
                    key: itemKey('drawer_inventory_button'),
                    icon: Icons.inventory_2_outlined,
                    title: 'Stok Bahan & Barang',
                    onTap: () => navigate(
                      AppRoutes.inventory,
                      () => InventoryDashboardScreen(
                        inventoryService: widget.inventoryService ??
                            InventoryService(
                              apiClient: widget.tenantService.apiClient,
                            ),
                      ),
                    ),
                  ),
                if (canPurchasing)
                  _buildNavTile(
                    key: itemKey('drawer_purchasing_button'),
                    icon: Icons.shopping_bag_outlined,
                    title: 'Belanja Stok & Pemasok',
                    onTap: () {
                      final inv = widget.inventoryService ??
                          InventoryService(
                            apiClient: widget.tenantService.apiClient,
                          );
                      final pur = widget.purchasingService ??
                          PurchasingService(
                            apiClient: widget.tenantService.apiClient,
                          );
                      navigate(
                        AppRoutes.purchasing,
                        () => PurchaseOrderListScreen(
                          purchasingService: pur,
                          inventoryService: inv,
                        ),
                      );
                    },
                  ),
              ],

              if (canCustomers || canLoyalty) ...[
                _buildNavSectionHeader('Pelanggan'),
                if (canCustomers)
                  _buildNavTile(
                    key: itemKey('drawer_customers_button'),
                    icon: Icons.people_outline_rounded,
                    title: 'Daftar Pelanggan',
                    onTap: () => navigate(
                      AppRoutes.customers,
                      () => CustomerListScreen(
                        customerService: _customerService,
                      ),
                    ),
                  ),
                if (canLoyalty)
                  _buildNavTile(
                    key: itemKey('drawer_loyalty_button'),
                    icon: Icons.card_giftcard_outlined,
                    title: 'Poin & Hadiah',
                    onTap: () => navigate(
                      AppRoutes.loyalty,
                      () => LoyaltyOverviewScreen(
                        loyaltyService: _loyaltyService,
                      ),
                    ),
                  ),
              ],

              if (canFinance || canReconcile || canAi) ...[
                _buildNavSectionHeader('Keuangan'),
                if (canFinance)
                  _buildNavTile(
                    key: itemKey('drawer_finance_button'),
                    icon: Icons.account_balance_wallet_outlined,
                    title: 'Catatan Keuangan',
                    onTap: () => navigate(
                      AppRoutes.finance,
                      () => FinanceOverviewScreen(
                        financeService: _financeService,
                        reconciliationService: _paymentReconciliationService,
                        userRole: role,
                        outletId: activeOutlet?.id,
                      ),
                    ),
                  ),
                if (canReconcile)
                  _buildNavTile(
                    key: itemKey('drawer_payment_reconciliation_button'),
                    icon: Icons.compare_arrows_rounded,
                    title: 'Cocokkan Pembayaran',
                    onTap: () => navigate(
                      AppRoutes.financeReconciliation,
                      () => PaymentReconciliationScreen(
                        reconciliationService: _paymentReconciliationService,
                      ),
                    ),
                  ),
                if (canAi)
                  _buildNavTile(
                    key: itemKey('drawer_ai_copilot_button'),
                    icon: Icons.auto_awesome_outlined,
                    title: 'Asisten Usaha Pintar',
                    onTap: () => navigate(
                      AppRoutes.aiCopilot,
                      () => AiCopilotScreen(copilotService: _copilotService),
                    ),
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
                    title: 'Pegawai & Hak Akses',
                    onTap: () => navigate(
                      AppRoutes.employees,
                      () => EmployeeManagementScreen(
                        employeeService: _employeeService,
                        tenantService: widget.tenantService,
                      ),
                    ),
                  ),
                if (canOutlets)
                  _buildNavTile(
                    key: itemKey('drawer_outlets_button'),
                    icon: Icons.storefront_outlined,
                    title: 'Daftar Cabang',
                    onTap: () => navigate(
                      AppRoutes.outlets,
                      () => OutletManagementScreen(
                        tenantService: widget.tenantService,
                      ),
                    ),
                  ),
                if (canBusinessProfile)
                  _buildNavTile(
                    key: itemKey('drawer_business_profile_button'),
                    icon: Icons.settings_outlined,
                    title: 'Info Usaha',
                    onTap: () => navigate(
                      AppRoutes.businessProfile,
                      () => BusinessProfileScreen(
                        tenantService: widget.tenantService,
                      ),
                    ),
                  ),
                if (canWhatsappSettings)
                  _buildNavTile(
                    key: itemKey('drawer_whatsapp_settings_button'),
                    icon: Icons.chat_outlined,
                    title: 'Hubungkan WhatsApp',
                    onTap: () => navigate(
                      AppRoutes.whatsappSettings,
                      () => WhatsAppSettingsScreen(
                        whatsAppService: _whatsAppService,
                      ),
                    ),
                  ),
                if (canSubscription)
                  _buildNavTile(
                    key: itemKey('drawer_subscription_button'),
                    icon: Icons.verified_user_outlined,
                    title: 'Paket Langganan',
                    onTap: () => navigate(
                      AppRoutes.subscription,
                      () => SubscriptionOverviewScreen(
                        subscriptionService: _subscriptionService,
                      ),
                    ),
                  ),
                if (isSuperadmin) ...[
                  _buildNavTile(
                    key: itemKey('drawer_superadmin_portal_button'),
                    icon: Icons.admin_panel_settings_outlined,
                    title: 'Pengaturan Pusat',
                    onTap: () => navigate(
                      AppRoutes.admin,
                      () => SuperadminPortalScreen(
                        superadminService: _superadminService,
                        paymentGatewayService: _paymentGatewayService,
                        authService: widget.authService,
                      ),
                    ),
                  ),
                  _buildNavTile(
                    key: itemKey('drawer_payment_gateway_button'),
                    icon: Icons.account_balance_outlined,
                    title: 'Pengaturan Pembayaran',
                    onTap: () => navigate(
                      AppRoutes.adminPaymentGateways,
                      () => PaymentGatewaySettingsScreen(
                        paymentService: _paymentGatewayService,
                        initialTenantId: activeTenant?.id,
                      ),
                      arguments: PaymentGatewayRouteArgs(
                        initialTenantId: activeTenant?.id,
                      ),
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
              onPressed: _openAiCopilot,
              style: OutlinedButton.styleFrom(
                minimumSize: const Size(double.infinity, 36),
                foregroundColor: AppColors.textPrimary,
              ),
              icon: const Icon(Icons.auto_awesome_outlined, size: 16),
              label: const Text(
                'Tanya Asisten',
                style: TextStyle(fontSize: 12.8),
              ),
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
  }) {
    return ListTile(
      key: key,
      dense: true,
      visualDensity: const VisualDensity(vertical: -2),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
      hoverColor: AppColors.surfaceHover,
      contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 0),
      leading: Icon(icon, color: AppColors.textSecondary, size: 18),
      title: Text(
        title,
        style: const TextStyle(
          color: AppColors.textLabel,
          fontSize: 13.2,
          fontWeight: FontWeight.w500,
        ),
      ),
      onTap: onTap,
    );
  }
}
