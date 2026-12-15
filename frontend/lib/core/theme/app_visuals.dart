import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'app_theme.dart';

/// Clean, restrained vector sparkline chart with progressive draw-in.
class AppSparklineChart extends StatelessWidget {
  final List<double> points;
  final Color color;
  final double height;
  final double strokeWidth;
  final bool showAreaFill;
  final Duration duration;

  const AppSparklineChart({
    super.key,
    required this.points,
    required this.color,
    this.height = 28,
    this.strokeWidth = 1.75,
    this.showAreaFill = true,
    this.duration = const Duration(milliseconds: 650),
  });

  @override
  Widget build(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeOf(context)?.disableAnimations ?? false;
    if (disableAnimations) {
      return SizedBox(
        height: height,
        width: double.infinity,
        child: CustomPaint(
          painter: _SparklinePainter(
            points: points,
            color: color,
            strokeWidth: strokeWidth,
            showAreaFill: showAreaFill,
            drawProgress: 1.0,
          ),
        ),
      );
    }

    return SizedBox(
      height: height,
      width: double.infinity,
      child: TweenAnimationBuilder<double>(
        tween: Tween<double>(begin: 0.0, end: 1.0),
        duration: duration,
        curve: Curves.easeOutCubic,
        builder: (context, progress, _) {
          return CustomPaint(
            painter: _SparklinePainter(
              points: points,
              color: color,
              strokeWidth: strokeWidth,
              showAreaFill: showAreaFill,
              drawProgress: progress,
            ),
          );
        },
      ),
    );
  }
}

class _SparklinePainter extends CustomPainter {
  final List<double> points;
  final Color color;
  final double strokeWidth;
  final bool showAreaFill;
  final double drawProgress;

  const _SparklinePainter({
    required this.points,
    required this.color,
    required this.strokeWidth,
    required this.showAreaFill,
    required this.drawProgress,
  });

  @override
  void paint(Canvas canvas, Size size) {
    if (points.length < 2 || size.width <= 0 || size.height <= 0) return;

    final minVal = points.reduce(math.min);
    final maxVal = points.reduce(math.max);
    final range = (maxVal - minVal).abs() < 0.001 ? 1.0 : (maxVal - minVal);
    final verticalPad = strokeWidth + 2;
    final usableH = math.max(4.0, size.height - verticalPad * 2);

    final offsets = <Offset>[];
    for (var i = 0; i < points.length; i++) {
      final x = (i / (points.length - 1)) * size.width;
      final norm = (points[i] - minVal) / range;
      final y = verticalPad + usableH * (1.0 - norm);
      offsets.add(Offset(x, y));
    }

    final fullLinePath = Path()..moveTo(offsets.first.dx, offsets.first.dy);
    for (var i = 0; i < offsets.length - 1; i++) {
      final p0 = offsets[i];
      final p1 = offsets[i + 1];
      final midX = (p0.dx + p1.dx) / 2;
      fullLinePath.cubicTo(midX, p0.dy, midX, p1.dy, p1.dx, p1.dy);
    }

    final p = drawProgress.clamp(0.0, 1.0);
    if (p <= 0.0) return;

    canvas.save();
    canvas.clipRect(Rect.fromLTWH(0, 0, size.width * p, size.height));

    if (showAreaFill) {
      final fillPath = Path.from(fullLinePath)
        ..lineTo(size.width, size.height)
        ..lineTo(0, size.height)
        ..close();

      final fillPaint = Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            color.withValues(alpha: 0.12 * p),
            color.withValues(alpha: 0.0),
          ],
        ).createShader(Offset.zero & size);
      canvas.drawPath(fillPath, fillPaint);
    }

    final strokePaint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;

    canvas.drawPath(fullLinePath, strokePaint);
    canvas.restore();
  }

  @override
  bool shouldRepaint(covariant _SparklinePainter oldDelegate) {
    return oldDelegate.color != color ||
        oldDelegate.strokeWidth != strokeWidth ||
        oldDelegate.showAreaFill != showAreaFill ||
        oldDelegate.drawProgress != drawProgress;
  }
}

/// Thin architectural circular progress ring for payment status summary.
class AppDonutRing extends StatelessWidget {
  final double progress;
  final String centerValue;
  final String centerCaption;
  final Color color;
  final double size;
  final Duration duration;

  const AppDonutRing({
    super.key,
    required this.progress,
    required this.centerValue,
    required this.centerCaption,
    this.color = AppColors.primary,
    this.size = 96,
    this.duration = const Duration(milliseconds: 650),
  });

  @override
  Widget build(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeOf(context)?.disableAnimations ?? false;
    final target = progress.clamp(0.0, 1.0);

    return SizedBox(
      width: size,
      height: size,
      child: TweenAnimationBuilder<double>(
        tween: Tween<double>(
          begin: disableAnimations ? target : 0.0,
          end: target,
        ),
        duration: disableAnimations ? Duration.zero : duration,
        curve: Curves.easeOutCubic,
        builder: (context, animatedProgress, child) {
          return CustomPaint(
            painter: _DonutRingPainter(
              progress: animatedProgress,
              color: color,
            ),
            child: child,
          );
        },
        child: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                centerValue,
                style: TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: size * 0.20,
                  fontWeight: FontWeight.w700,
                  letterSpacing: -0.4,
                  fontFeatures: const [FontFeature.tabularFigures()],
                ),
              ),
              Text(
                centerCaption,
                style: TextStyle(
                  color: AppColors.textMuted,
                  fontSize: size * 0.11,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _DonutRingPainter extends CustomPainter {
  final double progress;
  final Color color;

  const _DonutRingPainter({
    required this.progress,
    required this.color,
  });

  @override
  void paint(Canvas canvas, Size size) {
    const stroke = 7.5;
    final center = Offset(size.width / 2, size.height / 2);
    final radius = (math.min(size.width, size.height) - stroke) / 2;

    final trackPaint = Paint()
      ..color = AppColors.border
      ..style = PaintingStyle.stroke
      ..strokeWidth = stroke;

    canvas.drawCircle(center, radius, trackPaint);

    if (progress > 0) {
      final activePaint = Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = stroke
        ..strokeCap = StrokeCap.round;

      canvas.drawArc(
        Rect.fromCircle(center: center, radius: radius),
        -math.pi / 2,
        2 * math.pi * progress,
        false,
        activePaint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _DonutRingPainter oldDelegate) {
    return oldDelegate.progress != progress || oldDelegate.color != color;
  }
}
