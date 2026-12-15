import 'package:flutter/material.dart';
import 'package:frontend/core/inventory/inventory_service.dart';
import 'package:frontend/core/notification/notification_models.dart';
import 'package:frontend/core/notification/notification_service.dart';
import 'package:frontend/core/shift/shift_service.dart';
import 'package:frontend/core/tenant/tenant_service.dart';
import 'package:frontend/core/theme/app_theme.dart';
import 'package:frontend/presentation/inventory/inventory_dashboard_screen.dart';
import 'package:frontend/presentation/shift/shift_management_screen.dart';

class NotificationListScreen extends StatefulWidget {
  final NotificationService notificationService;
  final InventoryService? inventoryService;
  final ShiftService? shiftService;
  final TenantService? tenantService;

  const NotificationListScreen({
    super.key,
    required this.notificationService,
    this.inventoryService,
    this.shiftService,
    this.tenantService,
  });

  @override
  State<NotificationListScreen> createState() => _NotificationListScreenState();
}

class _NotificationListScreenState extends State<NotificationListScreen> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      widget.notificationService.fetchNotifications();
    });
  }

  Color _severityColor(String severity) {
    switch (severity) {
      case 'critical':
        return AppColors.rose;
      case 'warning':
        return AppColors.amber;
      case 'info':
      default:
        return AppColors.sky;
    }
  }

  IconData _notificationIcon(String type) {
    switch (type) {
      case 'low_stock':
        return Icons.inventory_2_outlined;
      case 'shift_variance':
        return Icons.point_of_sale_outlined;
      case 'payment_failed':
      case 'payment_status':
        return Icons.payment_outlined;
      default:
        return Icons.notifications_outlined;
    }
  }

  void _handleNotificationTap(AppNotification notif) {
    if (!notif.isRead) {
      widget.notificationService.markAsRead(notif.id);
    }

    if (notif.type == 'low_stock' && widget.inventoryService != null) {
      Navigator.of(context).push(
        MaterialPageRoute(
          builder: (_) => InventoryDashboardScreen(
            inventoryService: widget.inventoryService!,
          ),
        ),
      );
    } else if (notif.type == 'shift_variance' &&
        widget.shiftService != null &&
        widget.tenantService != null) {
      Navigator.of(context).push(
        MaterialPageRoute(
          builder: (_) => ShiftManagementScreen(
            shiftService: widget.shiftService!,
            tenantService: widget.tenantService!,
          ),
        ),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: widget.notificationService,
      builder: (context, _) {
        final notifications = widget.notificationService.notifications;
        final isLoading = widget.notificationService.isLoading;
        final errorMessage = widget.notificationService.errorMessage;

        return Scaffold(
          backgroundColor: AppColors.canvas,
          appBar: AppBar(
            title: const Text(
              'Notifikasi & Peringatan',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 18,
                fontWeight: FontWeight.w800,
              ),
            ),
            backgroundColor: AppColors.surface,
            foregroundColor: AppColors.textPrimary,
            elevation: 0,
            actions: [
              if (notifications.any((n) => !n.isRead))
                TextButton.icon(
                  key: const Key('notification_mark_all_read_button'),
                  icon: const Icon(
                    Icons.done_all_rounded,
                    size: 18,
                    color: AppColors.emerald,
                  ),
                  label: const Text(
                    'Tandai Semua Dibaca',
                    style: TextStyle(
                      color: AppColors.emerald,
                      fontSize: 13.5,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  onPressed: () {
                    widget.notificationService.markAllAsRead();
                  },
                ),
            ],
          ),
          body: isLoading && notifications.isEmpty
              ? const Center(
                  child: CircularProgressIndicator(color: AppColors.emerald),
                )
              : errorMessage != null && notifications.isEmpty
                  ? Center(
                      child: Padding(
                        padding: const EdgeInsets.all(24.0),
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            const Icon(
                              Icons.error_outline_rounded,
                              color: AppColors.rose,
                              size: 52,
                            ),
                            const SizedBox(height: 12),
                            Text(
                              errorMessage,
                              style: const TextStyle(
                                color: AppColors.textPrimary,
                                fontSize: 15,
                              ),
                              textAlign: TextAlign.center,
                            ),
                            const SizedBox(height: 16),
                            ElevatedButton(
                              onPressed: () =>
                                  widget.notificationService.fetchNotifications(),
                              child: const Text('Coba Lagi'),
                            ),
                          ],
                        ),
                      ),
                    )
                  : notifications.isEmpty
                      ? const Center(
                          child: Column(
                            mainAxisAlignment: MainAxisAlignment.center,
                            children: [
                              Icon(
                                Icons.notifications_none_rounded,
                                color: AppColors.textMuted,
                                size: 60,
                              ),
                              SizedBox(height: 12),
                              Text(
                                'Belum ada notifikasi baru',
                                style: TextStyle(
                                  color: AppColors.textSecondary,
                                  fontSize: 16,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ],
                          ),
                        )
                      : RefreshIndicator(
                          color: AppColors.emerald,
                          onRefresh: () =>
                              widget.notificationService.fetchNotifications(),
                          child: ListView.separated(
                            padding: const EdgeInsets.all(16),
                            itemCount: notifications.length,
                            separatorBuilder: (_, _) =>
                                const SizedBox(height: 12),
                            itemBuilder: (context, index) {
                              final notif = notifications[index];
                              final color = _severityColor(notif.severity);
                              final icon = _notificationIcon(notif.type);

                              return Material(
                                color: notif.isRead
                                    ? AppColors.surfaceElevated
                                    : AppColors.surface,
                                borderRadius: BorderRadius.circular(16),
                                child: InkWell(
                                  key: Key('notification_item_${notif.id}'),
                                  onTap: () => _handleNotificationTap(notif),
                                  borderRadius: BorderRadius.circular(16),
                                  child: Container(
                                    padding: const EdgeInsets.all(16),
                                    decoration: BoxDecoration(
                                      borderRadius: BorderRadius.circular(16),
                                      border: Border.all(
                                        color: notif.isRead
                                            ? AppColors.border
                                            : color.withValues(alpha: 0.5),
                                        width: notif.isRead ? 1 : 1.5,
                                      ),
                                      boxShadow:
                                          notif.isRead ? null : AppCardShadows.soft,
                                    ),
                                    child: Row(
                                      crossAxisAlignment:
                                          CrossAxisAlignment.start,
                                      children: [
                                        Container(
                                          padding: const EdgeInsets.all(12),
                                          decoration: BoxDecoration(
                                            color: color.withValues(alpha: 0.12),
                                            shape: BoxShape.circle,
                                          ),
                                          child:
                                              Icon(icon, color: color, size: 22),
                                        ),
                                        const SizedBox(width: 14),
                                        Expanded(
                                          child: Column(
                                            crossAxisAlignment:
                                                CrossAxisAlignment.start,
                                            children: [
                                              Row(
                                                children: [
                                                  Expanded(
                                                    child: Text(
                                                      notif.title,
                                                      style: TextStyle(
                                                        color:
                                                            AppColors.textPrimary,
                                                        fontWeight: notif.isRead
                                                            ? FontWeight.w600
                                                            : FontWeight.w800,
                                                        fontSize: 15.5,
                                                      ),
                                                    ),
                                                  ),
                                                  if (!notif.isRead)
                                                    Container(
                                                      width: 9,
                                                      height: 9,
                                                      decoration: BoxDecoration(
                                                        color: color,
                                                        shape: BoxShape.circle,
                                                      ),
                                                    ),
                                                ],
                                              ),
                                              const SizedBox(height: 4),
                                              Text(
                                                notif.message,
                                                style: TextStyle(
                                                  color: notif.isRead
                                                      ? AppColors.textMuted
                                                      : AppColors.textSecondary,
                                                  fontSize: 14,
                                                  height: 1.4,
                                                ),
                                              ),
                                              const SizedBox(height: 10),
                                              Row(
                                                children: [
                                                  AppStatusBadge(
                                                    label: notif.severity
                                                        .toUpperCase(),
                                                    color: color,
                                                  ),
                                                  const Spacer(),
                                                  if (notif.createdAt != null)
                                                    Text(
                                                      '${notif.createdAt!.day.toString().padLeft(2, '0')}/${notif.createdAt!.month.toString().padLeft(2, '0')} ${notif.createdAt!.hour.toString().padLeft(2, '0')}:${notif.createdAt!.minute.toString().padLeft(2, '0')}',
                                                      style: const TextStyle(
                                                        color:
                                                            AppColors.textMuted,
                                                        fontSize: 12,
                                                      ),
                                                    ),
                                                ],
                                              ),
                                            ],
                                          ),
                                        ),
                                      ],
                                    ),
                                  ),
                                ),
                              );
                            },
                          ),
                        ),
        );
      },
    );
  }
}
