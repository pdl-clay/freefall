//! Freefall Companion (the Drop), status label pill, and speech bubble
//! with type-on character reveal (22 ms/char, capped at 0.9 s) and fade-out,
//! matching exact macOS metrics from `BuddyViews.swift`.

use gpui::{
    BoxShadow, Div, FontWeight, IntoElement, LineCap, LineJoin, ParentElement, PathBuilder,
    PathStyle, Pixels, StrokeOptions, Styled, canvas, div, hsla, point, px, rgb, rgba,
};

use crate::theme::{BuddyState, Palette, buddy, radius, space, typography};

/// State for the speech bubble attached to the Companion.
#[derive(Clone, Debug)]
pub struct BubbleState {
    pub text: String,
    /// Seconds elapsed since this bubble began revealing.
    pub elapsed_secs: f32,
    /// Optional total lifetime before fade-out completes.
    pub lifetime_secs: Option<f32>,
}

impl BubbleState {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            elapsed_secs: 0.0,
            lifetime_secs: None,
        }
    }

    pub fn with_lifetime(mut self, secs: f32) -> Self {
        self.lifetime_secs = Some(secs.max(0.5));
        self
    }

    pub fn reset(&mut self) {
        self.elapsed_secs = 0.0;
    }

    /// Advance animation clock. Returns `false` if the bubble has finished fading out.
    pub fn tick(&mut self, dt_secs: f32) -> bool {
        self.elapsed_secs += dt_secs.max(0.0);
        match self.lifetime_secs {
            Some(total) => self.elapsed_secs < total,
            None => true,
        }
    }

    /// Visible prefix computed at 22 ms/char, capped so the full text finishes
    /// within 0.9 s regardless of length.
    pub fn visible_text(&self) -> String {
        let total_chars = self.text.chars().count();
        if total_chars == 0 {
            return String::new();
        }
        let natural_duration = total_chars as f32 * buddy::BUBBLE_REVEAL_PER_CHAR_SECS;
        let effective_duration = natural_duration
            .min(buddy::BUBBLE_REVEAL_CAP_SECS)
            .max(0.001);
        let progress = (self.elapsed_secs / effective_duration).clamp(0.0, 1.0);
        let count = (progress * total_chars as f32).ceil() as usize;
        self.text.chars().take(count.min(total_chars)).collect()
    }

    /// Opacity combining `fadeIn = 0.15s` and `fadeOut = BUBBLE_FADE_OUT_SECS` (`0.35s`).
    pub fn opacity(&self) -> f32 {
        let fade_in = (self.elapsed_secs / 0.15).clamp(0.0, 1.0);
        let fade_out = match self.lifetime_secs {
            Some(total) => {
                let remaining = (total - self.elapsed_secs).max(0.0);
                (remaining / buddy::BUBBLE_FADE_OUT_SECS).clamp(0.0, 1.0)
            }
            None => 1.0,
        };
        fade_in.min(fade_out)
    }
}

/// Render the 28×28 Drop companion glyph matching `DropShape` + `BuddyView`.
pub fn render_drop(
    state: BuddyState,
    palette: &Palette,
    size_px: f32,
    breath: f32,
) -> impl IntoElement {
    let glow = palette.state_glow(state);
    let [c_hi, c_mid, c_deep] = palette.state_gradient_colors(state);
    let stroke_white = rgba(0xFFFFFFF2);
    let highlight = rgba(0xFFFFFF59); // white@0.35
    let scale = 1.0 + 0.035 * breath;
    let bob = -1.5 * breath;
    let (glow_w, glow_opacity) = match state {
        BuddyState::Waiting | BuddyState::Paused => (7.0_f32, 0.45_f32),
        BuddyState::Error => (6.0_f32, 0.40_f32),
        BuddyState::Working => (10.0_f32, 0.55_f32),
        _ => (6.0_f32, 0.40_f32),
    };

    let drop_canvas = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            // Breath transform centered around (16/28, 16/28)
            let base_k = f32::from(bounds.size.width) / buddy::SIZE;
            let k = base_k * scale;
            let anchor_x = 16.0_f32 / buddy::SIZE;
            let anchor_y = 16.0_f32 / buddy::SIZE;
            let ox = f32::from(bounds.origin.x)
                + f32::from(bounds.size.width) * anchor_x
                - 16.0 * k;
            let oy = f32::from(bounds.origin.y)
                + f32::from(bounds.size.height) * anchor_y
                - 16.0 * k
                + bob;
            let pt = |x: f32, y: f32| point(px(ox + x * k), px(oy + y * k));

            let build_drop_points = || -> Vec<gpui::Point<Pixels>> {
                let mut pts = Vec::with_capacity(34);
                pts.push(pt(3.0, 3.0));
                let cx = 16.0_f32;
                let cy = 16.0_f32;
                let r = 9.0_f32;
                let a0 = (7.34_f32 - cy).atan2(18.43_f32 - cx);
                let mut a1 = (18.43_f32 - cy).atan2(7.34_f32 - cx);
                if a1 < a0 {
                    a1 += std::f32::consts::TAU;
                }
                let segs = 28;
                for i in 0..=segs {
                    let t = i as f32 / segs as f32;
                    let a = a0 + (a1 - a0) * t;
                    pts.push(pt(cx + r * a.cos(), cy + r * a.sin()));
                }
                pts
            };

            let round_stroke = |width: f32| {
                PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: width,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..Default::default()
                }))
            };

            let pts = build_drop_points();

            // Soft outer glow shadow layers (stacked translucent halo) matching BuddyView.glow
            let mut outer_halo = round_stroke(glow_w * 1.15 * k);
            outer_halo.add_polygon(&pts, true);
            if let Ok(path) = outer_halo.build() {
                window.paint_path(path, glow.opacity(glow_opacity * 0.28));
            }
            let mut inner_glow = round_stroke(glow_w * 0.65 * k);
            inner_glow.add_polygon(&pts, true);
            if let Ok(path) = inner_glow.build() {
                window.paint_path(path, glow.opacity(glow_opacity * 0.55));
            }

            // Filled drop body base
            let mut fill_builder = PathBuilder::fill();
            fill_builder.add_polygon(&pts, true);
            if let Ok(path) = fill_builder.build() {
                window.paint_path(path, c_mid);
            }

            // Richer shaded appearance: top-leading highlight wash + bottom-trailing deep shade
            let mut hi_builder = PathBuilder::fill();
            let hi_pts: Vec<_> = (0..=18)
                .map(|i| {
                    let a = (i as f32 / 18.0) * std::f32::consts::TAU;
                    let lx = 6.2 * a.cos();
                    let ly = 5.0 * a.sin();
                    let ang = -std::f32::consts::FRAC_PI_4;
                    let rx = lx * ang.cos() - ly * ang.sin();
                    let ry = lx * ang.sin() + ly * ang.cos();
                    pt(13.2 + rx, 13.0 + ry)
                })
                .collect();
            hi_builder.add_polygon(&hi_pts, true);
            if let Ok(path) = hi_builder.build() {
                window.paint_path(path, c_hi.opacity(0.45));
            }

            let mut deep_builder = PathBuilder::fill();
            let deep_pts: Vec<_> = (0..=18)
                .map(|i| {
                    let a = (i as f32 / 18.0) * std::f32::consts::PI - 0.35;
                    pt(16.6 + 7.2 * a.cos(), 17.6 + 6.4 * a.sin())
                })
                .collect();
            deep_builder.add_polygon(&deep_pts, true);
            if let Ok(path) = deep_builder.build() {
                window.paint_path(path, c_deep.opacity(0.55));
            }

            // Specular highlight ellipse 9x6 rotated -45° at (12.5, 12.5), white@0.35
            let mut spec_builder = PathBuilder::fill();
            let spec_pts: Vec<_> = (0..=16)
                .map(|i| {
                    let a = (i as f32 / 16.0) * std::f32::consts::TAU;
                    let lx = 4.5 * a.cos();
                    let ly = 3.0 * a.sin();
                    let ang = -std::f32::consts::FRAC_PI_4;
                    let rx = lx * ang.cos() - ly * ang.sin();
                    let ry = lx * ang.sin() + ly * ang.cos();
                    pt(12.5 + rx, 12.5 + ry)
                })
                .collect();
            spec_builder.add_polygon(&spec_pts, true);
            if let Ok(path) = spec_builder.build() {
                window.paint_path(path, highlight);
            }

            // White crisp border stroke 1.6pt
            let mut border = round_stroke(1.6 * k);
            border.add_polygon(&pts, true);
            if let Ok(path) = border.build() {
                window.paint_path(path, stroke_white);
            }

            // Inner state glyph aligned cleanly at (16, 16) with rounded caps
            match state {
                BuddyState::Paused | BuddyState::Waiting => {
                    for bar_x in [13.8_f32, 18.2_f32] {
                        let mut b = round_stroke(2.2 * k);
                        b.move_to(pt(bar_x, 13.4));
                        b.line_to(pt(bar_x, 18.6));
                        if let Ok(p) = b.build() {
                            window.paint_path(p, rgb(0xFFFFFF));
                        }
                    }
                }
                BuddyState::Done => {
                    let mut b = round_stroke(2.0 * k);
                    b.move_to(pt(12.4, 16.1));
                    b.line_to(pt(14.9, 18.7));
                    b.line_to(pt(19.6, 13.3));
                    if let Ok(p) = b.build() {
                        window.paint_path(p, rgb(0xFFFFFF));
                    }
                }
                BuddyState::Error => {
                    let mut stem = round_stroke(2.1 * k);
                    stem.move_to(pt(16.0, 12.4));
                    stem.line_to(pt(16.0, 16.2));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, rgb(0xFFFFFF));
                    }
                    let mut dot = PathBuilder::fill();
                    let dpts: Vec<_> = (0..=10)
                        .map(|i| {
                            let a = (i as f32 / 10.0) * std::f32::consts::TAU;
                            pt(16.0 + 1.2 * a.cos(), 19.2 + 1.2 * a.sin())
                        })
                        .collect();
                    dot.add_polygon(&dpts, true);
                    if let Ok(p) = dot.build() {
                        window.paint_path(p, rgb(0xFFFFFF));
                    }
                }
                _ => {}
            }
        },
    )
    .w(px(size_px))
    .h(px(size_px));

    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .w(px(size_px))
        .h(px(size_px))
        .child(drop_canvas)
}

/// Floating LabelPill: height 26pt, capsule, padding 10 left / 4 right,
/// 6×6 state dot, 18×18 stop circle (`ink@0.10`) with 7×7 rounded rect (`r=1.5`).
pub fn render_label_pill(state: BuddyState, palette: &Palette) -> Div {
    render_label_pill_with_breath(state, palette, 0.0)
}

/// Floating LabelPill with `breath`-modulated dot pulse when `Listening`.
pub fn render_label_pill_with_breath(state: BuddyState, palette: &Palette, breath: f32) -> Div {
    let dot_opacity = if state == BuddyState::Listening {
        0.45 + 0.55 * (0.5 + 0.5 * (breath * std::f32::consts::TAU).sin())
    } else {
        1.0
    };
    let dot_color = palette.state_dot(state).opacity(dot_opacity);
    let label = if state.word().is_empty() {
        "Ready"
    } else {
        state.word()
    };

    div()
        .h(px(26.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(7.0))
        .pl(px(10.0))
        .pr(px(4.0))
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
        .child(div().w(px(6.0)).h(px(6.0)).rounded_full().bg(dot_color))
        .child(
            div()
                .text_size(px(typography::LABEL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.ink)
                .child(label),
        )
        .child(
            div()
                .w(px(18.0))
                .h(px(18.0))
                .rounded_full()
                .bg(palette.ink.opacity(0.10))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(7.0))
                        .h(px(7.0))
                        .rounded(px(1.5))
                        .bg(palette.ink),
                ),
        )
}

/// Companion SpeechBubble: max text width 216pt, 13.5pt medium, radius 14pt,
/// type-on 22 ms/char capped 0.9 s, fadeIn 0.15 s / fadeOut 0.35 s,
/// padding `py(9)` `pl(20)` `pr(12)`, `ink2` transcript, curved left tail.
pub fn render_bubble(bubble: &BubbleState, palette: &Palette, show_cursor: bool) -> Div {
    let opacity = bubble.opacity();
    let visible = bubble.visible_text();
    let lift_y = -4.0 * (1.0 - opacity);
    let tail_fill = palette.material_tint.opacity(opacity);
    let tail_border = palette.hairline.opacity(opacity);

    let mut content = div()
        .flex()
        .flex_row()
        .items_end()
        .flex_wrap()
        .child(
            div()
                .max_w(px(216.0))
                .text_size(px(typography::BUBBLE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.ink2.opacity(opacity))
                .line_height(px(19.0))
                .child(visible),
        );

    if show_cursor {
        content = content.child(
            div()
                .ml(px(2.0))
                .w(px(1.5))
                .h(px(15.0))
                .bg(palette.canopy.opacity(opacity)),
        );
    }

    let tail = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let x = f32::from(bounds.origin.x);
            let y = f32::from(bounds.origin.y);
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);

            // Curved speech bubble tail pointing left toward the Drop
            let mut fill = PathBuilder::fill();
            fill.move_to(point(px(x + w), px(y)));
            fill.curve_to(
                point(px(x), px(y + h * 0.50)),
                point(px(x + w * 0.35), px(y + h * 0.20)),
            );
            fill.curve_to(
                point(px(x + w), px(y + h)),
                point(px(x + w * 0.35), px(y + h * 0.80)),
            );
            fill.close();
            if let Ok(p) = fill.build() {
                window.paint_path(p, tail_fill);
            }

            let mut edge = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                line_width: 1.0,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            }));
            edge.move_to(point(px(x + w), px(y)));
            edge.curve_to(
                point(px(x), px(y + h * 0.50)),
                point(px(x + w * 0.35), px(y + h * 0.20)),
            );
            edge.curve_to(
                point(px(x + w), px(y + h)),
                point(px(x + w * 0.35), px(y + h * 0.80)),
            );
            if let Ok(p) = edge.build() {
                window.paint_path(p, tail_border);
            }
        },
    )
    .absolute()
    .left(px(-7.0))
    .top(px(12.0))
    .w(px(8.0))
    .h(px(12.0));

    div()
        .relative()
        .top(px(lift_y))
        .max_w(px(244.0))
        .pt(px(9.0))
        .pb(px(9.0))
        .pl(px(20.0))
        .pr(px(12.0))
        .rounded(px(radius::BUBBLE))
        .bg(palette.material_tint.opacity(opacity))
        .border_1()
        .border_color(palette.hairline.opacity(opacity))
        .shadow(vec![
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.16 * opacity),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(9.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, 0.10 * opacity),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(1.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ])
        .child(tail)
        .child(content)
}

/// Combined Companion cluster: Drop badge + status label pill + optional speech bubble.
pub fn render_companion(
    state: BuddyState,
    bubble: Option<&BubbleState>,
    palette: &Palette,
    breath: f32,
) -> Div {
    let mut badge_col = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(space::S6))
        .child(render_drop(state, palette, buddy::SIZE, breath));

    if state != BuddyState::Idle {
        badge_col = badge_col.child(render_label_pill_with_breath(state, palette, breath));
    }

    let mut row = div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(space::S12))
        .child(badge_col);

    if let Some(b) = bubble {
        let cursor_on = state == BuddyState::Listening && ((b.elapsed_secs * 2.0) as i32 % 2 == 0);
        row = row.child(render_bubble(b, palette, cursor_on));
    }

    row
}
