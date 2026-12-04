//! Lumen's own notification panel (swipe down on home): a monochrome list read from the notification listener
//! (BadgeService), tap to open, swipe sideways to dismiss, plus root-free shortcuts: flashlight
//! (CameraManager.setTorchMode), Wi-Fi / Bluetooth / internet panels and Settings.

use crate::app::*;
use crate::fonts;
use crate::phosphor as ph;
use crate::platform;
use crate::widgets::{self, cr};
use egui::{pos2, vec2, Align2, Area, Color32, Context, Id, Order, Rect, Sense, Stroke};

fn ago(when: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    if when <= 0 {
        return String::new();
    }
    let m = ((now - when) / 60_000).max(0);
    match m {
        0 => "baru".into(),
        1..=59 => format!("{m} mnt"),
        60..=1439 => format!("{} jam", m / 60),
        _ => format!("{} hr", m / 1440),
    }
}

/// Cuts text to fit `max_w` points, with an ellipsis.
fn fit(ctx: &Context, s: &str, font: egui::FontId, max_w: f32) -> String {
    let w = |t: &str| ctx.fonts_mut(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x);
    if w(s) <= max_w {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if w(&t) <= max_w {
            return t;
        }
    }
    String::new()
}

impl Lumen {
    pub fn open_panel(&mut self) {
        self.panel = true;
        self.panel_drag.clear();
    }

    pub fn panel_ui(&mut self, ctx: &Context, screen: Rect) {
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        self.panel_t.target = if self.panel { 1.0 } else { 0.0 };
        if self.panel_t.step(dt, self.feel.drawer) {
            ctx.request_repaint();
        }
        let t = self.panel_t.x.clamp(0.0, 1.0);
        if t < 0.01 && !self.panel {
            return;
        }
        let cfg = self.cfg.clone();
        let k = ctx.pixels_per_point();
        let (top, bottom) = (screen.top() + self.insets.top / k, screen.bottom() - self.insets.bottom / k);
        let white = Color32::WHITE;
        let dim = Color32::from_gray(150);
        let line = Color32::from_white_alpha(60);
        let shift = -(1.0 - t) * 80.0;
        let open = self.panel;
        let notifs = self.notifs.clone();
        let access = self.notif_access;
        let mut act_open: Option<String> = None;
        let mut act_dismiss: Option<String> = None;
        let mut close = false;
        let mut quick: Option<i32> = None;
        let mut clear_all = false;
        let mut system = false;
        let mut ask = false;

        Area::new(Id::new("lumen-panel")).order(Order::Foreground).fixed_pos(screen.min).interactable(open).show(ctx, |ui| {
            ui.set_opacity(t);
            let p = ui.painter().clone();
            p.rect_filled(screen, 0.0, Color32::from_black_alpha(245));
            // the whole sheet: a swipe up anywhere closes it
            let bg = ui.allocate_rect(screen, Sense::click_and_drag());
            if bg.dragged() {
                self.panel_pull += bg.drag_delta().y;
            }
            if bg.drag_stopped() {
                if self.panel_pull < -70.0 {
                    close = true;
                }
                self.panel_pull = 0.0;
            }
            let x0 = screen.left() + 20.0;
            let x1 = screen.right() - 20.0;
            let mut y = top + 18.0 + shift;
            p.text(pos2(x0, y), Align2::LEFT_TOP, "NOTIFIKASI", fonts::condensed(34.0), white);
            p.text(pos2(x1, y + 6.0), Align2::RIGHT_TOP, notifs.len().to_string(), fonts::condensed(26.0), dim);
            y += 52.0;

            // quick actions
            let tiles: [(&str, &str, bool); 4] = [(ph::FLASHLIGHT, "Senter", self.torch_on), (ph::WIFI_HIGH, "Wi-Fi", false), (ph::BLUETOOTH, "Bluetooth", false), (ph::GEAR, "Setelan", false)];
            let gap = 10.0;
            let tw = ((x1 - x0) - gap * 3.0) / 4.0;
            for (i, (g, label, on)) in tiles.iter().enumerate() {
                let r = Rect::from_min_size(pos2(x0 + i as f32 * (tw + gap), y), vec2(tw, 66.0));
                let resp = ui.interact(r, Id::new(("panel-quick", i)), Sense::click());
                let (fill, fg) = if *on { (white, Color32::BLACK) } else { (Color32::TRANSPARENT, white) };
                p.rect_filled(r, cr(14.0), fill);
                p.rect_stroke(r, cr(14.0), Stroke::new(1.0, if *on { white } else { line }), egui::StrokeKind::Inside);
                widgets::glyph_at(&p, pos2(r.center().x, r.top() + 24.0), Align2::CENTER_CENTER, g, 22.0, fg);
                p.text(pos2(r.center().x, r.bottom() - 14.0), Align2::CENTER_CENTER, *label, fonts::body(&cfg, 12.0, false), fg);
                if resp.clicked() && open {
                    quick = Some(i as i32);
                }
            }
            y += 66.0 + 18.0;
            p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.0, line));
            y += 8.0;

            let foot_h = 64.0;
            let list = Rect::from_min_max(pos2(x0, y), pos2(x1, bottom - foot_h));
            if !access {
                p.text(pos2(x0, y + 14.0), Align2::LEFT_TOP, "Lumen belum boleh membaca notifikasi.", fonts::body(&cfg, 15.0, false), dim);
                let r = Rect::from_min_size(pos2(x0, y + 46.0), vec2(x1 - x0, 48.0));
                let resp = ui.interact(r, Id::new("panel-ask"), Sense::click());
                p.rect_stroke(r, cr(24.0), Stroke::new(1.0, white), egui::StrokeKind::Inside);
                p.text(r.center(), Align2::CENTER_CENTER, "Izinkan akses notifikasi", fonts::body(&cfg, 15.0, true), white);
                if resp.clicked() && open {
                    ask = true;
                }
            } else if notifs.is_empty() {
                p.text(pos2(list.center().x, y + 60.0), Align2::CENTER_CENTER, "Tidak ada notifikasi", fonts::body(&cfg, 15.0, false), dim);
            } else {
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
                egui::ScrollArea::vertical().id_salt("panel-list").show(&mut child, |ui| {
                    for n in &notifs {
                        let (r, resp) = ui.allocate_exact_size(vec2(list.width(), 74.0), Sense::click_and_drag());
                        let off = self.panel_drag.entry(n.key.clone()).or_insert(0.0);
                        if resp.dragged() && n.clearable {
                            *off += resp.drag_delta().x;
                        }
                        if resp.drag_stopped() {
                            if off.abs() > list.width() * 0.35 {
                                act_dismiss = Some(n.key.clone());
                            }
                            *off = 0.0;
                        }
                        let rr = r.translate(vec2(*off, 0.0));
                        let a = (1.0 - off.abs() / list.width()).clamp(0.2, 1.0);
                        let pp = ui.painter().with_clip_rect(r.intersect(list));
                        pp.rect_stroke(rr.shrink2(vec2(0.0, 4.0)), cr(14.0), Stroke::new(1.0, line.gamma_multiply(a)), egui::StrokeKind::Inside);
                        let tx = rr.left() + 14.0;
                        let tw = rr.width() - 28.0;
                        let app = self.label_of(&n.pkg).to_uppercase();
                        pp.text(pos2(tx, rr.top() + 12.0), Align2::LEFT_TOP, fit(ctx, &app, fonts::body(&cfg, 11.0, true), tw - 50.0), fonts::body(&cfg, 11.0, true), dim.gamma_multiply(a));
                        pp.text(pos2(rr.right() - 14.0, rr.top() + 12.0), Align2::RIGHT_TOP, ago(n.when), fonts::body(&cfg, 11.0, false), dim.gamma_multiply(a));
                        pp.text(pos2(tx, rr.top() + 28.0), Align2::LEFT_TOP, fit(ctx, &n.title, fonts::body(&cfg, 15.0, true), tw), fonts::body(&cfg, 15.0, true), white.gamma_multiply(a));
                        pp.text(pos2(tx, rr.top() + 48.0), Align2::LEFT_TOP, fit(ctx, &n.text, fonts::body(&cfg, 13.0, false), tw), fonts::body(&cfg, 13.0, false), dim.gamma_multiply(a));
                        if resp.clicked() && open {
                            act_open = Some(n.key.clone());
                        }
                    }
                });
            }

            // footer
            let fy = bottom - foot_h + 10.0;
            let bw = (x1 - x0 - gap) / 2.0;
            let b1 = Rect::from_min_size(pos2(x0, fy), vec2(bw, 44.0));
            let b2 = Rect::from_min_size(pos2(x0 + bw + gap, fy), vec2(bw, 44.0));
            for (r, label, id) in [(b1, "Hapus semua", "panel-clear"), (b2, "Panel sistem", "panel-system")] {
                let resp = ui.interact(r, Id::new(id), Sense::click());
                p.rect_stroke(r, cr(22.0), Stroke::new(1.0, line), egui::StrokeKind::Inside);
                p.text(r.center(), Align2::CENTER_CENTER, label, fonts::body(&cfg, 14.0, false), white);
                if resp.clicked() && open {
                    if id == "panel-clear" {
                        clear_all = true;
                    } else {
                        system = true;
                    }
                }
            }
            widgets::glyph_at(&p, pos2(screen.center().x, bottom - 6.0), Align2::CENTER_BOTTOM, ph::CARET_UP, 14.0, dim);
        });

        if let Some(key) = act_open {
            self.notifs.retain(|n| n.key != key || !n.clearable);
            crate::bridge::bg(move || {
                platform::notif_open(&key);
            });
            close = true;
        }
        if let Some(key) = act_dismiss {
            self.notifs.retain(|n| n.key != key);
            self.panel_drag.remove(&key);
            crate::bridge::bg(move || platform::notif_dismiss(&key));
        }
        if clear_all {
            self.notifs.retain(|n| !n.clearable);
            crate::bridge::bg(platform::notif_dismiss_all);
        }
        if let Some(q) = quick {
            if q == 0 {
                self.torch_on = !self.torch_on;
                crate::bridge::bg(|| {
                    platform::torch();
                });
            } else {
                crate::bridge::bg(move || platform::open_quick(match q {
                    1 => 0,
                    2 => 1,
                    _ => 3,
                }));
                close = true;
            }
        }
        if system {
            crate::bridge::bg(platform::expand_notifications);
            close = true;
        }
        if ask {
            crate::bridge::bg(platform::ask_badge_access);
            close = true;
        }
        if close {
            self.panel = false;
        }
    }
}
