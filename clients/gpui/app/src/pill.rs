//! Confirm Pill matching exact macOS metrics:
//! height `34pt`, capsule, padding `6`, `22x22` countdown ring (`2.2pt` stroke,
//! track `ink@0.12` / hover `hold@0.20`, progress `hold`), center integer
//! `monoStrong`, summary `12pt semibold`, `"in N s"` `12pt`, `0.5x18` divider
//! (`hairlineStrong`), `Cancel` (`22pt` capsule `ink@0.07`, Esc) and `Now`
//! (`canopy` text, transparent, NO Return shortcut).

use gpui::{
    BoxShadow, Div, FontWeight, InteractiveElement, ParentElement, PathBuilder,
    StatefulInteractiveElement, Styled, canvas, div, hsla, point, px,
};

use crate::theme::{Palette, space, typography};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ConfirmOutcome {
    Pending,
    Confirmed,
    Denied,
    TimedOut,
}

#[derive(Clone, Debug)]
pub struct ConfirmPillState {
    pub summary: String,
    pub total_secs: f32,
    pub remaining_secs: f32,
    pub hovered: bool,
    pub outcome: ConfirmOutcome,
}

impl ConfirmPillState {
    pub fn new(summary: impl Into<String>, total_secs: f32) -> Self {
        let total = total_secs.max(1.0);
        Self {
            summary: summary.into(),
            total_secs: total,
            remaining_secs: total,
            hovered: false,
            outcome: ConfirmOutcome::Pending,
        }
    }

    /// Fraction remaining (1.0 -> 0.0).
    pub fn progress(&self) -> f32 {
        (self.remaining_secs / self.total_secs).clamp(0.0, 1.0)
    }

    /// Advance countdown when not hovered. Fails closed (`TimedOut`) at zero.
    pub fn tick(&mut self, dt_secs: f32) {
        if self.outcome != ConfirmOutcome::Pending || self.hovered {
            return;
        }
        self.remaining_secs = (self.remaining_secs - dt_secs.max(0.0)).max(0.0);
        if self.remaining_secs <= 0.0 {
            self.outcome = ConfirmOutcome::TimedOut;
        }
    }

    pub fn confirm(&mut self) {
        if self.outcome == ConfirmOutcome::Pending {
            self.outcome = ConfirmOutcome::Confirmed;
        }
    }

    pub fn deny(&mut self) {
        if self.outcome == ConfirmOutcome::Pending {
            self.outcome = ConfirmOutcome::Denied;
        }
    }

    pub fn reset(&mut self) {
        self.remaining_secs = self.total_secs;
        self.hovered = false;
        self.outcome = ConfirmOutcome::Pending;
    }

    pub fn is_pending(&self) -> bool {
        self.outcome == ConfirmOutcome::Pending
    }
}

/// Render the floating Confirm Pill (34pt capsule).
pub fn render_confirm_pill(
    state: &ConfirmPillState,
    palette: &Palette,
    on_hover: impl Fn(bool, &mut gpui::Window, &mut gpui::App) + 'static,
    on_cancel: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    on_confirm: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    let pct = state.progress();
    let secs_int = state.remaining_secs.ceil().max(0.0) as u32;
    let track_color = if state.hovered {
        palette.hold.opacity(0.20)
    } else {
        palette.ink.opacity(0.12)
    };
    let progress_color = palette.hold;

    let ring = div()
        .relative()
        .w(px(22.0))
        .h(px(22.0))
        .flex()
        .items_center()
        .justify_center()
        .child(
            canvas(
                move |_bounds, _window, _cx| (),
                move |bounds, _, window, _cx| {
                    let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                    let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                    let r = 9.9_f32;
                    let segs = 32_usize;

                    // Full track ring
                    let track_pts: Vec<_> = (0..=segs)
                        .map(|i| {
                            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
                            point(px(cx + r * a.cos()), px(cy + r * a.sin()))
                        })
                        .collect();
                    let mut track = PathBuilder::stroke(px(2.2));
                    track.add_polygon(&track_pts, true);
                    if let Ok(p) = track.build() {
                        window.paint_path(p, track_color);
                    }

                    // Active countdown arc starting at 12 o'clock
                    if pct > 0.005 {
                        let arc_segs = ((segs as f32) * pct).ceil().max(2.0) as usize;
                        let mut arc = PathBuilder::stroke(px(2.2));
                        let start = -std::f32::consts::FRAC_PI_2;
                        let sweep = std::f32::consts::TAU * pct;
                        for i in 0..=arc_segs {
                            let t = i as f32 / arc_segs as f32;
                            let a = start + sweep * t;
                            let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                            if i == 0 {
                                arc.move_to(pt);
                            } else {
                                arc.line_to(pt);
                            }
                        }
                        if let Ok(p) = arc.build() {
                            window.paint_path(p, progress_color);
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(
            div()
                .text_size(px(typography::MONO))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.ink)
                .child(secs_int.to_string()),
        );

    div()
        .id("confirm-pill")
        .on_hover(move |hovered, window, cx| on_hover(*hovered, window, cx))
        .h(px(34.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(space::S8))
        .p(px(6.0))
        .rounded_full()
        .bg(palette.material_tint)
        .border_1()
        .border_color(palette.hairline)
        .shadow(vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.16),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(9.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.10),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(1.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ])
        .child(ring)
        .child(
            div()
                .min_w_0()
                .whitespace_nowrap()
                .truncate()
                .text_size(px(typography::LABEL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.ink)
                .child(state.summary.clone()),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(px(typography::CALLOUT))
                .text_color(palette.ink2)
                .child(format!("in {secs_int} s")),
        )
        // 0.5x18 hairline divider
        .child(div().w(px(0.5)).h(px(18.0)).bg(palette.hairline_strong))
        // Cancel capsule (22pt height, ink@0.07 fill)
        .child(
            div()
                .id("confirm-cancel-btn")
                .cursor_pointer()
                .h(px(22.0))
                .px(px(9.0))
                .rounded_full()
                .bg(palette.ink.opacity(0.07))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(typography::LABEL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.ink)
                .on_click(move |_ev, window, cx| on_cancel(window, cx))
                .child("Cancel"),
        )
        // Now button (canopy text, transparent, NO Return shortcut)
        .child(
            div()
                .id("confirm-now-btn")
                .cursor_pointer()
                .h(px(22.0))
                .px(px(9.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(typography::LABEL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.canopy)
                .on_click(move |_ev, window, cx| on_confirm(window, cx))
                .child("Now"),
        )
}
