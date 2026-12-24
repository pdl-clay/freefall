//! Real OS-level pointer & keyboard injection for Linux Wayland (niri).
//!
//! Uses:
//! - `/dev/uinput` (absolute virtual pointer via `python3` stdlib `fcntl`/`struct`,
//!   zero `unsafe` Rust and zero external crates) for `move`, `click`, `double`, `scroll`.
//! - `wtype` (`zwp_virtual_keyboard_v1`) for UTF-8 pt-BR `type` and `press KEY`.
//!
//! Safety: callers MUST only execute these actions when the user explicitly
//! selects `drive` mode.

use std::process::Command;

#[derive(Clone, Debug)]
pub enum ActionCmd {
    Move { x: i32, y: i32 },
    Click { x: i32, y: i32, button: MouseButton },
    DoubleClick { x: i32, y: i32 },
    Scroll { dy: i32 },
    Type { text: String },
    Press { key: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl ActionCmd {
    pub fn describe(&self) -> String {
        match self {
            Self::Move { x, y } => format!("move {x} {y}"),
            Self::Click { x, y, button } => format!("click {x} {y} {button:?}"),
            Self::DoubleClick { x, y } => format!("double {x} {y}"),
            Self::Scroll { dy } => format!("scroll {dy}"),
            Self::Type { text } => format!("type \"{}\"", text.chars().take(24).collect::<String>()),
            Self::Press { key } => format!("press {key}"),
        }
    }
}

/// Parse one action line (`click X Y`, `double X Y`, `move X Y`, `scroll X Y DX DY`,
/// `type "text"`, `press KEY`) if it matches. Returns `None` for non-action lines.
pub fn parse_action_line(line: &str) -> Option<ActionCmd> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("click ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 2 {
            let x = parts[0].trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            let y = parts[1].trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            let button = match parts.get(2).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("right") => MouseButton::Right,
                Some("middle") => MouseButton::Middle,
                _ => MouseButton::Left,
            };
            return Some(ActionCmd::Click { x, y, button });
        }
    }
    if let Some(rest) = trimmed.strip_prefix("double ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 2 {
            let x = parts[0].trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            let y = parts[1].trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            return Some(ActionCmd::DoubleClick { x, y });
        }
    }
    if let Some(rest) = trimmed.strip_prefix("move ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 2 {
            let x = parts[0].trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            let y = parts[1].trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            return Some(ActionCmd::Move { x, y });
        }
    }
    if let Some(rest) = trimmed.strip_prefix("scroll ") {
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if let Some(last) = parts.last() {
            let dy = last.trim_end_matches(',').parse::<f32>().ok()?.round() as i32;
            return Some(ActionCmd::Scroll { dy });
        }
    }
    if let Some(rest) = trimmed.strip_prefix("type ") {
        let t = rest.trim();
        let text = if (t.starts_with('"') && t.ends_with('"'))
            || (t.starts_with('\'') && t.ends_with('\''))
        {
            t[1..t.len().saturating_sub(1)].replace("\\n", "\n")
        } else {
            t.to_string()
        };
        if !text.is_empty() {
            return Some(ActionCmd::Type { text });
        }
    }
    if let Some(rest) = trimmed.strip_prefix("press ") {
        let key = rest.trim().to_string();
        if !key.is_empty() {
            return Some(ActionCmd::Press { key });
        }
    }
    None
}

/// Execute a sequence of actions on the real desktop via `/dev/uinput` and `wtype`.
pub fn execute_actions(actions: &[ActionCmd], screen_w: i32, screen_h: i32) -> Result<usize, String> {
    let mut executed = 0usize;
    let sw = screen_w.max(1);
    let sh = screen_h.max(1);

    for action in actions {
        match action {
            ActionCmd::Type { text } => {
                let status = Command::new("wtype")
                    .arg("--")
                    .arg(text)
                    .status()
                    .map_err(|e| format!("wtype failed: {e}"))?;
                if !status.success() {
                    return Err(format!("wtype exited with {status}"));
                }
            }
            ActionCmd::Press { key } => {
                execute_key_combo(key)?;
            }
            ActionCmd::Move { x, y } => {
                run_uinput_pointer("move", *x, *y, 0, sw, sh)?;
            }
            ActionCmd::Click { x, y, button } => {
                let btn = match button {
                    MouseButton::Left => 0x110,   // BTN_LEFT
                    MouseButton::Right => 0x111,  // BTN_RIGHT
                    MouseButton::Middle => 0x112, // BTN_MIDDLE
                };
                run_uinput_pointer("click", *x, *y, btn, sw, sh)?;
            }
            ActionCmd::DoubleClick { x, y } => {
                run_uinput_pointer("double", *x, *y, 0x110, sw, sh)?;
            }
            ActionCmd::Scroll { dy } => {
                run_uinput_pointer("scroll", 0, *dy, 0, sw, sh)?;
            }
        }
        executed += 1;
    }
    Ok(executed)
}

fn execute_key_combo(combo: &str) -> Result<(), String> {
    let parts: Vec<&str> = combo.split('+').map(str::trim).filter(|s| !s.is_empty()).collect();
    if parts.is_empty() {
        return Ok(());
    }
    let mut cmd = Command::new("wtype");
    let mods = &parts[..parts.len() - 1];
    let key = parts[parts.len() - 1];
    for m in mods {
        let lower = m.to_ascii_lowercase();
        let name = match lower.as_str() {
            "ctrl" | "control" => "ctrl",
            "alt" => "alt",
            "shift" => "shift",
            "super" | "meta" | "cmd" | "win" => "logo",
            other => other,
        };
        cmd.args(["-M", name]);
    }
    let mapped_key = match key.to_ascii_lowercase().as_str() {
        "enter" | "return" => "Return",
        "esc" | "escape" => "Escape",
        "tab" => "Tab",
        "backspace" => "BackSpace",
        "space" => "space",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        _ => key,
    };
    cmd.args(["-k", mapped_key]);
    for m in mods.iter().rev() {
        let lower = m.to_ascii_lowercase();
        let name = match lower.as_str() {
            "ctrl" | "control" => "ctrl",
            "alt" => "alt",
            "shift" => "shift",
            "super" | "meta" | "cmd" | "win" => "logo",
            other => other,
        };
        cmd.args(["-m", name]);
    }
    let status = cmd.status().map_err(|e| format!("wtype key failed: {e}"))?;
    if !status.success() {
        return Err(format!("wtype key exited with {status}"));
    }
    Ok(())
}

fn run_uinput_pointer(
    op: &str,
    x: i32,
    y: i32,
    btn: i32,
    screen_w: i32,
    screen_h: i32,
) -> Result<(), String> {
    let script = r#"
import fcntl, os, struct, sys, time

op, x, y, btn, sw, sh = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5]), int(sys.argv[6])

UI_SET_EVBIT = 0x40045564
UI_SET_KEYBIT = 0x40045565
UI_SET_RELBIT = 0x40045566
UI_SET_ABSBIT = 0x40045567
UI_DEV_CREATE = 0x5501
UI_DEV_DESTROY = 0x5502
UI_ABS_SETUP = 0x401c5504
UI_DEV_SETUP = 0x405c5503

EV_SYN, EV_KEY, EV_REL, EV_ABS = 0x00, 0x01, 0x02, 0x03
SYN_REPORT = 0
ABS_X, ABS_Y = 0x00, 0x01
REL_WHEEL = 0x08

fd = os.open("/dev/uinput", os.O_WRONLY | os.O_NONBLOCK)
try:
    fcntl.ioctl(fd, UI_SET_EVBIT, EV_KEY)
    for b in (0x110, 0x111, 0x112):
        fcntl.ioctl(fd, UI_SET_KEYBIT, b)
    fcntl.ioctl(fd, UI_SET_EVBIT, EV_ABS)
    fcntl.ioctl(fd, UI_SET_ABSBIT, ABS_X)
    fcntl.ioctl(fd, UI_SET_ABSBIT, ABS_Y)
    fcntl.ioctl(fd, UI_SET_EVBIT, EV_REL)
    fcntl.ioctl(fd, UI_SET_RELBIT, REL_WHEEL)

    fcntl.ioctl(fd, UI_ABS_SETUP, struct.pack("Hxxiiiiii", ABS_X, 0, 0, max(1, sw - 1), 0, 0, 0))
    fcntl.ioctl(fd, UI_ABS_SETUP, struct.pack("Hxxiiiiii", ABS_Y, 0, 0, max(1, sh - 1), 0, 0, 0))

    name = b"freefall-virtual-pointer".ljust(80, b"\0")
    fcntl.ioctl(fd, UI_DEV_SETUP, struct.pack("HHHH80sI", 0x03, 0x1234, 0x5678, 1, name, 0))
    fcntl.ioctl(fd, UI_DEV_CREATE)
    time.sleep(0.08)

    def emit(t, c, v):
        os.write(fd, struct.pack("llHHi", 0, 0, t, c, v))
    def syn():
        emit(EV_SYN, SYN_REPORT, 0)

    if op in ("move", "click", "double"):
        cx = max(0, min(sw - 1, x))
        cy = max(0, min(sh - 1, y))
        emit(EV_ABS, ABS_X, cx)
        emit(EV_ABS, ABS_Y, cy)
        syn()
        time.sleep(0.03)
    if op == "click":
        emit(EV_KEY, btn, 1); syn(); time.sleep(0.025)
        emit(EV_KEY, btn, 0); syn()
    elif op == "double":
        for _ in range(2):
            emit(EV_KEY, btn, 1); syn(); time.sleep(0.02)
            emit(EV_KEY, btn, 0); syn(); time.sleep(0.06)
    elif op == "scroll":
        emit(EV_REL, REL_WHEEL, y); syn()
    time.sleep(0.03)
    fcntl.ioctl(fd, UI_DEV_DESTROY)
finally:
    os.close(fd)
"#;
    let out = Command::new("python3")
        .arg("-c")
        .arg(script)
        .args([
            op,
            &x.to_string(),
            &y.to_string(),
            &btn.to_string(),
            &screen_w.to_string(),
            &screen_h.to_string(),
        ])
        .output()
        .map_err(|e| format!("uinput spawn failed: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            format!("uinput failed ({})", out.status)
        } else {
            err
        });
    }
    Ok(())
}
