//! Freefall Linux native overlay in GPUI 0.3.0 (Wayland `zwlr_layer_shell_v1`).
//!
//! Provides a real production-style floating command bar (text input + voice
//! capture via `pw-record` + model switcher) paired with the macOS-parity
//! Companion, Bubble, Confirm Pill, and `x-draw` overlay canvas.

mod ai;
mod companion;
mod flight;
mod input_linux;
mod overlay;
mod pill;
mod theme;

use std::collections::VecDeque;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use gpui::{
    App, AppContext, Application, Bounds, Context, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowKind, WindowOptions, div,
    layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions},
    px, size,
};

use ai::{AiConfig, AiReply, ask_model};
use companion::{BubbleState, render_companion, render_drop};
use flight::Flight;
use input_linux::ActionCmd;
use overlay::{OverlayShape, demo_scene, render_overlay, shapes_anim_duration};
use pill::{ConfirmOutcome, ConfirmPillState, render_confirm_pill};
use theme::{Appearance, BuddyState, Palette, radius, space, typography};

const DOUBLE_ESC_WINDOW: Duration = Duration::from_millis(450);

#[derive(Clone, Copy, PartialEq, Eq)]
enum FreefallMode {
    DryRun,
    Guide,
    Background,
    Drive,
}

impl FreefallMode {
    fn next(self) -> Self {
        match self {
            Self::DryRun => Self::Guide,
            Self::Guide => Self::Background,
            Self::Background => Self::Drive,
            Self::Drive => Self::DryRun,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::DryRun => "dry-run",
            Self::Guide => "guide",
            Self::Background => "background",
            Self::Drive => "drive",
        }
    }
}

struct FreefallSpike {
    appearance: Appearance,
    mode: FreefallMode,
    buddy_state: BuddyState,
    bubble: Option<BubbleState>,
    confirm: ConfirmPillState,
    shapes: Vec<OverlayShape>,
    /// Seconds elapsed since the current `shapes` batch appeared (drives draw-on animations).
    shapes_age: f32,
    elapsed_secs: f32,
    input_focused: bool,
    /// `Some(t)` while the simulated "Teste" agent flow is running.
    sim_t: Option<f32>,
    /// Active macOS-style quadratic Bezier flight of the Drop agent pointer.
    /// `Some((flight, Some(action)))` executes `action` on touchdown with a ripple;
    /// `Some((flight, None))` is the return-home flight.
    active_flight: Option<(Flight, Option<ActionCmd>)>,
    /// Last known Drop tip position in viewport points.
    drop_pos: (f32, f32),
    /// Sequential queue of desktop actions waiting for the Drop to fly & click.
    action_queue: VecDeque<ActionCmd>,
    /// Short pause between consecutive clicks/actions (seconds).
    action_cooldown: f32,
    /// Animated click ripples `(x, y, age_secs)` matching macOS `Overlay.swift` (0.60s).
    click_ripples: Vec<(f32, f32, f32)>,
    /// Cached viewport size for home position calculation.
    viewport_size: (f32, f32),
    last_esc: Option<Instant>,
    last_input_rects: Vec<(i32, i32, i32, i32)>,
    ai_cfg: Option<AiConfig>,
    ai_rx: Option<Receiver<Result<AiReply, String>>>,
    ai_busy: bool,
    stt_rx: Option<Receiver<Result<String, String>>>,
    stt_busy: bool,
    prompt_text: String,
    mic_child: Option<Child>,
    status_note: String,
    focus_handle: FocusHandle,
}

impl FreefallSpike {
    fn new(cx: &mut Context<Self>) -> Self {
        let appearance = Appearance::Dark;
        let focus_handle = cx.focus_handle();

        // Smart 120 Hz tick: ONLY call cx.notify() when something is actually animating.
        // When idle, zero frames are committed so Wayland/niri stays at native 120 Hz.
        // When the prompt input is focused and idle, blink the caret at ~1 Hz.
        cx.spawn(async move |this, cx| {
            let tick = Duration::from_micros(8333); // ~120 Hz
            let mut caret_accum = 0.0_f32;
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
                            view.drop_pos = (x, y);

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
                                view.shapes_age = 0.0;
                                view.buddy_state = BuddyState::Working;
                            }
                            if prev < 1.9 && cur >= 1.9 {
                                view.click_ripples.push((235.0, 175.0, 0.0));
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

                        // Advance active macOS Drop flight (arc + 12 trail dots + click ripple).
                        if let Some((flight, pending_act)) = view.active_flight.as_mut() {
                            dirty = true;
                            if flight.tick(dt) {
                                let dest = flight.end;
                                let finished_act = pending_act.take();
                                view.drop_pos = dest;
                                view.active_flight = None;

                                if let Some(act) = finished_act {
                                    // Spawn exact macOS expanding click ripple right on touchdown.
                                    match &act {
                                        ActionCmd::Click { x, y, .. } => {
                                            view.click_ripples.push((*x as f32, *y as f32, 0.0));
                                        }
                                        ActionCmd::DoubleClick { x, y } => {
                                            view.click_ripples.push((*x as f32, *y as f32, 0.0));
                                            view.click_ripples.push((*x as f32, *y as f32, -0.14));
                                        }
                                        _ => {}
                                    }
                                    let (sw, sh) = (
                                        view.viewport_size.0.round() as i32,
                                        view.viewport_size.1.round() as i32,
                                    );
                                    let sw = if sw > 0 { sw } else { 1920 };
                                    let sh = if sh > 0 { sh } else { 1080 };
                                    std::thread::spawn(move || {
                                        if let Err(err) = input_linux::execute_actions(&[act], sw, sh) {
                                            eprintln!("drive action error: {err}");
                                        }
                                    });
                                    view.action_cooldown = 0.28;
                                } else {
                                    // Finished returning home after all actions.
                                    view.buddy_state = BuddyState::Done;
                                }
                            }
                        } else if view.action_cooldown > 0.0 {
                            dirty = true;
                            view.action_cooldown = (view.action_cooldown - dt).max(0.0);
                        } else if let Some(next_act) = view.action_queue.pop_front() {
                            dirty = true;
                            view.buddy_state = BuddyState::Working;
                            match &next_act {
                                ActionCmd::Move { x, y }
                                | ActionCmd::Click { x, y, .. }
                                | ActionCmd::DoubleClick { x, y } => {
                                    let start = view.drop_pos;
                                    let end = (*x as f32, *y as f32);
                                    view.active_flight = Some((Flight::plan(start, end), Some(next_act)));
                                }
                                ActionCmd::Type { .. }
                                | ActionCmd::Press { .. }
                                | ActionCmd::Scroll { .. } => {
                                    let (sw, sh) = (
                                        view.viewport_size.0.round() as i32,
                                        view.viewport_size.1.round() as i32,
                                    );
                                    let sw = if sw > 0 { sw } else { 1920 };
                                    let sh = if sh > 0 { sh } else { 1080 };
                                    std::thread::spawn(move || {
                                        if let Err(err) = input_linux::execute_actions(&[next_act], sw, sh) {
                                            eprintln!("drive action error: {err}");
                                        }
                                    });
                                    view.action_cooldown = 0.20;
                                }
                            }
                        } else if view.buddy_state == BuddyState::Working {
                            // Queue drained — fly Drop smoothly back home to the bottom-left corner.
                            dirty = true;
                            let home = (58.0, (view.viewport_size.1 - 80.0).max(120.0));
                            let dx = view.drop_pos.0 - home.0;
                            let dy = view.drop_pos.1 - home.1;
                            if dx * dx + dy * dy > 16.0 {
                                view.active_flight = Some((Flight::plan(view.drop_pos, home), None));
                            } else {
                                view.drop_pos = home;
                                view.buddy_state = BuddyState::Done;
                            }
                        }

                        let max_shapes_dur = shapes_anim_duration(view.shapes.len());
                        if !view.shapes.is_empty() && view.shapes_age < max_shapes_dur {
                            dirty = true;
                            view.shapes_age = (view.shapes_age + dt).min(max_shapes_dur);
                        }

                        if !view.click_ripples.is_empty() {
                            dirty = true;
                            view.click_ripples.retain_mut(|(_, _, age)| {
                                *age += dt;
                                *age < 0.60
                            });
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

                        if let Some(rx) = view.stt_rx.as_ref() {
                            dirty = true;
                            if let Ok(res) = rx.try_recv() {
                                view.stt_rx = None;
                                view.stt_busy = false;
                                match res {
                                    Ok(text) if !text.is_empty() => {
                                        view.prompt_text = text.clone();
                                        view.status_note = format!("Voz: {text}");
                                        view.ask_live_ai(cx);
                                    }
                                    Ok(_) => {
                                        view.buddy_state = BuddyState::Idle;
                                        view.bubble = Some(
                                            BubbleState::new("Nenhuma fala detectada.")
                                                .with_lifetime(6.0),
                                        );
                                        view.status_note = "Nenhuma fala detectada".to_string();
                                    }
                                    Err(err) => {
                                        view.buddy_state = BuddyState::Error;
                                        view.bubble = Some(
                                            BubbleState::new(format!("Erro STT: {err}"))
                                                .with_lifetime(10.0),
                                        );
                                        view.status_note = format!("Erro STT: {err}");
                                    }
                                }
                            }
                        }

                        if let Some(rx) = view.ai_rx.as_ref() {
                            dirty = true;
                            if let Ok(res) = rx.try_recv() {
                                view.ai_rx = None;
                                view.ai_busy = false;
                                match res {
                                    Ok(reply) => {
                                        let count = reply.draw_lines_parsed;
                                        let act_count = reply.actions.len();
                                        let model = reply.model;
                                        if !reply.shapes.is_empty() {
                                            view.shapes = reply.shapes;
                                            view.shapes_age = 0.0;
                                        }
                                        let msg = reply.speech.unwrap_or_else(|| {
                                            if act_count > 0 {
                                                format!("Executando {act_count} ação(ões) ({model}).")
                                            } else {
                                                format!("{model} enviou {count} comandos de overlay.")
                                            }
                                        });
                                        if act_count > 0 && view.mode == FreefallMode::Drive {
                                            view.action_queue.clear();
                                            view.active_flight = None;
                                            view.action_cooldown = 0.0;
                                            view.drop_pos = (
                                                58.0,
                                                (view.viewport_size.1 - 80.0).max(120.0),
                                            );
                                            for act in reply.actions {
                                                view.action_queue.push_back(act);
                                            }
                                            view.buddy_state = BuddyState::Working;
                                        } else {
                                            view.buddy_state = BuddyState::Done;
                                        }
                                        view.bubble = Some(BubbleState::new(msg).with_lifetime(16.0));
                                        view.status_note = format!("IA ({model}): {count} desenhos · {act_count} ações");
                                    }
                                    Err(err) => {
                                        view.buddy_state = BuddyState::Error;
                                        view.bubble = Some(
                                            BubbleState::new(format!("Erro IA: {err}"))
                                                .with_lifetime(14.0),
                                        );
                                        view.status_note = format!("Erro IA: {err}");
                                    }
                                }
                            }
                        }

                        if dirty {
                            view.elapsed_secs += dt;
                            caret_accum = 0.0;
                            cx.notify();
                        } else if view.input_focused {
                            caret_accum += dt;
                            if caret_accum >= 0.53 {
                                caret_accum = 0.0;
                                view.elapsed_secs += 0.5;
                                cx.notify();
                            }
                        } else {
                            caret_accum = 0.0;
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

        let ai_cfg = AiConfig::load().ok();
        let initial_status = match &ai_cfg {
            Some(c) => format!("Pronto · {}", c.short_model()),
            None => "Sem chave em .env".to_string(),
        };

        Self {
            appearance,
            mode: FreefallMode::Drive,
            buddy_state: BuddyState::Idle,
            bubble: Some(
                BubbleState::new("Digite um comando acima (Enter) ou use o botão de voz.")
                    .with_lifetime(14.0),
            ),
            confirm,
            shapes: Vec::new(),
            shapes_age: 0.0,
            elapsed_secs: 0.0,
            input_focused: false,
            sim_t: None,
            active_flight: None,
            drop_pos: (58.0, 960.0),
            action_queue: VecDeque::new(),
            action_cooldown: 0.0,
            click_ripples: Vec::new(),
            viewport_size: (1920.0, 1080.0),
            last_esc: None,
            last_input_rects: Vec::new(),
            ai_cfg,
            ai_rx: None,
            ai_busy: false,
            stt_rx: None,
            stt_busy: false,
            prompt_text: String::new(),
            mic_child: None,
            status_note: initial_status,
            focus_handle,
        }
    }

    fn toggle_voice(&mut self, cx: &mut Context<Self>) {
        if let Some(mut child) = self.mic_child.take() {
            let _ = child.kill();
            let _ = child.wait();
            self.stt_busy = true;
            self.buddy_state = BuddyState::Thinking;
            self.bubble = Some(
                BubbleState::new("Transcrevendo áudio (whisper:small)...").with_lifetime(30.0),
            );
            self.status_note = "Transcrevendo...".to_string();
            let (tx, rx) = mpsc::channel();
            self.stt_rx = Some(rx);
            std::thread::spawn(move || {
                let res = ai::transcribe_pcm("/tmp/freefall-voice.pcm");
                let _ = tx.send(res);
            });
            cx.notify();
            return;
        }

        let _ = std::fs::remove_file("/tmp/freefall-voice.pcm");
        let spawn_res = Command::new("pw-record")
            .args([
                "--format",
                "s16",
                "--rate",
                "16000",
                "--channels",
                "1",
                "/tmp/freefall-voice.pcm",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        match spawn_res {
            Ok(child) => {
                self.mic_child = Some(child);
                self.buddy_state = BuddyState::Listening;
                self.bubble = Some(
                    BubbleState::new("Ouvindo... clique novamente no microfone para parar.")
                        .with_lifetime(60.0),
                );
                self.status_note = "Ouvindo (pw-record)...".to_string();
            }
            Err(e) => {
                self.buddy_state = BuddyState::Error;
                self.bubble = Some(
                    BubbleState::new(format!("Erro ao abrir microfone: {e}")).with_lifetime(10.0),
                );
                self.status_note = format!("Erro mic: {e}");
            }
        }
        cx.notify();
    }

    fn toggle_ai_model(&mut self, cx: &mut Context<Self>) {
        if let Some(cfg) = self.ai_cfg.as_mut() {
            cfg.toggle_model();
            self.status_note = format!("Modelo ativo: {}", cfg.short_model());
            self.bubble = Some(
                BubbleState::new(format!("Modelo trocado para {}", cfg.model)).with_lifetime(8.0),
            );
        } else {
            self.status_note = "Nenhuma chave encontrada em .env".to_string();
        }
        cx.notify();
    }

    fn ask_live_ai(&mut self, cx: &mut Context<Self>) {
        if self.ai_busy {
            return;
        }
        let prompt = self.prompt_text.trim().to_string();
        if prompt.is_empty() {
            self.status_note = "Digite um comando antes de enviar".to_string();
            cx.notify();
            return;
        }
        let Some(cfg) = self.ai_cfg.clone() else {
            self.status_note = "OPENAI_COMPATIBLE_API_KEY não encontrada em .env".to_string();
            cx.notify();
            return;
        };
        let palette = Palette::for_appearance(self.appearance);

        self.prompt_text.clear();
        self.shapes.clear();
        self.confirm.deny();
        self.ai_busy = true;
        self.buddy_state = BuddyState::Thinking;
        self.bubble = Some(
            BubbleState::new(format!("Pensando com {}...", cfg.short_model())).with_lifetime(30.0),
        );
        self.status_note = format!("Chamando {}...", cfg.short_model());

        let (tx, rx) = mpsc::channel();
        self.ai_rx = Some(rx);
        let allow_actions = self.mode == FreefallMode::Drive;
        std::thread::spawn(move || {
            let res = ask_model(&cfg, &prompt, &palette, allow_actions);
            let _ = tx.send(res);
        });
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.appearance = self.appearance.toggle();
        self.status_note = format!("Theme switched to {}", self.appearance.label());
        cx.notify();
    }

    fn cycle_mode(&mut self, cx: &mut Context<Self>) {
        self.mode = self.mode.next();
        self.status_note = format!("Modo ativo: {}", self.mode.label());
        cx.notify();
    }

    fn dismiss_answer(&mut self, id: usize, cx: &mut Context<Self>) {
        self.shapes
            .retain(|s| !matches!(s, OverlayShape::Answer { id: sid, .. } if *sid == id));
        self.status_note = format!("Dismissed answer card #{id}");
        cx.notify();
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.modifiers.control {
            match ev.keystroke.key.as_str() {
                "v" | "V" => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let cleaned: String = text
                            .chars()
                            .map(|c| {
                                if c == '\n' || c == '\r' || c == '\t' {
                                    ' '
                                } else {
                                    c
                                }
                            })
                            .filter(|c| !c.is_control())
                            .collect();
                        if !cleaned.is_empty() {
                            self.prompt_text.push_str(&cleaned);
                            cx.notify();
                        }
                    }
                    return;
                }
                "u" | "U" => {
                    if !self.prompt_text.is_empty() {
                        self.prompt_text.clear();
                        cx.notify();
                    }
                    return;
                }
                "backspace" => {
                    if !self.prompt_text.is_empty() {
                        self.prompt_text.clear();
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }

        match ev.keystroke.key.as_str() {
            "escape" => {
                if self.mic_child.is_some() {
                    self.toggle_voice(cx);
                    return;
                }
                // Confirm pill always gets first Esc (fail-closed deny).
                if self.confirm.is_pending() {
                    self.confirm.deny();
                    self.status_note = "Confirm pill denied via Esc".to_string();
                    cx.notify();
                    return;
                }

                let now = Instant::now();
                if let Some(prev) = self.last_esc
                    && now.duration_since(prev) <= DOUBLE_ESC_WINDOW
                {
                    self.last_esc = None;
                    self.sim_t = None;
                    self.active_flight = None;
                    self.action_queue.clear();
                    self.action_cooldown = 0.0;
                    self.click_ripples.clear();
                    self.ai_rx = None;
                    self.ai_busy = false;
                    self.shapes.clear();
                    self.confirm.deny();
                    self.buddy_state = BuddyState::Idle;
                    self.status_note = "Tarefa cancelada".to_string();
                    cx.notify();
                    return;
                }

                self.last_esc = Some(now);
                if !self.shapes.is_empty() {
                    self.shapes.clear();
                    self.status_note = "Desenhos limpos · Esc novamente cancela".to_string();
                } else {
                    self.status_note = "Pressione Esc novamente para cancelar".to_string();
                }
                cx.notify();
            }
            "enter" => {
                self.ask_live_ai(cx);
            }
            "backspace" => {
                if self.prompt_text.pop().is_some() {
                    cx.notify();
                }
            }
            "space" => {
                self.prompt_text.push(' ');
                cx.notify();
            }
            _ => {
                if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                    if let Some(ch) = ev.keystroke.key_char.as_deref() {
                        if !ch.is_empty() && ch.chars().all(|c| !c.is_control()) {
                            self.prompt_text.push_str(ch);
                            cx.notify();
                        }
                    } else if ev.keystroke.key.chars().count() == 1 {
                        self.prompt_text.push_str(&ev.keystroke.key);
                        cx.notify();
                    }
                }
            }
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
        if vw > 0.0 && vh > 0.0 {
            self.viewport_size = (vw, vh);
        }
        let mut raw_rects: Vec<(i32, i32, i32, i32)> = vec![(
            space::S16 as i32,
            space::S16 as i32,
            (vw - space::S16 * 2.0).max(0.0) as i32,
            52,
        )];
        if self.confirm.is_pending() {
            let pw = 480.0_f32;
            let ph = 34.0_f32;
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
            window.set_input_region(Some(&bounds));
        }

        let palette = Palette::for_appearance(self.appearance);
        let breath = (self.elapsed_secs * std::f32::consts::TAU / theme::buddy::BREATH_PERIOD_SECS)
            .sin();

        let toggle_entity = cx.entity().clone();
        let mode_entity = cx.entity().clone();
        let voice_entity = cx.entity().clone();
        let ai_entity = cx.entity().clone();
        let model_entity = cx.entity().clone();
        let input_focus = self.focus_handle.clone();
        let dismiss_entity = cx.entity().clone();
        let hover_entity = cx.entity().clone();
        let cancel_entity = cx.entity().clone();
        let confirm_entity = cx.entity().clone();

        // Truly transparent backdrop so the user's real niri windows remain visible underneath.
        let backdrop = gpui::transparent_black();

        let is_focused = self.focus_handle.is_focused(window);
        self.input_focused = is_focused;
        let caret_visible = is_focused && ((self.elapsed_secs * 2.0) as u64 % 2 == 0);
        let is_listening = self.mic_child.is_some();
        let has_prompt = !self.prompt_text.trim().is_empty();
        let prompt_content = if self.prompt_text.is_empty() {
            format!(
                "{}Pergunte ou dê um comando ao Freefall...",
                if caret_visible { "|" } else { "" }
            )
        } else {
            format!(
                "{}{}",
                self.prompt_text,
                if caret_visible { "|" } else { "" }
            )
        };

        let toolbar = div()
            .absolute()
            .top(px(space::S16))
            .left(px(space::S16))
            .right(px(space::S16))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(space::S8))
            .px(px(space::S12))
            .py(px(space::S8))
            .rounded(px(radius::POPOVER))
            .bg(palette.surface.opacity(0.92))
            .border_1()
            .border_color(palette.hairline_strong)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(space::S8))
                    .child(
                        div()
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded_full()
                            .bg(palette.canopy)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(gpui::white())
                            .child("F"),
                    ),
            )
            .child(
                div()
                    .id("prompt-input-box")
                    .flex_1()
                    .cursor_text()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(radius::FIELD))
                    .bg(palette.surface_sunken)
                    .border_1()
                    .border_color(palette.hairline_strong)
                    .text_size(px(typography::BODY))
                    .text_color(if self.prompt_text.is_empty() {
                        palette.ink3
                    } else {
                        palette.ink
                    })
                    .on_click(move |_ev, window, cx| {
                        window.focus(&input_focus, cx);
                    })
                    .child(prompt_content),
            )
            .child(
                div()
                    .id("voice-btn")
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(radius::BUTTON))
                    .bg(if is_listening {
                        palette.cutaway
                    } else {
                        palette.surface_sunken
                    })
                    .border_1()
                    .border_color(if is_listening {
                        palette.cutaway
                    } else {
                        palette.hairline_strong
                    })
                    .text_size(px(typography::LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if is_listening {
                        gpui::white()
                    } else {
                        palette.ink
                    })
                    .on_click(move |_ev, _window, cx| {
                        voice_entity.update(cx, |v, cx| v.toggle_voice(cx));
                    })
                    .child(if is_listening {
                        "Parar voz"
                    } else if self.stt_busy {
                        "STT..."
                    } else {
                        "Voz"
                    }),
            )
            .child(
                div()
                    .id("send-prompt-btn")
                    .cursor_pointer()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(radius::BUTTON))
                    .bg(if has_prompt || self.ai_busy {
                        palette.canopy
                    } else {
                        palette.surface_sunken
                    })
                    .border_1()
                    .border_color(if has_prompt || self.ai_busy {
                        palette.canopy
                    } else {
                        palette.hairline_strong
                    })
                    .text_size(px(typography::LABEL))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if has_prompt || self.ai_busy {
                        gpui::white()
                    } else {
                        palette.ink2
                    })
                    .on_click(move |_ev, _window, cx| {
                        ai_entity.update(cx, |v, cx| v.ask_live_ai(cx));
                    })
                    .child(if self.ai_busy { "..." } else { "Enviar" }),
            )
            .child(
                div()
                    .id("ai-model-btn")
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(radius::BUTTON))
                    .bg(palette.surface_sunken)
                    .border_1()
                    .border_color(palette.hairline_strong)
                    .text_size(px(typography::CAPTION))
                    .text_color(palette.ink2)
                    .on_click(move |_ev, _window, cx| {
                        model_entity.update(cx, |v, cx| v.toggle_ai_model(cx));
                    })
                    .child(
                        self.ai_cfg
                            .as_ref()
                            .map(|c| c.short_model())
                            .unwrap_or("off")
                            .to_string(),
                    ),
            )
            .child(
                div()
                    .id("mode-cycle-btn")
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(radius::BUTTON))
                    .bg(palette.surface_sunken)
                    .border_1()
                    .border_color(match self.mode {
                        FreefallMode::Drive => palette.cutaway,
                        FreefallMode::Guide => palette.canopy,
                        FreefallMode::DryRun | FreefallMode::Background => palette.hairline_strong,
                    })
                    .text_size(px(typography::CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(match self.mode {
                        FreefallMode::Drive => palette.cutaway,
                        FreefallMode::Guide => palette.canopy,
                        FreefallMode::DryRun | FreefallMode::Background => palette.ink2,
                    })
                    .on_click(move |_ev, _window, cx| {
                        mode_entity.update(cx, |v, cx| v.cycle_mode(cx));
                    })
                    .child(self.mode.label().to_string()),
            )
            .child(
                div()
                    .id("theme-toggle-btn")
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(radius::BUTTON))
                    .bg(palette.surface_sunken)
                    .border_1()
                    .border_color(palette.hairline_strong)
                    .text_size(px(typography::CAPTION))
                    .text_color(palette.ink2)
                    .on_click(move |_ev, _window, cx| {
                        toggle_entity.update(cx, |v, cx| v.toggle_theme(cx));
                    })
                    .child(self.appearance.label().to_string()),
            )
            .child(
                div()
                    .id("close-app-btn")
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(6.0))
                    .rounded(px(radius::BUTTON))
                    .bg(palette.surface_sunken)
                    .border_1()
                    .border_color(palette.hairline_strong)
                    .text_size(px(typography::LABEL))
                    .text_color(palette.ink3)
                    .on_click(|_ev, _window, cx| {
                        cx.quit();
                    })
                    .child("×"),
            );

        let overlay_layer = render_overlay(
            &self.shapes,
            self.shapes_age,
            &palette,
            move |id, _window, cx| {
                dismiss_entity.update(cx, |v, cx| v.dismiss_answer(id, cx));
            },
        );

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

        let confirm_cluster = self.confirm.is_pending().then(|| {
            div().absolute().right(px(44.0)).bottom(px(56.0)).child(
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
                ),
            )
        });

        let trail_dots: Vec<_> = self
            .active_flight
            .as_ref()
            .map(|(flight, _)| {
                flight
                    .trail()
                    .into_iter()
                    .map(|d| {
                        div()
                            .absolute()
                            .left(px(d.x - d.size * 0.5))
                            .top(px(d.y - d.size * 0.5))
                            .w(px(d.size))
                            .h(px(d.size))
                            .rounded_full()
                            .bg(palette.canopy.opacity(d.alpha))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Exact macOS Overlay.swift click ripple: 26x26 canopy 2pt ring, scale 0.4 + 1.2*k, opacity 0.7*(1-k) over 0.6s.
        let click_fx: Vec<_> = self
            .click_ripples
            .iter()
            .filter_map(|&(x, y, age)| {
                if age < 0.0 {
                    return None;
                }
                let k = (age / 0.60).clamp(0.0, 1.0);
                let diameter = 26.0 * (0.4 + 1.2 * k);
                let alpha = (0.7 * (1.0 - k)).max(0.0);
                Some(
                    div()
                        .absolute()
                        .left(px(x - diameter * 0.5))
                        .top(px(y - diameter * 0.5))
                        .w(px(diameter))
                        .h(px(diameter))
                        .rounded_full()
                        .border_2()
                        .border_color(palette.canopy.opacity(alpha)),
                )
            })
            .collect();

        // Flying DropShape pointer matching macOS `Flight.swift` (hotspot tip at (3, 3)).
        let flying_drop = self.active_flight.as_ref().map(|(flight, _)| {
            let ((x, y), scale) = flight.current_pose();
            let sz = theme::buddy::SIZE * scale;
            let tip_off = 3.0 * scale;
            div()
                .absolute()
                .left(px(x - tip_off))
                .top(px(y - tip_off))
                .child(render_drop(self.buddy_state, &palette, sz, breath))
        });

        let hide_docked_buddy = self.active_flight.is_some();

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .relative()
            .size_full()
            .bg(backdrop)
            .overflow_hidden()
            .child(overlay_layer)
            .children(trail_dots)
            .children(click_fx)
            .children(flying_drop)
            .child(toolbar)
            .children((!hide_docked_buddy).then_some(companion_cluster))
            .children(confirm_cluster)
    }
}

fn main() {
    Application::with_platform(gpui_platform::current_platform(false)).run(|cx: &mut App| {
        let bounds = Bounds::new(gpui::point(px(0.0), px(0.0)), size(px(0.0), px(0.0)));

        let task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: true,
                show: true,
                kind: WindowKind::LayerShell(LayerShellOptions {
                    namespace: "freefall-overlay".to_string(),
                    layer: Layer::Overlay,
                    anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                    exclusive_zone: Some(px(-1.0)),
                    margin: Some((px(0.0), px(0.0), px(0.0), px(0.0))),
                    keyboard_interactivity: KeyboardInteractivity::OnDemand,
                    ..Default::default()
                }),
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("ai.freefall.gpui-overlay".to_string()),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(FreefallSpike::new);
                let handle = view.focus_handle(cx);
                window.focus(&handle, cx);
                view
            },
        );
        cx.spawn(async move |_cx| {
            if let Err(err) = task.await {
                eprintln!("open_window ERROR: {err:#}");
            }
        })
        .detach();
    });
}
