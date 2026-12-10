import 'dart:ui' show lerpDouble;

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

/// Reveals / collapses [child] with a size + fade transition.
class MotionReveal extends StatelessWidget {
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
  Widget build(BuildContext context) {
    if (!enabled) return visible ? child : const SizedBox.shrink();
    return AnimatedSize(
      duration: FreetonMotion.medium,
      curve: FreetonMotion.emphasized,
      alignment: alignment,
      child: AnimatedSwitcher(
        duration: FreetonMotion.medium,
        switchInCurve: FreetonMotion.decelerate,
        switchOutCurve: Curves.easeInCubic,
        layoutBuilder: (current, previous) => Stack(
          alignment: alignment,
          clipBehavior: Clip.hardEdge,
          children: [
            // Outgoing children do not contribute to the size, so the
            // AnimatedSize collapses while they fade out.
            for (final p in previous)
              Positioned(left: 0, right: 0, top: 0, child: p),
            ?current,
          ],
        ),
        child: visible
            ? KeyedSubtree(key: const ValueKey('motion_reveal_on'), child: child)
            : const SizedBox.shrink(key: ValueKey('motion_reveal_off')),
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
