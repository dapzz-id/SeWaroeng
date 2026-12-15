import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/material.dart';
import '../ai/ai_copilot_service.dart';
import '../auth/auth_service.dart';
import '../catalog/catalog_service.dart';
import '../customer/customer_service.dart';
import '../dashboard/dashboard_service.dart';
import '../employee/employee_service.dart';
import '../finance/finance_service.dart';
import '../inventory/inventory_service.dart';
import '../loyalty/loyalty_service.dart';
import '../notification/notification_service.dart';
import '../order/order_service.dart';
import '../payment/payment_reconciliation_service.dart';
import '../payment/payment_service.dart';
import '../platform/superadmin_service.dart';
import '../pos/pos_service.dart';
import '../purchasing/purchasing_service.dart';
import '../recipe/recipe_service.dart';
import '../security/security_validator.dart';
import '../shift/shift_service.dart';
import '../subscription/subscription_service.dart';
import '../table/table_service.dart';
import '../tenant/outlet_model.dart';
import '../tenant/tenant_model.dart';
import '../tenant/tenant_service.dart';
import '../theme/app_theme.dart';
import '../whatsapp/whatsapp_service.dart';
import '../../presentation/ai/ai_copilot_screen.dart';
import '../../presentation/auth/login_screen.dart';
import '../../presentation/auth/register_screen.dart';
import '../../presentation/catalog/catalog_screen.dart';
import '../../presentation/common/error_screens.dart';
import '../../presentation/customer/customer_list_screen.dart';
import '../../presentation/dashboard/dashboard_placeholder_screen.dart';
import '../../presentation/employee/employee_management_screen.dart';
import '../../presentation/finance/finance_overview_screen.dart';
import '../../presentation/finance/payment_reconciliation_screen.dart';
import '../../presentation/inventory/inventory_dashboard_screen.dart';
import '../../presentation/inventory/stock_opname_screen.dart';
import '../../presentation/landing/landing_screen.dart';
import '../../presentation/common/app_workspace_shell.dart';
import '../../presentation/loyalty/loyalty_overview_screen.dart';
import '../../presentation/notification/notification_list_screen.dart';
import '../../presentation/order/order_management_screen.dart';
import '../../presentation/outlet/outlet_management_screen.dart';
import '../../presentation/platform/payment_gateway_settings_screen.dart';
import '../../presentation/platform/superadmin_portal_screen.dart';
import '../../presentation/platform/whatsapp_settings_screen.dart';
import '../../presentation/pos/pos_screen.dart';
import '../../presentation/purchasing/purchase_order_list_screen.dart';
import '../../presentation/recipe/recipe_list_screen.dart';
import '../../presentation/shift/shift_management_screen.dart';
import '../../presentation/subscription/subscription_overview_screen.dart';
import '../../presentation/table/booking_management_screen.dart';
import '../../presentation/table/table_management_screen.dart';
import '../../presentation/tenant/business_profile_screen.dart';
import '../../presentation/tenant/onboarding_screen.dart';
import '../../presentation/tenant/tenant_selection_screen.dart';
import 'app_routes.dart';

/// Optional typed arguments for `/pos` route.
class PosRouteArgs {
  final OutletModel? activeOutlet;
  final String? initialOpenSaleId;

  const PosRouteArgs({this.activeOutlet, this.initialOpenSaleId});
}

/// Optional typed arguments for `/admin/payment-gateways` route.
class PaymentGatewayRouteArgs {
  final String? initialTenantId;

  const PaymentGatewayRouteArgs({this.initialTenantId});
}

/// Inherited marker indicating that [AppRouter] is mounted on the enclosing [MaterialApp].
/// Allows individual screens to seamlessly push Laravel-style named URL routes in the
/// live app while falling back cleanly when mounted standalone in isolated widget tests.
class AppRouterScope extends InheritedWidget {
  final AppRouter router;

  const AppRouterScope({
    super.key,
    required this.router,
    required super.child,
  });

  static AppRouter? maybeOf(BuildContext context) {
    return context.dependOnInheritedWidgetOfExactType<AppRouterScope>()?.router;
  }

  @override
  bool updateShouldNotify(AppRouterScope oldWidget) =>
      router != oldWidget.router;
}

/// Centralized Laravel-inspired Router & OWASP Top 10 Middleware Guard Engine.
///
/// Enforces:
/// 1. `guest` middleware (`/login`, `/register`)
/// 2. `auth` middleware + OWASP A01 Open Redirect sanitization
/// 3. `platform.superadmin` middleware (`/admin`, `/admin/payment-gateways`)
/// 4. `tenant` middleware (ensures active business context)
/// 5. `permission:...` RBAC middleware (renders non-leaky 403 Forbidden screen)
/// 6. Unknown URL handler (renders non-leaky 404 Not Found screen)
class AppRouter {
  final GlobalKey<NavigatorState> navigatorKey;
  final AuthService authService;
  final TenantService tenantService;
  final CatalogService catalogService;
  final InventoryService inventoryService;
  final PurchasingService purchasingService;
  final ShiftService shiftService;
  final DashboardService dashboardService;
  final NotificationService notificationService;
  final EmployeeService employeeService;
  final CustomerService customerService;
  final TableService tableService;
  final OrderService orderService;
  final RecipeService recipeService;
  final LoyaltyService loyaltyService;
  final AiCopilotService aiCopilotService;
  final WhatsAppService whatsappService;
  final PaymentGatewayService paymentService;
  final PaymentReconciliationService paymentReconciliationService;
  final PosPaymentService posPaymentService;
  final SuperadminService superadminService;
  final SubscriptionService subscriptionService;
  final PosService posService;
  final FinanceService financeService;

  String? _pendingRedirectAfterAuth;

  AppRouter({
    required this.navigatorKey,
    required this.authService,
    required this.tenantService,
    required this.catalogService,
    required this.inventoryService,
    required this.purchasingService,
    required this.shiftService,
    required this.dashboardService,
    required this.notificationService,
    required this.employeeService,
    required this.customerService,
    required this.tableService,
    required this.orderService,
    required this.recipeService,
    required this.loyaltyService,
    required this.aiCopilotService,
    required this.whatsappService,
    required this.paymentService,
    required this.paymentReconciliationService,
    required this.posPaymentService,
    required this.superadminService,
    required this.subscriptionService,
    required this.posService,
    required this.financeService,
  });

  /// Helper that pushes a canonical named URL route when [AppRouterScope] is active,
  /// or safely falls back to a direct [MaterialPageRoute] in isolated widget tests.
  static Future<T?> pushOrFallback<T extends Object?>(
    BuildContext context,
    String routeName, {
    Object? arguments,
    required Widget Function() fallbackBuilder,
  }) {
    if (AppRouterScope.maybeOf(context) != null) {
      return Navigator.of(context).pushNamed<T>(
        routeName,
        arguments: arguments,
      );
    }
    return Navigator.of(context).push<T>(
      MaterialPageRoute<T>(builder: (_) => fallbackBuilder()),
    );
  }

  /// Resolves the canonical home route for an authenticated session.
  String resolveAuthenticatedHomeRoute() {
    if (!authService.state.isAuthenticated) {
      return kIsWeb ? AppRoutes.landing : AppRoutes.login;
    }
    if (authService.state.user?.isSuperadmin == true &&
        tenantService.businesses.isEmpty) {
      return AppRoutes.admin;
    }
    if (tenantService.activeTenant == null ||
        !tenantService.activeTenant!.isApprovedActive) {
      return AppRoutes.businesses;
    }
    return AppRoutes.dashboard;
  }

  /// Evaluates Laravel-equivalent route middleware guards and returns the final
  /// authorized route path (or `/login`, `/businesses`, `/403`, `/404`).
  String evaluateGuard(String rawRouteName) {
    final path = AppRoutes.normalizePath(rawRouteName);
    final policy = AppRoutes.policies[path];
    if (policy == null) {
      return AppRoutes.notFound;
    }

    final isAuthenticated = authService.state.isAuthenticated;
    final user = authService.state.user;
    final isSuperadmin = user?.isSuperadmin == true;

    // On Android/mobile (!kIsWeb), there is no landing page:
    // unauthenticated goes directly to /login, authenticated goes to home route.
    if (path == AppRoutes.landing && !kIsWeb) {
      return isAuthenticated ? resolveAuthenticatedHomeRoute() : AppRoutes.login;
    }

    // 1. Guest-only middleware (`/login`, `/register`)
    if (policy.guestOnly && isAuthenticated) {
      return resolveAuthenticatedHomeRoute();
    }

    // 2. Auth middleware
    if (policy.requiresAuth && !isAuthenticated) {
      final safeRedirect = SecurityValidator.sanitizeRedirectPath(path);
      if (safeRedirect != null &&
          safeRedirect != AppRoutes.login &&
          safeRedirect != AppRoutes.register &&
          safeRedirect != AppRoutes.forbidden &&
          safeRedirect != AppRoutes.notFound) {
        _pendingRedirectAfterAuth = safeRedirect;
      }
      return AppRoutes.login;
    }

    // 3. Superadmin middleware
    if (policy.requiresSuperadmin && !isSuperadmin) {
      return AppRoutes.forbidden;
    }

    // 4. Tenant middleware
    final activeTenant = tenantService.activeTenant;
    if (policy.requiresTenant &&
        (activeTenant == null || !activeTenant.isApprovedActive)) {
      return AppRoutes.businesses;
    }

    // 5. RBAC Permission middleware (OWASP A01)
    if (policy.requiredAnyPermissions.isNotEmpty) {
      final role = (activeTenant?.role ?? 'owner').toLowerCase();
      final permitted = (policy.allowOwnerBypass && role == 'owner') ||
          (activeTenant?.hasAnyPermission(policy.requiredAnyPermissions) ??
              (role == 'owner'));
      if (!permitted) {
        return AppRoutes.forbidden;
      }
    }

    return path;
  }

  Future<void> _completeAuthenticationFlow() async {
    await tenantService.loadBusinesses();
    final pending = SecurityValidator.sanitizeRedirectPath(
      _pendingRedirectAfterAuth,
    );
    _pendingRedirectAfterAuth = null;

    final target = (pending != null &&
            evaluateGuard(pending) == pending)
        ? pending
        : resolveAuthenticatedHomeRoute();

    navigatorKey.currentState?.pushNamedAndRemoveUntil(
      target,
      (route) => false,
    );
  }

  Route<dynamic> onGenerateRoute(RouteSettings settings) {
    final requestedPath = AppRoutes.normalizePath(settings.name);
    final resolvedPath = evaluateGuard(requestedPath);
    final policy =
        AppRoutes.policies[resolvedPath] ??
        const AppRoutePolicy(title: 'SeWaroeng');

    return MaterialPageRoute<dynamic>(
      settings: RouteSettings(
        name: resolvedPath,
        arguments: settings.arguments,
      ),
      builder: (context) => Title(
        title: policy.title,
        color: AppColors.emerald,
        child: _buildScreenForRoute(
          context: context,
          path: resolvedPath,
          requestedPath: requestedPath,
          arguments: settings.arguments,
        ),
      ),
    );
  }

  Route<dynamic> onUnknownRoute(RouteSettings settings) {
    return MaterialPageRoute<dynamic>(
      settings: const RouteSettings(name: AppRoutes.notFound),
      builder: (context) => Title(
        title: '404 Halaman Tidak Ditemukan — SeWaroeng',
        color: AppColors.emerald,
        child: NotFoundScreen(
          attemptedRoute: settings.name,
          onGoHome: () => navigatorKey.currentState?.pushNamedAndRemoveUntil(
            authService.state.isAuthenticated
                ? resolveAuthenticatedHomeRoute()
                : (kIsWeb ? AppRoutes.landing : AppRoutes.login),
            (route) => false,
          ),
        ),
      ),
    );
  }

  Widget _buildScreenForRoute({
    required BuildContext context,
    required String path,
    required String requestedPath,
    required Object? arguments,
  }) {
    final activeTenant = tenantService.activeTenant;
    final activeOutlet = tenantService.activeOutlet;
    final role = (activeTenant?.role ?? 'owner').toLowerCase();

    Widget wrapShell(Widget screen) {
      return AppWorkspaceShell(
        currentRoute: path,
        tenantService: tenantService,
        authService: authService,
        notificationService: notificationService,
        child: screen,
      );
    }

    switch (path) {
      case AppRoutes.landing:
        return LandingScreen(
          authService: authService,
          onOpenLogin: () =>
              navigatorKey.currentState?.pushNamed(AppRoutes.login),
          onOpenRegister: () =>
              navigatorKey.currentState?.pushNamed(AppRoutes.register),
          onOpenDashboard: () =>
              navigatorKey.currentState?.pushNamedAndRemoveUntil(
                resolveAuthenticatedHomeRoute(),
                (route) => false,
              ),
        );

      case AppRoutes.login:
        return LoginScreen(
          authService: authService,
          onLoginSuccess: _completeAuthenticationFlow,
          onNavigateRegister: () =>
              navigatorKey.currentState?.pushReplacementNamed(
                AppRoutes.register,
              ),
          onNavigateLanding: kIsWeb
              ? () => navigatorKey.currentState?.pushNamedAndRemoveUntil(
                    AppRoutes.landing,
                    (route) => false,
                  )
              : null,
        );

      case AppRoutes.register:
        return RegisterScreen(
          authService: authService,
          onRegisterSuccess: _completeAuthenticationFlow,
          onNavigateLogin: () =>
              navigatorKey.currentState?.pushReplacementNamed(AppRoutes.login),
          onNavigateLanding: kIsWeb
              ? () => navigatorKey.currentState?.pushNamedAndRemoveUntil(
                    AppRoutes.landing,
                    (route) => false,
                  )
              : null,
        );

      case AppRoutes.businesses:
        return TenantSelectionScreen(
          tenantService: tenantService,
          authService: authService,
          superadminService: superadminService,
          paymentGatewayService: paymentService,
          onTenantSelected: (TenantModel tenant) async {
            await tenantService.setActiveTenant(tenant, reloadOutlets: true);
            navigatorKey.currentState?.pushNamedAndRemoveUntil(
              AppRoutes.dashboard,
              (route) => false,
            );
          },
        );

      case AppRoutes.businessCreate:
        return OnboardingScreen(
          tenantService: tenantService,
          onSuccess: () {
            navigatorKey.currentState?.pushNamedAndRemoveUntil(
              resolveAuthenticatedHomeRoute(),
              (route) => false,
            );
          },
        );

      case AppRoutes.dashboard:
        return wrapShell(
          DashboardPlaceholderScreen(
            tenantService: tenantService,
            authService: authService,
            catalogService: catalogService,
            inventoryService: inventoryService,
            purchasingService: purchasingService,
            shiftService: shiftService,
            dashboardService: dashboardService,
            notificationService: notificationService,
            employeeService: employeeService,
            customerService: customerService,
            tableService: tableService,
            orderService: orderService,
            recipeService: recipeService,
            copilotService: aiCopilotService,
            posService: posService,
            financeService: financeService,
            loyaltyService: loyaltyService,
            subscriptionService: subscriptionService,
            whatsAppService: whatsappService,
            paymentGatewayService: paymentService,
            paymentReconciliationService: paymentReconciliationService,
            posPaymentService: posPaymentService,
            superadminService: superadminService,
          ),
        );

      case AppRoutes.pos:
        final posArgs = arguments is PosRouteArgs ? arguments : null;
        final outlet = posArgs?.activeOutlet ?? activeOutlet;
        return wrapShell(
          PosScreen(
            posService: posService,
            customerService: customerService,
            paymentService: posPaymentService,
            loyaltyService: loyaltyService,
            tableService: tableService,
            whatsAppService: whatsappService,
            outletId: outlet?.id ?? 'default',
            outletName: outlet?.name ?? 'Cabang Utama',
            activeShiftId: shiftService.currentShift?.id,
            cashierUserId: authService.state.user?.id,
            taxRatePercent: outlet?.taxRatePercent ?? 0.0,
            serviceChargePercent: outlet?.serviceChargePercent ?? 0.0,
            defaultPrinterIp: outlet?.printerIp,
            defaultPrinterPort: outlet?.printerPort ?? 9100,
            receiptFooter: outlet?.receiptFooter,
            initialOpenSaleId: posArgs?.initialOpenSaleId,
          ),
        );

      case AppRoutes.orders:
        return wrapShell(
          OrderManagementScreen(
            orderService: orderService,
            tenantService: tenantService,
            onOpenConvertedSale: (saleId) {
              navigatorKey.currentState?.pushReplacementNamed(
                AppRoutes.pos,
                arguments: PosRouteArgs(
                  activeOutlet: activeOutlet,
                  initialOpenSaleId: saleId,
                ),
              );
            },
          ),
        );

      case AppRoutes.tables:
        return wrapShell(
          TableManagementScreen(
            tableService: tableService,
            tenantService: tenantService,
          ),
        );

      case AppRoutes.bookings:
        return wrapShell(
          BookingManagementScreen(
            tableService: tableService,
            tenantService: tenantService,
          ),
        );

      case AppRoutes.shifts:
        return wrapShell(
          ShiftManagementScreen(
            shiftService: shiftService,
            tenantService: tenantService,
          ),
        );

      case AppRoutes.catalog:
        return wrapShell(
          CatalogScreen(
            catalogService: catalogService,
            tenantService: tenantService,
          ),
        );

      case AppRoutes.inventory:
        return wrapShell(
          InventoryDashboardScreen(inventoryService: inventoryService),
        );

      case AppRoutes.stockOpname:
        return wrapShell(
          StockOpnameScreen(inventoryService: inventoryService),
        );

      case AppRoutes.purchasing:
        return wrapShell(
          PurchaseOrderListScreen(
            purchasingService: purchasingService,
            inventoryService: inventoryService,
          ),
        );

      case AppRoutes.recipes:
        return wrapShell(RecipeListScreen(recipeService: recipeService));

      case AppRoutes.customers:
        return wrapShell(CustomerListScreen(customerService: customerService));

      case AppRoutes.loyalty:
        return wrapShell(LoyaltyOverviewScreen(loyaltyService: loyaltyService));

      case AppRoutes.finance:
        return wrapShell(
          FinanceOverviewScreen(
            financeService: financeService,
            reconciliationService: paymentReconciliationService,
            userRole: role,
            outletId: activeOutlet?.id,
          ),
        );

      case AppRoutes.financeReconciliation:
        return wrapShell(
          PaymentReconciliationScreen(
            reconciliationService: paymentReconciliationService,
          ),
        );

      case AppRoutes.aiCopilot:
        return wrapShell(AiCopilotScreen(copilotService: aiCopilotService));

      case AppRoutes.employees:
        return wrapShell(
          EmployeeManagementScreen(
            employeeService: employeeService,
            tenantService: tenantService,
          ),
        );

      case AppRoutes.outlets:
        return wrapShell(OutletManagementScreen(tenantService: tenantService));

      case AppRoutes.businessProfile:
        return wrapShell(BusinessProfileScreen(tenantService: tenantService));

      case AppRoutes.notifications:
        return wrapShell(
          NotificationListScreen(
            notificationService: notificationService,
            inventoryService: inventoryService,
            shiftService: shiftService,
            tenantService: tenantService,
          ),
        );

      case AppRoutes.whatsappSettings:
        return wrapShell(WhatsAppSettingsScreen(whatsAppService: whatsappService));

      case AppRoutes.subscription:
        return wrapShell(
          SubscriptionOverviewScreen(
            subscriptionService: subscriptionService,
          ),
        );

      case AppRoutes.admin:
        return SuperadminPortalScreen(
          superadminService: superadminService,
          paymentGatewayService: paymentService,
          authService: authService,
        );

      case AppRoutes.adminPaymentGateways:
        final gwArgs = arguments is PaymentGatewayRouteArgs ? arguments : null;
        return PaymentGatewaySettingsScreen(
          paymentService: paymentService,
          initialTenantId: gwArgs?.initialTenantId ?? activeTenant?.id,
        );

      case AppRoutes.forbidden:
        return ForbiddenScreen(
          attemptedRoute: requestedPath,
          onGoHome: () => navigatorKey.currentState?.pushNamedAndRemoveUntil(
            resolveAuthenticatedHomeRoute(),
            (route) => false,
          ),
        );

      case AppRoutes.notFound:
      default:
        return NotFoundScreen(
          attemptedRoute: requestedPath,
          onGoHome: () => navigatorKey.currentState?.pushNamedAndRemoveUntil(
            authService.state.isAuthenticated
                ? resolveAuthenticatedHomeRoute()
                : (kIsWeb ? AppRoutes.landing : AppRoutes.login),
            (route) => false,
          ),
        );
    }
  }
}
