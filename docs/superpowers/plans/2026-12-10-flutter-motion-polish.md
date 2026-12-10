# Flutter M3 Motion Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove abrupt UI state changes in the Flutter app (scan progress bar first) with M3 motion that respects the **Hiệu ứng** toggle.

**Architecture:** One shared module `flutter/lib/ui/motion.dart` (durations, curves, four helper widgets). Screens wrap their changing parts in those helpers, passing `ctrl.animationsEnabled`.

**Tech Stack:** Flutter 3.50.2 (`E:\flutter\bin\flutter.bat`), Dart, built-in animation widgets only.

**Spec:** `docs/superpowers/specs/2026-12-10-flutter-motion-polish-design.md`

## Global Constraints
- Branch `exp/flutter-m3`; do not touch `rust/`.
- No new pub dependencies.
- `enabled == false` ⇒ helper returns the child directly (no `AnimatedSize`, no `Duration.zero` animations).
- Durations: short 150 ms, medium 250 ms, long 350 ms; progress glide 300 ms `Curves.easeOutCubic`; size/reveal curve `Curves.easeInOutCubicEmphasized`.
- Run Flutter commands from `E:\proton-node-checker\flutter` with `--no-pub`.

## Review Focus
1. Login → Home → Login → Home quickly: no duplicate `GlobalKey` assertion (covered by `MotionEnter` enter-only design + Task 4 test).
2. New scan after a finished one: bar must snap back to the start, not glide backwards (Task 1 test `snaps back when value decreases`).
3. Animations disabled: bar value is exact immediately (Task 1 test `disabled jumps immediately`).
4. Connected-timer badge ticking every second must not crossfade every second (Task 3: switcher keyed by headline, not badge text).
5. Search typing in server list must not re-fade the list per keystroke (Task 5: key excludes query).

---

### Task 1: Motion module

**Files:**
- Create: `flutter/lib/ui/motion.dart`
- Test: `flutter/test/motion_test.dart`

**Interfaces (Produces):**
- `abstract final class FreetonMotion { static const Duration short, medium, long, progress; static const Curve emphasized, decelerate; }`
- `class AnimatedProgressBar extends StatefulWidget { const AnimatedProgressBar({super.key, required double? value, required bool enabled, double minHeight = 4, Color? backgroundColor, BorderRadius? borderRadius, Key? barKey}); }` — `value == null` ⇒ indeterminate `LinearProgressIndicator`; increases glide over `FreetonMotion.progress`; decreases snap; inner `LinearProgressIndicator` gets `key: barKey`.
- `class MotionReveal extends StatelessWidget { const MotionReveal({super.key, required bool enabled, required bool visible, required Widget child, Alignment alignment = Alignment.topCenter}); }` — `AnimatedSize` + `AnimatedSwitcher` fade; hidden ⇒ `SizedBox.shrink()`.
- `class MotionEnter extends StatefulWidget { const MotionEnter({super.key, required bool enabled, required Widget child, Offset beginOffset = Offset.zero, double beginScale = 1.0, Duration? duration}); }` — plays fade (+ slide/scale) once on mount; re-key to replay.
- `class MotionSwitcher extends StatelessWidget { const MotionSwitcher({super.key, required bool enabled, required Widget child, Duration? duration, Alignment alignment = Alignment.centerLeft}); }` — `AnimatedSwitcher` fade with `layoutBuilder` stacking at `alignment`; child must carry a `ValueKey`.

- [ ] **Step 1: Write failing tests** in `motion_test.dart`:
  - `AnimatedProgressBar glides between values`: value 0.2 → settle → rebuild 0.6, `pump(50ms)` ⇒ `0.2 < v < 0.6`; `pump(400ms)` ⇒ `v == 0.6`.
  - `AnimatedProgressBar snaps back when value decreases`: 0.8 settled → rebuild 0.0, `pump()` ⇒ `v == 0.0`.
  - `AnimatedProgressBar disabled jumps immediately`: enabled false, 0.2 → 0.6, `pump()` ⇒ `v == 0.6`.
  - `AnimatedProgressBar null value is indeterminate`: `v == null`.
  - `MotionReveal disabled has no AnimatedSize`: `find.byType(AnimatedSize)` ⇒ nothing; visible toggles child instantly.
  - `MotionReveal enabled reveals and hides child`: hidden → visible, `pumpAndSettle` ⇒ child found; visible → hidden, `pumpAndSettle` ⇒ child not found.
  - `MotionEnter fades in once`: enabled, at first frame opacity of its `FadeTransition` < 0.1; after `pump(400ms)` == 1.0. Disabled ⇒ no `FadeTransition` from MotionEnter (find descendant by key).
- [ ] **Step 2:** `E:\flutter\bin\flutter.bat test --no-pub test/motion_test.dart` ⇒ FAIL (missing file).
- [ ] **Step 3:** Implement `motion.dart` per Interfaces. `AnimatedProgressBar` uses an `AnimationController` + `Tween` restarted from the current animated value in `didUpdateWidget`.
- [ ] **Step 4:** Re-run ⇒ all pass.
- [ ] **Step 5:** Commit `flutter: add shared M3 motion helpers`.

### Task 2: Progress bars

**Files:** Modify `flutter/lib/ui/app_shell.dart:366-407`, `flutter/lib/ui/game_mode_screen.dart:631-636`, `flutter/lib/ui/dialogs.dart:452-455`, test `flutter/test/screens_test.dart` (scan progress test).

- [ ] **Step 1:** Update test `AppShell renders detailed scan progress text and determinate progress bar`: after emitting progress 0.2, `pump(const Duration(milliseconds: 400))` before asserting `value == 0.2` on `Key('scan_progress_bar')`; after `ScanCompleteEvent` pump past the 1400 ms hide delay + `pumpAndSettle` before asserting the label is gone.
- [ ] **Step 2:** Scan strip: replace `Builder`+`AnimatedSize` with `MotionReveal(enabled: ctrl.animationsEnabled, visible: showScan, child: …)`; replace its `LinearProgressIndicator` with `AnimatedProgressBar(barKey: const Key('scan_progress_bar'), value: ctrl.scanProgress, enabled: ctrl.animationsEnabled, minHeight: 4, backgroundColor: scheme.surfaceContainerHigh, borderRadius: BorderRadius.circular(3))`.
- [ ] **Step 3:** Game Mode bar and update-download bar → `AnimatedProgressBar` with the same `value` expressions, `enabled: ctrl.animationsEnabled` / `controller.animationsEnabled`, `borderRadius: BorderRadius.circular(4)`.
- [ ] **Step 4:** `flutter test --no-pub` ⇒ all pass.
- [ ] **Step 5:** Commit `flutter: glide scan, game and update progress bars`.

### Task 3: Home — status card, banner, selected-server card

**Files:** Modify `flutter/lib/ui/status_card.dart:99-171`, `flutter/lib/ui/home_screen.dart:43-102,119-187`.

- [ ] **Step 1:** Status card: wrap the text `Column` in `AnimatedSize` (only when enabled, `FreetonMotion.medium`, `emphasized`, `alignment: Alignment.topLeft`); headline+badge `Wrap` and subtitle each in `MotionSwitcher` keyed `ValueKey(headline)` (badge timer text ticks without crossfade). Badge container → `AnimatedContainer` for color.
- [ ] **Step 2:** Service-health banner → `MotionReveal(visible: !controller.serviceHealth.healthy, …)` (include its top `SizedBox(height: 8)` inside the child).
- [ ] **Step 3:** Selected-server card: wrap the `Row` inside `Padding` in `MotionSwitcher(child: KeyedSubtree(key: ValueKey(curSelected?.name ?? '_auto'), child: Row(...)))`.
- [ ] **Step 4:** `flutter test --no-pub` ⇒ all pass (existing `home_screen_test.dart` finders still match).
- [ ] **Step 5:** Commit `flutter: animate status card, service banner and selected server`.

### Task 4: Shell & login

**Files:** Modify `flutter/lib/ui/app_shell.dart:408-464`, `flutter/lib/ui/login_screen.dart:125-211`; test `flutter/test/screens_test.dart`.

- [ ] **Step 1:** Add test `AppShell login to home transition with animations does not throw`: toggle `canEnterHome` false→true→false→true across pumps of 100 ms with animations enabled; `expect(tester.takeException(), isNull)`.
- [ ] **Step 2:** Body: wrap login and Navigator branches in `MotionEnter(key: ValueKey(ctrl.canEnterHome ? 'home' : 'login'), enabled: ctrl.animationsEnabled, beginScale: 0.96, duration: FreetonMotion.long, child: …)`.
- [ ] **Step 3:** Top-bar error banner → `MotionReveal(visible: ctrl.lastErrorMessage != null, …)` (guard the `!` with the visible check; render child only when non-null).
- [ ] **Step 4:** Login: 2FA field block, reset-2FA button block → `MotionReveal(visible: ctrl.needsTwoFactor)`; captcha/error/status message block → `MotionReveal(visible: anyMessage)` whose child is a `MotionSwitcher` keyed by which message kind.
- [ ] **Step 5:** `flutter test --no-pub` ⇒ all pass.
- [ ] **Step 6:** Commit `flutter: fade-through login/home and reveal login & error banners`.

### Task 5: Game Mode steps & server list

**Files:** Modify `flutter/lib/ui/game_mode_screen.dart:137-159`, `flutter/lib/ui/server_drawer_screen.dart:224-253`.

- [ ] **Step 1:** Game Mode: store `_lastStep` in State; in build compute `forward = step >= _lastStep`, then update `_lastStep = step`; wrap the step `switch` in `MotionEnter(key: ValueKey('game_step_$step'), enabled: ctrl.animationsEnabled, beginOffset: Offset(forward ? 0.08 : -0.08, 0), duration: FreetonMotion.medium, child: …)`. Slide uses `SlideTransition` (fractional offset).
- [ ] **Step 2:** Server list: wrap the `Expanded` child in `MotionEnter(key: ValueKey('${_countryFilter}|${_sortMode.name}'), enabled: ctrl.animationsEnabled, beginOffset: const Offset(0, 0.02), duration: FreetonMotion.medium, …)`.
- [ ] **Step 3:** `flutter test --no-pub` ⇒ all pass (`game_mode_test.dart` steps still navigate; add `pumpAndSettle` where a finder runs mid-animation).
- [ ] **Step 4:** Commit `flutter: shared-axis game mode steps and server list filter fade`.

### Task 6: Verify & ship

- [ ] `E:\flutter\bin\flutter.bat analyze --no-pub` ⇒ 0 errors, 0 warnings.
- [ ] `E:\flutter\bin\flutter.bat test --no-pub` ⇒ all pass.
- [ ] Rebuild Release with `flutter\scripts\build_windows_prototype.ps1` (if `flutter.bat` hangs in the sandbox again, rerun that one command outside the sandbox); verify `Release\freeton_flutter.exe` timestamp updated.
- [ ] Commit spec + plan: `docs: flutter motion polish spec and plan`.
