import 'package:flutter/material.dart';
import '../../core/catalog/catalog_service.dart';
import '../../core/catalog/product_model.dart';
import '../../core/tenant/tenant_service.dart';
import '../../core/theme/app_theme.dart';
import '../common/app_workspace_shell.dart';
import 'category_management_sheet.dart';
import 'modifier_management_sheet.dart';
import 'product_form_screen.dart';

class CatalogScreen extends StatefulWidget {
  final CatalogService catalogService;
  final TenantService tenantService;

  const CatalogScreen({
    super.key,
    required this.catalogService,
    required this.tenantService,
  });

  @override
  State<CatalogScreen> createState() => _CatalogScreenState();
}

class _CatalogScreenState extends State<CatalogScreen> {
  final _searchController = TextEditingController();

  @override
  void initState() {
    super.initState();
    _loadInitialData();
  }

  void _loadInitialData() {
    widget.catalogService.fetchCategories();
    widget.catalogService.fetchProducts(
      outletId: widget.tenantService.activeOutlet?.id,
    );
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  void _openCategoryManagement() {
    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) =>
          CategoryManagementSheet(catalogService: widget.catalogService),
    );
  }

  void _openModifierManagement() {
    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Colors.transparent,
      builder: (_) =>
          ModifierManagementSheet(catalogService: widget.catalogService),
    );
  }

  Future<void> _openProductForm([ProductModel? existing]) async {
    final result = await Navigator.of(context).push(
      MaterialPageRoute(
        builder: (_) => ProductFormScreen(
          catalogService: widget.catalogService,
          tenantService: widget.tenantService,
          existingProduct: existing,
        ),
      ),
    );

    if (result == true) {
      widget.catalogService.fetchProducts(
        outletId: widget.tenantService.activeOutlet?.id,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final insideShell = AppWorkspaceShellScope.maybeOf(context) != null;
    return Scaffold(
      backgroundColor: AppColors.canvas,
      appBar: AppBar(
        automaticallyImplyLeading: !insideShell,
        title: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Katalog Produk',
              style: TextStyle(
                fontWeight: FontWeight.w800,
                fontSize: 18,
                color: AppColors.textPrimary,
              ),
            ),
            Text(
              widget.tenantService.activeTenant?.name ?? 'SeWaroeng Merchant',
              style: const TextStyle(
                fontSize: 12.5,
                color: AppColors.textSecondary,
              ),
            ),
          ],
        ),
        backgroundColor: AppColors.surface,
        foregroundColor: AppColors.textPrimary,
        actions: [
          IconButton(
            tooltip: 'Kelola Kategori',
            icon: const Icon(Icons.category_outlined, color: AppColors.emerald),
            onPressed: _openCategoryManagement,
          ),
          IconButton(
            tooltip: 'Kelola Modifier',
            icon: const Icon(Icons.tune_rounded, color: AppColors.emerald),
            onPressed: _openModifierManagement,
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        onPressed: () => _openProductForm(),
        backgroundColor: AppColors.emerald,
        foregroundColor: Colors.white,
        icon: const Icon(Icons.add_rounded),
        label: const Text(
          'Tambah Produk',
          style: TextStyle(fontWeight: FontWeight.w800),
        ),
      ),
      body: AnimatedBuilder(
        animation: Listenable.merge([
          widget.catalogService,
          widget.tenantService,
        ]),
        builder: (context, _) {
          final service = widget.catalogService;
          final categories = service.categories;
          final products = service.products;
          final outlets = widget.tenantService.outlets;
          final activeOutlet = widget.tenantService.activeOutlet;

          return RefreshIndicator(
            onRefresh: () async {
              await service.fetchCategories();
              await service.fetchProducts(outletId: activeOutlet?.id);
            },
            child: Column(
              children: [
                // Top Filter & Search Section
                Container(
                  color: Colors.white,
                  padding: const EdgeInsets.symmetric(
                    horizontal: 16,
                    vertical: 12,
                  ),
                  child: Column(
                    children: [
                      // Search Bar
                      TextField(
                        controller: _searchController,
                        decoration: InputDecoration(
                          hintText: 'Cari nama produk, SKU, barcode...',
                          prefixIcon: const Icon(
                            Icons.search,
                            color: Color(0xFF64748B),
                          ),
                          suffixIcon: _searchController.text.isNotEmpty
                              ? IconButton(
                                  icon: const Icon(Icons.clear),
                                  onPressed: () {
                                    _searchController.clear();
                                    service.setSearchQuery(null);
                                  },
                                )
                              : null,
                          isDense: true,
                          filled: true,
                          fillColor: const Color(0xFFF1F5F9),
                          border: OutlineInputBorder(
                            borderRadius: BorderRadius.circular(10),
                            borderSide: BorderSide.none,
                          ),
                        ),
                        onSubmitted: (val) => service.setSearchQuery(
                          val.trim().isEmpty ? null : val.trim(),
                        ),
                      ),

                      // Outlet Selector if multiple outlets exist
                      if (outlets.length > 1) ...[
                        const SizedBox(height: 8),
                        Row(
                          children: [
                            const Icon(
                              Icons.storefront,
                              size: 16,
                              color: Color(0xFF64748B),
                            ),
                            const SizedBox(width: 6),
                            const Text(
                              'Harga & Stok Outlet:',
                              style: TextStyle(
                                fontSize: 12,
                                color: Color(0xFF64748B),
                              ),
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: DropdownButton<String?>(
                                value:
                                    service.selectedOutletId ??
                                    activeOutlet?.id,
                                isDense: true,
                                underline: const SizedBox(),
                                style: const TextStyle(
                                  fontSize: 13,
                                  fontWeight: FontWeight.w600,
                                  color: Color(0xFF0F766E),
                                ),
                                items: [
                                  const DropdownMenuItem(
                                    value: null,
                                    child: Text('Harga Standar (Semua Outlet)'),
                                  ),
                                  ...outlets.map(
                                    (o) => DropdownMenuItem(
                                      value: o.id,
                                      child: Text(o.name),
                                    ),
                                  ),
                                ],
                                onChanged: (val) {
                                  service.setOutletContext(val);
                                },
                              ),
                            ),
                          ],
                        ),
                      ],

                      const SizedBox(height: 8),

                      // Horizontal Category Filter Chips
                      SingleChildScrollView(
                        scrollDirection: Axis.horizontal,
                        child: Row(
                          children: [
                            ChoiceChip(
                              label: const Text('Semua'),
                              selected: service.selectedCategoryId == null,
                              selectedColor: AppColors.emeraldSoft,
                              labelStyle: TextStyle(
                                color: service.selectedCategoryId == null
                                    ? AppColors.emerald
                                    : AppColors.textSecondary,
                                fontWeight: service.selectedCategoryId == null
                                    ? FontWeight.w700
                                    : FontWeight.w600,
                              ),
                              onSelected: (_) =>
                                  service.setCategoryFilter(null),
                            ),
                            const SizedBox(width: 6),
                            ...categories.map((c) {
                              final isSelected =
                                  service.selectedCategoryId == c.id;
                              return Padding(
                                padding: const EdgeInsets.only(right: 6),
                                child: ChoiceChip(
                                  label: Text(c.name),
                                  selected: isSelected,
                                  selectedColor: AppColors.emeraldSoft,
                                  labelStyle: TextStyle(
                                    color: isSelected
                                        ? AppColors.emerald
                                        : AppColors.textSecondary,
                                    fontWeight: isSelected
                                        ? FontWeight.w700
                                        : FontWeight.w600,
                                  ),
                                  onSelected: (_) => service.setCategoryFilter(
                                    isSelected ? null : c.id,
                                  ),
                                ),
                              );
                            }),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),

                // Error message banner
                if (service.errorMessage != null)
                  Container(
                    width: double.infinity,
                    color: Colors.red.shade50,
                    padding: const EdgeInsets.symmetric(
                      horizontal: 16,
                      vertical: 8,
                    ),
                    child: Row(
                      children: [
                        Icon(
                          Icons.error_outline,
                          size: 18,
                          color: Colors.red.shade700,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: Text(
                            service.errorMessage!,
                            style: TextStyle(
                              color: Colors.red.shade800,
                              fontSize: 13,
                            ),
                          ),
                        ),
                        TextButton(
                          onPressed: () =>
                              service.fetchProducts(outletId: activeOutlet?.id),
                          child: const Text('Coba Lagi'),
                        ),
                      ],
                    ),
                  ),

                // Products List / Status
                Expanded(
                  child: service.isLoading
                      ? const Center(
                          child: CircularProgressIndicator(
                            color: Color(0xFF0F766E),
                          ),
                        )
                      : products.isEmpty
                      ? _buildEmptyState()
                      : ListView.builder(
                          padding: const EdgeInsets.only(
                            left: 16,
                            right: 16,
                            top: 12,
                            bottom: 80,
                          ),
                          itemCount: products.length,
                          itemBuilder: (context, index) {
                            final product = products[index];
                            return _buildProductCard(product);
                          },
                        ),
                ),
              ],
            ),
          );
        },
      ),
    );
  }

  Widget _buildEmptyState() {
    return Center(
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          Icon(
            Icons.inventory_2_outlined,
            size: 64,
            color: Colors.grey.shade400,
          ),
          const SizedBox(height: 16),
          const Text(
            'Belum ada produk di katalog',
            style: TextStyle(
              fontSize: 17,
              fontWeight: FontWeight.w800,
              color: AppColors.textPrimary,
            ),
          ),
          const SizedBox(height: 8),
          const Text(
            'Mulai dengan menambahkan produk pertama Anda.',
            style: TextStyle(color: AppColors.textSecondary, fontSize: 14),
          ),
          const SizedBox(height: 16),
          ElevatedButton.icon(
            onPressed: () => _openProductForm(),
            icon: const Icon(Icons.add),
            label: const Text('Tambah Produk'),
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.emerald,
              foregroundColor: Colors.white,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildProductCard(ProductModel product) {
    final variantCount = product.variants.length;
    final isAvailable = product.isAvailable;

    return Container(
      margin: const EdgeInsets.only(bottom: 12),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: AppColors.border),
        boxShadow: AppCardShadows.soft,
      ),
      child: InkWell(
        borderRadius: BorderRadius.circular(16),
        onTap: () => _openProductForm(product),
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // Product Image or Icon placeholder
              Container(
                width: 54,
                height: 54,
                decoration: BoxDecoration(
                  color: AppColors.emeraldSoft,
                  borderRadius: BorderRadius.circular(12),
                ),
                child: const Icon(
                  Icons.fastfood_outlined,
                  color: AppColors.emerald,
                  size: 28,
                ),
              ),
              const SizedBox(width: 14),

              // Product Info
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            product.name,
                            style: const TextStyle(
                              fontSize: 16,
                              fontWeight: FontWeight.w800,
                              color: AppColors.textPrimary,
                            ),
                          ),
                        ),
                        // Availability Tag
                        AppStatusBadge(
                          label: isAvailable ? 'Tersedia' : 'Nonaktif',
                          color: isAvailable ? AppColors.emerald : AppColors.amber,
                        ),
                      ],
                    ),
                    const SizedBox(height: 6),

                    // Badges: Category & Variant Count
                    Row(
                      children: [
                        if (product.category != null) ...[
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 8,
                              vertical: 3,
                            ),
                            decoration: BoxDecoration(
                              color: AppColors.skySoft,
                              borderRadius: BorderRadius.circular(6),
                            ),
                            child: Text(
                              product.category!.name,
                              style: const TextStyle(
                                fontSize: 12,
                                fontWeight: FontWeight.w600,
                                color: AppColors.sky,
                              ),
                            ),
                          ),
                          const SizedBox(width: 8),
                        ],
                        Text(
                          variantCount > 1
                              ? '$variantCount Varian'
                              : '1 Varian',
                          style: const TextStyle(
                            fontSize: 13,
                            color: AppColors.textSecondary,
                          ),
                        ),
                        if (product.displaySku != null) ...[
                          const Text(
                            ' • ',
                            style: TextStyle(color: AppColors.textMuted),
                          ),
                          Text(
                            product.displaySku!,
                            style: const TextStyle(
                              fontSize: 13,
                              color: AppColors.textSecondary,
                            ),
                          ),
                        ],
                      ],
                    ),

                    const SizedBox(height: 8),

                    // Price
                    Text(
                      product.formattedPrice,
                      style: const TextStyle(
                        fontSize: 16,
                        fontWeight: FontWeight.w800,
                        color: AppColors.emerald,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
