class EmployeeRoleModel {
  final String id;
  final String name;
  final String slug;
  final String? description;
  final List<String> permissions;

  const EmployeeRoleModel({
    required this.id,
    required this.name,
    required this.slug,
    this.description,
    this.permissions = const [],
  });

  factory EmployeeRoleModel.fromJson(Map<String, dynamic> json) {
    return EmployeeRoleModel(
      id: json['id'] as String? ?? '',
      name: json['name'] as String? ?? '',
      slug: json['slug'] as String? ?? '',
      description: json['description'] as String?,
      permissions: (json['permissions'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'slug': slug,
        'description': description,
        'permissions': permissions,
      };
}

class DivisionModel {
  final String id;
  final String name;
  final String slug;
  final String? description;
  final List<String> permissions;
  final bool isDefault;
  final int memberCount;

  const DivisionModel({
    required this.id,
    required this.name,
    required this.slug,
    this.description,
    this.permissions = const [],
    this.isDefault = false,
    this.memberCount = 0,
  });

  factory DivisionModel.fromJson(Map<String, dynamic> json) {
    return DivisionModel(
      id: json['id'] as String? ?? '',
      name: json['name'] as String? ?? '',
      slug: json['slug'] as String? ?? '',
      description: json['description'] as String?,
      permissions: (json['permissions'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      isDefault: json['is_default'] as bool? ?? false,
      memberCount: (json['member_count'] as num?)?.toInt() ?? 0,
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'slug': slug,
        'description': description,
        'permissions': permissions,
        'is_default': isDefault,
        'member_count': memberCount,
      };
}

class PermissionCatalogItem {
  final String key;
  final String label;
  final String description;
  final List<String> grants;

  const PermissionCatalogItem({
    required this.key,
    required this.label,
    required this.description,
    required this.grants,
  });

  factory PermissionCatalogItem.fromJson(Map<String, dynamic> json) {
    return PermissionCatalogItem(
      key: json['key'] as String? ?? '',
      label: json['label'] as String? ?? '',
      description: json['description'] as String? ?? '',
      grants: (json['grants'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
    );
  }
}

class PermissionCatalogGroup {
  final String group;
  final List<PermissionCatalogItem> items;

  const PermissionCatalogGroup({
    required this.group,
    required this.items,
  });

  factory PermissionCatalogGroup.fromJson(Map<String, dynamic> json) {
    return PermissionCatalogGroup(
      group: json['group'] as String? ?? '',
      items: (json['items'] as List<dynamic>?)
              ?.map(
                (e) => PermissionCatalogItem.fromJson(
                  e as Map<String, dynamic>,
                ),
              )
              .toList() ??
          const [],
    );
  }
}

class PermittedOutletModel {
  final String id;
  final String name;

  const PermittedOutletModel({required this.id, required this.name});

  factory PermittedOutletModel.fromJson(Map<String, dynamic> json) {
    return PermittedOutletModel(
      id: json['id'] as String? ?? '',
      name: json['name'] as String? ?? '',
    );
  }

  Map<String, dynamic> toJson() => {'id': id, 'name': name};
}

class EmployeeModel {
  final String id;
  final String userId;
  final String name;
  final String email;
  final String? phoneNumber;
  final EmployeeRoleModel role;
  final List<DivisionModel> divisions;
  final List<String> divisionIds;
  final List<String> customPermissions;
  final List<String> effectivePermissions;
  final String status;
  final String outletAccess;
  final List<String> assignedOutletIds;
  final List<PermittedOutletModel> permittedOutlets;
  final String? createdAt;

  const EmployeeModel({
    required this.id,
    required this.userId,
    required this.name,
    required this.email,
    this.phoneNumber,
    required this.role,
    this.divisions = const [],
    this.divisionIds = const [],
    this.customPermissions = const [],
    this.effectivePermissions = const [],
    this.status = 'active',
    this.outletAccess = 'all',
    this.assignedOutletIds = const [],
    this.permittedOutlets = const [],
    this.createdAt,
  });

  bool get isActive => status == 'active';
  bool get isOwner => role.slug == 'owner';
  bool get isManager => role.slug == 'manager';
  bool get isCashier => role.slug == 'cashier';

  String get divisionsSummary {
    if (isOwner) return 'Pemilik Usaha';
    if (divisions.isNotEmpty) {
      return divisions.map((d) => d.name).join(' • ');
    }
    return role.name.isNotEmpty ? role.name : 'Karyawan';
  }

  factory EmployeeModel.fromJson(Map<String, dynamic> json) {
    final parsedRole = json['role'] is Map<String, dynamic>
        ? EmployeeRoleModel.fromJson(json['role'] as Map<String, dynamic>)
        : EmployeeRoleModel(
            id: json['role_id'] as String? ?? '',
            name: json['role_name'] as String? ??
                (json['role']?.toString() ?? 'Karyawan'),
            slug: json['role_slug'] as String? ??
                (json['role']?.toString() ?? 'staff'),
          );

    final parsedDivs = (json['divisions'] as List<dynamic>?)
            ?.map((e) => DivisionModel.fromJson(e as Map<String, dynamic>))
            .toList() ??
        const [];

    return EmployeeModel(
      id: json['id'] as String? ?? '',
      userId: json['user_id'] as String? ?? '',
      name: json['name'] as String? ?? '',
      email: json['email'] as String? ?? '',
      phoneNumber: json['phone_number'] as String?,
      role: parsedRole,
      divisions: parsedDivs,
      divisionIds: (json['division_ids'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          parsedDivs.map((d) => d.id).toList(),
      customPermissions: (json['custom_permissions'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      effectivePermissions: (json['effective_permissions'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          parsedRole.permissions,
      status: json['status'] as String? ?? 'active',
      outletAccess: json['outlet_access'] as String? ?? 'all',
      assignedOutletIds: (json['assigned_outlet_ids'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      permittedOutlets: (json['permitted_outlets'] as List<dynamic>?)
              ?.map(
                (e) => PermittedOutletModel.fromJson(e as Map<String, dynamic>),
              )
              .toList() ??
          const [],
      createdAt: json['created_at'] as String?,
    );
  }

  Map<String, dynamic> toJson() => {
        'id': id,
        'user_id': userId,
        'name': name,
        'email': email,
        'phone_number': phoneNumber,
        'role': role.toJson(),
        'divisions': divisions.map((d) => d.toJson()).toList(),
        'division_ids': divisionIds,
        'custom_permissions': customPermissions,
        'effective_permissions': effectivePermissions,
        'status': status,
        'outlet_access': outletAccess,
        'assigned_outlet_ids': assignedOutletIds,
        'permitted_outlets': permittedOutlets.map((o) => o.toJson()).toList(),
        'created_at': createdAt,
      };
}
