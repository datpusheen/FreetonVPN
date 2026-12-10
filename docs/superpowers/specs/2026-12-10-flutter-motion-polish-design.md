# Flutter M3 Motion Polish — Design (short)

**Branch:** `exp/flutter-m3` · **Date:** 2026-12-10

## Intent
The user feels the Flutter app is "khựng" (abrupt) in several places: state changes snap instantly and
layout jumps. Every visible state change should move smoothly in an M3 way, while the existing
Settings toggle **Hiệu ứng** (`AppController.animationsEnabled`) still turns all of it off.

## Goals
1. **Scan progress bar** (user-reported): value glides between the 100 ms throttled bridge updates
   instead of jumping; the strip fades/expands in and collapses out.
2. Login ↔ Home swap: fade-through instead of a hard swap.
3. Game Mode steps 1→2→3: horizontal shared-axis style enter (forward slides from right, back from left).
4. Status card: headline / badge / subtitle crossfade on state change; card height animates.
5. Error banners (top-bar error, home service-health banner) and login 2FA field / login messages
   reveal and collapse with size + fade.
6. Bottom "selected server" card: content crossfades when the server changes.
7. Server list: list fades in when the country chip or sort mode changes.
8. Game Mode benchmark bar and update-download bar use the same gliding progress bar.

## Non-goals / anti-goals
- No changes to Rust crates, the bridge protocol, or business logic.
- No new dependencies (`animations` package not added; built-in widgets only).
- Must not regress: with **Hiệu ứng** off, everything renders instantly; no
  `AnimatedSize(duration: Duration.zero)` (it asserts in Flutter 3.50.2); no duplicate `GlobalKey`
  for the shell `Navigator` during the login↔home transition.
- Do not re-animate on every keystroke in search, or every second on the connected timer badge.

## Approach (single sensible way)
A small shared motion module `flutter/lib/ui/motion.dart` with M3 durations/curves and four helpers
that return the plain child when animations are disabled:
`AnimatedProgressBar`, `MotionReveal`, `MotionEnter`, `MotionSwitcher`.
Enter-only animations (`MotionEnter`) are used where the outgoing child owns a `GlobalKey` or
controllers (shell Navigator, Game Mode steps), avoiding duplicate keys.
Alternatives rejected: the `animations` package (new dependency for a prototype branch);
`AnimatedSwitcher` everywhere (duplicate `GlobalKey` risk for the shell Navigator).

## Left to the builder
Exact offsets/scales within M3 ranges (enter offset ≤ 8 % width, scale ≥ 0.94), keys used for
crossfades, test structure.
