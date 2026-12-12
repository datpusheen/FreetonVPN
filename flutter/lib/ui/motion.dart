import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

/// Shared M3 motion tokens for the Freeton Flutter shell.
///
/// Every helper below takes an `enabled` flag (wired to
/// `AppController.animationsEnabled`). When it is false the helper returns
/// its child as-is: no implicit animation widgets with `Duration.zero`
/// (which asserts for `AnimatedSize` in Flutter 3.50.2).
abstract final class FreetonMotion {
  static const Duration short = Duration(milliseconds: 150);
  static const Duration medium = Duration(milliseconds: 250);
  static const Duration long = Duration(milliseconds: 350);

  /// Glide time between two throttled progress updates (bridge sends ~10/s).
  static const Duration progress = Duration(milliseconds: 300);

  static const Curve emphasized = Curves.easeInOutCubicEmphasized;
  static const Curve decelerate = Curves.easeOutCubic;
}

/// A [LinearProgressIndicator] whose determinate value glides forward
/// instead of jumping, and snaps back instantly when the value decreases
/// (e.g. a new scan starting from 0).
class AnimatedProgressBar extends StatefulWidget {
  const AnimatedProgressBar({
    super.key,
    required this.value,
    required this.enabled,
    this.minHeight = 4,
    this.backgroundColor,
    this.borderRadius,
    this.barKey,
  });

  final double? value;
  final bool enabled;
  final double minHeight;
  final Color? backgroundColor;
  final BorderRadius? borderRadius;

  /// Key placed on the inner [LinearProgressIndicator] (for finders in tests).
  final Key? barKey;

  @override
  State<AnimatedProgressBar> createState() => _AnimatedProgressBarState();
}

class _AnimatedProgressBarState extends State<AnimatedProgressBar>
    with SingleTickerProviderStateMixin {
  late final AnimationController _ctrl;
  late final CurvedAnimation _curve;
  double _from = 0;
  double _to = 0;

  double get _current => lerpDouble(_from, _to, _curve.value) ?? _to;

  @override
  void initState() {
    super.initState();
    _ctrl = AnimationController(vsync: this, duration: FreetonMotion.progress, value: 1);
    _curve = CurvedAnimation(parent: _ctrl, curve: FreetonMotion.decelerate);
    _from = _to = widget.value ?? 0;
  }

  @override
  void didUpdateWidget(covariant AnimatedProgressBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    final next = widget.value;
    if (next == null) {
      _ctrl.stop();
      return;
    }
    final snap = !widget.enabled ||
        oldWidget.value == null ||
        next < _current - 1e-6;
    if (snap) {
      _ctrl.stop();
      _from = _to = next;
      _ctrl.value = 1;
      return;
    }
    if ((next - _to).abs() < 1e-9) return;
    _from = _current;
    _to = next;
    _ctrl.forward(from: 0);
  }

  @override
  void dispose() {
    _curve.dispose();
    _ctrl.dispose();
    super.dispose();
  }

  Widget _bar(double? v) => LinearProgressIndicator(
        key: widget.barKey,
        value: v,
        minHeight: widget.minHeight,
        backgroundColor: widget.backgroundColor,
        borderRadius: widget.borderRadius,
      );

  @override
  Widget build(BuildContext context) {
    if (!widget.enabled || widget.value == null) return _bar(widget.value);
    return AnimatedBuilder(
      animation: _ctrl,
      builder: (context, _) => _bar(_current.clamp(0.0, 1.0)),
    );
  }
}

/// Reveals / collapses [child] with a size + fade transition while
/// preserving incoming width constraints and preventing interaction while hidden.
class MotionReveal extends StatefulWidget {
  const MotionReveal({
    super.key,
    required this.enabled,
    required this.visible,
    required this.child,
    this.alignment = Alignment.topCenter,
  });

  final bool enabled;
  final bool visible;
  final Widget child;
  final Alignment alignment;

  @override
  State<MotionReveal> createState() => _MotionRevealState();
}

class _MotionRevealState extends State<MotionReveal> with SingleTickerProviderStateMixin {
  late final AnimationController _ctrl;
  late final CurvedAnimation _sizeAnim;
  late final CurvedAnimation _fadeAnim;
  Widget? _retainedChild;

  @override
  void initState() {
    super.initState();
    _ctrl = AnimationController(
      vsync: this,
      duration: FreetonMotion.medium,
      value: widget.visible ? 1 : 0,
    );
    _sizeAnim = CurvedAnimation(
      parent: _ctrl,
      curve: FreetonMotion.emphasized,
      reverseCurve: FreetonMotion.emphasized,
    );
    _fadeAnim = CurvedAnimation(
      parent: _ctrl,
      curve: FreetonMotion.decelerate,
      reverseCurve: Curves.easeInCubic,
    );
    _ctrl.addStatusListener((status) {
      if (status == AnimationStatus.dismissed && !widget.visible && mounted) {
        setState(() => _retainedChild = null);
      }
    });
    if (widget.visible) {
      _retainedChild = widget.child;
    }
  }

  @override
  void didUpdateWidget(covariant MotionReveal oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.enabled) {
      _ctrl.stop();
      _ctrl.value = widget.visible ? 1 : 0;
      _retainedChild = widget.visible ? widget.child : null;
      return;
    }
    if (widget.visible) {
      _retainedChild = widget.child;
      if (_ctrl.status != AnimationStatus.forward && _ctrl.value < 1) {
        _ctrl.forward();
      }
    } else {
      if (_ctrl.status != AnimationStatus.reverse && _ctrl.value > 0) {
        _ctrl.reverse();
      } else if (_ctrl.value == 0) {
        _retainedChild = null;
      }
    }
  }

  @override
  void dispose() {
    _sizeAnim.dispose();
    _fadeAnim.dispose();
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (!widget.enabled) {
      return widget.visible ? widget.child : const SizedBox.shrink();
    }
    final child = widget.visible ? widget.child : _retainedChild;
    if (child == null) return const SizedBox.shrink();

    return IgnorePointer(
      ignoring: !widget.visible,
      child: ExcludeFocus(
        excluding: !widget.visible,
        child: FadeTransition(
          opacity: _fadeAnim,
          child: ClipRect(
            child: AnimatedBuilder(
              animation: _sizeAnim,
              builder: (context, inner) => Align(
                alignment: widget.alignment,
                heightFactor: _sizeAnim.value.clamp(0.0, 1.0),
                widthFactor: null,
                child: inner,
              ),
              child: child,
            ),
          ),
        ),
      ),
    );
  }
}

/// Plays an enter transition (fade, optional slide / scale) once on mount.
/// Change its `key` to replay. Only the incoming child is ever built, so it
/// is safe around widgets owning a `GlobalKey` (e.g. a nested Navigator).
class MotionEnter extends StatefulWidget {
  const MotionEnter({
    super.key,
    required this.enabled,
    required this.child,
    this.beginOffset = Offset.zero,
    this.beginScale = 1.0,
    this.duration,
  });

  final bool enabled;
  final Widget child;

  /// Fractional offset (of the child's size) the child slides in from.
  final Offset beginOffset;
  final double beginScale;
  final Duration? duration;

  @override
  State<MotionEnter> createState() => _MotionEnterState();
}

class _MotionEnterState extends State<MotionEnter> with SingleTickerProviderStateMixin {
  late final AnimationController _ctrl;
  late final CurvedAnimation _curve;

  @override
  void initState() {
    super.initState();
    _ctrl = AnimationController(
      vsync: this,
      duration: widget.duration ?? FreetonMotion.medium,
      value: widget.enabled ? 0 : 1,
    );
    _curve = CurvedAnimation(parent: _ctrl, curve: FreetonMotion.decelerate);
    if (widget.enabled) _ctrl.forward();
  }

  @override
  void dispose() {
    _curve.dispose();
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (!widget.enabled) return widget.child;
    Widget out = widget.child;
    if (widget.beginScale != 1.0) {
      out = ScaleTransition(
        scale: Tween<double>(begin: widget.beginScale, end: 1).animate(_curve),
        child: out,
      );
    }
    if (widget.beginOffset != Offset.zero) {
      out = SlideTransition(
        position: Tween<Offset>(begin: widget.beginOffset, end: Offset.zero).animate(_curve),
        child: out,
      );
    }
    return FadeTransition(opacity: _curve, child: out);
  }
}

/// Crossfades between children whose `key` differs.
class MotionSwitcher extends StatelessWidget {
  const MotionSwitcher({
    super.key,
    required this.enabled,
    required this.child,
    this.duration,
    this.alignment = Alignment.centerLeft,
  });

  final bool enabled;
  final Widget child;
  final Duration? duration;
  final AlignmentGeometry alignment;

  @override
  Widget build(BuildContext context) {
    if (!enabled) return child;
    return AnimatedSwitcher(
      duration: duration ?? FreetonMotion.medium,
      switchInCurve: FreetonMotion.decelerate,
      switchOutCurve: Curves.easeInCubic,
      layoutBuilder: (current, previous) => Stack(
        alignment: alignment,
        children: [...previous, ?current],
      ),
      child: child,
    );
  }
}

bool _alwaysTrue() => true;

/// [ScrollPosition] that interpolates discrete mouse-wheel notches smoothly
/// instead of jumping in a single frame, stacking same-direction ticks and
/// reversing immediately on opposite ticks.
class SmoothScrollPosition extends ScrollPositionWithSingleContext {
  SmoothScrollPosition({
    required super.physics,
    required super.context,
    super.initialPixels,
    super.keepScrollOffset,
    super.oldPosition,
    super.debugLabel,
    required this.isSmoothEnabled,
  });

  final bool Function() isSmoothEnabled;
  bool _animatingWheel = false;
  double _wheelTarget = 0.0;
  int _wheelGen = 0;

  @override
  void beginActivity(ScrollActivity? newActivity) {
    if (newActivity is! DrivenScrollActivity) {
      _animatingWheel = false;
    }
    super.beginActivity(newActivity);
  }

  @override
  void jumpTo(double value) {
    _wheelGen++;
    _animatingWheel = false;
    super.jumpTo(value);
  }

  @override
  void pointerScroll(double delta) {
    if (delta == 0.0) return;
    if (!isSmoothEnabled() || !hasPixels || !hasContentDimensions) {
      _wheelGen++;
      _animatingWheel = false;
      super.pointerScroll(delta);
      return;
    }
    if (maxScrollExtent <= minScrollExtent) return;

    if (_animatingWheel && (_wheelTarget - pixels).sign == delta.sign) {
      _wheelTarget = (_wheelTarget + delta).clamp(minScrollExtent, maxScrollExtent);
    } else {
      _wheelTarget = (pixels + delta).clamp(minScrollExtent, maxScrollExtent);
    }
    if ((_wheelTarget - pixels).abs() < 0.5) {
      _animatingWheel = false;
      return;
    }

    final gen = ++_wheelGen;
    _animatingWheel = true;
    animateTo(
      _wheelTarget,
      duration: const Duration(milliseconds: 220),
      curve: FreetonMotion.decelerate,
    ).whenComplete(() {
      if (_wheelGen == gen) {
        _animatingWheel = false;
      }
    });
  }
}

/// [ScrollController] using [SmoothScrollPosition] for silky desktop wheel
/// scrolling while respecting the app's animations toggle.
class SmoothScrollController extends ScrollController {
  SmoothScrollController({
    super.initialScrollOffset,
    super.keepScrollOffset,
    super.debugLabel,
    bool Function()? smoothEnabled,
  }) : _smoothEnabled = smoothEnabled ?? _alwaysTrue;

  final bool Function() _smoothEnabled;

  @override
  ScrollPosition createScrollPosition(
    ScrollPhysics physics,
    ScrollContext context,
    ScrollPosition? oldPosition,
  ) {
    return SmoothScrollPosition(
      physics: physics,
      context: context,
      initialPixels: initialScrollOffset,
      keepScrollOffset: keepScrollOffset,
      oldPosition: oldPosition,
      debugLabel: debugLabel,
      isSmoothEnabled: _smoothEnabled,
    );
  }

  /// Scrolls smoothly by [delta] logical pixels (for custom horizontal wheel bars).
  void smoothScrollBy(double delta) {
    if (hasClients) {
      position.pointerScroll(delta);
    }
  }
}

/// Convenience wrapper that allocates and disposes a [SmoothScrollController]
/// for stateless screens and dialogs.
class SmoothScroll extends StatefulWidget {
  const SmoothScroll({
    super.key,
    required this.enabled,
    required this.builder,
  });

  final bool enabled;
  final Widget Function(BuildContext context, SmoothScrollController controller) builder;

  @override
  State<SmoothScroll> createState() => _SmoothScrollState();
}

class _SmoothScrollState extends State<SmoothScroll> {
  late final SmoothScrollController _ctrl;

  @override
  void initState() {
    super.initState();
    _ctrl = SmoothScrollController(smoothEnabled: () => widget.enabled);
  }

  @override
  void dispose() {
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.builder(context, _ctrl);
}

/// App-wide [ScrollBehavior] enabling desktop pointer drags and M3 stretch
/// overscroll when animations are enabled.
class FreetonScrollBehavior extends MaterialScrollBehavior {
  const FreetonScrollBehavior({required this.animationsEnabled});

  final bool animationsEnabled;

  @override
  Set<PointerDeviceKind> get dragDevices => const {
        PointerDeviceKind.touch,
        PointerDeviceKind.mouse,
        PointerDeviceKind.trackpad,
        PointerDeviceKind.stylus,
      };

  @override
  Widget buildOverscrollIndicator(
    BuildContext context,
    Widget child,
    ScrollableDetails details,
  ) {
    if (!animationsEnabled) return child;
    return StretchingOverscrollIndicator(
      axisDirection: details.direction,
      child: child,
    );
  }

  @override
  bool shouldNotify(covariant FreetonScrollBehavior oldDelegate) =>
      oldDelegate.animationsEnabled != animationsEnabled;
}

/// Concentrically painted Material 3 rounded refresh icon that spins smoothly
/// without font-glyph wobble and finishes its turn back to upright on stop.
class AnimatedRefreshIcon extends StatefulWidget {
  const AnimatedRefreshIcon({
    super.key,
    required this.spinning,
    required this.enabled,
    required this.color,
    this.size = 20.0,
  });

  final bool spinning;
  final bool enabled;
  final Color color;
  final double size;

  @override
  State<AnimatedRefreshIcon> createState() => _AnimatedRefreshIconState();
}

class _AnimatedRefreshIconState extends State<AnimatedRefreshIcon>
    with SingleTickerProviderStateMixin {
  late final AnimationController _ctrl;
  bool _settling = false;
  int _settleGen = 0;

  @override
  void initState() {
    super.initState();
    _ctrl = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 850),
    );
    if (widget.spinning && widget.enabled) {
      _ctrl.repeat();
    }
  }

  @override
  void didUpdateWidget(covariant AnimatedRefreshIcon oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.spinning != widget.spinning || oldWidget.enabled != widget.enabled) {
      _syncAnimation();
    }
  }

  void _syncAnimation() {
    if (!widget.enabled) {
      _settleGen++;
      _settling = false;
      _ctrl.stop();
      _ctrl.value = 0.0;
      return;
    }
    if (widget.spinning) {
      if (_settling || !_ctrl.isAnimating) {
        _settleGen++;
        _settling = false;
        _ctrl.repeat();
      }
      return;
    }
    final v = _ctrl.value;
    if (v <= 1e-3 || v >= 1.0 - 1e-3) {
      _settleGen++;
      _settling = false;
      _ctrl.stop();
      _ctrl.value = 0.0;
      return;
    }
    if (_settling) return;
    _settling = true;
    final gen = ++_settleGen;
    final remaining = (1.0 - v).clamp(0.0, 1.0);
    final ms = (remaining * 1400).round().clamp(140, 800);
    _ctrl
        .animateTo(
          1.0,
          duration: Duration(milliseconds: ms),
          curve: FreetonMotion.decelerate,
        )
        .whenComplete(() {
          if (mounted && _settleGen == gen && !widget.spinning) {
            _settling = false;
            _ctrl.value = 0.0;
          }
        });
  }

  @override
  void dispose() {
    _ctrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return RotationTransition(
      turns: _ctrl,
      child: CustomPaint(
        size: Size.square(widget.size),
        painter: _RefreshIconPainter(color: widget.color),
      ),
    );
  }
}

class _RefreshIconPainter extends CustomPainter {
  const _RefreshIconPainter({required this.color});

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final s = size.shortestSide;
    final center = Offset(size.width / 2, size.height / 2);
    final radius = s * 0.305;
    final strokeW = s * 0.095;

    const headAngle = -0.22 * math.pi;
    const gapRad = 0.44 * math.pi;
    const startAngle = headAngle + gapRad;
    const sweepAngle = 2 * math.pi - gapRad;

    final arcPaint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeW
      ..strokeCap = StrokeCap.round
      ..isAntiAlias = true;
    canvas.drawArc(
      Rect.fromCircle(center: center, radius: radius),
      startAngle,
      sweepAngle,
      false,
      arcPaint,
    );

    final headPt = Offset(
      center.dx + radius * math.cos(headAngle),
      center.dy + radius * math.sin(headAngle),
    );
    final rad = Offset(math.cos(headAngle), math.sin(headAngle));
    final tan = Offset(-math.sin(headAngle), math.cos(headAngle));

    final tip = headPt + tan * (s * 0.14);
    final outerWing = headPt - tan * (s * 0.03) + rad * (s * 0.145);
    final innerWing = headPt - tan * (s * 0.03) - rad * (s * 0.145);

    final arrow = Path()
      ..moveTo(tip.dx, tip.dy)
      ..lineTo(outerWing.dx, outerWing.dy)
      ..lineTo(innerWing.dx, innerWing.dy)
      ..close();

    canvas.drawPath(
      arrow,
      Paint()
        ..color = color
        ..style = PaintingStyle.fill
        ..isAntiAlias = true,
    );
    canvas.drawPath(
      arrow,
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeWidth = s * 0.035
        ..strokeJoin = StrokeJoin.round
        ..isAntiAlias = true,
    );
  }

  @override
  bool shouldRepaint(covariant _RefreshIconPainter oldDelegate) =>
      oldDelegate.color != color;
}
