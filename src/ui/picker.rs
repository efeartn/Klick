use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, pos2, vec2, Color32, CornerRadius, CursorIcon, FontId, Frame, Stroke, StrokeKind,
    ViewportBuilder, ViewportId,
};

use crate::core::input_backend::InputBackend;
use crate::core::system::virtual_screen_bounds;

pub enum PickerOutcome {
    Pending,
    Picked(i32, i32),
    PickedContinue(i32, i32),
    Cancelled,
}

pub struct CoordinatePicker {
    active: bool,
    opened_at: Instant,
    last_pick_at: Instant,
    bounds: (i32, i32, i32, i32),
    prompt_label: Option<String>,
    allow_continue: bool,
}

impl CoordinatePicker {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            active: false,
            opened_at: now,
            last_pick_at: now,
            bounds: (0, 0, 1920, 1080),
            prompt_label: None,
            allow_continue: false,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn open(&mut self, label: Option<String>) {
        self.open_with_continue(label, false);
    }

    pub fn open_with_continue(&mut self, label: Option<String>, allow_continue: bool) {
        let now = Instant::now();
        self.bounds = virtual_screen_bounds().unwrap_or((0, 0, 1920, 1080));
        self.opened_at = now;
        self.last_pick_at = now;
        self.prompt_label = label;
        self.allow_continue = allow_continue;
        self.active = true;
    }

    pub fn set_prompt_label(&mut self, label: Option<String>) {
        self.prompt_label = label;
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.prompt_label = None;
        self.allow_continue = false;
    }

    pub fn show(&mut self, ctx: &egui::Context, backend: &Arc<dyn InputBackend>) -> PickerOutcome {
        if !self.active {
            return PickerOutcome::Pending;
        }

        let (left, top, width, height) = self.bounds;
        let ppp = ctx.pixels_per_point().max(1.0);
        #[cfg(target_os = "linux")]
        let wayland_fs = crate::core::wayland::linux_rt::is_wayland_session();
        #[cfg(not(target_os = "linux"))]
        let wayland_fs = false;

        let mut builder = ViewportBuilder::default()
            .with_title("Klick Coordinate Picker")
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_position(pos2(left as f32 / ppp, top as f32 / ppp))
            .with_inner_size(vec2(width as f32 / ppp, height as f32 / ppp));
        if wayland_fs {
            builder = builder.with_fullscreen(true);
        }

        let mut outcome = PickerOutcome::Pending;
        let opened_at = self.opened_at;
        let last_pick_at = self.last_pick_at;
        let allow_continue = self.allow_continue;

        ctx.show_viewport_immediate(ViewportId::from_hash_of("klick_picker"), builder, |vctx, _class| {
            vctx.set_cursor_icon(CursorIcon::Crosshair);
            vctx.request_repaint_after(Duration::from_millis(16));

            if vctx.input(|i| i.key_pressed(egui::Key::Escape) || i.viewport().close_requested()) {
                outcome = PickerOutcome::Cancelled;
                return;
            }

            let global_pos = backend.position().unwrap_or_else(|| {
                vctx.input(|i| i.pointer.latest_pos())
                    .map(|p| {
                        (
                            left + (p.x * ppp).round() as i32,
                            top + (p.y * ppp).round() as i32,
                        )
                    })
                    .unwrap_or((0, 0))
            });

            let ready = opened_at.elapsed() >= Duration::from_millis(140)
                && last_pick_at.elapsed() >= Duration::from_millis(140);
            if ready {
                if vctx.input(|i| i.pointer.secondary_clicked()) {
                    outcome = PickerOutcome::Cancelled;
                    return;
                }
                if vctx.input(|i| i.pointer.primary_clicked()) {
                    let shift = allow_continue && vctx.input(|i| i.modifiers.shift);
                    outcome = if shift {
                        PickerOutcome::PickedContinue(global_pos.0, global_pos.1)
                    } else {
                        PickerOutcome::Picked(global_pos.0, global_pos.1)
                    };
                    return;
                }
            }

            egui::CentralPanel::default()
                .frame(Frame::NONE.fill(Color32::from_rgba_unmultiplied(10, 11, 13, 128)))
                .show(vctx, |ui| {
                    let screen = ui.max_rect();
                    let painter = ui.painter();
                    let local_cur = vctx.input(|i| i.pointer.hover_pos()).unwrap_or(screen.center());

                    let emerald = Color32::from_rgb(0x42, 0xE0, 0xB0);
                    let line_col = Color32::from_rgba_unmultiplied(0x42, 0xE0, 0xB0, 185);
                    painter.line_segment(
                        [pos2(screen.min.x, local_cur.y), pos2(screen.max.x, local_cur.y)],
                        Stroke::new(1.0_f32, line_col),
                    );
                    painter.line_segment(
                        [pos2(local_cur.x, screen.min.y), pos2(local_cur.x, screen.max.y)],
                        Stroke::new(1.0_f32, line_col),
                    );
                    let pulse = (opened_at.elapsed().as_secs_f32() * 4.5).sin() * 0.5 + 0.5;
                    let pulse_alpha = (145.0 * (1.0 - pulse * 0.65)).round() as u8;
                    let pulse_col = Color32::from_rgba_unmultiplied(0x44, 0xDC, 0xAC, pulse_alpha);
                    painter.circle_stroke(
                        local_cur,
                        12.0 + pulse * 6.0,
                        Stroke::new(1.2_f32, pulse_col),
                    );
                    painter.circle_stroke(local_cur, 11.0, Stroke::new(1.5_f32, emerald));
                    painter.circle_filled(
                        local_cur,
                        3.8,
                        Color32::from_rgba_unmultiplied(10, 11, 13, 210),
                    );
                    painter.circle_filled(local_cur, 2.5, Color32::WHITE);

                    // Cursor-anchored floating HUD pill (stays on the active monitor)
                    let action_hint = if allow_continue {
                        "Click to finish  ·  Shift+Click: add more  ·  Esc / Right-click"
                    } else {
                        "Click to pick  ·  Esc / Right-click"
                    };
                    let hud_text = match &self.prompt_label {
                        Some(lbl) if !lbl.is_empty() => format!(
                            "{lbl}  ·  X: {}  Y: {}  ·  {action_hint}",
                            global_pos.0, global_pos.1
                        ),
                        _ => format!(
                            "X: {}  Y: {}  ·  {action_hint}",
                            global_pos.0, global_pos.1
                        ),
                    };
                    let font = FontId::monospace(12.0);
                    let text_col = Color32::from_rgb(0xEC, 0xED, 0xEF);
                    let galley = painter.layout_no_wrap(hud_text, font, text_col);
                    let pill_w = (galley.size().x + 24.0).max(300.0);
                    let pill_h = 30.0;
                    let margin = 12.0;

                    let mut px = local_cur.x + 18.0;
                    if px + pill_w > screen.max.x - margin {
                        px = local_cur.x - 18.0 - pill_w;
                    }
                    let mut py = local_cur.y + 22.0;
                    if py + pill_h > screen.max.y - margin {
                        py = local_cur.y - 22.0 - pill_h;
                    }
                    px = px.clamp(screen.min.x + margin, (screen.max.x - margin - pill_w).max(screen.min.x + margin));
                    py = py.clamp(screen.min.y + margin, (screen.max.y - margin - pill_h).max(screen.min.y + margin));

                    let pill_rect = egui::Rect::from_min_size(pos2(px, py), vec2(pill_w, pill_h));
                    painter.rect(
                        pill_rect,
                        CornerRadius::same(9),
                        Color32::from_rgba_unmultiplied(0x12, 0x14, 0x18, 240),
                        Stroke::new(1.0_f32, Color32::from_rgb(0x30, 0x36, 0x42)),
                        StrokeKind::Inside,
                    );
                    painter.galley(
                        pos2(
                            pill_rect.center().x - galley.size().x * 0.5,
                            pill_rect.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        text_col,
                    );
                });
        });

        match outcome {
            PickerOutcome::PickedContinue(_, _) => {
                self.last_pick_at = Instant::now();
            }
            PickerOutcome::Picked(_, _) | PickerOutcome::Cancelled => {
                self.active = false;
                self.prompt_label = None;
                self.allow_continue = false;
            }
            PickerOutcome::Pending => {}
        }
        outcome
    }
}
