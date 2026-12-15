import 'package:flutter/foundation.dart';
import '../api/api_client.dart';

class PlatformTenantItem {
  final String id;
  final String name;
  final String slug;
  final String businessType;
  final String status;
  final String? activePlanName;
  final String? activePlanCode;
  final String? subscriptionStatus;

  const PlatformTenantItem({
    required this.id,
    required this.name,
    required this.slug,
    required this.businessType,
    required this.status,
    this.activePlanName,
    this.activePlanCode,
    this.subscriptionStatus,
  });

  factory PlatformTenantItem.fromJson(Map<String, dynamic> json) {
    final subs = json['subscriptions'] as List<dynamic>?;
    Map<String, dynamic>? latestSub;
    if (subs != null && subs.isNotEmpty && subs.first is Map<String, dynamic>) {
      latestSub = subs.first as Map<String, dynamic>;
    }
    final plan = latestSub?['plan'] as Map<String, dynamic>?;

    return PlatformTenantItem(
      id: json['id'] as String? ?? '',
      name: json['name'] as String? ?? '',
      slug: (json['slug'] ?? json['code'] ?? '') as String,
      businessType: json['business_type'] as String? ?? 'fnb',
      status: json['status'] as String? ?? 'active',
      activePlanName: plan?['name'] as String?,
      activePlanCode: plan?['code'] as String?,
      subscriptionStatus: latestSub?['status'] as String?,
    );
  }
}

class PlatformPlanItem {
  final String id;
  final String code;
  final String name;
  final String? description;
  final int priceMinor;
  final String currency;
  final String billingInterval;
  final bool isActive;

  const PlatformPlanItem({
    required this.id,
    required this.code,
    required this.name,
    this.description,
    required this.priceMinor,
    required this.currency,
    required this.billingInterval,
    required this.isActive,
  });

  factory PlatformPlanItem.fromJson(Map<String, dynamic> json) {
    return PlatformPlanItem(
      id: json['id'] as String? ?? '',
      code: json['code'] as String? ?? '',
      name: json['name'] as String? ?? '',
      description: json['description'] as String?,
      priceMinor: (json['price_minor'] as num?)?.toInt() ?? 0,
      currency: json['currency'] as String? ?? 'IDR',
      billingInterval: json['billing_interval'] as String? ?? 'monthly',
      isActive: json['is_active'] as bool? ?? true,
    );
  }
}

class SuperadminService extends ChangeNotifier {
  final ApiClient apiClient;

  List<PlatformTenantItem> _tenants = [];
  List<PlatformPlanItem> _plans = [];
  bool _isLoading = false;
  String? _errorMessage;

  List<PlatformTenantItem> get tenants => _tenants;
  List<PlatformPlanItem> get plans => _plans;
  bool get isLoading => _isLoading;
  String? get errorMessage => _errorMessage;

  SuperadminService({required this.apiClient});

  void _setLoading(bool loading) {
    _isLoading = loading;
    notifyListeners();
  }

  void _setError(String? message) {
    _errorMessage = message;
    notifyListeners();
  }

  Future<void> loadDashboard() async {
    _setLoading(true);
    _setError(null);
    try {
      final results = await Future.wait([
        apiClient.get<dynamic>('/api/v1/platform/tenants'),
        apiClient.get<dynamic>('/api/v1/platform/subscription-plans'),
      ]);

      final tenantsRes = results[0];
      if (tenantsRes.isSuccess && tenantsRes.data != null) {
        final raw = tenantsRes.data;
        final list = raw is Map && raw['data'] is List
            ? raw['data'] as List<dynamic>
            : (raw is List ? raw : <dynamic>[]);
        _tenants = list
            .map((e) => PlatformTenantItem.fromJson(e as Map<String, dynamic>))
            .toList();
      } else {
        _setError(tenantsRes.message ?? 'Gagal memuat daftar tenant platform.');
      }

      final plansRes = results[1];
      if (plansRes.isSuccess && plansRes.data is List) {
        _plans = (plansRes.data as List<dynamic>)
            .map((e) => PlatformPlanItem.fromJson(e as Map<String, dynamic>))
            .toList();
      }
    } catch (e) {
      _setError('Kesalahan memuat data Superadmin: $e');
    } finally {
      _setLoading(false);
    }
  }

  Future<bool> assignPlanToTenant({
    required String tenantId,
    required String planId,
    String transitionType = 'upgrade',
  }) async {
    _setLoading(true);
    _setError(null);
    try {
      final res = await apiClient.post<dynamic>(
        '/api/v1/platform/tenants/$tenantId/subscription/assign',
        body: {
          'plan_id': planId,
          'transition_type': transitionType,
        },
      );
      if (res.isSuccess) {
        await loadDashboard();
        return true;
      }
      _setError(res.message ?? 'Gagal menetapkan paket langganan.');
      return false;
    } catch (e) {
      _setError('Kesalahan menetapkan paket: $e');
      return false;
    } finally {
      _setLoading(false);
    }
  }
}
