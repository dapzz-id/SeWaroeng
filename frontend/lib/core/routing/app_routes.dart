/// Declarative, Laravel-inspired route registry for SeWaroeng.
/// Every screen owns a canonical URL path and an explicit security policy
/// enforced centrally by [AppRouter] (OWASP A01 — Broken Access Control).
class AppRoutes {
  AppRoutes._();

  // Public & Guest Auth Routes
  static const String landing = '/';
  static const String login = '/login';
  static const String register = '/register';

  // Authenticated Account & Workspace Selection Routes
  static const String businesses = '/businesses';
  static const String businessCreate = '/businesses/create';
  static const String notifications = '/notifications';

  // Tenant-Scoped Operational & Management Routes
  static const String dashboard = '/dashboard';
  static const String pos = '/pos';
  static const String orders = '/orders';
  static const String tables = '/tables';
  static const String bookings = '/bookings';
  static const String shifts = '/shifts';
  static const String catalog = '/catalog';
  static const String inventory = '/inventory';
  static const String stockOpname = '/inventory/opname';
  static const String purchasing = '/purchasing';
  static const String recipes = '/recipes';
  static const String customers = '/customers';
  static const String loyalty = '/loyalty';
  static const String finance = '/finance';
  static const String financeReconciliation = '/finance/reconciliation';
  static const String aiCopilot = '/ai-copilot';
  static const String employees = '/employees';
  static const String outlets = '/outlets';
  static const String businessProfile = '/business-profile';
  static const String whatsappSettings = '/settings/whatsapp';
  static const String subscription = '/subscription';

  // Platform Superadmin Routes
  static const String admin = '/admin';
  static const String adminPaymentGateways = '/admin/payment-gateways';

  // Security & Error Routes
  static const String forbidden = '/403';
  static const String notFound = '/404';

  /// Centralized Laravel-style middleware metadata per route.
  static const Map<String, AppRoutePolicy> policies = {
    landing: AppRoutePolicy(
      title: 'SeWaroeng — Platform Kasir & Usaha Kuliner Modern',
    ),
    login: AppRoutePolicy(
      title: 'Masuk — SeWaroeng',
      guestOnly: true,
    ),
    register: AppRoutePolicy(
      title: 'Daftar Akun — SeWaroeng',
      guestOnly: true,
    ),
    businesses: AppRoutePolicy(
      title: 'Pilih Usaha — SeWaroeng',
      requiresAuth: true,
    ),
    businessCreate: AppRoutePolicy(
      title: 'Buat Bisnis Baru — SeWaroeng',
      requiresAuth: true,
    ),
    notifications: AppRoutePolicy(
      title: 'Pemberitahuan — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
    ),
    dashboard: AppRoutePolicy(
      title: 'Dashboard Usaha — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
    ),
    pos: AppRoutePolicy(
      title: 'Kasir POS — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['pos.sell', 'pos.view', 'pos.create'],
    ),
    orders: AppRoutePolicy(
      title: 'Pesanan Masuk & Dapur — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['order.view', 'order.manage'],
    ),
    tables: AppRoutePolicy(
      title: 'Daftar Meja — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'table.view',
        'table.manage',
        'booking.view',
        'booking.manage',
      ],
    ),
    bookings: AppRoutePolicy(
      title: 'Reservasi Meja — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'table.view',
        'table.manage',
        'booking.view',
        'booking.manage',
      ],
    ),
    shifts: AppRoutePolicy(
      title: 'Buka / Tutup Kasir — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['shift.view', 'shift.open', 'shift.close'],
    ),
    catalog: AppRoutePolicy(
      title: 'Daftar Menu & Harga — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'catalog.view',
        'catalog.create',
        'catalog.update',
      ],
    ),
    inventory: AppRoutePolicy(
      title: 'Stok Bahan & Barang — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['inventory.view', 'inventory.adjust'],
    ),
    stockOpname: AppRoutePolicy(
      title: 'Stock Opname — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'inventory.view',
        'inventory.opname.create',
        'inventory.adjust',
      ],
    ),
    purchasing: AppRoutePolicy(
      title: 'Belanja Stok & Pemasok — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['purchasing.view', 'purchasing.create'],
    ),
    recipes: AppRoutePolicy(
      title: 'Resep & Modal Masak — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'recipe.view',
        'recipe.cost.view',
        'recipe.create',
      ],
    ),
    customers: AppRoutePolicy(
      title: 'Daftar Pelanggan — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['customer.view', 'customer.create'],
    ),
    loyalty: AppRoutePolicy(
      title: 'Poin & Hadiah — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'loyalty.view',
        'loyalty.manage',
        'loyalty.redeem',
      ],
    ),
    finance: AppRoutePolicy(
      title: 'Catatan Keuangan — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'finance.view',
        'finance.report.view',
        'finance.expense.view',
      ],
    ),
    financeReconciliation: AppRoutePolicy(
      title: 'Cocokkan Pembayaran — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['payment.reconcile'],
    ),
    aiCopilot: AppRoutePolicy(
      title: 'Asisten Usaha Pintar — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'dashboard.view',
        'report.view',
        'finance.report.view',
      ],
    ),
    employees: AppRoutePolicy(
      title: 'Karyawan & Divisi — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['employee.view', 'employee.manage'],
    ),
    outlets: AppRoutePolicy(
      title: 'Daftar Cabang — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: [
        'outlet.view',
        'outlet.create',
        'outlet.update',
      ],
    ),
    businessProfile: AppRoutePolicy(
      title: 'Info Usaha — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['tenant.update', 'business.update'],
    ),
    whatsappSettings: AppRoutePolicy(
      title: 'Hubungkan WhatsApp — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['whatsapp.manage'],
    ),
    subscription: AppRoutePolicy(
      title: 'Paket Langganan — SeWaroeng',
      requiresAuth: true,
      requiresTenant: true,
      requiredAnyPermissions: ['subscription.view'],
      allowOwnerBypass: true,
    ),
    admin: AppRoutePolicy(
      title: 'Pengaturan Pusat — SeWaroeng',
      requiresAuth: true,
      requiresSuperadmin: true,
    ),
    adminPaymentGateways: AppRoutePolicy(
      title: 'Pengaturan Pembayaran — SeWaroeng',
      requiresAuth: true,
      requiresSuperadmin: true,
    ),
    forbidden: AppRoutePolicy(title: '403 Akses Ditolak — SeWaroeng'),
    notFound: AppRoutePolicy(title: '404 Halaman Tidak Ditemukan — SeWaroeng'),
  };

  /// Normalizes incoming route URIs (stripping trailing slashes & query strings).
  static String normalizePath(String? rawName) {
    if (rawName == null || rawName.trim().isEmpty) return landing;
    final parsed = Uri.tryParse(rawName.trim());
    var path = parsed?.path ?? rawName.trim();
    if (!path.startsWith('/')) {
      path = '/$path';
    }
    if (path.length > 1 && path.endsWith('/')) {
      path = path.substring(0, path.length - 1);
    }
    return path;
  }
}

/// Security middleware specification for a route (mirrors Laravel middleware stack).
class AppRoutePolicy {
  final String title;
  final bool guestOnly;
  final bool requiresAuth;
  final bool requiresTenant;
  final bool requiresSuperadmin;
  final List<String> requiredAnyPermissions;
  final bool allowOwnerBypass;

  const AppRoutePolicy({
    required this.title,
    this.guestOnly = false,
    this.requiresAuth = false,
    this.requiresTenant = false,
    this.requiresSuperadmin = false,
    this.requiredAnyPermissions = const [],
    this.allowOwnerBypass = false,
  });
}
