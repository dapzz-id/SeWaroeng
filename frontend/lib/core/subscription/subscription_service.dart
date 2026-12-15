import 'package:flutter/foundation.dart';
import 'package:frontend/core/api/api_client.dart';
import 'package:frontend/core/subscription/subscription_models.dart';

class SubscriptionService extends ChangeNotifier {
  final ApiClient apiClient;

  TenantSubscription? _subscription;
  SubscriptionUsage? _usage;
  SubscriptionEntitlements? _entitlements;
  List<SubscriptionPlan> _availablePlans = const [];
  List<SubscriptionUpgradeTransaction> _upgradeHistory = const [];
  bool _isLoading = false;
  bool _isProcessingUpgrade = false;
  String? _errorMessage;

  TenantSubscription? get subscription => _subscription;
  SubscriptionUsage? get usage => _usage;
  SubscriptionEntitlements? get entitlements => _entitlements;
  List<SubscriptionPlan> get availablePlans => _availablePlans;
  List<SubscriptionUpgradeTransaction> get upgradeHistory => _upgradeHistory;
  bool get isLoading => _isLoading;
  bool get isProcessingUpgrade => _isProcessingUpgrade;
  String? get errorMessage => _errorMessage;

  SubscriptionService({required this.apiClient});

  void _setLoading(bool value) {
    _isLoading = value;
    notifyListeners();
  }

  void _setError(String? message) {
    _errorMessage = message;
    notifyListeners();
  }

  /// Fetches tenant subscription overview
  Future<TenantSubscription?> fetchSubscription() async {
    _setLoading(true);
    _setError(null);

    try {
      final response = await apiClient.get<dynamic>('/api/v1/subscription');

      if (response.isSuccess && response.data != null) {
        final dynamic raw = response.data;
        Map<String, dynamic> dataMap = {};
        if (raw is Map && raw.containsKey('data') && raw['data'] is Map) {
          dataMap = Map<String, dynamic>.from(raw['data'] as Map);
        } else if (raw is Map) {
          dataMap = Map<String, dynamic>.from(raw);
        }

        _subscription = TenantSubscription.fromJson(dataMap);
        notifyListeners();
        return _subscription;
      } else {
        _setError(response.message ?? 'Gagal memuat status langganan');
        return null;
      }
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _setLoading(false);
    }
  }

  /// Fetches authoritative quota usage
  Future<SubscriptionUsage?> fetchUsage() async {
    try {
      final response = await apiClient.get<dynamic>('/api/v1/subscription/usage');

      if (response.isSuccess && response.data != null) {
        final dynamic raw = response.data;
        Map<String, dynamic> dataMap = {};
        if (raw is Map && raw.containsKey('data') && raw['data'] is Map) {
          dataMap = Map<String, dynamic>.from(raw['data'] as Map);
        } else if (raw is Map) {
          dataMap = Map<String, dynamic>.from(raw);
        }

        _usage = SubscriptionUsage.fromJson(dataMap);
        notifyListeners();
        return _usage;
      }
      return null;
    } catch (e) {
      _setError(e.toString());
      return null;
    }
  }

  /// Fetches active entitlements
  Future<SubscriptionEntitlements?> fetchEntitlements() async {
    try {
      final response = await apiClient.get<dynamic>('/api/v1/subscription/entitlements');

      if (response.isSuccess && response.data != null) {
        final dynamic raw = response.data;
        Map<String, dynamic> dataMap = {};
        if (raw is Map && raw.containsKey('data') && raw['data'] is Map) {
          dataMap = Map<String, dynamic>.from(raw['data'] as Map);
        } else if (raw is Map) {
          dataMap = Map<String, dynamic>.from(raw);
        }

        _entitlements = SubscriptionEntitlements.fromJson(dataMap);
        notifyListeners();
        return _entitlements;
      }
      return null;
    } catch (e) {
      _setError(e.toString());
      return null;
    }
  }

  /// Fetches public/upgradeable subscription plans (non-fatal on older endpoints)
  Future<List<SubscriptionPlan>> fetchAvailablePlans() async {
    try {
      final response = await apiClient.get<dynamic>('/api/v1/subscription/plans');
      if (response.isSuccess && response.data != null) {
        final raw = response.data;
        final list = raw is List
            ? raw
            : (raw is Map && raw['data'] is List ? raw['data'] as List : const []);
        _availablePlans = list
            .whereType<Map>()
            .map((e) => SubscriptionPlan.fromJson(Map<String, dynamic>.from(e)))
            .toList();
        notifyListeners();
      }
    } catch (_) {
      // Non-fatal so overview continues to load
    }
    return _availablePlans;
  }

  /// Fetches tenant's QRIS upgrade ledger history (non-fatal on older endpoints)
  Future<List<SubscriptionUpgradeTransaction>> fetchUpgradeHistory() async {
    try {
      final response = await apiClient.get<dynamic>('/api/v1/subscription/upgrades');
      if (response.isSuccess && response.data != null) {
        final raw = response.data;
        final list = raw is List
            ? raw
            : (raw is Map && raw['data'] is List ? raw['data'] as List : const []);
        _upgradeHistory = list
            .whereType<Map>()
            .map((e) => SubscriptionUpgradeTransaction.fromJson(
                  Map<String, dynamic>.from(e),
                ))
            .toList();
        notifyListeners();
      }
    } catch (_) {
      // Non-fatal so overview continues to load
    }
    return _upgradeHistory;
  }

  /// Creates a QRIS Static-to-Dynamic subscription upgrade transaction
  Future<SubscriptionUpgradeTransaction?> createQrisUpgrade(String planId) async {
    _isProcessingUpgrade = true;
    _setError(null);
    try {
      final response = await apiClient.post<dynamic>(
        '/api/v1/subscription/upgrades',
        body: {'plan_id': planId},
      );
      if (response.isSuccess && response.data != null) {
        final raw = response.data;
        final map = raw is Map && raw['data'] is Map
            ? Map<String, dynamic>.from(raw['data'] as Map)
            : (raw is Map ? Map<String, dynamic>.from(raw) : <String, dynamic>{});
        final tx = SubscriptionUpgradeTransaction.fromJson(map);
        await fetchUpgradeHistory();
        return tx;
      }
      _setError(response.message ?? 'Gagal membuat transaksi QRIS Dinamis');
      return null;
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _isProcessingUpgrade = false;
      notifyListeners();
    }
  }

  /// Confirms payment by owner/admin so Superadmin can verify mutasi & reconcile
  Future<SubscriptionUpgradeTransaction?> confirmQrisUpgrade(
    String upgradeId, {
    String? senderName,
    String? paymentProofNote,
  }) async {
    _isProcessingUpgrade = true;
    _setError(null);
    try {
      final response = await apiClient.post<dynamic>(
        '/api/v1/subscription/upgrades/$upgradeId/confirm',
        body: {
          if (senderName != null && senderName.trim().isNotEmpty)
            'sender_name': senderName.trim(),
          if (paymentProofNote != null && paymentProofNote.trim().isNotEmpty)
            'payment_proof_note': paymentProofNote.trim(),
        },
      );
      if (response.isSuccess && response.data != null) {
        final raw = response.data;
        final map = raw is Map && raw['data'] is Map
            ? Map<String, dynamic>.from(raw['data'] as Map)
            : (raw is Map ? Map<String, dynamic>.from(raw) : <String, dynamic>{});
        final tx = SubscriptionUpgradeTransaction.fromJson(map);
        await fetchUpgradeHistory();
        return tx;
      }
      _setError(response.message ?? 'Gagal mengonfirmasi pembayaran QRIS');
      return null;
    } catch (e) {
      _setError(e.toString());
      return null;
    } finally {
      _isProcessingUpgrade = false;
      notifyListeners();
    }
  }

  /// Load all subscription information at once
  Future<void> loadSubscriptionData() async {
    _setLoading(true);
    _setError(null);
    try {
      await Future.wait([
        fetchSubscription(),
        fetchUsage(),
        fetchEntitlements(),
        fetchAvailablePlans(),
        fetchUpgradeHistory(),
      ]);
    } finally {
      _setLoading(false);
    }
  }

  /// Cancels tenant subscription
  Future<bool> cancelSubscription() async {
    _setLoading(true);
    _setError(null);

    try {
      final response = await apiClient.post<dynamic>(
        '/api/v1/subscription/cancel',
        body: {},
      );

      if (response.isSuccess) {
        await loadSubscriptionData();
        return true;
      } else {
        _setError(response.message ?? 'Gagal membatalkan langganan');
        return false;
      }
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }
}
