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
    BoxShadow, ClipboardItem, Div, FontWeight, Hsla, InteractiveElement, ParentElement,
    PathBuilder, Pixels, Point, StatefulInteractiveElement, Styled, canvas, div, hsla, point, px,
    rgb, rgba,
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
            body: "This 380×420 Answer card demonstrates Freefall's floating answer surface on Linux with GPUI 0.3.0.\n\n• Click Close or the card itself to dismiss.\n• Press Esc once to deny the Confirm Pill or clear drawings.\n• Press Esc twice quickly to quit.".to_string(),
            code: Some("cargo run -p freefall-gpui-app".to_string()),
            x: 780.0,
            y: 92.0,
        },
    ]
}

fn rounded_rect_points(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Point<Pixels>> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let mut pts = Vec::with_capacity(29);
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
    if let Some(&first) = pts.first() {
        pts.push(first);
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

fn quadratic_points(
    p0: Point<Pixels>,
    ctrl: Point<Pixels>,
    p2: Point<Pixels>,
    segs: usize,
) -> Vec<Point<Pixels>> {
    let (x0, y0) = (f32::from(p0.x), f32::from(p0.y));
    let (cx, cy) = (f32::from(ctrl.x), f32::from(ctrl.y));
    let (x2, y2) = (f32::from(p2.x), f32::from(p2.y));
    (0..=segs)
        .map(|i| {
            let t = i as f32 / segs as f32;
            let mt = 1.0 - t;
            let x = mt * mt * x0 + 2.0 * mt * t * cx + t * t * x2;
            let y = mt * mt * y0 + 2.0 * mt * t * cy + t * t * y2;
            point(px(x), px(y))
        })
        .collect()
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

const SHAPE_STAGGER_SECS: f32 = 0.08;
const SHAPE_MAX_STAGGER_SECS: f32 = 0.65;

/// Total duration (seconds) until every shape in a batch finishes its draw-on animation.
pub fn shapes_anim_duration(count: usize) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let last_delay = ((count - 1) as f32 * SHAPE_STAGGER_SECS).min(SHAPE_MAX_STAGGER_SECS);
    last_delay + 0.50
}

fn shape_progress(index: usize, elapsed_secs: f32, duration: f32) -> f32 {
    let delay = (index as f32 * SHAPE_STAGGER_SECS).min(SHAPE_MAX_STAGGER_SECS);
    ((elapsed_secs - delay) / duration).clamp(0.0, 1.0)
}

/// Slice a polyline to the first `progress` fraction (0.0..=1.0) of its total arc length.
/// Returns the sliced points and, while actively drawing, the moving tip position.
fn slice_polyline(
    pts: &[Point<Pixels>],
    progress: f32,
) -> (Vec<Point<Pixels>>, Option<Point<Pixels>>) {
    let p = progress.clamp(0.0, 1.0);
    if pts.len() < 2 || p <= 0.0 {
        return (Vec::new(), None);
    }
    if p >= 1.0 {
        return (pts.to_vec(), None);
    }

    let mut total = 0.0_f32;
    let mut seg_lens = Vec::with_capacity(pts.len() - 1);
    for w in pts.windows(2) {
        let dx = f32::from(w[1].x) - f32::from(w[0].x);
        let dy = f32::from(w[1].y) - f32::from(w[0].y);
        let len = (dx * dx + dy * dy).sqrt();
        seg_lens.push(len);
        total += len;
    }
    if total <= 0.001 {
        return (pts.to_vec(), None);
    }

    let target = total * p;
    let mut accum = 0.0_f32;
    let mut out = Vec::with_capacity(pts.len() + 1);
    out.push(pts[0]);

    for (i, &seg) in seg_lens.iter().enumerate() {
        let a = pts[i];
        let b = pts[i + 1];
        if accum + seg >= target {
            let local_t = if seg > 0.0001 {
                ((target - accum) / seg).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let tip = point(
                px(f32::from(a.x) + (f32::from(b.x) - f32::from(a.x)) * local_t),
                px(f32::from(a.y) + (f32::from(b.y) - f32::from(a.y)) * local_t),
            );
            out.push(tip);
            return (out, Some(tip));
        }
        out.push(b);
        accum += seg;
    }

    (out, None)
}

/// Paint a small glowing drawing-tip spark while a stroke is actively animating.
fn paint_draw_tip(window: &mut gpui::Window, tip: Point<Pixels>, color: Hsla, width: f32) {
    let cx = f32::from(tip.x);
    let cy = f32::from(tip.y);
    let halo_r = (width * 1.45).max(4.5);
    let core_r = (width * 0.65).max(2.2);

    let mut halo = PathBuilder::fill();
    halo.add_polygon(&ellipse_points(cx, cy, halo_r, halo_r, 12), true);
    if let Ok(path) = halo.build() {
        window.paint_path(path, color.opacity(0.65));
    }

    let mut core = PathBuilder::fill();
    core.add_polygon(&ellipse_points(cx, cy, core_r, core_r, 10), true);
    if let Ok(path) = core.build() {
        window.paint_path(path, hsla(0.0, 0.0, 1.0, 0.95));
    }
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
    if pts.len() < 2 {
        return;
    }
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

/// Render the full overlay canvas plus positioned rich UI primitives with draw-on animations.
pub fn render_overlay(
    shapes: &[OverlayShape],
    elapsed_secs: f32,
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

            for (idx, shape) in vector_shapes.iter().enumerate() {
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
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.42));
                        if p <= 0.001 {
                            continue;
                        }
                        let r = w.min(*h) / 3.0;
                        let r = r.min(8.0);
                        let pts = rounded_rect_points(ox + *x, oy + *y, *w, *h, r);
                        if *highlight {
                            let fill_k = ((p - 0.30) / 0.70).clamp(0.0, 1.0);
                            if fill_k > 0.0 {
                                let mut fill = PathBuilder::fill();
                                fill.add_polygon(&pts, true);
                                if let Ok(path) = fill.build() {
                                    window.paint_path(path, color.opacity(0.08 * fill_k));
                                }
                            }
                        }
                        let (sliced, tip) = slice_polyline(&pts, p);
                        paint_three_pass_polygon(window, &sliced, p >= 1.0, *color, *stroke_width);
                        if let Some(tip_pt) = tip {
                            paint_draw_tip(window, tip_pt, *color, *stroke_width);
                        }
                    }
                    OverlayShape::Circle {
                        cx,
                        cy,
                        r,
                        color,
                        stroke_width,
                    } => {
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.40));
                        if p <= 0.001 {
                            continue;
                        }
                        let pts = ellipse_points(ox + *cx, oy + *cy, *r, *r, 44);
                        let (sliced, tip) = slice_polyline(&pts, p);
                        paint_three_pass_polygon(window, &sliced, p >= 1.0, *color, *stroke_width);
                        if let Some(tip_pt) = tip {
                            paint_draw_tip(window, tip_pt, *color, *stroke_width);
                        }
                    }
                    OverlayShape::Ellipse {
                        cx,
                        cy,
                        rx,
                        ry,
                        color,
                        stroke_width,
                    } => {
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.40));
                        if p <= 0.001 {
                            continue;
                        }
                        let pts = ellipse_points(ox + *cx, oy + *cy, *rx, *ry, 48);
                        let (sliced, tip) = slice_polyline(&pts, p);
                        paint_three_pass_polygon(window, &sliced, p >= 1.0, *color, *stroke_width);
                        if let Some(tip_pt) = tip {
                            paint_draw_tip(window, tip_pt, *color, *stroke_width);
                        }
                    }
                    OverlayShape::Line {
                        x1,
                        y1,
                        x2,
                        y2,
                        color,
                        stroke_width,
                    } => {
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.28));
                        if p <= 0.001 {
                            continue;
                        }
                        let pts = [shift(*x1, *y1), shift(*x2, *y2)];
                        let (sliced, tip) = slice_polyline(&pts, p);
                        paint_three_pass_polygon(window, &sliced, false, *color, *stroke_width);
                        if let Some(tip_pt) = tip {
                            paint_draw_tip(window, tip_pt, *color, *stroke_width);
                        }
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
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.38));
                        if p <= 0.001 {
                            continue;
                        }
                        let shaft_pts = if let Some((cx, cy)) = ctrl {
                            quadratic_points(shift(*x1, *y1), shift(*cx, *cy), shift(*x2, *y2), 28)
                        } else {
                            vec![shift(*x1, *y1), shift(*x2, *y2)]
                        };
                        let (sliced, tip) = slice_polyline(&shaft_pts, p);
                        paint_three_pass_polygon(window, &sliced, false, *color, *stroke_width);
                        if let Some(tip_pt) = tip {
                            if p < 0.78 {
                                paint_draw_tip(window, tip_pt, *color, *stroke_width);
                            }
                        }

                        // Arrowhead pops in smoothly as the shaft approaches the tip.
                        let head_t = ((p - 0.70) / 0.30).clamp(0.0, 1.0);
                        if head_t > 0.01 {
                            let head_scale = ease_out_back(head_t).max(0.01);
                            let (tx, ty) = if let Some((cx, cy)) = ctrl {
                                (*x2 - *cx, *y2 - *cy)
                            } else {
                                (*x2 - *x1, *y2 - *y1)
                            };
                            let len = (tx * tx + ty * ty).sqrt().max(0.001);
                            let ux = tx / len;
                            let uy = ty / len;
                            let head_len = (11.0 + *stroke_width * 1.6) * head_scale;
                            let head_w = head_len * 0.45;
                            let tip_pt = shift(*x2, *y2);
                            let p1 = shift(
                                *x2 - ux * head_len - uy * head_w,
                                *y2 - uy * head_len + ux * head_w,
                            );
                            let p2 = shift(
                                *x2 - ux * head_len + uy * head_w,
                                *y2 - uy * head_len - ux * head_w,
                            );
                            let head_pts = [tip_pt, p1, p2];
                            let mut halo = PathBuilder::stroke(px(2.5));
                            halo.add_polygon(&head_pts, true);
                            if let Ok(path) = halo.build() {
                                window.paint_path(path, hsla(0.0, 0.0, 0.0, 0.28 * head_t));
                            }
                            let mut head = PathBuilder::fill();
                            head.add_polygon(&head_pts, true);
                            if let Ok(path) = head.build() {
                                window.paint_path(path, color.opacity(head_t));
                            }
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
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.45));
                        if p <= 0.001 {
                            continue;
                        }
                        if points.len() >= 2 {
                            let pts: Vec<_> = points.iter().map(|(x, y)| shift(*x, *y)).collect();
                            let (sliced, tip) = slice_polyline(&pts, p);
                            paint_three_pass_polygon(window, &sliced, false, *color, *stroke_width);
                            if let Some(tip_pt) = tip {
                                paint_draw_tip(window, tip_pt, *color, *stroke_width);
                            }
                        }
                    }
                    OverlayShape::Marker {
                        points,
                        color,
                        stroke_width,
                    } => {
                        let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.38));
                        if p <= 0.001 {
                            continue;
                        }
                        // Single pass `color@0.38`, width `16pt`
                        if points.len() >= 2 {
                            let pts: Vec<_> = points.iter().map(|(x, y)| shift(*x, *y)).collect();
                            let (sliced, _tip) = slice_polyline(&pts, p);
                            if sliced.len() >= 2 {
                                let mut b = PathBuilder::stroke(px(*stroke_width));
                                b.move_to(sliced[0]);
                                for &pt in &sliced[1..] {
                                    b.line_to(pt);
                                }
                                if let Ok(path) = b.build() {
                                    window.paint_path(path, color.opacity(0.38));
                                }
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

    for (idx, shape) in shapes.iter().enumerate() {
        match shape {
            OverlayShape::Step {
                number,
                x,
                y,
                color,
            } => {
                let raw = shape_progress(idx, elapsed_secs, 0.24);
                if raw <= 0.001 {
                    continue;
                }
                let p = ease_out_cubic(raw);
                let scale = 0.55 + 0.45 * ease_out_back(raw);
                let sz = 26.0 * scale;
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x - sz * 0.5))
                        .top(px(*y - sz * 0.5))
                        .w(px(sz))
                        .h(px(sz))
                        .opacity(p)
                        .rounded_full()
                        .bg(*color)
                        .border_2()
                        .border_color(rgb(0xFFFFFF))
                        .flex()
                        .items_center()
                        .justify_center()
                        .shadow(vec![BoxShadow {
                            color: hsla(0.0, 0.0, 0.0, 0.30 * p),
                            offset: point(px(0.0), px(2.0)),
                            blur_radius: px(4.0),
                            spread_radius: px(0.0),
                            inset: false,
                        }])
                        .child(
                            div()
                                .text_size(px(13.0 * scale))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(number.to_string()),
                        ),
                );
            }
            OverlayShape::Label { text, x, y, color } => {
                let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.26));
                if p <= 0.001 {
                    continue;
                }
                let dy = 6.0 * (1.0 - p);
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y + dy))
                        .opacity(p)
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
                            inset: false,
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
                let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.30));
                if p <= 0.001 {
                    continue;
                }
                let dy = 10.0 * (1.0 - p);
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y + dy))
                        .opacity(p)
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
                        // 3pt left accent bar inset 4pt horizontally and 8pt vertically
                        .child(
                            div()
                                .absolute()
                                .left(px(4.0))
                                .top(px(8.0))
                                .bottom(px(8.0))
                                .w(px(3.0))
                                .rounded(px(2.0))
                                .bg(*color),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .w_full()
                                .px(px(14.0))
                                .py(px(11.0))
                                .flex()
                                .flex_col()
                                .gap(px(space::S4))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .w(px(11.0))
                                                .h(px(11.0))
                                                .rounded_full()
                                                .bg(*color)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .child(
                                                    div()
                                                        .text_size(px(7.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .child("F"),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(palette.ink2)
                                                .child("Freefall"),
                                        ),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .text_size(px(12.5))
                                        .text_color(palette.ink)
                                        .line_height(px(18.0))
                                        .child(body.clone()),
                                ),
                        ),
                );
            }
            OverlayShape::Text { text, x, y, color } => {
                let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.26));
                if p <= 0.001 {
                    continue;
                }
                let dy = 6.0 * (1.0 - p);
                root = root.child(
                    div()
                        .absolute()
                        .left(px(*x))
                        .top(px(*y + dy))
                        .opacity(p)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(space::S6))
                        .child(
                            div()
                                .w(px(14.0))
                                .h(px(14.0))
                                .rounded_full()
                                .bg(*color)
                                .shadow(vec![BoxShadow {
                                    color: hsla(0.0, 0.0, 0.0, 0.25),
                                    offset: point(px(0.0), px(1.0)),
                                    blur_radius: px(2.0),
                                    spread_radius: px(0.0),
                                    inset: false,
                                }])
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .font_weight(FontWeight::EXTRA_BOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child("F"),
                                ),
                        )
                        .child(
                            div()
                                .relative()
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(0.0))
                                        .top(px(1.0))
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(hsla(0.0, 0.0, 0.0, 0.35))
                                        .child(text.clone()),
                                )
                                .child(
                                    div()
                                        .relative()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(*color)
                                        .child(text.clone()),
                                ),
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
                let p = ease_out_cubic(shape_progress(idx, elapsed_secs, 0.32));
                if p <= 0.001 {
                    continue;
                }
                let dy = 12.0 * (1.0 - p);
                let answer_id = *id;
                let on_dismiss = on_dismiss_answer.clone();
                let on_dismiss_close = on_dismiss_answer.clone();
                let copy_text = match code {
                    Some(snippet) => format!("{body}\n\n{snippet}"),
                    None => body.clone(),
                };

                let mut card = div()
                    .id(("answer-card", answer_id))
                    .absolute()
                    .left(px(*x))
                    .top(px(*y + dy))
                    .opacity(p)
                    .max_w(px(380.0))
                    .w(px(380.0))
                    .max_h(px(420.0))
                    .p(px(space::S16))
                    .rounded(px(radius::BUBBLE))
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
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(space::S6))
                                    .child(
                                        div()
                                            .w(px(12.0))
                                            .h(px(12.0))
                                            .rounded_full()
                                            .bg(palette.canopy)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .text_size(px(8.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(0xFFFFFF))
                                                    .child("F"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(typography::CAPTION))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(palette.ink2)
                                            .child("Freefall"),
                                    ),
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
                                            .on_click(move |_ev, _window, cx| {
                                                cx.stop_propagation();
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    copy_text.clone(),
                                                ));
                                            })
                                            .child("Copy"),
                                    )
                                    .child(
                                        div()
                                            .id(("answer-close", answer_id))
                                            .cursor_pointer()
                                            .h(px(22.0))
                                            .px(px(8.0))
                                            .rounded_full()
                                            .bg(palette.ink.opacity(0.06))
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
                                            .child("×"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_size(px(typography::BODY))
                            .text_color(palette.ink)
                            .line_height(px(20.0))
                            .child(body.clone()),
                    );

                if let Some(snippet) = code {
                    card = card.child(
                        div()
                            .w_full()
                            .min_w_0()
                            .p(px(space::S8))
                            .rounded(px(6.0))
                            .bg(palette.surface_sunken)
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
