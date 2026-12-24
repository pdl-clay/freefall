//! Lightweight OpenCode Go / OpenAI-compatible client for live GPUI testing.
//!
//! Reads `.env` at runtime (never embeds the API key in the binary) and uses
//! `python3` stdlib `urllib.request` in a background thread so we add zero
//! extra Rust dependencies to `clients/gpui/`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;

use freefall_gpui_draw::{
    AnswerTarget, ArrowTarget, BoundsTarget, CircleTarget, DrawCommand, Rgba, Target, parse_line,
};
use gpui::Hsla;

use crate::input_linux::{ActionCmd, parse_action_line};
use crate::overlay::OverlayShape;
use crate::theme::Palette;

pub const MODEL_PRIMARY: &str = "deepseek-v4.1-flash";
pub const MODEL_FAST: &str = "glm-5.3-flash";
const DEFAULT_BASE_URL: &str = "https://opencode.ai/zen/go/v1";

#[derive(Clone, Debug)]
pub struct AiConfig {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

impl AiConfig {
    /// Load `OPENAI_COMPATIBLE_API_KEY`, `FREEFALL_OPENAI_COMPATIBLE_BASE_URL`,
    /// and `FREEFALL_PROVIDER` from environment or local `.env`.
    pub fn load() -> Result<Self, String> {
        let mut file_env = HashMap::new();
        for path in [
            PathBuf::from(".env"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.env"),
        ] {
            if let Ok(content) = std::fs::read_to_string(&path) {
                for line in content.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with('#') {
                        continue;
                    }
                    if let Some((k, v)) = trimmed.split_once('=') {
                        file_env.insert(
                            k.trim().to_string(),
                            v.trim().trim_matches('"').trim_matches('\'').to_string(),
                        );
                    }
                }
                break;
            }
        }

        let get = |name: &str| {
            std::env::var(name)
                .ok()
                .filter(|s| !s.is_empty())
                .or_else(|| file_env.get(name).cloned())
        };

        let api_key = get("OPENAI_COMPATIBLE_API_KEY")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "OPENAI_COMPATIBLE_API_KEY not found in env or .env".to_string())?;

        let base_url = get("FREEFALL_OPENAI_COMPATIBLE_BASE_URL")
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
            .trim_end_matches('/')
            .to_string();

        let model = get("FREEFALL_PROVIDER")
            .and_then(|p| p.strip_prefix("openai-compatible:").map(str::to_string))
            .unwrap_or_else(|| MODEL_PRIMARY.to_string());

        Ok(Self {
            base_url,
            api_key,
            model,
        })
    }

    pub fn toggle_model(&mut self) {
        if self.model == MODEL_PRIMARY {
            self.model = MODEL_FAST.to_string();
        } else {
            self.model = MODEL_PRIMARY.to_string();
        }
    }

    pub fn short_model(&self) -> &str {
        if self.model == MODEL_PRIMARY {
            "deepseek-flash"
        } else {
            &self.model
        }
    }
}

#[derive(Debug)]
pub struct AiReply {
    pub model: String,
    pub speech: Option<String>,
    pub raw_text: String,
    pub shapes: Vec<OverlayShape>,
    pub actions: Vec<ActionCmd>,
    pub draw_lines_parsed: usize,
}

const SYSTEM_PROMPT_GUIDE: &str = r#"You are Freefall, a desktop overlay assistant running on Linux Wayland.
ALWAYS write ALL visible text (say, label, card, answer) in Brazilian Portuguese (pt-BR).
You receive a live screenshot of the user's screen along with its exact pixel dimensions [W x H].
Use coordinates strictly in that image's pixel space (0..W, 0..H) — the app automatically scales them to the real display.
Respond concisely with overlay drawing commands, one per line, using ONLY these commands:
- say "mensagem curta em pt-BR"
- box X Y W H "rótulo em pt-BR" color=orange
- circle X Y R "rótulo em pt-BR" color=blue
- arrow X1 Y1 X2 Y2 "rótulo em pt-BR" color=orange
- step K X Y "rótulo em pt-BR" color=green
- label X Y "texto em pt-BR" color=purple
- card X Y "texto em pt-BR" color=cyan
- answer X Y "resumo em markdown em pt-BR"

Do NOT output code fences or extra prose."#;

const SYSTEM_PROMPT_DRIVE: &str = r#"You are Freefall, a desktop automation & overlay assistant running on Linux Wayland.
ALWAYS write ALL visible text (say, label, card, answer) in Brazilian Portuguese (pt-BR).
You receive a live screenshot of the user's screen along with its exact pixel dimensions [W x H].
Use coordinates strictly in that image's pixel space (0..W, 0..H) — the app automatically scales them to the real display.
Respond concisely with overlay and/or REAL desktop action commands, one per line:
- say "mensagem curta em pt-BR"
- box X Y W H "rótulo" color=orange
- circle X Y R "rótulo" color=blue
- arrow X1 Y1 X2 Y2 "rótulo" color=orange
- step K X Y "rótulo" color=green
- label X Y "texto" color=purple
- card X Y "texto" color=cyan
- answer X Y "resumo em markdown em pt-BR"
- move X Y
- click X Y [left|right|middle]
- double X Y
- scroll X Y 0 DY
- type "texto para digitar"
- press KEY   (ex: Return, Escape, Tab, ctrl+l, super+d)

Do NOT output code fences or extra prose."#;

/// Transcribe raw 16 kHz mono PCM16 audio via local `whisper:small` in `.venv`.
pub fn transcribe_pcm(pcm_path: &str) -> Result<String, String> {
    let venv_py = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.venv/bin/python");
    let py_bin = if venv_py.exists() {
        venv_py
    } else {
        PathBuf::from(".venv/bin/python")
    };
    let script = r#"
import sys
from freefall.audio import local_speech
raw = open(sys.argv[1], "rb").read()
if len(raw) % 2:
    raw = raw[:-1]
if len(raw) < 3200:
    sys.stderr.write("Áudio muito curto. Fale por pelo menos meio segundo.")
    sys.exit(2)
text = local_speech._run("whisper:small", raw, 16000, "pt").strip()
sys.stdout.write(text)
"#;
    let out = Command::new(&py_bin)
        .arg("-c")
        .arg(script)
        .arg(pcm_path)
        .output()
        .map_err(|e| format!("Falha ao iniciar STT local ({}): {e}", py_bin.display()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("STT local falhou ({})", out.status)
        } else {
            err
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Blocking HTTP call via Python stdlib (run on a worker thread).
pub fn ask_model(
    cfg: &AiConfig,
    prompt: &str,
    palette: &Palette,
    allow_actions: bool,
) -> Result<AiReply, String> {
    let py = r#"
import base64, io, json, os, subprocess, sys, urllib.request, urllib.error

base = os.environ["FF_AI_BASE"].rstrip("/")
key = os.environ["FF_AI_KEY"]
model = os.environ["FF_AI_MODEL"]
system_prompt = os.environ["FF_AI_SYS"]
user_prompt = sys.stdin.read()

scale_x, scale_y = 1.0, 1.0
user_content = user_prompt

# Capture live Wayland screenshot via grim and resize to max 1280px wide JPEG.
try:
    from PIL import Image
    try:
        png = subprocess.check_output(["grim", "-o", "eDP-1", "-"], timeout=8, stderr=subprocess.DEVNULL)
    except Exception:
        png = subprocess.check_output(["grim", "-"], timeout=8, stderr=subprocess.DEVNULL)
    img = Image.open(io.BytesIO(png)).convert("RGB")
    orig_w, orig_h = img.size
    max_w = 1280
    if img.width > max_w:
        nh = round(img.height * (max_w / img.width))
        img = img.resize((max_w, nh), Image.Resampling.LANCZOS)
    img_w, img_h = img.size
    scale_x = orig_w / img_w
    scale_y = orig_h / img_h
    buf = io.BytesIO()
    img.save(buf, format="JPEG", quality=80)
    b64 = base64.b64encode(buf.getvalue()).decode("ascii")
    user_content = [
        {"type": "text", "text": f"[Captura {img_w}x{img_h} — responda coordenadas nessa escala {img_w}x{img_h}] {user_prompt}"},
        {"type": "image_url", "image_url": {"url": f"data:image/jpeg;base64,{b64}"}},
    ]
except Exception as e:
    sys.stderr.write(f"warn: screenshot skipped ({e})\n")

payload = json.dumps({
    "model": model,
    "messages": [
        {"role": "system", "content": system_prompt},
        {"role": "user", "content": user_content},
    ],
    "max_tokens": 2048,
    "temperature": 0.2,
}).encode("utf-8")

req = urllib.request.Request(
    base + "/chat/completions",
    data=payload,
    method="POST",
    headers={
        "Authorization": f"Bearer {key}",
        "Content-Type": "application/json",
        "x-opencode-session": "freefall-gpui-live",
        "User-Agent": "freefall/0.3.1",
    },
)
try:
    with urllib.request.urlopen(req, timeout=45) as resp:
        data = json.loads(resp.read().decode("utf-8"))
except urllib.error.HTTPError as e:
    sys.stderr.write(f"HTTP {e.code}: {e.read().decode('utf-8', 'replace')[:300]}")
    sys.exit(2)
except Exception as e:
    sys.stderr.write(f"{type(e).__name__}: {e}")
    sys.exit(3)

msg = data.get("choices", [{}])[0].get("message", {})
content = (msg.get("content") or "").strip()
if not content:
    sys.stderr.write("Modelo esgotou max_tokens no reasoning sem gerar resposta. Troque para glm-5.3-flash.")
    sys.exit(4)
sys.stdout.write(json.dumps({"scale_x": scale_x, "scale_y": scale_y, "content": content}))
"#;

    let sys_prompt = if allow_actions {
        SYSTEM_PROMPT_DRIVE
    } else {
        SYSTEM_PROMPT_GUIDE
    };

    let venv_py = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.venv/bin/python");
    let py_bin = if venv_py.exists() {
        venv_py
    } else {
        PathBuf::from("python3")
    };

    let mut child = Command::new(&py_bin)
        .arg("-c")
        .arg(py)
        .env("FF_AI_BASE", &cfg.base_url)
        .env("FF_AI_KEY", &cfg.api_key)
        .env("FF_AI_MODEL", &cfg.model)
        .env("FF_AI_SYS", sys_prompt)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn python3: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(prompt.as_bytes());
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("failed waiting for AI call: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("AI request failed ({})", output.status)
        } else {
            err
        });
    }

    let out_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let (scale_x, scale_y, raw_text) = extract_envelope(&out_str);
    let mut reply = parse_ai_reply(cfg.model.clone(), raw_text, palette, allow_actions);
    scale_reply(&mut reply, scale_x, scale_y);
    Ok(reply)
}

/// Extract `{"scale_x": .., "scale_y": .., "content": "..."}` without adding serde_json.
fn extract_envelope(s: &str) -> (f32, f32, String) {
    let parse_f32_after = |needle: &str| -> Option<f32> {
        let idx = s.find(needle)? + needle.len();
        let rest = s[idx..].trim_start();
        let end = rest
            .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .unwrap_or(rest.len());
        rest[..end].parse::<f32>().ok()
    };
    let sx = parse_f32_after("\"scale_x\":").unwrap_or(1.0);
    let sy = parse_f32_after("\"scale_y\":").unwrap_or(1.0);
    if let Some(cidx) = s.find("\"content\":") {
        let rest = s[cidx + "\"content\":".len()..].trim_start();
        if let Some(inner) = rest.strip_prefix('"') {
            let mut out = String::new();
            let mut chars = inner.chars();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    match chars.next() {
                        Some('n') => out.push('\n'),
                        Some('r') => out.push('\r'),
                        Some('t') => out.push('\t'),
                        Some('"') => out.push('"'),
                        Some('\\') => out.push('\\'),
                        Some('u') => {
                            let hex: String = chars.by_ref().take(4).collect();
                            if let Ok(code) = u32::from_str_radix(&hex, 16)
                                && let Some(uc) = char::from_u32(code)
                            {
                                out.push(uc);
                            }
                        }
                        Some(other) => out.push(other),
                        None => break,
                    }
                } else if ch == '"' {
                    break;
                } else {
                    out.push(ch);
                }
            }
            return (sx, sy, out);
        }
    }
    (1.0, 1.0, s.to_string())
}

fn scale_reply(reply: &mut AiReply, sx: f32, sy: f32) {
    if (sx - 1.0).abs() < 0.001 && (sy - 1.0).abs() < 0.001 {
        return;
    }
    let avg = (sx + sy) * 0.5;
    for shape in &mut reply.shapes {
        match shape {
            OverlayShape::Box { x, y, w, h, .. } => {
                *x *= sx;
                *y *= sy;
                *w *= sx;
                *h *= sy;
            }
            OverlayShape::Circle { cx, cy, r, .. } => {
                *cx *= sx;
                *cy *= sy;
                *r *= avg;
            }
            OverlayShape::Ellipse { cx, cy, rx, ry, .. } => {
                *cx *= sx;
                *cy *= sy;
                *rx *= sx;
                *ry *= sy;
            }
            OverlayShape::Line { x1, y1, x2, y2, .. } => {
                *x1 *= sx;
                *y1 *= sy;
                *x2 *= sx;
                *y2 *= sy;
            }
            OverlayShape::Arrow {
                x1, y1, x2, y2, ctrl, ..
            } => {
                *x1 *= sx;
                *y1 *= sy;
                *x2 *= sx;
                *y2 *= sy;
                if let Some((cx, cy)) = ctrl {
                    *cx *= sx;
                    *cy *= sy;
                }
            }
            OverlayShape::Stroke { points, .. }
            | OverlayShape::Pen { points, .. }
            | OverlayShape::Marker { points, .. } => {
                for (px, py) in points {
                    *px *= sx;
                    *py *= sy;
                }
            }
            OverlayShape::Step { x, y, .. }
            | OverlayShape::Label { x, y, .. }
            | OverlayShape::Card { x, y, .. }
            | OverlayShape::Text { x, y, .. }
            | OverlayShape::Answer { x, y, .. } => {
                *x *= sx;
                *y *= sy;
            }
        }
    }
    for action in &mut reply.actions {
        match action {
            ActionCmd::Move { x, y }
            | ActionCmd::Click { x, y, .. }
            | ActionCmd::DoubleClick { x, y } => {
                *x = (*x as f32 * sx).round() as i32;
                *y = (*y as f32 * sy).round() as i32;
            }
            ActionCmd::Scroll { .. } | ActionCmd::Type { .. } | ActionCmd::Press { .. } => {}
        }
    }
}

fn rgba_to_hsla(c: Rgba) -> Hsla {
    let [r, g, b, a] = c.to_f32_array();
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < f32::EPSILON {
        return gpui::hsla(0.0, 0.0, l, a);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < f32::EPSILON {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < f32::EPSILON {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    gpui::hsla(h, s, l, a)
}

fn parse_ai_reply(
    model: String,
    raw_text: String,
    palette: &Palette,
    allow_actions: bool,
) -> AiReply {
    let mut speech = None;
    let mut shapes = Vec::new();
    let mut actions = Vec::new();
    let mut draw_lines_parsed = 0;
    let mut answer_id = 100usize;

    for raw_line in raw_text.lines() {
        let line = raw_line
            .trim()
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim()
            .trim_matches('`');
        if line.is_empty() || line.starts_with("```") {
            continue;
        }

        if let Some(rest) = line.strip_prefix("say ") {
            let text = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            if !text.is_empty() {
                speech = Some(text);
            }
            continue;
        }

        if allow_actions && let Some(act) = parse_action_line(line) {
            actions.push(act);
            continue;
        }

        let Ok(parsed) = parse_line(line) else {
            continue;
        };
        let color = parsed
            .options
            .color
            .map(rgba_to_hsla)
            .unwrap_or(palette.canopy);
        let width = parsed.options.width.map(|w| w as f32).unwrap_or(3.0);

        match parsed.command {
            DrawCommand::Box {
                target: BoundsTarget::Rect(rect),
                label,
            } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Box {
                    x: rect.x as f32,
                    y: rect.y as f32,
                    w: rect.w as f32,
                    h: rect.h as f32,
                    color,
                    stroke_width: width,
                    highlight: true,
                });
                if let Some(lbl) = label {
                    shapes.push(OverlayShape::Label {
                        text: lbl,
                        x: rect.x as f32,
                        y: (rect.y as f32 - 30.0).max(76.0),
                        color,
                    });
                }
            }
            DrawCommand::Circle {
                target: CircleTarget::Center { x, y, r },
                label,
            } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Circle {
                    cx: x as f32,
                    cy: y as f32,
                    r: r as f32,
                    color,
                    stroke_width: width,
                });
                if let Some(lbl) = label {
                    shapes.push(OverlayShape::Label {
                        text: lbl,
                        x: (x - r) as f32,
                        y: ((y - r) as f32 - 30.0).max(76.0),
                        color,
                    });
                }
            }
            DrawCommand::Ellipse {
                target: BoundsTarget::Rect(rect),
                label,
            } => {
                draw_lines_parsed += 1;
                let rx = (rect.w * 0.5) as f32;
                let ry = (rect.h * 0.5) as f32;
                shapes.push(OverlayShape::Ellipse {
                    cx: rect.x as f32 + rx,
                    cy: rect.y as f32 + ry,
                    rx,
                    ry,
                    color,
                    stroke_width: width,
                });
                if let Some(lbl) = label {
                    shapes.push(OverlayShape::Label {
                        text: lbl,
                        x: rect.x as f32,
                        y: (rect.y as f32 - 30.0).max(76.0),
                        color,
                    });
                }
            }
            DrawCommand::Line { from, to } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Line {
                    x1: from.x as f32,
                    y1: from.y as f32,
                    x2: to.x as f32,
                    y2: to.y as f32,
                    color,
                    stroke_width: width,
                });
            }
            DrawCommand::Arrow {
                target: ArrowTarget::Coords { from, to },
                label,
            } => {
                draw_lines_parsed += 1;
                let ctrl = if parsed.options.straight {
                    None
                } else {
                    Some((
                        ((from.x + to.x) * 0.5) as f32,
                        ((from.y + to.y) * 0.5 - 40.0) as f32,
                    ))
                };
                shapes.push(OverlayShape::Arrow {
                    x1: from.x as f32,
                    y1: from.y as f32,
                    x2: to.x as f32,
                    y2: to.y as f32,
                    ctrl,
                    color,
                    stroke_width: parsed.options.width.map(|w| w as f32).unwrap_or(3.5),
                });
                if let Some(lbl) = label {
                    shapes.push(OverlayShape::Label {
                        text: lbl,
                        x: from.x as f32,
                        y: (from.y as f32 - 30.0).max(76.0),
                        color,
                    });
                }
            }
            DrawCommand::Step {
                k,
                target: Target::Point(pos),
                label,
            } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Step {
                    number: k as u32,
                    x: pos.x as f32,
                    y: pos.y as f32,
                    color,
                });
                if let Some(lbl) = label {
                    shapes.push(OverlayShape::Label {
                        text: lbl,
                        x: pos.x as f32 + 22.0,
                        y: (pos.y as f32 - 12.0).max(76.0),
                        color,
                    });
                }
            }
            DrawCommand::Label {
                target: Target::Point(pos),
                text,
            } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Label {
                    text,
                    x: pos.x as f32,
                    y: pos.y as f32,
                    color,
                });
            }
            DrawCommand::Card {
                target: Target::Point(pos),
                text,
            } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Card {
                    body: text,
                    x: pos.x as f32,
                    y: pos.y as f32,
                    color,
                });
            }
            DrawCommand::Text { pos, text } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Text {
                    text,
                    x: pos.x as f32,
                    y: pos.y as f32,
                    color,
                });
            }
            DrawCommand::Answer { target, markdown } => {
                draw_lines_parsed += 1;
                answer_id += 1;
                let (x, y) = match target {
                    AnswerTarget::Point(p) => (p.x as f32, p.y as f32),
                    _ => (780.0, 120.0),
                };
                shapes.push(OverlayShape::Answer {
                    id: answer_id,
                    body: markdown,
                    code: None,
                    x,
                    y,
                });
            }
            DrawCommand::Clear => {
                shapes.clear();
            }
            DrawCommand::Stroke { points } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Stroke {
                    points: points.into_iter().map(|p| (p.x as f32, p.y as f32)).collect(),
                    color,
                    stroke_width: width,
                });
            }
            DrawCommand::Pen { start, deltas } => {
                draw_lines_parsed += 1;
                let mut pts = vec![(start.x as f32, start.y as f32)];
                let (mut cx, mut cy) = (start.x as f32, start.y as f32);
                for d in deltas {
                    cx += d.x as f32;
                    cy += d.y as f32;
                    pts.push((cx, cy));
                }
                shapes.push(OverlayShape::Pen {
                    points: pts,
                    color,
                    stroke_width: width,
                });
            }
            DrawCommand::Marker { start, deltas } => {
                draw_lines_parsed += 1;
                let mut pts = vec![(start.x as f32, start.y as f32)];
                let (mut cx, mut cy) = (start.x as f32, start.y as f32);
                for d in deltas {
                    cx += d.x as f32;
                    cy += d.y as f32;
                    pts.push((cx, cy));
                }
                shapes.push(OverlayShape::Marker {
                    points: pts,
                    color,
                    stroke_width: parsed.options.width.map(|w| w as f32).unwrap_or(16.0),
                });
            }
            DrawCommand::Point { pos, label } => {
                draw_lines_parsed += 1;
                shapes.push(OverlayShape::Circle {
                    cx: pos.x as f32,
                    cy: pos.y as f32,
                    r: 14.0,
                    color,
                    stroke_width: 3.0,
                });
                if let Some(lbl) = label {
                    shapes.push(OverlayShape::Label {
                        text: lbl,
                        x: pos.x as f32 + 18.0,
                        y: (pos.y as f32 - 12.0).max(76.0),
                        color,
                    });
                }
            }
            _ => {}
        }
    }

    // If the model replied in plain prose without x-draw/action commands, show it in the bubble.
    if speech.is_none() && shapes.is_empty() && actions.is_empty() && !raw_text.is_empty() {
        let preview = raw_text.chars().take(240).collect::<String>();
        speech = Some(preview);
    }

    AiReply {
        model,
        speech,
        raw_text,
        shapes,
        actions,
        draw_lines_parsed,
    }
}
