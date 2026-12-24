//! Full Freefall overlay canvas matching exact macOS metrics from
//! `DrawLayer.swift` and `DrawOverlay.swift`:
//! - 3-pass strokes (glow `color@0.55 w+5`, dark halo `black@0.28 w+2.5`, main `color w`).
//! - `marker`: single pass `color@0.38`, width `16pt`.
//! - `arrow`/`stroke`/`pen`: default width `3.5pt`; others `3.0pt`.
//! - `box`/`highlight`: radius `min(8, min(w,h)/3)`, fill `color@0.08`.
//! - Arrow head: size `11 + w*1.6`, halo `black@0.28` + filled `color`.
//! - Shape `label` pill: fill `color`, border `white@0.85` `1pt`, white `14pt` `"F"` disc, white `12.5pt semibold`.
//! - Free `text`: `color` `"F"` disc (white ink) + `15pt semibold` text.
//! - `step`: `26pt` circle, fill `color`, `2pt` white border, `13pt bold` white number.
//! - `NoteCard`: `260pt` wide, `3pt` left accent bar, header `"Freefall"` (`11pt` `ink2`), body `12.5pt` (`ink`).
//! - `AnswerCard`: `380x420pt` max, header `"Freefall"` + `Copy`/`Close` `22pt` capsule buttons, `surfaceSunken` code blocks `r=6`.

use gpui::{
    BoxShadow, Div, FontWeight, Hsla, InteractiveElement, ParentElement, PathBuilder, Pixels,
    Point, StatefulInteractiveElement, Styled, canvas, div, hsla, point, px, rgb, rgba,
};

use crate::theme::{Palette, radius, space, typography};

/// Overlay drawing primitives supported by the GPUI spike.
#[derive(Clone, Debug)]
pub enum OverlayShape {
    Box {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Hsla,
        stroke_width: f32,
        highlight: bool,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        color: Hsla,
        stroke_width: f32,
    },
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        color: Hsla,
        stroke_width: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Hsla,
        stroke_width: f32,
    },
    Arrow {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        /// Optional quadratic curve control point; `None` draws a straight arrow.
        ctrl: Option<(f32, f32)>,
        color: Hsla,
        stroke_width: f32,
    },
    Stroke {
        points: Vec<(f32, f32)>,
        color: Hsla,
        stroke_width: f32,
    },
    Pen {
        points: Vec<(f32, f32)>,
        color: Hsla,
        stroke_width: f32,
    },
    Marker {
        points: Vec<(f32, f32)>,
        color: Hsla,
        stroke_width: f32,
    },
    Step {
        number: u32,
        x: f32,
        y: f32,
        color: Hsla,
    },
    Label {
        text: String,
        x: f32,
        y: f32,
        color: Hsla,
    },
    Card {
        body: String,
        x: f32,
        y: f32,
        color: Hsla,
    },
    Text {
        text: String,
        x: f32,
        y: f32,
        color: Hsla,
    },
    Answer {
        id: usize,
        body: String,
        code: Option<String>,
        x: f32,
        y: f32,
    },
}

/// Build a realistic demo scene showcasing every overlay shape.
pub fn demo_scene(palette: &Palette) -> Vec<OverlayShape> {
    vec![
        // Highlighted box (3.0pt default)
        OverlayShape::Box {
            x: 44.0,
            y: 92.0,
            w: 220.0,
            h: 84.0,
            color: palette.canopy,
            stroke_width: 3.0,
            highlight: true,
        },
        // Plain box (3.0pt default)
        OverlayShape::Box {
            x: 290.0,
            y: 92.0,
            w: 150.0,
            h: 84.0,
            color: palette.sky,
            stroke_width: 3.0,
            highlight: false,
        },
        // Circle (3.0pt default)
        OverlayShape::Circle {
            cx: 525.0,
            cy: 134.0,
            r: 40.0,
            color: palette.landed,
            stroke_width: 3.0,
        },
        // Ellipse (3.0pt default)
        OverlayShape::Ellipse {
            cx: 675.0,
            cy: 134.0,
            rx: 68.0,
            ry: 36.0,
            color: palette.hold,
            stroke_width: 3.0,
        },
        // Straight line (3.0pt default)
        OverlayShape::Line {
            x1: 44.0,
            y1: 214.0,
            x2: 240.0,
            y2: 214.0,
            color: palette.ink2,
            stroke_width: 3.0,
        },
        // Straight arrow (3.5pt default)
        OverlayShape::Arrow {
            x1: 264.0,
            y1: 134.0,
            x2: 290.0,
            y2: 134.0,
            ctrl: None,
            color: palette.canopy,
            stroke_width: 3.5,
        },
        // Curved arrow (3.5pt default)
        OverlayShape::Arrow {
            x1: 154.0,
            y1: 176.0,
            x2: 335.0,
            y2: 280.0,
            ctrl: Some((175.0, 272.0)),
            color: palette.cutaway,
            stroke_width: 3.5,
        },
        // Freehand stroke (3.5pt default)
        OverlayShape::Stroke {
            points: vec![
                (44.0, 250.0),
                (82.0, 238.0),
                (122.0, 256.0),
                (166.0, 240.0),
                (212.0, 254.0),
            ],
            color: palette.sky,
            stroke_width: 3.5,
        },
        // Pen ink (3.5pt default)
        OverlayShape::Pen {
            points: vec![
                (44.0, 294.0),
                (76.0, 286.0),
                (108.0, 300.0),
                (142.0, 288.0),
                (180.0, 298.0),
                (218.0, 290.0),
            ],
            color: palette.canopy,
            stroke_width: 3.5,
        },
        // Marker highlight (single pass color@0.38, width 16pt)
        OverlayShape::Marker {
            points: vec![
                (44.0, 334.0),
                (104.0, 332.0),
                (168.0, 336.0),
                (238.0, 334.0),
            ],
            color: palette.hold,
            stroke_width: 16.0,
        },
        // Free text annotation (color "F" disc + 15pt semibold)
        OverlayShape::Text {
            text: "Marker, pen & freehand stroke".to_string(),
            x: 44.0,
            y: 358.0,
            color: palette.canopy,
        },
        // Step badge (26pt circle)
        OverlayShape::Step {
            number: 1,
            x: 34.0,
            y: 82.0,
            color: palette.canopy,
        },
        OverlayShape::Step {
            number: 2,
            x: 280.0,
            y: 82.0,
            color: palette.sky,
        },
        // Shape label pill (color fill, white 14pt "F" disc, white 12.5pt semibold)
        OverlayShape::Label {
            text: "Click target".to_string(),
            x: 84.0,
            y: 120.0,
            color: palette.canopy,
        },
        // NoteCard (260pt wide, 3pt left accent bar, header "Freefall" 11pt ink2, body 12.5pt ink)
        OverlayShape::Card {
            body: "All overlay primitives rendered in 3 passes on one GPUI canvas with transparent Wayland backing.".to_string(),
            x: 340.0,
            y: 256.0,
            color: palette.canopy,
        },
        // AnswerCard (380x420 max, header "Freefall" + Copy/Close 22pt capsules, code block r=6)
        OverlayShape::Answer {
            id: 1,
            body: "This 380×420 Answer card demonstrates Freefall's floating answer surface on Linux with GPUI 0.2.2.\n\n• Click Close or the card itself to dismiss.\n• Press Esc once to deny the Confirm Pill or clear drawings.\n• Press Esc twice quickly to quit.".to_string(),
            code: Some("cargo run -p freefall-gpui-app".to_string()),
            x: 780.0,
            y: 92.0,
        },
    ]
}

fn rounded_rect_points(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Point<Pixels>> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let mut pts = Vec::with_capacity(28);
    let corners = [
        (x + w - r, y + r, -std::f32::consts::FRAC_PI_2, 0.0),
        (x + w - r, y + h - r, 0.0, std::f32::consts::FRAC_PI_2),
        (x + r, y + h - r, std::f32::consts::FRAC_PI_2, std::f32::consts::PI),
        (
            x + r,
            y + r,
            std::f32::consts::PI,
            3.0 * std::f32::consts::FRAC_PI_2,
        ),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..=6 {
            let t = i as f32 / 6.0;
            let a = a0 + (a1 - a0) * t;
            pts.push(point(px(cx + r * a.cos()), px(cy + r * a.sin())));
        }
    }
    pts
}

fn ellipse_points(cx: f32, cy: f32, rx: f32, ry: f32, segs: usize) -> Vec<Point<Pixels>> {
    (0..=segs)
        .map(|i| {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            point(px(cx + rx * a.cos()), px(cy + ry * a.sin()))
        })
        .collect()
}

/// Draw a 3-pass Freefall stroke matching `DrawLayer.swift`:
/// 1. Glow: `color@0.55`, width `w + 5` (softened outer halo approximation)
/// 2. Dark halo: `black@0.28`, width `w + 2.5`
/// 3. Main: `color`, width `w`
fn paint_three_pass_polygon(
    window: &mut gpui::Window,
    pts: &[Point<Pixels>],
    closed: bool,
    color: Hsla,
    width: f32,
) {
    let mut glow = PathBuilder::stroke(px(width + 5.0));
    glow.add_polygon(pts, closed);
    if let Ok(path) = glow.build() {
        window.paint_path(path, color.opacity(0.55 * 0.45));
    }

    let mut halo = PathBuilder::stroke(px(width + 2.5));
    halo.add_polygon(pts, closed);
    if let Ok(path) = halo.build() {
        window.paint_path(path, hsla(0.0, 0.0, 0.0, 0.28));
    }

    let mut main = PathBuilder::stroke(px(width));
    main.add_polygon(pts, closed);
    if let Ok(path) = main.build() {
        window.paint_path(path, color);
    }
}

/// Render the full overlay canvas plus positioned rich UI primitives.
pub fn render_overlay(
    shapes: &[OverlayShape],
    palette: &Palette,
    on_dismiss_answer: impl Fn(usize, &mut gpui::Window, &mut gpui::App) + Clone + 'static,
) -> Div {
    let vector_shapes = shapes.to_vec();

    let vector_layer = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let ox = f32::from(bounds.origin.x);
            let oy = f32::from(bounds.origin.y);
            let shift = |x: f32, y: f32| point(px(ox + x), px(oy + y));

            for shape in &vector_shapes {
                match shape {
                    OverlayShape::Box {
                        x,
                        y,
                        w,
                        h,
                        color,
                        stroke_width,
                        highlight,
                    } => {
                        let r = w.min(*h) / 3.0;
                        let r = r.min(8.0);
                        let pts = rounded_rect_points(ox + *x, oy + *y, *w, *h, r);
                        if *highlight {
                            let mut fill = PathBuilder::fill();
                            fill.add_polygon(&pts, true);
                            if let Ok(path) = fill.build() {
                                window.paint_path(path, color.opacity(0.08));
                            }
                        }
                        paint_three_pass_polygon(window, &pts, true, *color, *stroke_width);
                    }
                    OverlayShape::Circle {
                        cx,
                        cy,
                        r,
                        color,
                        stroke_width,
                    } => {
                        let pts = ellipse_points(ox + *cx, oy + *cy, *r, *r, 40);
                        paint_three_pass_polygon(window, &pts, true, *color, *stroke_width);
                    }
                    OverlayShape::Ellipse {
                        cx,
                        cy,
                        rx,
                        ry,
                        color,
                        stroke_width,
                    } => {
                        let pts = ellipse_points(ox + *cx, oy + *cy, *rx, *ry, 44);
                        paint_three_pass_polygon(window, &pts, true, *color, *stroke_width);
                    }
                    OverlayShape::Line {
                        x1,
                        y1,
                        x2,
                        y2,
                        color,
                        stroke_width,
                    } => {
                        let pts = [shift(*x1, *y1), shift(*x2, *y2)];
                        paint_three_pass_polygon(window, &pts, false, *color, *stroke_width);
                    }
                    OverlayShape::Arrow {
                        x1,
                        y1,
                        x2,
                        y2,
                        ctrl,
                        color,
                        stroke_width,
                    } => {
                        let build_shaft = |w: f32| {
                            let mut b = PathBuilder::stroke(px(w));
                            b.move_to(shift(*x1, *y1));
                            if let Some((cx, cy)) = ctrl {
                                b.curve_to(shift(*x2, *y2), shift(*cx, *cy));
                            } else {
                                b.line_to(shift(*x2, *y2));
                            }
                            b.build()
                        };
                        if let Ok(p) = build_shaft(*stroke_width + 5.0) {
                            window.paint_path(p, color.opacity(0.55 * 0.45));
                        }
                        if let Ok(p) = build_shaft(*stroke_width + 2.5) {
                            window.paint_path(p, hsla(0.0, 0.0, 0.0, 0.28));
                        }
                        if let Ok(p) = build_shaft(*stroke_width) {
                            window.paint_path(p, *color);
                        }

                        // Arrowhead: size `11 + w * 1.6`, halo `black@0.28` `2.5pt` + filled `color`
                        let (tx, ty) = if let Some((cx, cy)) = ctrl {
                            (*x2 - *cx, *y2 - *cy)
                        } else {
                            (*x2 - *x1, *y2 - *y1)
                        };
                        let len = (tx * tx + ty * ty).sqrt().max(0.001);
                        let ux = tx / len;
                        let uy = ty / len;
                        let head_len = 11.0 + *stroke_width * 1.6;
                        let head_w = head_len * 0.45;
                        let tip = shift(*x2, *y2);
                        let p1 = shift(
                            *x2 - ux * head_len - uy * head_w,
                            *y2 - uy * head_len + ux * head_w,
                        );
                        let p2 = shift(
                            *x2 - ux * head_len + uy * head_w,
                            *y2 - uy * head_len - ux * head_w,
                        );
                        let head_pts = [tip, p1, p2];
                        let mut halo = PathBuilder::stroke(px(2.5));
                        halo.add_polygon(&head_pts, true);
                        if let Ok(p) = halo.build() {
                            window.paint_path(p, hsla(0.0, 0.0, 0.0, 0.28));
                        }
                        let mut head = PathBuilder::fill();
                        head.add_polygon(&head_pts, true);
                        if let Ok(p) = head.build() {
                            window.paint_path(p, *color);
                        }
                    }
                    OverlayShape::Stroke {
                        points,
                        color,
                        stroke_width,
                    }
                    | OverlayShape::Pen {
                        points,
                        color,
                        stroke_width,
                    } => {
                        if points.len() >= 2 {
                            let pts: Vec<_> = points.iter().map(|(x, y)| shift(*x, *y)).collect();
                            paint_three_pass_polygon(window, &pts, false, *color, *stroke_width);
                        }
                    }
                    OverlayShape::Marker {
                        points,
                        color,
                        stroke_width,
                    } => {
                        // Single pass `color@0.38`, width `16pt`
                        if points.len() >= 2 {
                            let mut b = PathBuilder::stroke(px(*stroke_width));
                            b.move_to(shift(points[0].0, points[0].1));
                            for (px_i, py_i) in &points[1..] {
                                b.line_to(shift(*px_i, *py_i));
                            }
                            if let Ok(path) = b.build() {
                                window.paint_path(path, color.opacity(0.38));
                            }
                        }
                    }
                    _ => {}
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full();

    let mut root = div().relative().size_full().child(vector_layer);

    for shape in shapes {
        match shape {
            OverlayShape::Step {
                number,
                x,
                y,
                color,
            } => {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y))
                        .w(px(26.0))
                        .h(px(26.0))
                        .rounded_full()
                        .bg(*color)
                        .border_2()
                        .border_color(rgb(0xFFFFFF))
                        .flex()
                        .items_center()
                        .justify_center()
                        .shadow(vec![BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, 0.22),
                            offset: point(px(0.0), px(2.0)),
                            blur_radius: px(6.0),
                            spread_radius: px(0.0),
                        }])
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(number.to_string()),
                        ),
                );
            }
            OverlayShape::Label { text, x, y, color } => {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y))
                        .min_h(px(22.0))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(space::S6))
                        .pl(px(4.0))
                        .pr(px(10.0))
                        .py(px(3.0))
                        .rounded_full()
                        .bg(*color)
                        .border_1()
                        .border_color(rgba(0xFFFFFFD9))
                        .shadow(vec![BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, 0.16),
                            offset: point(px(0.0), px(4.0)),
                            blur_radius: px(9.0),
                            spread_radius: px(0.0),
                        }])
                        .child(
                            div()
                                .w(px(14.0))
                                .h(px(14.0))
                                .rounded_full()
                                .bg(rgb(0xFFFFFF))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(*color)
                                        .child("F"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(text.clone()),
                        ),
                );
            }
            OverlayShape::Card { body, x, y, color } => {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y))
                        .w(px(260.0))
                        .flex()
                        .flex_row()
                        .rounded(px(radius::CARD))
                        .overflow_hidden()
                        .bg(palette.material_tint)
                        .border_1()
                        .border_color(palette.hairline)
                        .shadow(vec![
                            BoxShadow {
                                color: hsla(0.0, 0.0, 0.0, 0.16),
                                offset: point(px(0.0), px(6.0)),
                                blur_radius: px(9.0),
                                spread_radius: px(0.0),
                            },
                            BoxShadow {
                                color: hsla(0.0, 0.0, 0.0, 0.10),
                                offset: point(px(0.0), px(1.0)),
                                blur_radius: px(1.0),
                                spread_radius: px(0.0),
                            },
                        ])
                        // 3pt left accent bar
                        .child(div().w(px(3.0)).bg(*color))
                        .child(
                            div()
                                .flex_1()
                                .p(px(space::S12))
                                .flex()
                                .flex_col()
                                .gap(px(space::S4))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(palette.ink2)
                                        .child("Freefall"),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(palette.ink)
                                        .line_height(px(18.0))
                                        .child(body.clone()),
                                ),
                        ),
                );
            }
            OverlayShape::Text { text, x, y, color } => {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(space::S6))
                        .child(
                            div()
                                .w(px(16.0))
                                .h(px(16.0))
                                .rounded_full()
                                .bg(*color)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("F"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(*color)
                                .child(text.clone()),
                        ),
                );
            }
            OverlayShape::Answer {
                id,
                body,
                code,
                x,
                y,
            } => {
                let answer_id = *id;
                let on_dismiss = on_dismiss_answer.clone();
                let on_dismiss_close = on_dismiss_answer.clone();

                let mut card = div()
                    .id(("answer-card", answer_id))
                    .absolute()
                    .left(px(*x))
                    .top(px(*y))
                    .max_w(px(380.0))
                    .w(px(380.0))
                    .max_h(px(420.0))
                    .p(px(space::S16))
                    .rounded(px(radius::WINDOW))
                    .bg(palette.material_tint)
                    .border_1()
                    .border_color(palette.hairline)
                    .shadow(vec![
                        BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, 0.16),
                            offset: point(px(0.0), px(6.0)),
                            blur_radius: px(9.0),
                            spread_radius: px(0.0),
                        },
                        BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, 0.10),
                            offset: point(px(0.0), px(1.0)),
                            blur_radius: px(1.0),
                            spread_radius: px(0.0),
                        },
                    ])
                    .flex()
                    .flex_col()
                    .gap(px(space::S12))
                    .on_click(move |_ev, window, cx| on_dismiss(answer_id, window, cx))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(typography::TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink)
                                    .child("Freefall"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(space::S6))
                                    .child(
                                        div()
                                            .id(("answer-copy", answer_id))
                                            .cursor_pointer()
                                            .h(px(22.0))
                                            .px(px(10.0))
                                            .rounded_full()
                                            .bg(palette.ink.opacity(0.07))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(typography::CAPTION))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(palette.ink)
                                            .child("Copy"),
                                    )
                                    .child(
                                        div()
                                            .id(("answer-close", answer_id))
                                            .cursor_pointer()
                                            .h(px(22.0))
                                            .px(px(10.0))
                                            .rounded_full()
                                            .bg(palette.surface.opacity(0.95))
                                            .border_1()
                                            .border_color(palette.hairline_strong)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(typography::CAPTION))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(palette.ink2)
                                            .on_click(move |_ev, window, cx| {
                                                cx.stop_propagation();
                                                on_dismiss_close(answer_id, window, cx);
                                            })
                                            .child("Close"),
                                    ),
                            ),
                    )
                    .child(div().w_full().h(px(0.5)).bg(palette.hairline))
                    .child(
                        div()
                            .text_size(px(typography::BODY))
                            .text_color(palette.ink)
                            .line_height(px(20.0))
                            .child(body.clone()),
                    );

                if let Some(snippet) = code {
                    card = card.child(
                        div()
                            .p(px(space::S8))
                            .rounded(px(6.0))
                            .bg(palette.surface_sunken)
                            .border_1()
                            .border_color(palette.hairline)
                            .text_size(px(typography::MONO))
                            .text_color(palette.ink2)
                            .child(snippet.clone()),
                    );
                }

                root = root.child(card);
            }
            _ => {}
        }
    }

    root
}
