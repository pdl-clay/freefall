# Freefall Linux Native UI (GPUI — Long-running Prototype)

Linux-only native desktop interface prototype built with **GPUI (`0.2.2`)** in Rust, targeting visual parity with the macOS app (`Theme.swift`, `BuddyViews.swift`, `DrawLayer.swift`, `DrawOverlay.swift`, and `x-draw` in `protocol/freefall-protocol.v1.json`).

This workspace is intentionally **isolated** from `clients/Cargo.toml` and `src/freefall/` so it does not affect headless clients, Windows builds, or CI.

## What is included

- **`draw/` (`freefall-gpui-draw`)**: pure-Rust, zero-dependency crate implementing all 14 `x-draw` commands (`box`/`highlight`, `circle`, `ellipse`, `line`, `arrow`, `stroke`, `step`, `label`, `card`, `text`, `pen`, `marker`, `erase`, `clear`, `answer`), options (`@id`, `color`, `keep`, `icon`, `width`, `speed`, `straight`), limits (24 on screen / 8 kept), `draw_secure_field`, `draw_paused`, fade timings (`fadeOut = 0.8s`), and `draw.event` emission.
- **`app/` (`freefall-gpui-app`)**: GPUI visual prototype featuring:
  - Dynamic Light/Dark palette and motion constants matching `Theme.swift`.
  - Companion (`Drop` 28×28), `LabelPill`, and `SpeechBubble` with type-on animation (`22 ms/char`, capped at `0.9s`).
  - `ConfirmPill` (34 pt capsule, 22×22 countdown ring, hover pause, fail-closed timeout, `Esc` deny).
  - Full overlay renderer with 3-pass strokes (glow + halo + main), `F` mark disc, `NoteCard`, `AnswerCard`, close button, and click ripple.
  - Smart 120 Hz tick (zero redraws when idle so Wayland compositors stay at native refresh rate).
- **`vendor-gpui/`**: minimal patch to `gpui 0.2.2` adding Wayland `zwlr_layer_shell_v1` (`Layer::Overlay`) and dynamic `wl_surface::set_input_region` click-through support.
- **`vendor-xattr/`**: Linux `libc >= 0.2.192` compatibility fix (`ENOATTR` → `ENODATA`) for transitive `xattr 0.2.3`.

## Quick start (Linux Wayland)

```bash
cargo test --manifest-path clients/gpui/Cargo.toml
cargo run --manifest-path clients/gpui/Cargo.toml -p freefall-gpui-app
```

Controls in the spike:
- **`Teste`**: runs the simulated agent flow (Listening → Thinking → Working → overlay drawing → simulated click ripple → Confirm Pill).
- **`Theme`**: toggles Light/Dark palette.
- **Single `Esc`**: denies Confirm Pill or clears drawings.
- **Double `Esc`**: quits the overlay.

## Tested environment

- Linux Wayland (`niri`)
- `rustc 1.100.0` / `cargo 1.100.0`
- `wayland-client 1.26.0`, `xkbcommon 1.13.3`, `vulkan 1.4.370`

## Scope & feedback

This is a **Linux-only, long-running Draft PR**. Please test on your compositor (niri, Hyprland, Sway, GNOME/KDE Wayland, X11) and report results, bugs, and fixes directly in the PR!
