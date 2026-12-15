import 'package:flutter/foundation.dart';
import '../api/api_client.dart';
import '../subscription/subscription_models.dart';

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

class PlatformQrisSettings {
  final String staticQris;
  final String merchantLabel;
  final bool isConfigured;

  const PlatformQrisSettings({
    required this.staticQris,
    required this.merchantLabel,
    required this.isConfigured,
  });

  factory PlatformQrisSettings.fromJson(Map<String, dynamic> json) {
    final qris = (json['static_qris'] as String?) ?? '';
    return PlatformQrisSettings(
      staticQris: qris,
      merchantLabel: (json['merchant_label'] as String?) ?? 'SeWaroeng Platform',
      isConfigured: (json['is_configured'] as bool?) ?? qris.isNotEmpty,
    );
  }
}

class QueueSummaryItem {
  final String queueName;
  final int pending;
  final int processing;
  final int completed;
  final int failed;
  final int dead;

  const QueueSummaryItem({
    required this.queueName,
    required this.pending,
    required this.processing,
    required this.completed,
    required this.failed,
    required this.dead,
  });

  factory QueueSummaryItem.fromJson(Map<String, dynamic> json) {
    return QueueSummaryItem(
      queueName: (json['queue_name'] as String?) ?? 'default',
      pending: (json['pending'] as num?)?.toInt() ?? 0,
      processing: (json['processing'] as num?)?.toInt() ?? 0,
      completed: (json['completed'] as num?)?.toInt() ?? 0,
      failed: (json['failed'] as num?)?.toInt() ?? 0,
      dead: (json['dead'] as num?)?.toInt() ?? 0,
    );
  }
}

class QueueJobItem {
  final String id;
  final String queueName;
  final String jobType;
  final String status;
  final int attempts;
  final int maxAttempts;
  final String? lastError;
  final String? createdAt;
  final String? completedAt;

  const QueueJobItem({
    required this.id,
    required this.queueName,
    required this.jobType,
    required this.status,
    required this.attempts,
    required this.maxAttempts,
    this.lastError,
    this.createdAt,
    this.completedAt,
  });

  factory QueueJobItem.fromJson(Map<String, dynamic> json) {
    return QueueJobItem(
      id: (json['id'] as String?) ?? '',
      queueName: (json['queue_name'] as String?) ?? '',
      jobType: (json['job_type'] as String?) ?? '',
      status: (json['status'] as String?) ?? 'pending',
      attempts: (json['attempts'] as num?)?.toInt() ?? 0,
      maxAttempts: (json['max_attempts'] as num?)?.toInt() ?? 5,
      lastError: json['last_error'] as String?,
      createdAt: json['created_at'] as String?,
      completedAt: json['completed_at'] as String?,
    );
  }
}

class MerchantVerificationItem {
  final String id;
  final String tenantId;
  final String tenantName;
  final String tenantSlug;
  final String tenantStatus;
  final String? ownerEmail;
  final String businessType;
  final String ownerFullName;
  final String nikMasked;
  final String? nikDecrypted;
  final String? nib;
  final String fullAddress;
  final String businessDescription;
  final int photoCount;
  final List<String> locationPhotos;
  final bool hasQrisImage;
  final String? qrisStaticImage;
  final bool pdpConsentAccepted;
  final String? pdpConsentVersion;
  final String? pdpConsentAt;
  final String verificationStatus;
  final String? rejectionReason;
  final String? adminNotes;
  final Map<String, dynamic> tenantSettings;
  final String? createdAt;

  const MerchantVerificationItem({
    required this.id,
    required this.tenantId,
    required this.tenantName,
    required this.tenantSlug,
    required this.tenantStatus,
    this.ownerEmail,
    required this.businessType,
    required this.ownerFullName,
    required this.nikMasked,
    this.nikDecrypted,
    this.nib,
    required this.fullAddress,
    required this.businessDescription,
    this.photoCount = 0,
    this.locationPhotos = const [],
    this.hasQrisImage = false,
    this.qrisStaticImage,
    this.pdpConsentAccepted = false,
    this.pdpConsentVersion,
    this.pdpConsentAt,
    required this.verificationStatus,
    this.rejectionReason,
    this.adminNotes,
    this.tenantSettings = const {},
    this.createdAt,
  });

  factory MerchantVerificationItem.fromJson(Map<String, dynamic> json) {
    return MerchantVerificationItem(
      id: (json['id'] as String?) ?? '',
      tenantId: (json['tenant_id'] as String?) ?? '',
      tenantName: (json['tenant_name'] as String?) ?? '',
      tenantSlug: (json['tenant_slug'] as String?) ?? '',
      tenantStatus: (json['tenant_status'] as String?) ?? 'pending_verification',
      ownerEmail: json['owner_email'] as String?,
      businessType: (json['business_type'] as String?) ?? 'fnb',
      ownerFullName: (json['owner_full_name'] as String?) ?? '',
      nikMasked: (json['nik_masked'] as String?) ?? '',
      nikDecrypted: json['nik_decrypted'] as String?,
      nib: json['nib'] as String?,
      fullAddress: (json['full_address'] as String?) ?? '',
      businessDescription: (json['business_description'] as String?) ?? '',
      photoCount: (json['photo_count'] as num?)?.toInt() ?? 0,
      locationPhotos: (json['location_photos'] as List?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      hasQrisImage: json['has_qris_image'] as bool? ?? false,
      qrisStaticImage: json['qris_static_image'] as String?,
      pdpConsentAccepted: json['pdp_consent_accepted'] as bool? ?? false,
      pdpConsentVersion: json['pdp_consent_version'] as String?,
      pdpConsentAt: json['pdp_consent_at'] as String?,
      verificationStatus:
          (json['verification_status'] as String?) ?? 'pending_verification',
      rejectionReason: json['rejection_reason'] as String?,
      adminNotes: json['admin_notes'] as String?,
      tenantSettings: json['tenant_settings'] is Map
          ? Map<String, dynamic>.from(json['tenant_settings'] as Map)
          : const {},
      createdAt: json['created_at'] as String?,
    );
  }
}

class SuperadminService extends ChangeNotifier {
  final ApiClient apiClient;

  List<PlatformTenantItem> _tenants = [];
  List<PlatformPlanItem> _plans = [];
  PlatformQrisSettings? _qrisSettings;
  List<SubscriptionUpgradeTransaction> _upgradeTransactions = [];
  Map<String, int> _upgradeSummary = const {};
  List<QueueSummaryItem> _queueSummaries = [];
  List<QueueJobItem> _recentQueueJobs = [];
  List<MerchantVerificationItem> _merchantVerifications = [];
  bool _isLoading = false;
  bool _isSavingOps = false;
  String? _errorMessage;

  List<PlatformTenantItem> get tenants => _tenants;
  List<PlatformPlanItem> get plans => _plans;
  PlatformQrisSettings? get qrisSettings => _qrisSettings;
  List<SubscriptionUpgradeTransaction> get upgradeTransactions =>
      _upgradeTransactions;
  Map<String, int> get upgradeSummary => _upgradeSummary;
  List<QueueSummaryItem> get queueSummaries => _queueSummaries;
  List<QueueJobItem> get recentQueueJobs => _recentQueueJobs;
  List<MerchantVerificationItem> get merchantVerifications =>
      _merchantVerifications;
  bool get isLoading => _isLoading;
  bool get isSavingOps => _isSavingOps;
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

  Future<void> loadOperationsData({String? upgradeStatus}) async {
    await Future.wait([
      fetchQrisSettings(),
      fetchUpgradeTransactions(status: upgradeStatus),
      fetchQueueStats(),
    ]);
  }

  Future<PlatformQrisSettings?> fetchQrisSettings() async {
    try {
      final res = await apiClient.get<dynamic>('/api/v1/platform/qris-settings');
      if (res.isSuccess && res.data is Map) {
        final raw = Map<String, dynamic>.from(res.data as Map);
        final map = raw['data'] is Map
            ? Map<String, dynamic>.from(raw['data'] as Map)
            : raw;
        _qrisSettings = PlatformQrisSettings.fromJson(map);
        notifyListeners();
      }
    } catch (_) {
      // Non-fatal on legacy endpoints
    }
    return _qrisSettings;
  }

  Future<bool> saveQrisSettings({
    required String staticQris,
    required String merchantLabel,
  }) async {
    _isSavingOps = true;
    _setError(null);
    try {
      final res = await apiClient.put<dynamic>(
        '/api/v1/platform/qris-settings',
        body: {
          'static_qris': staticQris.trim(),
          'merchant_label': merchantLabel.trim(),
        },
      );
      if (res.isSuccess) {
        await fetchQrisSettings();
        return true;
      }
      _setError(res.message ?? 'Gagal menyimpan QRIS Statis pusat.');
      return false;
    } catch (e) {
      _setError('Kesalahan menyimpan QRIS: $e');
      return false;
    } finally {
      _isSavingOps = false;
      notifyListeners();
    }
  }

  Future<void> fetchUpgradeTransactions({String? status}) async {
    try {
      final path = status != null && status.isNotEmpty
          ? '/api/v1/platform/subscription-upgrades?status=$status'
          : '/api/v1/platform/subscription-upgrades';
      final res = await apiClient.get<dynamic>(path);
      if (res.isSuccess && res.data != null) {
        final raw = res.data;
        if (raw is Map) {
          final rawMap = Map<String, dynamic>.from(raw);
          final dataMap = rawMap['data'] is Map
              ? Map<String, dynamic>.from(rawMap['data'] as Map)
              : rawMap;
          if (dataMap['summary'] is Map) {
            final sm = Map<String, dynamic>.from(dataMap['summary'] as Map);
            _upgradeSummary = sm.map(
              (k, v) => MapEntry(k, (v as num?)?.toInt() ?? 0),
            );
          }
          final items = dataMap['items'] is List
              ? dataMap['items'] as List
              : (rawMap['data'] is List ? rawMap['data'] as List : const []);
          _upgradeTransactions = items
              .whereType<Map>()
              .map((e) => SubscriptionUpgradeTransaction.fromJson(
                    Map<String, dynamic>.from(e),
                  ))
              .toList();
        } else if (raw is List) {
          _upgradeTransactions = raw
              .whereType<Map>()
              .map((e) => SubscriptionUpgradeTransaction.fromJson(
                    Map<String, dynamic>.from(e),
                  ))
              .toList();
        }
        notifyListeners();
      }
    } catch (_) {
      // Non-fatal
    }
  }

  Future<bool> verifyUpgradeTransaction(
    String id, {
    required String action,
    String? adminNotes,
  }) async {
    _isSavingOps = true;
    _setError(null);
    try {
      final res = await apiClient.post<dynamic>(
        '/api/v1/platform/subscription-upgrades/$id/verify',
        body: {
          'action': action,
          if (adminNotes != null && adminNotes.trim().isNotEmpty)
            'admin_notes': adminNotes.trim(),
        },
      );
      if (res.isSuccess) {
        await Future.wait([
          fetchUpgradeTransactions(),
          loadDashboard(),
        ]);
        return true;
      }
      _setError(res.message ?? 'Gagal memproses verifikasi transaksi QRIS.');
      return false;
    } catch (e) {
      _setError('Kesalahan verifikasi QRIS: $e');
      return false;
    } finally {
      _isSavingOps = false;
      notifyListeners();
    }
  }

  Future<void> fetchQueueStats() async {
    try {
      final res = await apiClient.get<dynamic>('/api/v1/platform/queues');
      if (res.isSuccess && res.data is Map) {
        final raw = Map<String, dynamic>.from(res.data as Map);
        final data = raw['data'] is Map
            ? Map<String, dynamic>.from(raw['data'] as Map)
            : raw;
        final qs = data['queues'] as List? ?? const [];
        final jobs = data['recent_jobs'] as List? ?? const [];
        _queueSummaries = qs
            .whereType<Map>()
            .map((e) => QueueSummaryItem.fromJson(Map<String, dynamic>.from(e)))
            .toList();
        _recentQueueJobs = jobs
            .whereType<Map>()
            .map((e) => QueueJobItem.fromJson(Map<String, dynamic>.from(e)))
            .toList();
        notifyListeners();
      }
    } catch (_) {
      // Non-fatal
    }
  }

  Future<void> fetchMerchantVerifications({String? status}) async {
    try {
      final path = status != null && status.isNotEmpty
          ? '/api/v1/platform/merchant-verifications?status=$status'
          : '/api/v1/platform/merchant-verifications';
      final res = await apiClient.get<dynamic>(path);
      if (res.isSuccess && res.data != null) {
        final raw = res.data;
        final list = raw is List
            ? raw
            : (raw is Map && raw['data'] is List ? raw['data'] as List : const []);
        _merchantVerifications = list
            .whereType<Map>()
            .map(
              (e) => MerchantVerificationItem.fromJson(
                Map<String, dynamic>.from(e),
              ),
            )
            .toList();
        notifyListeners();
      }
    } catch (_) {
      // Non-fatal
    }
  }

  Future<MerchantVerificationItem?> fetchMerchantVerificationDetail(String id) async {
    try {
      final res = await apiClient.get<dynamic>(
        '/api/v1/platform/merchant-verifications/$id',
      );
      if (res.isSuccess && res.data is Map) {
        final raw = Map<String, dynamic>.from(res.data as Map);
        final map = raw['data'] is Map
            ? Map<String, dynamic>.from(raw['data'] as Map)
            : raw;
        return MerchantVerificationItem.fromJson(map);
      }
    } catch (_) {}
    return null;
  }

  Future<bool> reviewMerchantVerification(
    String id, {
    required String action,
    String? rejectionReason,
    String? adminNotes,
    String? merchantQrisStatic,
  }) async {
    _isSavingOps = true;
    _setError(null);
    try {
      final res = await apiClient.post<dynamic>(
        '/api/v1/platform/merchant-verifications/$id/review',
        body: {
          'action': action,
          if (rejectionReason != null && rejectionReason.trim().isNotEmpty)
            'rejection_reason': rejectionReason.trim(),
          if (adminNotes != null && adminNotes.trim().isNotEmpty)
            'admin_notes': adminNotes.trim(),
          if (merchantQrisStatic != null && merchantQrisStatic.trim().isNotEmpty)
            'merchant_qris_static': merchantQrisStatic.trim(),
        },
      );
      if (res.isSuccess) {
        await Future.wait([
          fetchMerchantVerifications(),
          loadDashboard(),
        ]);
        return true;
      }
      _setError(res.message ?? 'Gagal memproses verifikasi merchant.');
      return false;
    } catch (e) {
      _setError('Kesalahan verifikasi merchant: $e');
      return false;
    } finally {
      _isSavingOps = false;
      notifyListeners();
    }
  }
}
