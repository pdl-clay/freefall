# Freefall Linux Native UI (GPUI 0.3.0 — Long-running Prototype)

Linux-only native desktop interface and overlay built with **upstream GPUI `0.3.0`** + `gpui_platform 0.3.0` (`features = ["wayland"]`) in Rust, targeting visual, functional, and usability parity with the macOS app (`Theme.swift`, `BuddyViews.swift`, `DrawLayer.swift`, `DrawOverlay.swift`, `Flight.swift`, `Overlay.swift`, and `x-draw` in `protocol/freefall-protocol.v1.json`).

This workspace is intentionally **isolated** from `clients/Cargo.toml` and `src/freefall/` so it does not affect headless clients, Windows builds, or CI.

## What is included

- **`draw/` (`freefall-gpui-draw`)**: pure-Rust, zero-dependency crate implementing all 14 `x-draw` commands (`box`/`highlight`, `circle`, `ellipse`, `line`, `arrow`, `stroke`, `step`, `label`, `card`, `text`, `pen`, `marker`, `erase`, `clear`, `answer`), options (`@id`, `color`, `keep`, `icon`, `width`, `speed`, `straight`), limits (24 on screen / 8 kept), `draw_secure_field`, `draw_paused`, fade timings (`fadeOut = 0.8s`), and `draw.event` emission.
- **`app/` (`freefall-gpui-app`)**: native Wayland `zwlr_layer_shell_v1` overlay (`Layer::Overlay`, `KeyboardInteractivity::OnDemand`, native `window.set_input_region` click-through) featuring:
  - Dynamic Light/Dark palette and motion constants matching `Theme.swift`.
  - Companion (`Drop` 28×28), `LabelPill`, and `SpeechBubble` with curved left tail and type-on animation (`22 ms/char`, capped at `0.9s`).
  - `ConfirmPill` (34 pt capsule, countdown ring, hover pause keeping remaining seconds, fail-closed timeout, `Esc` deny).
  - Real-time draw-on animations for every overlay shape (arc-length-parameterized strokes for `Box`, `Circle`, `Ellipse`, `Line`, `Arrow` with pop-in head, `Stroke`/`Pen`, `Marker`, glowing active tip, plus pop/slide-fade for `Step`, `Label`, `Card`, `Text`, and `Answer`).
  - Properly wrapped `NoteCard` (`min_w_0()` + `w_full()`) and `AnswerCard` (working `Copy` button + icon-only `×` close).
  - macOS-style quadratic Bezier `Flight` animation for the `Drop` agent pointer with 12 canopy trail dots and `0.60s` click ripple before executing actions.
  - Real Wayland screenshot capture (`grim`) with coordinate rescaling (`1280px` → native resolution), runtime `.env` config loading (OpenAI-compatible endpoint, no hardcoded keys), local offline voice transcription (`pw-record` → `whisper:small` via `.venv`), and Drive-mode desktop input (`/dev/uinput` + `wtype`).
  - Smart 120 Hz tick (zero redraws when idle so Wayland compositors stay at native refresh rate).
- **`scripts/`**:
  - `chat_agent.py`: interactive/probe CLI to test the Freefall agent directly.
  - `bench_clicks.py`: 6-target click precision benchmark across `1920×1080` → `1280×720` rescaling.

No vendored crates are required anymore (`vendor-gpui/` and `vendor-xattr/` were removed after migrating to upstream `gpui 0.3.0`).

## Quick start (Linux Wayland)

```bash
cargo test --manifest-path clients/gpui/Cargo.toml
cargo run --manifest-path clients/gpui/Cargo.toml -p freefall-gpui-app
```

Controls:
- **Prompt bar**: click to focus, type a command, press `Enter` to send (`Ctrl+V` paste, `Ctrl+U` / `Ctrl+Backspace` clear).
- **`Voz`**: record microphone PCM via `pw-record` and auto-transcribe locally with `whisper:small` (requires `.venv` with `.[local-stt]`).
- **Mode chip**: cycles `dry-run` / `guide` / `background` / `drive` (default: `drive`).
- **Theme chip**: toggles Light/Dark palette while preserving live shapes.
- **Single `Esc`**: denies Confirm Pill or clears drawings.
- **Double `Esc`**: cancels active task/flight/queue (use `×` to quit).

## Tested environment

- Linux Wayland (`niri`, `eDP-1` `1920×1080 @ 120.213 Hz`, `Scale: 1`)
- `rustc 1.100.0` / `cargo 1.100.0`
- Upstream `gpui 0.3.0` / `gpui_platform 0.3.0` (`wayland`)
- `grim`, `pw-record`, `wtype`, writable `/dev/uinput`

## Scope & feedback

This is a **Linux-only, long-running Draft PR**. Please test on your compositor (niri, Hyprland, Sway, GNOME/KDE Wayland, X11) and report results, bugs, and fixes directly in the PR!
