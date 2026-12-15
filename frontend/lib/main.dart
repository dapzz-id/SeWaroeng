import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/material.dart';
import 'core/ai/ai_copilot_service.dart';
import 'core/api/api_client.dart';
import 'core/auth/auth_service.dart';
import 'core/auth/auth_state.dart';
import 'core/auth/token_storage.dart';
import 'core/catalog/catalog_service.dart';
import 'core/config/app_config.dart';
import 'core/customer/customer_service.dart';
import 'core/dashboard/dashboard_service.dart';
import 'core/database/database.dart';
import 'core/device/device_service.dart';
import 'core/employee/employee_service.dart';
import 'core/finance/finance_service.dart';
import 'core/inventory/inventory_service.dart';
import 'core/loyalty/loyalty_service.dart';
import 'core/notification/notification_service.dart';
import 'core/order/order_service.dart';
import 'core/payment/payment_reconciliation_service.dart';
import 'core/payment/payment_service.dart';
import 'core/platform/superadmin_service.dart';
import 'core/pos/pos_service.dart';
import 'core/purchasing/purchasing_service.dart';
import 'core/recipe/recipe_service.dart';
import 'core/routing/app_router.dart';
import 'core/routing/app_routes.dart';
import 'core/routing/url_strategy.dart';
import 'core/shift/shift_service.dart';
import 'core/subscription/subscription_service.dart';
import 'core/sync/outbox_service.dart';
import 'core/sync/sync_service.dart';
import 'core/table/table_service.dart';
import 'core/tenant/tenant_service.dart';
import 'core/theme/app_motion.dart';
import 'core/theme/app_theme.dart';
import 'core/whatsapp/whatsapp_service.dart';

void main() async {
  WidgetsFlutterBinding.ensureInitialized();
  configureAppUrlStrategy();
  AppConfig.validate();

  final tokenStorage = SecureTokenStorage();
  final deviceService = DeviceService();

  late final AuthService authService;
  final apiClient = ApiClient(
    baseUrl: AppConfig.apiBaseUrl,
    tokenProvider: () => tokenStorage.getToken(),
    onUnauthorized: () => authService.handleUnauthorized(),
  );

  authService = AuthService(
    apiClient: apiClient,
    tokenStorage: tokenStorage,
    deviceService: deviceService,
  );

  final tenantService = TenantService(
    apiClient: apiClient,
    tokenStorage: tokenStorage,
  );

  // Initialize offline local database + transactional outbox + sync engine
  final appDb = AppDatabase();
  final outboxService = OutboxService(appDb);
  final syncService = SyncService(
    db: appDb,
    apiClient: apiClient,
    outboxService: outboxService,
  );

  // Initialize and restore persisted session
  await authService.restoreSession();
  if (authService.state.isAuthenticated) {
    await tenantService.loadBusinesses();
  }

  runApp(
    SeWaroengApp(
      apiClient: apiClient,
      authService: authService,
      tenantService: tenantService,
      syncService: syncService,
    ),
  );
}

class SeWaroengApp extends StatefulWidget {
  final ApiClient apiClient;
  final AuthService authService;
  final TenantService tenantService;
  final SyncService? syncService;
  final String? initialRoute;

  const SeWaroengApp({
    super.key,
    required this.apiClient,
    required this.authService,
    required this.tenantService,
    this.syncService,
    this.initialRoute,
  });

  @override
  State<SeWaroengApp> createState() => _SeWaroengAppState();
}

class _SeWaroengAppState extends State<SeWaroengApp> {
  final GlobalKey<NavigatorState> _navigatorKey = GlobalKey<NavigatorState>();

  late final CatalogService _catalogService;
  late final InventoryService _inventoryService;
  late final PurchasingService _purchasingService;
  late final ShiftService _shiftService;
  late final DashboardService _dashboardService;
  late final NotificationService _notificationService;
  late final EmployeeService _employeeService;
  late final CustomerService _customerService;
  late final TableService _tableService;
  late final OrderService _orderService;
  late final RecipeService _recipeService;
  late final LoyaltyService _loyaltyService;
  late final AiCopilotService _aiCopilotService;
  late final WhatsAppService _whatsappService;
  late final PaymentGatewayService _paymentService;
  late final PaymentReconciliationService _paymentReconciliationService;
  late final PosPaymentService _posPaymentService;
  late final SuperadminService _superadminService;
  late final SubscriptionService _subscriptionService;
  late final PosService _posService;
  late final FinanceService _financeService;
  late final AppRouter _router;

  bool _wasAuthenticated = false;

  @override
  void initState() {
    super.initState();
    final client = widget.apiClient;
    _catalogService = CatalogService(apiClient: client);
    _inventoryService = InventoryService(apiClient: client);
    _purchasingService = PurchasingService(apiClient: client);
    _shiftService = ShiftService(apiClient: client);
    _dashboardService = DashboardService(apiClient: client);
    _notificationService = NotificationService(apiClient: client);
    _employeeService = EmployeeService(apiClient: client);
    _customerService = CustomerService(apiClient: client);
    _tableService = TableService(apiClient: client);
    _orderService = OrderService(apiClient: client);
    _recipeService = RecipeService(apiClient: client);
    _loyaltyService = LoyaltyService(apiClient: client);
    _aiCopilotService = AiCopilotService(apiClient: client);
    _whatsappService = WhatsAppService(apiClient: client);
    _paymentService = PaymentGatewayService(apiClient: client);
    _paymentReconciliationService = PaymentReconciliationService(apiClient: client);
    _posPaymentService = PosPaymentService(apiClient: client);
    _superadminService = SuperadminService(apiClient: client);
    _subscriptionService = SubscriptionService(apiClient: client);
    _posService = PosService(apiClient: client, syncService: widget.syncService);
    _financeService = FinanceService(apiClient: client);

    _router = AppRouter(
      navigatorKey: _navigatorKey,
      authService: widget.authService,
      tenantService: widget.tenantService,
      catalogService: _catalogService,
      inventoryService: _inventoryService,
      purchasingService: _purchasingService,
      shiftService: _shiftService,
      dashboardService: _dashboardService,
      notificationService: _notificationService,
      employeeService: _employeeService,
      customerService: _customerService,
      tableService: _tableService,
      orderService: _orderService,
      recipeService: _recipeService,
      loyaltyService: _loyaltyService,
      aiCopilotService: _aiCopilotService,
      whatsappService: _whatsappService,
      paymentService: _paymentService,
      paymentReconciliationService: _paymentReconciliationService,
      posPaymentService: _posPaymentService,
      superadminService: _superadminService,
      subscriptionService: _subscriptionService,
      posService: _posService,
      financeService: _financeService,
    );

    _wasAuthenticated = widget.authService.state.isAuthenticated;

    widget.authService.addListener(_onAuthChanged);
    widget.tenantService.addListener(_onTenantChanged);
  }

  @override
  void dispose() {
    widget.authService.removeListener(_onAuthChanged);
    widget.tenantService.removeListener(_onTenantChanged);
    super.dispose();
  }

  void _onAuthChanged() {
    if (!mounted) return;
    final status = widget.authService.state.status;
    final isAuthNow = widget.authService.state.isAuthenticated;

    // OWASP A01/A07: On logout or 401 session expiry, wipe the entire protected
    // back-stack immediately so pressing browser Back cannot reveal stale views.
    if (_wasAuthenticated &&
        !isAuthNow &&
        (status == AuthStatus.unauthenticated ||
            status == AuthStatus.sessionExpired)) {
      _navigatorKey.currentState?.pushNamedAndRemoveUntil(
        AppRoutes.login,
        (route) => false,
      );
    }

    _wasAuthenticated = isAuthNow;
    setState(() {});
  }

  void _onTenantChanged() {
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final resolvedInitialRoute = widget.initialRoute ??
        (widget.authService.state.isAuthenticated
            ? _router.resolveAuthenticatedHomeRoute()
            : (kIsWeb ? AppRoutes.landing : AppRoutes.login));

    return MaterialApp(
      title: 'SeWaroeng',
      debugShowCheckedModeBanner: false,
      navigatorKey: _navigatorKey,
      theme: AppTheme.lightTheme,
      scrollBehavior: const AppScrollBehavior(),
      initialRoute: resolvedInitialRoute,
      onGenerateRoute: _router.onGenerateRoute,
      onUnknownRoute: _router.onUnknownRoute,
      builder: (context, child) {
        return AppRouterScope(
          router: _router,
          child: child ?? const SizedBox.shrink(),
        );
      },
    );
  }
}
