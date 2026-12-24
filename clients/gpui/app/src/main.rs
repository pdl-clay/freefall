//! Runnable Freefall GPUI demo/spike on Linux Wayland.
//!
//! NOTE on Wayland layer-shell gap in `gpui 0.2.2`:
//! `gpui::WindowKind` only exposes `Normal`, `PopUp`, and `Floating`, and
//! `gpui::WindowOptions` has no `layer_shell` / `wlr-layer-shell` field.
//! Until GPUI gains native layer-shell options (or we fork/patch the platform
//! crate), this spike opens a frameless transparent `WindowKind::PopUp` with
//! `WindowBackgroundAppearance::Transparent` and `WindowDecorations::Client`.

mod companion;
mod overlay;
mod pill;
mod theme;

use std::time::{Duration, Instant};

use gpui::{
    App, AppContext, Application, Bounds, Context, FocusHandle, Focusable, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, StatefulInteractiveElement, Styled, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions, div,
    px, size,
};

use companion::{BubbleState, render_companion};
use overlay::{OverlayShape, demo_scene, render_overlay};
use pill::{ConfirmOutcome, ConfirmPillState, render_confirm_pill};
use theme::{Appearance, BuddyState, Palette, radius, space, typography};

const DOUBLE_ESC_WINDOW: Duration = Duration::from_millis(450);

struct FreefallSpike {
    appearance: Appearance,
    buddy_state: BuddyState,
    bubble: Option<BubbleState>,
    confirm: ConfirmPillState,
    shapes: Vec<OverlayShape>,
    elapsed_secs: f32,
    /// `Some(t)` while the simulated "Teste" agent flow is running.
    sim_t: Option<f32>,
    /// Animated click ripple `(x, y, age_secs)` matching macOS `Overlay.swift`.
    click_ripple: Option<(f32, f32, f32)>,
    /// Simulated agent pointer position `(x, y)` during "Teste".
    agent_cursor: Option<(f32, f32)>,
    last_esc: Option<Instant>,
    last_input_rects: Vec<(i32, i32, i32, i32)>,
    status_note: String,
    focus_handle: FocusHandle,
}

impl FreefallSpike {
    fn new(cx: &mut Context<Self>) -> Self {
        let appearance = Appearance::Dark;
        let focus_handle = cx.focus_handle();

        // Smart 120 Hz tick: ONLY call cx.notify() when something is actually animating.
        // When idle, zero frames are committed so Wayland/niri stays at native 120 Hz.
        cx.spawn(async move |this, cx| {
            let tick = Duration::from_micros(8333); // ~120 Hz
            loop {
                cx.background_executor().timer(tick).await;
                let keep_going = this
                    .update(cx, |view, cx| {
                        let dt = tick.as_secs_f32();
                        let mut dirty = false;

                        if let Some(t) = view.sim_t.as_mut() {
                            dirty = true;
                            let prev = *t;
                            *t += dt;
                            let cur = *t;
                            let palette = Palette::for_appearance(view.appearance);

                            // Smoothly move simulated agent pointer toward the target button.
                            let move_u = ((cur - 0.8) / 1.1).clamp(0.0, 1.0);
                            let ease = 1.0 - (1.0 - move_u).powi(3);
                            let x = 140.0 + (235.0 - 140.0) * ease;
                            let y = 520.0 + (175.0 - 520.0) * ease;
                            view.agent_cursor = Some((x, y));

                            if prev < 0.7 && cur >= 0.7 {
                                view.buddy_state = BuddyState::Thinking;
                                view.bubble = Some(
                                    BubbleState::new("Desenhando overlay e mirando no alvo...")
                                        .with_lifetime(10.0),
                                );
                                view.status_note = "Teste: desenhando overlay...".to_string();
                            }
                            if prev < 1.0 && cur >= 1.0 {
                                view.shapes = demo_scene(&palette);
                                view.buddy_state = BuddyState::Working;
                            }
                            if prev < 1.9 && cur >= 1.9 {
                                view.click_ripple = Some((235.0, 175.0, 0.0));
                                view.bubble = Some(
                                    BubbleState::new("Clique simulado em (235, 175)! Aguardando confirmação.")
                                        .with_lifetime(12.0),
                                );
                                view.status_note = "Teste: clique simulado · Confirm Pill aberto".to_string();
                            }
                            if prev < 2.2 && cur >= 2.2 {
                                view.buddy_state = BuddyState::Waiting;
                                view.confirm = ConfirmPillState::new("Confirmar clique em Enviar?", 12.0);
                                view.sim_t = None;
                            }
                        }

                        if let Some((_, _, age)) = view.click_ripple.as_mut() {
                            dirty = true;
                            *age += dt;
                            if *age >= 0.65 {
                                view.click_ripple = None;
                            }
                        }

                        if let Some(bubble) = view.bubble.as_mut() {
                            dirty = true;
                            if !bubble.tick(dt) {
                                view.bubble = None;
                            }
                        }

                        if view.confirm.is_pending() {
                            dirty = true;
                            view.confirm.tick(dt);
                            if view.confirm.outcome == ConfirmOutcome::TimedOut {
                                view.status_note = "Confirm pill timed out (fail-closed: denied)".to_string();
                            }
                        }

                        if dirty {
                            view.elapsed_secs += dt;
                            cx.notify();
                        }
                    })
                    .is_ok();

                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        let mut confirm = ConfirmPillState::new("Confirmar clique em Enviar?", 12.0);
        confirm.deny();

        Self {
            appearance,
            buddy_state: BuddyState::Idle,
            bubble: Some(
                BubbleState::new("Clique em \"Teste\" para mostrar o overlay e simular o agente clicando.")
                    .with_lifetime(20.0),
            ),
            confirm,
            shapes: Vec::new(),
            elapsed_secs: 0.0,
            sim_t: None,
            click_ripple: None,
            agent_cursor: None,
            last_esc: None,
            last_input_rects: Vec::new(),
            status_note: "Pronto · clique em \"Teste\" · Esc duplo sai".to_string(),
            focus_handle,
        }
    }

    fn run_test_simulation(&mut self, cx: &mut Context<Self>) {
        self.shapes.clear();
        self.click_ripple = None;
        self.agent_cursor = Some((140.0, 520.0));
        self.sim_t = Some(0.0);
        self.buddy_state = BuddyState::Listening;
        self.confirm.deny();
        self.bubble = Some(
            BubbleState::new("Iniciando simulação do agente...").with_lifetime(10.0),
        );
        self.status_note = "Teste iniciado...".to_string();
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.appearance = self.appearance.toggle();
        let palette = Palette::for_appearance(self.appearance);
        if !self.shapes.is_empty() {
            self.shapes = demo_scene(&palette);
        }
        self.status_note = format!("Theme switched to {}", self.appearance.label());
        cx.notify();
    }

    fn cycle_buddy_state(&mut self, cx: &mut Context<Self>) {
        self.buddy_state = self.buddy_state.next();
        self.status_note = format!("Companion state: {:?}", self.buddy_state);
        if let Some(b) = self.bubble.as_mut() {
            b.reset();
        } else {
            self.bubble = Some(
                BubbleState::new(format!("State changed to {:?}.", self.buddy_state))
                    .with_lifetime(10.0),
            );
        }
        cx.notify();
    }

    fn restore_demo(&mut self, cx: &mut Context<Self>) {
        let palette = Palette::for_appearance(self.appearance);
        self.shapes = demo_scene(&palette);
        self.confirm.reset();
        self.bubble = Some(
            BubbleState::new("Demo scene restored. Hover the Confirm Pill to pause its countdown.")
                .with_lifetime(14.0),
        );
        self.status_note = "Demo scene restored".to_string();
        cx.notify();
    }

    fn dismiss_answer(&mut self, id: usize, cx: &mut Context<Self>) {
        self.shapes
            .retain(|s| !matches!(s, OverlayShape::Answer { id: sid, .. } if *sid == id));
        self.status_note = format!("Dismissed answer card #{id}");
        cx.notify();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" {
            // Confirm pill always gets first Esc (fail-closed deny).
            if self.confirm.is_pending() {
                self.confirm.deny();
                self.status_note = "Confirm pill denied via Esc".to_string();
                self.last_esc = Some(Instant::now());
                cx.notify();
                return;
            }

            let now = Instant::now();
            if let Some(prev) = self.last_esc
                && now.duration_since(prev) <= DOUBLE_ESC_WINDOW
            {
                cx.quit();
                return;
            }

            self.last_esc = Some(now);
            if !self.shapes.is_empty() {
                self.shapes.clear();
                self.status_note = "Drawings cleared · Press Esc again to quit".to_string();
            } else {
                self.status_note = "Press Esc again within 450ms to quit".to_string();
            }
            cx.notify();
        }
    }
}

impl Focusable for FreefallSpike {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for FreefallSpike {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Update Wayland wl_surface input region so clicks pass straight through
        // everywhere except the toolbar, active Confirm Pill, and Answer cards.
        let vp = window.viewport_size();
        let vw = f32::from(vp.width);
        let vh = f32::from(vp.height);
        let mut raw_rects: Vec<(i32, i32, i32, i32)> = vec![(
            space::S16 as i32,
            space::S16 as i32,
            (vw - space::S16 * 2.0).max(0.0) as i32,
            52,
        )];
        if self.confirm.is_pending() {
            let pw = 480.0_f32;
            let ph = 46.0_f32;
            raw_rects.push((
                (vw - 44.0 - pw).max(0.0) as i32,
                (vh - 56.0 - ph).max(0.0) as i32,
                pw as i32,
                ph as i32,
            ));
        }
        for shape in &self.shapes {
            if let OverlayShape::Answer { x, y, .. } = shape {
                raw_rects.push((*x as i32, *y as i32, 380, 420));
            }
        }
        if raw_rects != self.last_input_rects {
            self.last_input_rects = raw_rects.clone();
            let bounds: Vec<Bounds<gpui::Pixels>> = raw_rects
                .iter()
                .map(|&(x, y, w, h)| {
                    Bounds::new(
                        gpui::point(px(x as f32), px(y as f32)),
                        size(px(w as f32), px(h as f32)),
                    )
                })
                .collect();
            window.set_input_region(&bounds);
        }

        let palette = Palette::for_appearance(self.appearance);
        let breath = (self.elapsed_secs * std::f32::consts::TAU / theme::buddy::BREATH_PERIOD_SECS)
            .sin();

        let toggle_entity = cx.entity().clone();
        let state_entity = cx.entity().clone();
        let test_entity = cx.entity().clone();
        let reset_entity = cx.entity().clone();
        let dismiss_entity = cx.entity().clone();
        let hover_entity = cx.entity().clone();
        let cancel_entity = cx.entity().clone();
        let confirm_entity = cx.entity().clone();

        // Truly transparent backdrop so the user's real niri windows remain visible underneath.
        let backdrop = gpui::transparent_black();

        let toolbar = div()
            .absolute()
            .top(px(space::S16))
            .left(px(space::S16))
            .right(px(space::S16))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(space::S12))
            .py(px(space::S8))
            .rounded(px(radius::POPOVER))
            .bg(palette.surface.opacity(0.90))
            .border_1()
            .border_color(palette.hairline_strong)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::S12))
                    .child(
                        div()
                            .text_size(px(typography::TITLE))
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.canopy)
                            .child("Freefall GPUI Spike"),
                    )
                    .child(
                        div()
                            .text_size(px(typography::CAPTION))
                            .text_color(palette.ink3)
                            .child(self.status_note.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::S8))
                    .child(
                        div()
                            .id("run-test-btn")
                            .cursor_pointer()
                            .px(px(14.0))
                            .py(px(5.0))
                            .rounded(px(radius::BUTTON))
                            .bg(palette.canopy)
                            .text_size(px(typography::LABEL))
                            .font_weight(FontWeight::BOLD)
                            .text_color(gpui::white())
                            .on_click(move |_ev, _window, cx| {
                                test_entity.update(cx, |v, cx| v.run_test_simulation(cx));
                            })
                            .child("Teste"),
                    )
                    .child(
                        div()
                            .id("cycle-state-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(radius::BUTTON))
                            .bg(palette.surface_sunken)
                            .border_1()
                            .border_color(palette.hairline_strong)
                            .text_size(px(typography::LABEL))
                            .text_color(palette.ink)
                            .on_click(move |_ev, _window, cx| {
                                state_entity.update(cx, |v, cx| v.cycle_buddy_state(cx));
                            })
                            .child(format!("State: {:?}", self.buddy_state)),
                    )
                    .child(
                        div()
                            .id("theme-toggle-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(radius::BUTTON))
                            .bg(palette.canopy_soft)
                            .border_1()
                            .border_color(palette.canopy.opacity(0.35))
                            .text_size(px(typography::LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.canopy)
                            .on_click(move |_ev, _window, cx| {
                                toggle_entity.update(cx, |v, cx| v.toggle_theme(cx));
                            })
                            .child(format!("Theme: {}", self.appearance.label())),
                    )
                    .child(
                        div()
                            .id("restore-demo-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(radius::BUTTON))
                            .bg(palette.surface_sunken)
                            .border_1()
                            .border_color(palette.hairline_strong)
                            .text_size(px(typography::LABEL))
                            .text_color(palette.ink2)
                            .on_click(move |_ev, _window, cx| {
                                reset_entity.update(cx, |v, cx| v.restore_demo(cx));
                            })
                            .child("Reset"),
                    ),
            );

        let overlay_layer = render_overlay(&self.shapes, &palette, move |id, _window, cx| {
            dismiss_entity.update(cx, |v, cx| v.dismiss_answer(id, cx));
        });

        let companion_cluster = div()
            .absolute()
            .left(px(44.0))
            .bottom(px(56.0))
            .child(render_companion(
                self.buddy_state,
                self.bubble.as_ref(),
                &palette,
                breath,
            ));

        let confirm_cluster = div().absolute().right(px(44.0)).bottom(px(56.0)).child(
            if self.confirm.is_pending() {
                render_confirm_pill(
                    &self.confirm,
                    &palette,
                    move |hovered, _window, cx| {
                        hover_entity.update(cx, |v, cx| {
                            v.confirm.hovered = hovered;
                            cx.notify();
                        });
                    },
                    move |_window, cx| {
                        cancel_entity.update(cx, |v, cx| {
                            v.confirm.deny();
                            v.status_note = "Confirm pill denied".to_string();
                            cx.notify();
                        });
                    },
                    move |_window, cx| {
                        confirm_entity.update(cx, |v, cx| {
                            v.confirm.confirm();
                            v.status_note = "Confirm pill confirmed".to_string();
                            cx.notify();
                        });
                    },
                )
                .into_any_element()
            } else {
                div()
                    .px(px(space::POPOVER_PADDING))
                    .py(px(10.0))
                    .rounded(px(radius::POPOVER))
                    .bg(palette.surface.opacity(0.92))
                    .border_1()
                    .border_color(palette.hairline_strong)
                    .text_size(px(typography::LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(match self.confirm.outcome {
                        ConfirmOutcome::Confirmed => palette.landed,
                        ConfirmOutcome::Denied | ConfirmOutcome::TimedOut => palette.cutaway,
                        ConfirmOutcome::Pending => palette.ink,
                    })
                    .child(format!("Confirm outcome: {:?}", self.confirm.outcome))
                    .into_any_element()
            },
        );

        let click_fx = self.click_ripple.map(|(x, y, age)| {
            let p = (age / 0.65).clamp(0.0, 1.0);
            let size_px = 26.0 + 48.0 * p;
            let alpha = (1.0 - p) * 0.9;
            div()
                .absolute()
                .left(px(x - size_px * 0.5))
                .top(px(y - size_px * 0.5))
                .w(px(size_px))
                .h(px(size_px))
                .rounded_full()
                .border_2()
                .border_color(palette.canopy.opacity(alpha))
                .bg(palette.canopy.opacity(alpha * 0.18))
        });

        let cursor_fx = self.agent_cursor.map(|(x, y)| {
            div()
                .absolute()
                .left(px(x - 7.0))
                .top(px(y - 7.0))
                .w(px(14.0))
                .h(px(14.0))
                .rounded_full()
                .bg(palette.canopy)
                .border_2()
                .border_color(gpui::white())
        });

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .relative()
            .size_full()
            .bg(backdrop)
            .overflow_hidden()
            .child(overlay_layer)
            .children(click_fx)
            .children(cursor_fx)
            .child(toolbar)
            .child(companion_cluster)
            .child(confirm_cluster)
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1220.0), px(720.0)), cx);

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: true,
                show: true,
                kind: WindowKind::PopUp,
                is_movable: true,
                is_resizable: true,
                is_minimizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("ai.freefall.gpui-spike".to_string()),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(FreefallSpike::new);
                let handle = view.focus_handle(cx);
                window.focus(&handle);
                view
            },
        )
        .expect("failed to open Freefall GPUI spike window");

        cx.activate(true);
    });
}
