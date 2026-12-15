import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';
import '../api/api_client.dart';
import 'employee_models.dart';

class EmployeeService extends ChangeNotifier {
  static final _uuid = const Uuid();

  final ApiClient apiClient;

  List<EmployeeModel> _employees = [];
  List<EmployeeRoleModel> _availableRoles = [];
  List<DivisionModel> _divisions = [];
  List<PermissionCatalogGroup> _permissionGroups = [];
  bool _isLoading = false;
  String? _errorMessage;

  List<EmployeeModel> get employees => _employees;
  List<EmployeeRoleModel> get availableRoles => _availableRoles;
  List<DivisionModel> get divisions => _divisions;
  List<PermissionCatalogGroup> get permissionGroups => _permissionGroups;
  bool get isLoading => _isLoading;
  String? get errorMessage => _errorMessage;

  EmployeeService({required this.apiClient});

  void _setLoading(bool loading) {
    _isLoading = loading;
    notifyListeners();
  }

  void _setError(String? message) {
    _errorMessage = message;
    notifyListeners();
  }

  /// Load employees list with optional filters (role, divisionId, status, search)
  Future<void> fetchEmployees({
    String? role,
    String? divisionId,
    String? status,
    String? search,
  }) async {
    _setLoading(true);
    _setError(null);

    try {
      final queryParams = <String, String>{};
      if (role != null && role.isNotEmpty) queryParams['role'] = role;
      if (divisionId != null && divisionId.isNotEmpty) {
        queryParams['division_id'] = divisionId;
      }
      if (status != null && status.isNotEmpty) queryParams['status'] = status;
      if (search != null && search.isNotEmpty) queryParams['search'] = search;

      final uri = Uri(
        path: '/api/v1/employees',
        queryParameters: queryParams.isEmpty ? null : queryParams,
      );

      final response = await apiClient.get<List<dynamic>>(uri.toString());

      if (response.isSuccess && response.data != null) {
        _employees = response.data!
            .map((e) => EmployeeModel.fromJson(e as Map<String, dynamic>))
            .toList();
      } else {
        _setError(response.message ?? 'Gagal memuat daftar karyawan.');
      }
    } catch (e) {
      _setError(e.toString());
    } finally {
      _setLoading(false);
    }
  }

  /// Fetch system assignable roles
  Future<void> fetchRoles() async {
    try {
      final response = await apiClient.get<List<dynamic>>(
        '/api/v1/employees/roles',
      );
      if (response.isSuccess && response.data != null) {
        _availableRoles = response.data!
            .map((e) => EmployeeRoleModel.fromJson(e as Map<String, dynamic>))
            .toList();
        notifyListeners();
      }
    } catch (e) {
      debugPrint('Failed to load employee roles: $e');
    }
  }

  /// Fetch human-friendly grouped permissions catalog
  Future<void> fetchPermissionsCatalog() async {
    try {
      final response = await apiClient.get<List<dynamic>>(
        '/api/v1/employees/permissions-catalog',
      );
      if (response.isSuccess && response.data != null) {
        _permissionGroups = response.data!
            .map(
              (e) => PermissionCatalogGroup.fromJson(e as Map<String, dynamic>),
            )
            .toList();
        notifyListeners();
      }
    } catch (e) {
      debugPrint('Failed to load permissions catalog: $e');
    }
  }

  /// Fetch tenant divisions
  Future<void> fetchDivisions() async {
    try {
      final response = await apiClient.get<List<dynamic>>('/api/v1/divisions');
      if (response.isSuccess && response.data != null) {
        _divisions = response.data!
            .map((e) => DivisionModel.fromJson(e as Map<String, dynamic>))
            .toList();
        notifyListeners();
      }
    } catch (e) {
      debugPrint('Failed to load divisions: $e');
    }
  }

  Future<bool> createDivision({
    required String name,
    String? description,
    required List<String> permissions,
  }) async {
    _setLoading(true);
    _setError(null);
    try {
      final response = await apiClient.post<Map<String, dynamic>>(
        '/api/v1/divisions',
        idempotencyKey: _uuid.v7(),
        body: {
          'name': name.trim(),
          if (description != null && description.trim().isNotEmpty)
            'description': description.trim(),
          'permissions': permissions,
        },
      );
      if (response.isSuccess) {
        await fetchDivisions();
        return true;
      }
      _setError(response.message ?? 'Gagal membuat divisi.');
      return false;
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  Future<bool> updateDivision({
    required String divisionId,
    required String name,
    String? description,
    required List<String> permissions,
  }) async {
    _setLoading(true);
    _setError(null);
    try {
      final response = await apiClient.patch<Map<String, dynamic>>(
        '/api/v1/divisions/$divisionId',
        idempotencyKey: _uuid.v7(),
        body: {
          'name': name.trim(),
          'description': description?.trim(),
          'permissions': permissions,
        },
      );
      if (response.isSuccess) {
        await fetchDivisions();
        await fetchEmployees();
        return true;
      }
      _setError(response.message ?? 'Gagal memperbarui divisi.');
      return false;
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  Future<bool> deleteDivision(String divisionId) async {
    _setLoading(true);
    _setError(null);
    try {
      final response = await apiClient.delete<dynamic>(
        '/api/v1/divisions/$divisionId',
      );
      if (response.isSuccess) {
        await fetchDivisions();
        await fetchEmployees();
        return true;
      }
      _setError(response.message ?? 'Gagal menghapus divisi.');
      return false;
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  /// Add a new employee user with 1, 2, or more divisions + optional extra user permissions
  Future<bool> addEmployee({
    required String name,
    required String email,
    String? phoneNumber,
    String? password,
    String roleSlug = 'staff',
    List<String> divisionIds = const [],
    List<String> customPermissions = const [],
    String outletAccess = 'all',
    List<String> assignedOutletIds = const [],
    String? idempotencyKey,
  }) async {
    _setLoading(true);
    _setError(null);

    final key = idempotencyKey ?? _uuid.v7();

    try {
      final response = await apiClient.post<Map<String, dynamic>>(
        '/api/v1/employees',
        idempotencyKey: key,
        body: {
          'name': name.trim(),
          'email': email.trim().toLowerCase(),
          if (phoneNumber != null && phoneNumber.isNotEmpty)
            'phone_number': phoneNumber.trim(),
          if (password != null && password.isNotEmpty) 'password': password,
          'role_slug': roleSlug,
          'division_ids': divisionIds,
          'custom_permissions': customPermissions,
          'outlet_access': outletAccess,
          'assigned_outlet_ids': assignedOutletIds,
        },
      );

      if (response.isSuccess) {
        await fetchEmployees();
        await fetchDivisions();
        return true;
      } else {
        _setError(response.message ?? 'Gagal menambahkan karyawan.');
        return false;
      }
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  /// Update employee divisions (multi-division), custom permissions, outlets, password, or status
  Future<bool> updateEmployee({
    required String membershipId,
    String? name,
    String? phoneNumber,
    String? password,
    String? roleSlug,
    List<String>? divisionIds,
    List<String>? customPermissions,
    String? status,
    String? outletAccess,
    List<String>? assignedOutletIds,
    String? idempotencyKey,
  }) async {
    _setLoading(true);
    _setError(null);

    final key = idempotencyKey ?? _uuid.v7();

    try {
      final body = <String, dynamic>{};
      if (name != null) body['name'] = name.trim();
      if (phoneNumber != null) body['phone_number'] = phoneNumber.trim();
      if (password != null && password.isNotEmpty) body['password'] = password;
      if (roleSlug != null) body['role_slug'] = roleSlug;
      if (divisionIds != null) body['division_ids'] = divisionIds;
      if (customPermissions != null) {
        body['custom_permissions'] = customPermissions;
      }
      if (status != null) body['status'] = status;
      if (outletAccess != null) body['outlet_access'] = outletAccess;
      if (assignedOutletIds != null) {
        body['assigned_outlet_ids'] = assignedOutletIds;
      }

      final response = await apiClient.patch<Map<String, dynamic>>(
        '/api/v1/employees/$membershipId',
        idempotencyKey: key,
        body: body,
      );

      if (response.isSuccess) {
        await fetchEmployees();
        await fetchDivisions();
        return true;
      } else {
        _setError(response.message ?? 'Gagal memperbarui karyawan.');
        return false;
      }
    } catch (e) {
      _setError(e.toString());
      return false;
    } finally {
      _setLoading(false);
    }
  }

  /// Delete / revoke employee membership
  Future<bool> removeEmployee(String membershipId) async {
    _setLoading(true);
    _setError(null);

    try {
      final response = await apiClient.delete<dynamic>(
        '/api/v1/employees/$membershipId',
      );

      if (response.isSuccess) {
        await fetchEmployees();
        await fetchDivisions();
        return true;
      } else {
        _setError(response.message ?? 'Gagal menghapus karyawan.');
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
