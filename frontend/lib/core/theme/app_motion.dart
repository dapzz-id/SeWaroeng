import 'dart:math' as math;
import 'dart:ui';
import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'app_theme.dart';

/// Unified smooth scrolling behavior for Web & Mobile with restrained scrollbar.
class AppScrollBehavior extends MaterialScrollBehavior {
  const AppScrollBehavior();

  @override
  Set<PointerDeviceKind> get dragDevices => const {
        PointerDeviceKind.touch,
        PointerDeviceKind.mouse,
        PointerDeviceKind.trackpad,
        PointerDeviceKind.stylus,
        PointerDeviceKind.unknown,
      };

  @override
  ScrollPhysics getScrollPhysics(BuildContext context) {
    return const ClampingScrollPhysics(
      parent: RangeMaintainingScrollPhysics(),
    );
  }

  @override
  Widget buildScrollbar(
    BuildContext context,
    Widget child,
    ScrollableDetails details,
  ) {
    switch (getPlatform(context)) {
      case TargetPlatform.windows:
      case TargetPlatform.macOS:
      case TargetPlatform.linux:
        return RawScrollbar(
          controller: details.controller,
          thumbColor: AppColors.borderStrong,
          radius: const Radius.circular(4),
          thickness: 6,
          fadeDuration: const Duration(milliseconds: 220),
          timeToFade: const Duration(milliseconds: 800),
          child: child,
        );
      case TargetPlatform.android:
      case TargetPlatform.iOS:
      case TargetPlatform.fuchsia:
        return child;
    }
  }
}

/// Inertial smooth mouse-wheel scrolling using exponential lerp (`Ticker`)
/// on desktop/web while keeping native touch, trackpad, and scrollbar behavior.
class AppSmoothWheelScroll extends StatefulWidget {
  final ScrollController controller;
  final Widget child;
  final double wheelMultiplier;
  final double lerpFactor;

  const AppSmoothWheelScroll({
    super.key,
    required this.controller,
    required this.child,
    this.wheelMultiplier = 1.2,
    this.lerpFactor = 0.14,
  });

  @override
  State<AppSmoothWheelScroll> createState() => _AppSmoothWheelScrollState();
}

class _AppSmoothWheelScrollState extends State<AppSmoothWheelScroll>
    with SingleTickerProviderStateMixin {
  late final Ticker _ticker;
  double? _targetOffset;
  Duration _lastElapsed = Duration.zero;

  @override
  void initState() {
    super.initState();
    _ticker = createTicker(_onTick);
  }

  @override
  void dispose() {
    _ticker.dispose();
    super.dispose();
  }

  void _stopLerp() {
    _targetOffset = null;
    _lastElapsed = Duration.zero;
    if (_ticker.isActive) _ticker.stop();
  }

  void _onTick(Duration elapsed) {
    if (!mounted || !widget.controller.hasClients || _targetOffset == null) {
      _stopLerp();
      return;
    }

    final dtSeconds = _lastElapsed == Duration.zero
        ? (1.0 / 60.0)
        : ((elapsed - _lastElapsed).inMicroseconds / 1000000.0)
            .clamp(0.001, 0.05);
    _lastElapsed = elapsed;

    final pos = widget.controller.position;
    final clampedTarget =
        _targetOffset!.clamp(pos.minScrollExtent, pos.maxScrollExtent);
    final current = pos.pixels;
    final diff = clampedTarget - current;

    if (diff.abs() < 0.45) {
      widget.controller.jumpTo(clampedTarget);
      _stopLerp();
      return;
    }

    final factor = 1.0 - math.pow(1.0 - widget.lerpFactor, dtSeconds * 60.0);
    final next = (current + diff * factor)
        .clamp(pos.minScrollExtent, pos.maxScrollExtent);
    widget.controller.jumpTo(next);
  }

  void _handlePointerSignal(PointerSignalEvent event) {
    if (event is! PointerScrollEvent) return;
    if (event.kind == PointerDeviceKind.trackpad) return;
    if (!widget.controller.hasClients) return;
    if (event.scrollDelta.dy == 0) return;

    final position = widget.controller.position;
    if (position.maxScrollExtent <= position.minScrollExtent) return;

    GestureBinding.instance.pointerSignalResolver.register(event, (
      PointerSignalEvent resolvedEvent,
    ) {
      if (!mounted || !widget.controller.hasClients) return;
      final scrollEvent = resolvedEvent as PointerScrollEvent;
      final pos = widget.controller.position;
      final base = _targetOffset ?? pos.pixels;
      _targetOffset =
          (base + scrollEvent.scrollDelta.dy * widget.wheelMultiplier)
              .clamp(pos.minScrollExtent, pos.maxScrollExtent);

      if (!_ticker.isActive) {
        _lastElapsed = Duration.zero;
        _ticker.start();
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    return NotificationListener<ScrollStartNotification>(
      onNotification: (notification) {
        if (notification.dragDetails != null) _stopLerp();
        return false;
      },
      child: Listener(
        onPointerSignal: _handlePointerSignal,
        child: widget.child,
      ),
    );
  }
}

/// Restrained entrance transition (opacity + subtle 8px vertical settle).
class AppFadeSlideIn extends StatefulWidget {
  final Widget child;
  final Duration duration;
  final Duration delay;
  final double offsetY;
  final double offsetX;
  final Curve curve;

  const AppFadeSlideIn({
    super.key,
    required this.child,
    this.duration = const Duration(milliseconds: 300),
    this.delay = Duration.zero,
    this.offsetY = 8,
    this.offsetX = 0,
    this.curve = Curves.easeOutCubic,
  });

  @override
  State<AppFadeSlideIn> createState() => _AppFadeSlideInState();
}

class _AppFadeSlideInState extends State<AppFadeSlideIn>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final Animation<double> _progress;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(vsync: this, duration: widget.duration);
    _progress = CurvedAnimation(parent: _controller, curve: widget.curve);
    if (widget.delay == Duration.zero) {
      _controller.forward();
    } else {
      Future.delayed(widget.delay, () {
        if (mounted) _controller.forward();
      });
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeOf(context)?.disableAnimations ?? false;
    if (disableAnimations) return widget.child;

    return AnimatedBuilder(
      animation: _progress,
      child: widget.child,
      builder: (context, child) {
        final v = _progress.value.clamp(0.0, 1.0);
        return Opacity(
          opacity: v,
          child: Transform.translate(
            offset: Offset(
              (1.0 - v) * widget.offsetX,
              (1.0 - v) * widget.offsetY,
            ),
            child: child,
          ),
        );
      },
    );
  }
}

/// Restrained scroll-triggered reveal for below-the-fold sections.
class AppScrollReveal extends StatefulWidget {
  final ScrollController? scrollController;
  final Widget child;
  final Duration duration;
  final Duration delay;
  final double offsetY;
  final Curve curve;

  const AppScrollReveal({
    super.key,
    this.scrollController,
    required this.child,
    this.duration = const Duration(milliseconds: 360),
    this.delay = Duration.zero,
    this.offsetY = 14,
    this.curve = Curves.easeOutCubic,
  });

  @override
  State<AppScrollReveal> createState() => _AppScrollRevealState();
}

class _AppScrollRevealState extends State<AppScrollReveal>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final Animation<double> _animation;
  bool _revealed = false;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(vsync: this, duration: widget.duration);
    _animation = CurvedAnimation(parent: _controller, curve: widget.curve);
    widget.scrollController?.addListener(_checkVisibility);
    WidgetsBinding.instance.addPostFrameCallback((_) => _checkVisibility());
  }

  @override
  void didUpdateWidget(covariant AppScrollReveal oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.scrollController != widget.scrollController) {
      oldWidget.scrollController?.removeListener(_checkVisibility);
      if (!_revealed) widget.scrollController?.addListener(_checkVisibility);
    }
  }

  @override
  void dispose() {
    widget.scrollController?.removeListener(_checkVisibility);
    _controller.dispose();
    super.dispose();
  }

  void _checkVisibility() {
    if (_revealed || !mounted) return;
    final renderObj = context.findRenderObject();
    if (renderObj is! RenderBox || !renderObj.hasSize) return;

    final viewportHeight = MediaQuery.maybeOf(context)?.size.height ?? 900.0;
    final topY = renderObj.localToGlobal(Offset.zero).dy;

    if (topY <= viewportHeight * 0.96) {
      _revealed = true;
      widget.scrollController?.removeListener(_checkVisibility);
      if (widget.delay == Duration.zero) {
        _controller.forward();
      } else {
        Future.delayed(widget.delay, () {
          if (mounted) _controller.forward();
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeOf(context)?.disableAnimations ?? false;
    if (disableAnimations) return widget.child;

    return AnimatedBuilder(
      animation: _animation,
      child: widget.child,
      builder: (context, child) {
        final v = _animation.value.clamp(0.0, 1.0);
        return Opacity(
          opacity: v,
          child: Transform.translate(
            offset: Offset(0, (1.0 - v) * widget.offsetY),
            child: child,
          ),
        );
      },
    );
  }
}

/// Restrained masked upward text reveal.
class AppTextReveal extends StatelessWidget {
  final Widget child;
  final Duration duration;
  final Duration delay;

  const AppTextReveal({
    super.key,
    required this.child,
    this.duration = const Duration(milliseconds: 340),
    this.delay = Duration.zero,
  });

  @override
  Widget build(BuildContext context) {
    return ClipRect(
      child: AppFadeSlideIn(
        duration: duration,
        delay: delay,
        offsetY: 12,
        curve: Curves.easeOutCubic,
        child: child,
      ),
    );
  }
}

/// Smooth numeric count-up for live KPI figures.
class AppCountUpText extends StatelessWidget {
  final num targetValue;
  final String Function(num currentValue) formatter;
  final TextStyle? style;
  final Duration duration;

  const AppCountUpText({
    super.key,
    required this.targetValue,
    required this.formatter,
    this.style,
    this.duration = const Duration(milliseconds: 600),
  });

  @override
  Widget build(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeOf(context)?.disableAnimations ?? false;
    if (disableAnimations) {
      return Text(formatter(targetValue), style: style);
    }

    return TweenAnimationBuilder<double>(
      tween: Tween<double>(begin: 0, end: targetValue.toDouble()),
      duration: duration,
      curve: Curves.easeOutCubic,
      builder: (context, value, _) {
        return Text(formatter(value), style: style);
      },
    );
  }
}

/// Crisp, restrained interactive surface (subtle border & background shift on hover).
class AppInteractiveCard extends StatefulWidget {
  final Key? interactionKey;
  final Widget child;
  final VoidCallback? onTap;
  final EdgeInsetsGeometry padding;
  final BorderRadius borderRadius;
  final Color backgroundColor;
  final Color? borderColor;
  final Color? hoverBorderColor;
  final double borderWidth;
  final List<BoxShadow>? boxShadow;

  const AppInteractiveCard({
    super.key,
    this.interactionKey,
    required this.child,
    this.onTap,
    this.padding = const EdgeInsets.all(16),
    this.borderRadius = const BorderRadius.all(Radius.circular(10)),
    this.backgroundColor = AppColors.surface,
    this.borderColor,
    this.hoverBorderColor,
    this.borderWidth = 1.0,
    this.boxShadow,
  });

  @override
  State<AppInteractiveCard> createState() => _AppInteractiveCardState();
}

class _AppInteractiveCardState extends State<AppInteractiveCard> {
  bool _isHovered = false;
  bool _isPressed = false;

  @override
  Widget build(BuildContext context) {
    final enabled = widget.onTap != null;
    final effectiveBorderColor = _isHovered && enabled
        ? (widget.hoverBorderColor ?? AppColors.borderStrong)
        : (widget.borderColor ?? AppColors.border);

    return MouseRegion(
      onEnter: enabled ? (_) => setState(() => _isHovered = true) : null,
      onExit: enabled
          ? (_) => setState(() {
                _isHovered = false;
                _isPressed = false;
              })
          : null,
      cursor: enabled ? SystemMouseCursors.click : SystemMouseCursors.basic,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 160),
        curve: Curves.easeOutCubic,
        transform: Matrix4.translationValues(
          0,
          _isPressed && enabled ? 0.5 : (_isHovered && enabled ? -1.5 : 0.0),
          0,
        ),
        decoration: BoxDecoration(
          color: _isHovered && enabled
              ? AppColors.surfaceHover
              : widget.backgroundColor,
          borderRadius: widget.borderRadius,
          border: Border.all(
            color: effectiveBorderColor,
            width: widget.borderWidth,
          ),
          boxShadow: _isHovered && enabled
              ? AppCardShadows.hover
              : widget.boxShadow,
        ),
        child: Material(
          color: Colors.transparent,
          child: InkWell(
            key: widget.interactionKey,
            borderRadius: widget.borderRadius,
            onTap: widget.onTap,
            onHighlightChanged: enabled
                ? (v) => setState(() => _isPressed = v)
                : null,
            hoverColor: Colors.transparent,
            splashColor: AppColors.primary.withValues(alpha: 0.06),
            highlightColor: AppColors.primary.withValues(alpha: 0.03),
            child: Padding(
              padding: widget.padding,
              child: widget.child,
            ),
          ),
        ),
      ),
    );
  }
}

/// Animated shimmer placeholder box for skeleton loading states.
class AppShimmerBox extends StatefulWidget {
  final double? width;
  final double height;
  final BorderRadius borderRadius;

  const AppShimmerBox({
    super.key,
    this.width,
    required this.height,
    this.borderRadius = const BorderRadius.all(Radius.circular(8)),
  });

  @override
  State<AppShimmerBox> createState() => _AppShimmerBoxState();
}

class _AppShimmerBoxState extends State<AppShimmerBox>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 1350),
    )..repeat();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final reduceMotion = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (reduceMotion) {
      return Container(
        width: widget.width,
        height: widget.height,
        decoration: BoxDecoration(
          color: AppColors.border.withValues(alpha: 0.55),
          borderRadius: widget.borderRadius,
        ),
      );
    }

    return AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        final t = _controller.value * 2 - 1;
        return Container(
          width: widget.width,
          height: widget.height,
          decoration: BoxDecoration(
            borderRadius: widget.borderRadius,
            gradient: LinearGradient(
              begin: Alignment(t - 1, -0.2),
              end: Alignment(t + 1, 0.2),
              colors: const [
                Color(0xFFEEF2F6),
                Color(0xFFF8FAFC),
                Color(0xFFEEF2F6),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// Reusable skeleton card mimicking a standard list/entity card.
class AppSkeletonCard extends StatelessWidget {
  final double height;

  const AppSkeletonCard({super.key, this.height = 112});

  @override
  Widget build(BuildContext context) {
    return Container(
      margin: const EdgeInsets.only(bottom: 12),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: AppColors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              const AppShimmerBox(
                width: 40,
                height: 40,
                borderRadius: BorderRadius.all(Radius.circular(20)),
              ),
              const SizedBox(width: 12),
              const Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    AppShimmerBox(width: 180, height: 14),
                    SizedBox(height: 8),
                    AppShimmerBox(width: 120, height: 11),
                  ],
                ),
              ),
              const SizedBox(width: 12),
              AppShimmerBox(
                width: 68,
                height: 24,
                borderRadius: BorderRadius.circular(999),
              ),
            ],
          ),
          if (height >= 100) ...[
            const SizedBox(height: 14),
            const AppShimmerBox(width: double.infinity, height: 11),
            const SizedBox(height: 8),
            const AppShimmerBox(width: 220, height: 11),
          ],
        ],
      ),
    );
  }
}

/// Vertical list of skeleton cards for initial loading states.
class AppSkeletonList extends StatelessWidget {
  final int itemCount;
  final EdgeInsetsGeometry padding;

  const AppSkeletonList({
    super.key,
    this.itemCount = 4,
    this.padding = const EdgeInsets.all(16),
  });

  @override
  Widget build(BuildContext context) {
    return ListView.builder(
      padding: padding,
      itemCount: itemCount,
      itemBuilder: (context, index) => const AppSkeletonCard(),
    );
  }
}

/// Structured skeleton for the main dashboard KPI & summary cards.
class AppDashboardSkeleton extends StatelessWidget {
  const AppDashboardSkeleton({super.key});

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: const [
              Expanded(child: AppShimmerBox(height: 92, borderRadius: BorderRadius.all(Radius.circular(14)))),
              SizedBox(width: 12),
              Expanded(child: AppShimmerBox(height: 92, borderRadius: BorderRadius.all(Radius.circular(14)))),
              SizedBox(width: 12),
              Expanded(child: AppShimmerBox(height: 92, borderRadius: BorderRadius.all(Radius.circular(14)))),
            ],
          ),
          const SizedBox(height: 18),
          const AppSkeletonCard(height: 140),
          const AppSkeletonCard(height: 140),
        ],
      ),
    );
  }
}
