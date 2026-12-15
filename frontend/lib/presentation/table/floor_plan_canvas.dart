import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../../core/table/table_models.dart';
import '../../core/theme/app_theme.dart';

class FloorPlanCanvas extends StatefulWidget {
  final FloorPlanData floorPlan;
  final List<TableModel> tables;
  final bool isEditor;
  final double dragSensitivity;
  final TableModel? selectedTable;
  final ValueChanged<TableModel>? onTableSelected;
  final ValueChanged<FloorPlanElement>? onElementSelected;
  final void Function(List<TableModel> updatedTables)? onTablesUpdated;
  final void Function(FloorPlanData updatedPlan)? onPlanUpdated;

  const FloorPlanCanvas({
    super.key,
    required this.floorPlan,
    required this.tables,
    this.isEditor = false,
    this.dragSensitivity = 1.4,
    this.selectedTable,
    this.onTableSelected,
    this.onElementSelected,
    this.onTablesUpdated,
    this.onPlanUpdated,
  });

  @override
  State<FloorPlanCanvas> createState() => _FloorPlanCanvasState();
}

class _FloorPlanCanvasState extends State<FloorPlanCanvas> {
  late List<TableModel> _localTables;
  late FloorPlanData _localPlan;
  final TransformationController _transformController = TransformationController();
  bool _isDraggingItem = false;

  @override
  void initState() {
    super.initState();
    _localTables = List.from(widget.tables);
    _localPlan = widget.floorPlan;
  }

  @override
  void didUpdateWidget(covariant FloorPlanCanvas oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.isEditor || oldWidget.tables.length != widget.tables.length) {
      _localTables = List.from(widget.tables);
    }
    if (!widget.isEditor || oldWidget.floorPlan != widget.floorPlan) {
      _localPlan = widget.floorPlan;
    }
  }

  @override
  void dispose() {
    _transformController.dispose();
    super.dispose();
  }

  double _getEffectiveDelta(double screenDelta) {
    final scale = _transformController.value.getMaxScaleOnAxis().clamp(0.2, 5.0);
    return (screenDelta / scale) * widget.dragSensitivity;
  }

  @override
  Widget build(BuildContext context) {
    final canvasWidth = _localPlan.canvasWidth;
    final canvasHeight = _localPlan.canvasHeight;

    return Container(
      color: const Color(0xFFEEF3F0),
      child: InteractiveViewer(
        transformationController: _transformController,
        constrained: false,
        panEnabled: !_isDraggingItem,
        boundaryMargin: const EdgeInsets.all(240),
        minScale: 0.5,
        maxScale: 2.5,
        child: SizedBox(
          width: canvasWidth,
          height: canvasHeight,
          child: Stack(
            children: [
              Positioned.fill(
                child: CustomPaint(
                  painter: _GridBackgroundPainter(),
                ),
              ),

              ..._localPlan.elements
                  .where((e) => e.type == 'zone')
                  .map((zone) => _buildZoneWidget(zone)),

              Positioned.fill(
                child: CustomPaint(
                  painter: _WallsPainter(
                    walls: _localPlan.elements.where((e) => e.type == 'wall').toList(),
                  ),
                ),
              ),

              if (widget.isEditor)
                ..._localPlan.elements
                    .where((e) => e.type == 'wall')
                    .map((wall) => _buildInteractiveWallControls(wall)),

              ..._localPlan.elements
                  .where((e) => e.type == 'text')
                  .map((txt) => _buildTextLandmarkWidget(txt)),

              ..._localTables.map((table) => _buildTableWidget(table)),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildZoneWidget(FloorPlanElement zone) {
    final x = zone.x ?? 0;
    final y = zone.y ?? 0;
    final w = zone.width ?? 300;
    final h = zone.height ?? 300;
    final isOutdoor = (zone.label ?? '').toLowerCase().contains('outdoor');

    return Positioned(
      left: x,
      top: y,
      width: w,
      height: h,
      child: Container(
        decoration: BoxDecoration(
          color: isOutdoor
              ? AppColors.emeraldSoft.withValues(alpha: 0.65)
              : Colors.white.withValues(alpha: 0.72),
          borderRadius: BorderRadius.circular(18),
          border: Border.all(
            color: isOutdoor
                ? AppColors.emerald.withValues(alpha: 0.45)
                : AppColors.sky.withValues(alpha: 0.4),
            width: 2,
            strokeAlign: BorderSide.strokeAlignInside,
          ),
        ),
        padding: const EdgeInsets.all(12),
        alignment: Alignment.topLeft,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 5),
              decoration: BoxDecoration(
                color: isOutdoor ? AppColors.emerald : AppColors.sky,
                borderRadius: BorderRadius.circular(20),
              ),
              child: Text(
                zone.label ?? 'Area',
                style: const TextStyle(
                  color: Colors.white,
                  fontWeight: FontWeight.w800,
                  fontSize: 12,
                  letterSpacing: 0.4,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildInteractiveWallControls(FloorPlanElement wall) {
    final x1 = wall.x1 ?? 0;
    final y1 = wall.y1 ?? 0;
    final x2 = wall.x2 ?? 0;
    final y2 = wall.y2 ?? 0;
    final midX = (x1 + x2) / 2;
    final midY = (y1 + y2) / 2;

    const handleRadius = 16.0;
    const centerBtnSize = 34.0;

    return Stack(
      children: [
        Positioned(
          left: midX - (centerBtnSize / 2),
          top: midY - (centerBtnSize / 2),
          child: GestureDetector(
            onPanStart: (_) => setState(() => _isDraggingItem = true),
            onPanUpdate: (details) {
              final dx = _getEffectiveDelta(details.delta.dx);
              final dy = _getEffectiveDelta(details.delta.dy);
              final idx = _localPlan.elements.indexWhere((e) => e.id == wall.id);
              if (idx != -1) {
                setState(() {
                  _localPlan.elements[idx] = wall.copyWith(
                    x1: (wall.x1 ?? 0) + dx,
                    y1: (wall.y1 ?? 0) + dy,
                    x2: (wall.x2 ?? 0) + dx,
                    y2: (wall.y2 ?? 0) + dy,
                  );
                });
              }
            },
            onPanEnd: (_) {
              setState(() => _isDraggingItem = false);
              widget.onPlanUpdated?.call(_localPlan);
            },
            onTap: () {
              if (widget.onElementSelected != null) {
                widget.onElementSelected!(wall);
              }
            },
            child: Container(
              width: centerBtnSize,
              height: centerBtnSize,
              decoration: BoxDecoration(
                color: Colors.white,
                shape: BoxShape.circle,
                border: Border.all(color: AppColors.emerald, width: 2),
                boxShadow: AppCardShadows.soft,
              ),
              child: const Icon(Icons.open_with, color: AppColors.emerald, size: 17),
            ),
          ),
        ),

        Positioned(
          left: x1 - (handleRadius / 2),
          top: y1 - (handleRadius / 2),
          child: GestureDetector(
            onPanStart: (_) => setState(() => _isDraggingItem = true),
            onPanUpdate: (details) {
              final dx = _getEffectiveDelta(details.delta.dx);
              final dy = _getEffectiveDelta(details.delta.dy);
              final idx = _localPlan.elements.indexWhere((e) => e.id == wall.id);
              if (idx != -1) {
                setState(() {
                  _localPlan.elements[idx] = wall.copyWith(
                    x1: (wall.x1 ?? 0) + dx,
                    y1: (wall.y1 ?? 0) + dy,
                  );
                });
              }
            },
            onPanEnd: (_) {
              setState(() => _isDraggingItem = false);
              widget.onPlanUpdated?.call(_localPlan);
            },
            child: Container(
              width: handleRadius,
              height: handleRadius,
              decoration: BoxDecoration(
                color: AppColors.amberBright,
                shape: BoxShape.circle,
                border: Border.all(color: Colors.white, width: 2),
                boxShadow: AppCardShadows.soft,
              ),
            ),
          ),
        ),

        Positioned(
          left: x2 - (handleRadius / 2),
          top: y2 - (handleRadius / 2),
          child: GestureDetector(
            onPanStart: (_) => setState(() => _isDraggingItem = true),
            onPanUpdate: (details) {
              final dx = _getEffectiveDelta(details.delta.dx);
              final dy = _getEffectiveDelta(details.delta.dy);
              final idx = _localPlan.elements.indexWhere((e) => e.id == wall.id);
              if (idx != -1) {
                setState(() {
                  _localPlan.elements[idx] = wall.copyWith(
                    x2: (wall.x2 ?? 0) + dx,
                    y2: (wall.y2 ?? 0) + dy,
                  );
                });
              }
            },
            onPanEnd: (_) {
              setState(() => _isDraggingItem = false);
              widget.onPlanUpdated?.call(_localPlan);
            },
            child: Container(
              width: handleRadius,
              height: handleRadius,
              decoration: BoxDecoration(
                color: AppColors.amberBright,
                shape: BoxShape.circle,
                border: Border.all(color: Colors.white, width: 2),
                boxShadow: AppCardShadows.soft,
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildTextLandmarkWidget(FloorPlanElement txt) {
    final x = txt.x ?? 50;
    final y = txt.y ?? 50;
    final fontSize = txt.fontSize ?? 13.5;

    return Positioned(
      left: x,
      top: y,
      child: GestureDetector(
        onPanStart: widget.isEditor ? (_) => setState(() => _isDraggingItem = true) : null,
        onPanUpdate: widget.isEditor
            ? (details) {
                final dx = _getEffectiveDelta(details.delta.dx);
                final dy = _getEffectiveDelta(details.delta.dy);
                setState(() {
                  final idx = _localPlan.elements.indexWhere((e) => e.id == txt.id);
                  if (idx != -1) {
                    final updatedElem = txt.copyWith(
                      x: math.max(10, x + dx),
                      y: math.max(10, y + dy),
                    );
                    _localPlan.elements[idx] = updatedElem;
                  }
                });
              }
            : null,
        onPanEnd: widget.isEditor
            ? (_) {
                setState(() => _isDraggingItem = false);
                widget.onPlanUpdated?.call(_localPlan);
              }
            : null,
        onTap: widget.isEditor
            ? () {
                if (widget.onElementSelected != null) {
                  widget.onElementSelected!(txt);
                }
              }
            : null,
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
          decoration: BoxDecoration(
            color: AppColors.surface,
            borderRadius: BorderRadius.circular(10),
            border: Border.all(
              color: widget.isEditor ? AppColors.amberBright : AppColors.borderStrong,
              width: 1.5,
            ),
            boxShadow: AppCardShadows.soft,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                txt.label ?? '',
                style: TextStyle(
                  color: AppColors.textPrimary,
                  fontWeight: FontWeight.w700,
                  fontSize: fontSize,
                ),
              ),
              if (widget.isEditor) ...[
                const SizedBox(width: 6),
                const Icon(Icons.edit_rounded, size: 13, color: AppColors.amber),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildTableWidget(TableModel table) {
    final isSelected = widget.selectedTable?.id == table.id;
    final isEditor = widget.isEditor;

    Color statusColor;
    Color statusBgColor;
    Color textColor;
    String statusText;

    if (!table.isActive) {
      statusColor = AppColors.borderStrong;
      statusBgColor = AppColors.surfaceElevated;
      textColor = AppColors.textMuted;
      statusText = 'Nonaktif';
    } else if (table.isOccupied) {
      statusColor = AppColors.rose;
      statusBgColor = AppColors.roseSoft;
      textColor = const Color(0xFF7F1D1D);
      statusText = 'Terisi';
    } else if (table.isReserved) {
      statusColor = AppColors.amberBright;
      statusBgColor = AppColors.amberSoft;
      textColor = const Color(0xFF78350F);
      statusText = 'Dipesan';
    } else {
      statusColor = AppColors.emerald;
      statusBgColor = AppColors.emeraldSoft;
      textColor = AppColors.emeraldDark;
      statusText = 'Tersedia';
    }

    final isCircle = table.shape == 'circle';
    final width = table.tableWidth;
    final height = isCircle ? width : table.tableHeight;
    final posX = table.posX;
    final posY = table.posY;

    return Positioned(
      left: posX,
      top: posY,
      width: width,
      height: height,
      child: GestureDetector(
        onPanStart: isEditor ? (_) => setState(() => _isDraggingItem = true) : null,
        onPanUpdate: isEditor
            ? (details) {
                final dx = _getEffectiveDelta(details.delta.dx);
                final dy = _getEffectiveDelta(details.delta.dy);
                setState(() {
                  final idx = _localTables.indexWhere((t) => t.id == table.id);
                  if (idx != -1) {
                    final newX = math.max(10.0, math.min(_localPlan.canvasWidth - width - 10, posX + dx));
                    final newY = math.max(10.0, math.min(_localPlan.canvasHeight - height - 10, posY + dy));
                    _localTables[idx] = table.copyWith(x: newX, y: newY);
                  }
                });
              }
            : null,
        onPanEnd: isEditor
            ? (_) {
                setState(() => _isDraggingItem = false);
                widget.onTablesUpdated?.call(_localTables);
              }
            : null,
        onTap: () {
          if (widget.onTableSelected != null) {
            widget.onTableSelected!(table);
          }
        },
        child: Container(
          decoration: BoxDecoration(
            color: isSelected ? AppColors.sky : statusBgColor,
            shape: isCircle ? BoxShape.circle : BoxShape.rectangle,
            borderRadius: isCircle ? null : BorderRadius.circular(14),
            border: Border.all(
              color: isSelected
                  ? AppColors.skyDark
                  : isEditor
                      ? AppColors.amberBright
                      : statusColor,
              width: isSelected ? 3 : 2,
            ),
            boxShadow: [
              BoxShadow(
                color: (isSelected ? AppColors.sky : statusColor)
                    .withValues(alpha: isSelected ? 0.35 : 0.18),
                blurRadius: isSelected ? 14 : 8,
                offset: const Offset(0, 3),
              ),
            ],
          ),
          child: Stack(
            children: [
              ..._buildChairs(
                table.capacity,
                width,
                height,
                isCircle,
                isSelected ? Colors.white : statusColor,
              ),

              Center(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 4),
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Text(
                        table.name,
                        textAlign: TextAlign.center,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          color: isSelected ? Colors.white : AppColors.textPrimary,
                          fontWeight: FontWeight.w800,
                          fontSize: isCircle ? 12.5 : 13.5,
                        ),
                      ),
                      const SizedBox(height: 2),
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Icon(
                            Icons.person,
                            size: 12,
                            color: isSelected ? Colors.white : textColor,
                          ),
                          const SizedBox(width: 2),
                          Text(
                            '${table.capacity}',
                            style: TextStyle(
                              color: isSelected ? Colors.white : textColor,
                              fontSize: 11.5,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 3),
                      Container(
                        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                        decoration: BoxDecoration(
                          color: isSelected
                              ? Colors.white.withValues(alpha: 0.22)
                              : statusColor.withValues(alpha: 0.16),
                          borderRadius: BorderRadius.circular(6),
                        ),
                        child: Text(
                          isEditor ? 'Geser' : statusText,
                          style: TextStyle(
                            color: isSelected ? Colors.white : textColor,
                            fontSize: 9.5,
                            fontWeight: FontWeight.w800,
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),

              if (isSelected)
                Positioned(
                  top: 4,
                  right: 4,
                  child: Container(
                    padding: const EdgeInsets.all(3),
                    decoration: const BoxDecoration(
                      color: Colors.white,
                      shape: BoxShape.circle,
                    ),
                    child: const Icon(Icons.check, size: 12, color: AppColors.skyDark),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  List<Widget> _buildChairs(int capacity, double w, double h, bool isCircle, Color color) {
    final chairs = <Widget>[];
    const chairSize = 6.0;

    if (isCircle) {
      for (int i = 0; i < capacity; i++) {
        final angle = (2 * math.pi / capacity) * i;
        final r = (w / 2) - 4;
        final cx = (w / 2) + r * math.cos(angle) - (chairSize / 2);
        final cy = (h / 2) + r * math.sin(angle) - (chairSize / 2);
        chairs.add(
          Positioned(
            left: cx,
            top: cy,
            child: Container(
              width: chairSize,
              height: chairSize,
              decoration: BoxDecoration(
                color: color.withValues(alpha: 0.45),
                shape: BoxShape.circle,
              ),
            ),
          ),
        );
      }
    } else {
      final sideCount = math.max(1, capacity ~/ 2);
      for (int i = 0; i < sideCount; i++) {
        final cx = ((w - 16) / (sideCount + 1)) * (i + 1) + 8 - (chairSize / 2);
        chairs.add(
          Positioned(
            left: cx,
            top: 2,
            child: Container(
              width: chairSize,
              height: chairSize,
              decoration: BoxDecoration(
                color: color.withValues(alpha: 0.45),
                shape: BoxShape.circle,
              ),
            ),
          ),
        );
        chairs.add(
          Positioned(
            left: cx,
            bottom: 2,
            child: Container(
              width: chairSize,
              height: chairSize,
              decoration: BoxDecoration(
                color: color.withValues(alpha: 0.45),
                shape: BoxShape.circle,
              ),
            ),
          ),
        );
      }
    }

    return chairs;
  }
}

class _GridBackgroundPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final dotPaint = Paint()
      ..color = const Color(0xFFB8C7BF)
      ..strokeWidth = 1.5;

    const step = 24.0;
    for (double x = 0; x < size.width; x += step) {
      for (double y = 0; y < size.height; y += step) {
        canvas.drawCircle(Offset(x, y), 1.1, dotPaint);
      }
    }
  }

  @override
  bool shouldRepaint(covariant CustomPainter oldDelegate) => false;
}

class _WallsPainter extends CustomPainter {
  final List<FloorPlanElement> walls;

  _WallsPainter({required this.walls});

  @override
  void paint(Canvas canvas, Size size) {
    for (final wall in walls) {
      final x1 = wall.x1 ?? 0;
      final y1 = wall.y1 ?? 0;
      final x2 = wall.x2 ?? 0;
      final y2 = wall.y2 ?? 0;
      final thickness = wall.thickness ?? 6.0;

      final paint = Paint()
        ..color = const Color(0xFF3E524C)
        ..strokeWidth = thickness
        ..strokeCap = StrokeCap.round;

      final shadowPaint = Paint()
        ..color = const Color(0x220F1F1C)
        ..strokeWidth = thickness + 3
        ..strokeCap = StrokeCap.round
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 2);

      canvas.drawLine(Offset(x1, y1), Offset(x2, y2), shadowPaint);
      canvas.drawLine(Offset(x1, y1), Offset(x2, y2), paint);
    }
  }

  @override
  bool shouldRepaint(covariant _WallsPainter oldDelegate) =>
      oldDelegate.walls != walls;
}
