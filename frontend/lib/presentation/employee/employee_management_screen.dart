import 'package:flutter/material.dart';
import '../../core/employee/employee_models.dart';
import '../../core/employee/employee_service.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_theme.dart';
import '../common/app_workspace_shell.dart';

class EmployeeManagementScreen extends StatefulWidget {
  final EmployeeService employeeService;
  final TenantService tenantService;

  const EmployeeManagementScreen({
    super.key,
    required this.employeeService,
    required this.tenantService,
  });

  @override
  State<EmployeeManagementScreen> createState() =>
      _EmployeeManagementScreenState();
}

class _EmployeeManagementScreenState extends State<EmployeeManagementScreen>
    with SingleTickerProviderStateMixin {
  final _searchController = TextEditingController();
  late final TabController _tabController;
  String? _selectedDivisionFilter;

  @override
  void initState() {
    super.initState();
    _tabController = TabController(length: 2, vsync: this);
    widget.employeeService.addListener(_onServiceChanged);
    _loadData();
  }

  @override
  void dispose() {
    widget.employeeService.removeListener(_onServiceChanged);
    _searchController.dispose();
    _tabController.dispose();
    super.dispose();
  }

  void _onServiceChanged() {
    if (mounted) setState(() {});
  }

  Future<void> _loadData() async {
    await Future.wait([
      widget.employeeService.fetchRoles(),
      widget.employeeService.fetchDivisions(),
      widget.employeeService.fetchPermissionsCatalog(),
      widget.employeeService.fetchEmployees(divisionId: _selectedDivisionFilter),
    ]);
    if (widget.tenantService.outlets.isEmpty) {
      await widget.tenantService.loadOutlets();
    }
  }

  void _applyFilter() {
    widget.employeeService.fetchEmployees(
      divisionId: _selectedDivisionFilter,
      search: _searchController.text.trim(),
    );
  }

  Set<String> _divisionPermissionsUnion(Set<String> selectedDivisionIds) {
    final perms = <String>{};
    for (final div in widget.employeeService.divisions) {
      if (selectedDivisionIds.contains(div.id)) {
        perms.addAll(div.permissions);
      }
    }
    return perms;
  }

  @override
  Widget build(BuildContext context) {
    final service = widget.employeeService;
    final employees = service.employees;
    final divisions = service.divisions;
    final insideShell = AppWorkspaceShellScope.maybeOf(context) != null;

    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        automaticallyImplyLeading: !insideShell,
        title: const Text('Karyawan, Divisi & Hak Akses'),
        bottom: TabBar(
          controller: _tabController,
          tabs: const [
            Tab(icon: Icon(Icons.people_outline, size: 18), text: 'Daftar Karyawan'),
            Tab(icon: Icon(Icons.workspaces_outline, size: 18), text: 'Divisi & Hak Akses'),
          ],
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.refresh),
            onPressed: _loadData,
            tooltip: 'Segarkan',
          ),
        ],
      ),
      body: Column(
        children: [
          if (service.errorMessage != null)
            Container(
              color: Colors.red.shade50,
              padding: const EdgeInsets.all(12),
              child: Row(
                children: [
                  Icon(Icons.error_outline, color: Colors.red.shade700),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      service.errorMessage!,
                      style: TextStyle(color: Colors.red.shade900),
                    ),
                  ),
                ],
              ),
            ),
          Expanded(
            child: TabBarView(
              controller: _tabController,
              children: [
                _buildEmployeesTab(service, employees, divisions),
                _buildDivisionsTab(service, divisions),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildEmployeesTab(
    EmployeeService service,
    List<EmployeeModel> employees,
    List<DivisionModel> divisions,
  ) {
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.all(16),
          child: Wrap(
            spacing: 12,
            runSpacing: 10,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              SizedBox(
                width: 280,
                child: TextField(
                  controller: _searchController,
                  decoration: InputDecoration(
                    hintText: 'Cari nama, email, telepon...',
                    prefixIcon: const Icon(Icons.search, size: 19),
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(8),
                    ),
                    isDense: true,
                  ),
                  onSubmitted: (_) => _applyFilter(),
                ),
              ),
              SizedBox(
                width: 240,
                child: DropdownButtonFormField<String?>(
                  initialValue: _selectedDivisionFilter,
                  isDense: true,
                  isExpanded: true,
                  decoration: const InputDecoration(
                    labelText: 'Filter Divisi',
                    border: OutlineInputBorder(),
                  ),
                  items: [
                    const DropdownMenuItem(
                      value: null,
                      child: Text('Semua Divisi', overflow: TextOverflow.ellipsis),
                    ),
                    ...divisions.map(
                      (d) => DropdownMenuItem(
                        value: d.id,
                        child: Text(d.name, overflow: TextOverflow.ellipsis),
                      ),
                    ),
                  ],
                  onChanged: (val) {
                    setState(() => _selectedDivisionFilter = val);
                    _applyFilter();
                  },
                ),
              ),
              FilledButton.icon(
                onPressed: _showAddEmployeeDialog,
                icon: const Icon(Icons.person_add, size: 18),
                label: const Text('Tambah Karyawan'),
              ),
            ],
          ),
        ),
        Expanded(
          child: service.isLoading && employees.isEmpty
              ? const Center(child: CircularProgressIndicator())
              : employees.isEmpty
                  ? Center(
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        children: [
                          Icon(
                            Icons.people_outline,
                            size: 64,
                            color: Colors.grey.shade400,
                          ),
                          const SizedBox(height: 16),
                          const Text(
                            'Belum ada karyawan terdaftar',
                            style: TextStyle(fontSize: 16, fontWeight: FontWeight.bold),
                          ),
                          const SizedBox(height: 8),
                          const Text(
                            'Tambahkan akun karyawan dan pilih 1 atau beberapa divisi kerja.',
                            style: TextStyle(color: Colors.grey),
                          ),
                        ],
                      ),
                    )
                  : ListView.separated(
                      padding: const EdgeInsets.fromLTRB(16, 0, 16, 24),
                      itemCount: employees.length,
                      separatorBuilder: (_, _) => const SizedBox(height: 12),
                      itemBuilder: (context, index) =>
                          _buildEmployeeCard(employees[index]),
                    ),
        ),
      ],
    );
  }

  Widget _buildEmployeeCard(EmployeeModel emp) {
    final badgeColor = emp.isOwner ? AppColors.primary : AppColors.emerald;

    return Card(
      elevation: 0,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: const BorderSide(color: AppColors.border),
      ),
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                CircleAvatar(
                  backgroundColor: badgeColor.withValues(alpha: 0.12),
                  child: Text(
                    emp.name.isNotEmpty ? emp.name[0].toUpperCase() : '?',
                    style: TextStyle(
                      color: badgeColor,
                      fontWeight: FontWeight.bold,
                    ),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        emp.name,
                        style: const TextStyle(
                          fontSize: 15.5,
                          fontWeight: FontWeight.bold,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        emp.phoneNumber != null && emp.phoneNumber!.isNotEmpty
                            ? '${emp.email} • ${emp.phoneNumber}'
                            : emp.email,
                        style: TextStyle(
                          color: Colors.grey.shade600,
                          fontSize: 13,
                        ),
                      ),
                      const SizedBox(height: 8),
                      Wrap(
                        spacing: 6,
                        runSpacing: 6,
                        children: [
                          if (emp.isOwner)
                            _pillChip('Pemilik Usaha (Akses Penuh)', AppColors.primary)
                          else if (emp.divisions.isEmpty)
                            _pillChip(
                              emp.role.name.isEmpty ? 'Karyawan' : emp.role.name,
                              Colors.blueGrey,
                            )
                          else
                            ...emp.divisions.map(
                              (d) => _pillChip(d.name, AppColors.emerald),
                            ),
                          if (emp.customPermissions.isNotEmpty && !emp.isOwner)
                            _pillChip(
                              '+${emp.customPermissions.length} izin khusus',
                              AppColors.amber,
                            ),
                          if (emp.status != 'active')
                            _pillChip('Nonaktif', AppColors.rose),
                        ],
                      ),
                    ],
                  ),
                ),
              ],
            ),
            const Divider(height: 22),
            Row(
              children: [
                Icon(Icons.storefront, size: 16, color: Colors.grey.shade600),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    emp.outletAccess == 'all'
                        ? 'Akses: Semua Cabang'
                        : 'Akses: ${emp.permittedOutlets.isEmpty ? "${emp.assignedOutletIds.length} cabang" : emp.permittedOutlets.map((o) => o.name).join(", ")}',
                    style: TextStyle(fontSize: 13, color: Colors.grey.shade700),
                  ),
                ),
                if (!emp.isOwner) ...[
                  OutlinedButton.icon(
                    icon: const Icon(Icons.tune_rounded, size: 16),
                    label: const Text('Atur Divisi & Izin'),
                    onPressed: () => _showEditEmployeeDialog(emp),
                  ),
                  const SizedBox(width: 8),
                  IconButton(
                    icon: const Icon(Icons.delete_outline, color: Colors.red),
                    onPressed: () => _confirmRemoveEmployee(emp),
                    tooltip: 'Hapus Karyawan',
                  ),
                ],
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildDivisionsTab(
    EmployeeService service,
    List<DivisionModel> divisions,
  ) {
    return Column(
      children: [
        Container(
          margin: const EdgeInsets.fromLTRB(16, 16, 16, 8),
          padding: const EdgeInsets.all(14),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(12),
            border: Border.all(color: AppColors.border),
          ),
          child: Row(
            children: [
              const Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      'Divisi & Hak Akses Fitur',
                      style: TextStyle(fontSize: 15, fontWeight: FontWeight.w700),
                    ),
                    SizedBox(height: 2),
                    Text(
                      'Buat divisi sesuai kebutuhan toko (misal: Kasir, Gudang, Dapur). Karyawan bisa merangkap 2 divisi atau lebih sekaligus.',
                      style: TextStyle(fontSize: 12.8, color: AppColors.textSecondary),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 12),
              FilledButton.icon(
                onPressed: () => _showDivisionDialog(),
                icon: const Icon(Icons.add_rounded, size: 18),
                label: const Text('Buat Divisi'),
              ),
            ],
          ),
        ),
        Expanded(
          child: service.isLoading && divisions.isEmpty
              ? const Center(child: CircularProgressIndicator())
              : ListView.separated(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 24),
                  itemCount: divisions.length,
                  separatorBuilder: (_, _) => const SizedBox(height: 10),
                  itemBuilder: (context, idx) {
                    final div = divisions[idx];
                    final matchedLabels = <String>[];
                    for (final grp in service.permissionGroups) {
                      for (final item in grp.items) {
                        if (item.grants.any(div.permissions.contains)) {
                          matchedLabels.add(item.label);
                        }
                      }
                    }

                    return Card(
                      elevation: 0,
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(12),
                        side: const BorderSide(color: AppColors.border),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Row(
                              children: [
                                Expanded(
                                  child: Column(
                                    crossAxisAlignment: CrossAxisAlignment.start,
                                    children: [
                                      Text(
                                        div.name,
                                        style: const TextStyle(
                                          fontSize: 15.5,
                                          fontWeight: FontWeight.w700,
                                        ),
                                      ),
                                      if (div.description != null &&
                                          div.description!.isNotEmpty)
                                        Text(
                                          div.description!,
                                          style: const TextStyle(
                                            fontSize: 12.8,
                                            color: AppColors.textSecondary,
                                          ),
                                        ),
                                    ],
                                  ),
                                ),
                                _pillChip('${div.memberCount} karyawan', AppColors.primary),
                                const SizedBox(width: 8),
                                OutlinedButton.icon(
                                  icon: const Icon(Icons.edit_outlined, size: 16),
                                  label: const Text('Ubah Izin'),
                                  onPressed: () => _showDivisionDialog(division: div),
                                ),
                                if (!div.isDefault) ...[
                                  const SizedBox(width: 4),
                                  IconButton(
                                    icon: const Icon(Icons.delete_outline, color: Colors.red),
                                    tooltip: 'Hapus Divisi',
                                    onPressed: () async {
                                      await widget.employeeService.deleteDivision(div.id);
                                    },
                                  ),
                                ],
                              ],
                            ),
                            if (matchedLabels.isNotEmpty) ...[
                              const SizedBox(height: 10),
                              Wrap(
                                spacing: 6,
                                runSpacing: 6,
                                children: matchedLabels
                                    .map((lbl) => _pillChip(lbl, AppColors.emerald))
                                    .toList(),
                              ),
                            ],
                          ],
                        ),
                      ),
                    );
                  },
                ),
        ),
      ],
    );
  }

  Widget _pillChip(String text, Color color) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
      decoration: BoxDecoration(
        color: color.withValues(alpha: 0.1),
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: color.withValues(alpha: 0.35)),
      ),
      child: Text(
        text,
        style: TextStyle(
          color: color,
          fontSize: 11.8,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }

  Future<void> _showDivisionDialog({DivisionModel? division}) async {
    final nameCtrl = TextEditingController(text: division?.name ?? '');
    final descCtrl = TextEditingController(text: division?.description ?? '');
    final selectedPerms = Set<String>.from(division?.permissions ?? const []);

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) {
          final groups = widget.employeeService.permissionGroups;

          return AlertDialog(
            title: Text(division == null ? 'Buat Divisi Baru' : 'Ubah Divisi & Hak Akses'),
            content: SingleChildScrollView(
              child: SizedBox(
                width: 520,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    TextField(
                      controller: nameCtrl,
                      decoration: const InputDecoration(
                        labelText: 'Nama Divisi *',
                        hintText: 'Contoh: Kasir & Gudang, Staff Malam',
                        isDense: true,
                      ),
                    ),
                    const SizedBox(height: 12),
                    TextField(
                      controller: descCtrl,
                      decoration: const InputDecoration(
                        labelText: 'Keterangan Tugas (opsional)',
                        isDense: true,
                      ),
                    ),
                    const SizedBox(height: 16),
                    const Text(
                      'Fitur yang Diizinkan untuk Divisi Ini:',
                      style: TextStyle(fontWeight: FontWeight.w700, fontSize: 14),
                    ),
                    const SizedBox(height: 8),
                    ...groups.map((grp) {
                      return Container(
                        margin: const EdgeInsets.only(bottom: 10),
                        padding: const EdgeInsets.all(10),
                        decoration: BoxDecoration(
                          color: AppColors.canvas,
                          borderRadius: BorderRadius.circular(10),
                          border: Border.all(color: AppColors.border),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              grp.group,
                              style: const TextStyle(
                                fontWeight: FontWeight.w700,
                                fontSize: 13,
                                color: AppColors.primary,
                              ),
                            ),
                            const SizedBox(height: 4),
                            ...grp.items.map((item) {
                              final checked = item.grants.every(selectedPerms.contains);
                              return CheckboxListTile(
                                dense: true,
                                contentPadding: EdgeInsets.zero,
                                value: checked,
                                title: Text(
                                  item.label,
                                  style: const TextStyle(
                                    fontSize: 13.2,
                                    fontWeight: FontWeight.w600,
                                  ),
                                ),
                                subtitle: Text(
                                  item.description,
                                  style: const TextStyle(fontSize: 11.8),
                                ),
                                onChanged: (val) {
                                  setDialogState(() {
                                    if (val == true) {
                                      selectedPerms.addAll(item.grants);
                                    } else {
                                      selectedPerms.removeAll(item.grants);
                                    }
                                  });
                                },
                              );
                            }),
                          ],
                        ),
                      );
                    }),
                  ],
                ),
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(ctx),
                child: const Text('Batal'),
              ),
              FilledButton(
                onPressed: () async {
                  if (nameCtrl.text.trim().length < 2) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(content: Text('Nama divisi minimal 2 karakter.')),
                    );
                    return;
                  }
                  Navigator.pop(ctx);
                  if (division == null) {
                    await widget.employeeService.createDivision(
                      name: nameCtrl.text,
                      description: descCtrl.text,
                      permissions: selectedPerms.toList(),
                    );
                  } else {
                    await widget.employeeService.updateDivision(
                      divisionId: division.id,
                      name: nameCtrl.text,
                      description: descCtrl.text,
                      permissions: selectedPerms.toList(),
                    );
                  }
                },
                child: const Text('Simpan Divisi'),
              ),
            ],
          );
        },
      ),
    );
  }

  void _showAddEmployeeDialog() {
    _showEmployeeFormDialog(existing: null);
  }

  void _showEditEmployeeDialog(EmployeeModel emp) {
    _showEmployeeFormDialog(existing: emp);
  }

  Future<void> _showEmployeeFormDialog({EmployeeModel? existing}) async {
    final isEdit = existing != null;
    final nameCtrl = TextEditingController(text: existing?.name ?? '');
    final emailCtrl = TextEditingController(text: existing?.email ?? '');
    final phoneCtrl = TextEditingController(text: existing?.phoneNumber ?? '');
    final passCtrl = TextEditingController();

    String status = existing?.status ?? 'active';
    String outletAccess = existing?.outletAccess ?? 'all';
    final selectedOutletIds = Set<String>.from(existing?.assignedOutletIds ?? const []);
    final selectedDivisionIds = Set<String>.from(existing?.divisionIds ?? const []);
    final customPerms = Set<String>.from(existing?.customPermissions ?? const []);

    // Pre-select first division on new employee if available
    if (!isEdit && selectedDivisionIds.isEmpty && widget.employeeService.divisions.isNotEmpty) {
      selectedDivisionIds.add(widget.employeeService.divisions.first.id);
    }

    await showDialog<void>(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setDialogState) {
          final divisions = widget.employeeService.divisions;
          final groups = widget.employeeService.permissionGroups;
          final divUnion = _divisionPermissionsUnion(selectedDivisionIds);

          return AlertDialog(
            title: Text(isEdit ? 'Atur Karyawan: ${existing.name}' : 'Tambah Karyawan Baru'),
            content: SingleChildScrollView(
              child: SizedBox(
                width: 540,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    TextField(
                      controller: nameCtrl,
                      decoration: const InputDecoration(
                        labelText: 'Nama Lengkap *',
                        isDense: true,
                      ),
                    ),
                    const SizedBox(height: 10),
                    if (!isEdit) ...[
                      TextField(
                        controller: emailCtrl,
                        keyboardType: TextInputType.emailAddress,
                        decoration: const InputDecoration(
                          labelText: 'Email Login Karyawan *',
                          isDense: true,
                        ),
                      ),
                      const SizedBox(height: 10),
                    ],
                    TextField(
                      controller: phoneCtrl,
                      keyboardType: TextInputType.phone,
                      decoration: const InputDecoration(
                        labelText: 'Nomor WhatsApp / Telepon',
                        isDense: true,
                      ),
                    ),
                    const SizedBox(height: 10),
                    TextField(
                      controller: passCtrl,
                      obscureText: true,
                      decoration: InputDecoration(
                        labelText: isEdit
                            ? 'Ganti Kata Sandi (kosongkan jika tetap)'
                            : 'Kata Sandi Awal (min. 8 karakter, default SeWaroeng123)',
                        isDense: true,
                      ),
                    ),
                    if (isEdit) ...[
                      const SizedBox(height: 12),
                      DropdownButtonFormField<String>(
                        initialValue: status,
                        decoration: const InputDecoration(
                          labelText: 'Status Akun',
                          isDense: true,
                        ),
                        items: const [
                          DropdownMenuItem(value: 'active', child: Text('Aktif')),
                          DropdownMenuItem(value: 'suspended', child: Text('Nonaktif / Ditangguhkan')),
                        ],
                        onChanged: (v) {
                          if (v != null) setDialogState(() => status = v);
                        },
                      ),
                    ],
                    const SizedBox(height: 16),

                    // MULTI-DIVISION SECTION
                    Row(
                      children: [
                        const Expanded(
                          child: Text(
                            'Divisi Kerja (Bisa pilih lebih dari 1):',
                            style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13.8),
                          ),
                        ),
                        TextButton.icon(
                          icon: const Icon(Icons.add, size: 16),
                          label: const Text('Buat Divisi'),
                          onPressed: () async {
                            await _showDivisionDialog();
                            setDialogState(() {});
                          },
                        ),
                      ],
                    ),
                    const SizedBox(height: 6),
                    Wrap(
                      spacing: 8,
                      runSpacing: 8,
                      children: divisions.map((div) {
                        final selected = selectedDivisionIds.contains(div.id);
                        return FilterChip(
                          label: Text(div.name),
                          selected: selected,
                          selectedColor: AppColors.emeraldSoft,
                          checkmarkColor: AppColors.emerald,
                          onSelected: (val) {
                            setDialogState(() {
                              if (val) {
                                selectedDivisionIds.add(div.id);
                              } else {
                                selectedDivisionIds.remove(div.id);
                              }
                            });
                          },
                        );
                      }).toList(),
                    ),
                    const SizedBox(height: 16),

                    // OUTLET ACCESS
                    const Text(
                      'Akses Cabang:',
                      style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13.8),
                    ),
                    RadioGroup<String>(
                      groupValue: outletAccess,
                      onChanged: (val) {
                        if (val != null) setDialogState(() => outletAccess = val);
                      },
                      child: const Row(
                        children: [
                          Expanded(
                            child: RadioListTile<String>(
                              dense: true,
                              contentPadding: EdgeInsets.zero,
                              title: Text('Semua Cabang'),
                              value: 'all',
                            ),
                          ),
                          Expanded(
                            child: RadioListTile<String>(
                              dense: true,
                              contentPadding: EdgeInsets.zero,
                              title: Text('Cabang Tertentu'),
                              value: 'specific',
                            ),
                          ),
                        ],
                      ),
                    ),
                    if (outletAccess == 'specific')
                      Wrap(
                        spacing: 8,
                        children: widget.tenantService.outlets.map((outlet) {
                          return FilterChip(
                            label: Text(outlet.name),
                            selected: selectedOutletIds.contains(outlet.id),
                            onSelected: (checked) {
                              setDialogState(() {
                                if (checked) {
                                  selectedOutletIds.add(outlet.id);
                                } else {
                                  selectedOutletIds.remove(outlet.id);
                                }
                              });
                            },
                          );
                        }).toList(),
                      ),
                    const SizedBox(height: 16),

                    // PER-FEATURE PERMISSIONS (FROM DIVISIONS + EXTRA CUSTOM USER PERMS)
                    const Text(
                      'Hak Akses Fitur (Otomatis dari Divisi + Izin Tambahan User):',
                      style: TextStyle(fontWeight: FontWeight.w700, fontSize: 13.8),
                    ),
                    const SizedBox(height: 4),
                    const Text(
                      'Centang fitur tambahan di luar divisi jika karyawan ini merangkap tugas khusus.',
                      style: TextStyle(fontSize: 12, color: AppColors.textSecondary),
                    ),
                    const SizedBox(height: 8),
                    ...groups.map((grp) {
                      return Container(
                        margin: const EdgeInsets.only(bottom: 8),
                        padding: const EdgeInsets.all(10),
                        decoration: BoxDecoration(
                          color: AppColors.canvas,
                          borderRadius: BorderRadius.circular(10),
                          border: Border.all(color: AppColors.border),
                        ),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              grp.group,
                              style: const TextStyle(
                                fontWeight: FontWeight.w700,
                                fontSize: 12.8,
                                color: AppColors.primary,
                              ),
                            ),
                            ...grp.items.map((item) {
                              final fromDivision = item.grants.every(divUnion.contains);
                              final fromCustom = item.grants.every(customPerms.contains);
                              final effective = fromDivision || fromCustom;

                              return CheckboxListTile(
                                dense: true,
                                contentPadding: EdgeInsets.zero,
                                value: effective,
                                title: Row(
                                  children: [
                                    Expanded(
                                      child: Text(
                                        item.label,
                                        style: const TextStyle(
                                          fontSize: 13,
                                          fontWeight: FontWeight.w600,
                                        ),
                                      ),
                                    ),
                                    if (fromDivision)
                                      _pillChip('Ikut Divisi', AppColors.emerald)
                                    else if (fromCustom)
                                      _pillChip('Izin Khusus', AppColors.amber),
                                  ],
                                ),
                                subtitle: Text(
                                  item.description,
                                  style: const TextStyle(fontSize: 11.5),
                                ),
                                onChanged: fromDivision
                                    ? null
                                    : (val) {
                                        setDialogState(() {
                                          if (val == true) {
                                            customPerms.addAll(item.grants);
                                          } else {
                                            customPerms.removeAll(item.grants);
                                          }
                                        });
                                      },
                              );
                            }),
                          ],
                        ),
                      );
                    }),
                  ],
                ),
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(ctx),
                child: const Text('Batal'),
              ),
              FilledButton(
                onPressed: () async {
                  if (nameCtrl.text.trim().isEmpty ||
                      (!isEdit && emailCtrl.text.trim().isEmpty)) {
                    ScaffoldMessenger.of(context).showSnackBar(
                      const SnackBar(
                        content: Text('Nama lengkap dan email wajib diisi.'),
                      ),
                    );
                    return;
                  }
                  Navigator.pop(ctx);
                  if (isEdit) {
                    await widget.employeeService.updateEmployee(
                      membershipId: existing.id,
                      name: nameCtrl.text,
                      phoneNumber: phoneCtrl.text,
                      password: passCtrl.text.trim().isNotEmpty ? passCtrl.text.trim() : null,
                      divisionIds: selectedDivisionIds.toList(),
                      customPermissions: customPerms.toList(),
                      status: status,
                      outletAccess: outletAccess,
                      assignedOutletIds: outletAccess == 'specific'
                          ? selectedOutletIds.toList()
                          : const [],
                    );
                  } else {
                    await widget.employeeService.addEmployee(
                      name: nameCtrl.text,
                      email: emailCtrl.text,
                      phoneNumber: phoneCtrl.text,
                      password: passCtrl.text.trim().isNotEmpty ? passCtrl.text.trim() : null,
                      divisionIds: selectedDivisionIds.toList(),
                      customPermissions: customPerms.toList(),
                      outletAccess: outletAccess,
                      assignedOutletIds: outletAccess == 'specific'
                          ? selectedOutletIds.toList()
                          : const [],
                    );
                  }
                },
                child: Text(isEdit ? 'Simpan Perubahan' : 'Tambahkan Karyawan'),
              ),
            ],
          );
        },
      ),
    );
  }

  void _confirmRemoveEmployee(EmployeeModel emp) {
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Hapus Karyawan?'),
        content: Text(
          'Akses ${emp.name} (${emp.email}) akan dicabut dari usaha ini.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Batal'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(backgroundColor: Colors.red),
            onPressed: () async {
              Navigator.pop(ctx);
              await widget.employeeService.removeEmployee(emp.id);
            },
            child: const Text('Ya, Cabut Akses'),
          ),
        ],
      ),
    );
  }
}
