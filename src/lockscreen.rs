//! Optional Lumen lock screen (Settings > Lock screen, off by default), in Minimal Mono style: big date and clock,
//! battery, how many notifications there are (never what they say), swipe up to unlock.
//!
//! Safety: this is LumenActivity shown over the system keyguard (setShowWhenLocked). The keyguard is never turned off;
//! a swipe up calls KeyguardManager.requestDismissKeyguard, so the phone's PIN / fingerprint decide. If Lumen is not
//! brought up (Funtouch killed the service, a crash...) the stock lock screen shows, as before.

use crate::app::*;
use crate::bridge::LOCK_ACTIVE;
use crate::fonts;
use crate::phosphor as ph;
use crate::platform;
use crate::widgets;
use egui::{pos2, Align2, Area, Color32, Context, Id, Order, Sense, Stroke};
use std::sync::atomic::Ordering;

#[derive(Clone, Debug, Default)]
pub struct LockUi {
    /// the keyguard was seen up while showing: once it goes away (fingerprint on the system sheet) we leave too
    pub seen_locked: bool,
    /// finger pull upwards, in points
    pub pull: f32,
    /// spring back after a short pull
    pub back: f32,
}

impl Lumen {
    /// Screen went off with the Lumen lock screen on: show it, and only then let the window sit over the keyguard.
    pub fn lock_begin(&mut self, ctx: &Context) {
        self.go_home(ctx);
        self.panel = false;
        self.screen = Screen::Home;
        self.lock = Some(LockUi::default());
        LOCK_ACTIVE.store(true, Ordering::Relaxed);
        crate::bridge::bg(|| platform::lock_show(true));
        ctx.request_repaint();
    }

    pub fn lock_end(&mut self, ctx: &Context) {
        self.lock = None;
        LOCK_ACTIVE.store(false, Ordering::Relaxed);
        crate::bridge::bg(|| platform::lock_show(false));
        ctx.request_repaint();
    }

    /// Called every frame from tick: start / end the lock screen from what the phone says.
    pub fn lock_tick(&mut self, ctx: &Context, keyguard: bool) {
        if self.bridge.take_lock_requested() && self.cfg.lumen_lock {
            self.lock_begin(ctx);
        }
        let unlocked = self.bridge.take_lock_unlocked();
        if let Some(l) = self.lock.as_mut() {
            if keyguard {
                l.seen_locked = true;
            }
            if unlocked || (l.seen_locked && !keyguard) || !self.cfg.lumen_lock {
                self.lock_end(ctx);
            }
        }
        // the foreground service follows the setting
        if self.cfg.lumen_lock != self.lock_guard_on {
            self.lock_guard_on = self.cfg.lumen_lock;
            let on = self.lock_guard_on;
            crate::bridge::bg(move || platform::lock_guard(on));
        }
    }

    pub fn lock_ui(&mut self, ctx: &Context) {
        let Some(mut l) = self.lock.clone() else { return };
        let screen = ctx.content_rect();
        let k = ctx.pixels_per_point();
        let (top, bottom) = (screen.top() + self.insets.top / k, screen.bottom() - self.insets.bottom / k);
        let white = Color32::WHITE;
        let dim = Color32::from_gray(150);
        let c = self.clock.clone();
        let b = self.battery;
        let count = self.notifs.len();
        let show_count = self.cfg.lock_notif_count && self.notif_access;
        let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.05);
        let mut unlock = false;
        let mut sleep = false;
        Area::new(Id::new("lumen-lock")).order(Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let p = ui.painter().clone();
            p.rect_filled(screen, 0.0, Color32::BLACK);
            let resp = ui.allocate_rect(screen, Sense::click_and_drag());
            if resp.dragged() {
                l.pull = (l.pull - resp.drag_delta().y).max(0.0);
            }
            if resp.drag_stopped() {
                if l.pull > 120.0 || ctx.input(|i| i.pointer.velocity().y) < -900.0 {
                    unlock = true;
                }
                l.back = l.pull;
                l.pull = 0.0;
            }
            if resp.double_clicked() {
                sleep = true;
            }
            if !resp.dragged() && l.back > 0.5 {
                l.back *= (1.0 - dt * 12.0).max(0.0);
                ctx.request_repaint();
            } else if !resp.dragged() {
                l.back = 0.0;
            }
            let lift = -(l.pull + l.back) * 0.5;
            let fade = (1.0 - (l.pull + l.back) / 300.0).clamp(0.2, 1.0);
            let x = screen.left() + 24.0;
            let mut y = top + 40.0 + lift;
            for line in [c.weekday_full().to_string(), format!("{} {}", c.day, c.month_short())] {
                p.text(pos2(x, y), Align2::LEFT_TOP, line, fonts::condensed(60.0), white.gamma_multiply(fade));
                y += 56.0;
            }
            y += 10.0;
            p.text(pos2(x, y), Align2::LEFT_TOP, c.time(), fonts::condensed(120.0), white.gamma_multiply(fade));
            y += 156.0;
            let icon = if b.charging { ph::BATTERY_CHARGING } else if b.level < 20 { ph::BATTERY_LOW } else { ph::BATTERY_FULL };
            widgets::glyph_at(&p, pos2(x + 1.0, y + 9.0), Align2::LEFT_CENTER, icon, 18.0, white.gamma_multiply(fade));
            p.text(pos2(x + 26.0, y + 9.0), Align2::LEFT_CENTER, format!("{}%{}", b.level, if b.charging { " · mengisi" } else { "" }), fonts::condensed(20.0), white.gamma_multiply(0.85 * fade));
            y += 34.0;
            p.line_segment([pos2(x, y), pos2(screen.right() - 24.0, y)], Stroke::new(1.0, white.gamma_multiply(0.3 * fade)));
            y += 14.0;
            if show_count && count > 0 {
                // privacy: a count only, nothing from the notifications themselves
                widgets::glyph_at(&p, pos2(x + 1.0, y + 9.0), Align2::LEFT_CENTER, ph::BELL, 18.0, white.gamma_multiply(fade));
                p.text(pos2(x + 26.0, y + 9.0), Align2::LEFT_CENTER, format!("{count} notifikasi"), fonts::condensed(20.0), white.gamma_multiply(0.85 * fade));
            }
            let hint_y = bottom - 40.0 + lift;
            widgets::glyph_at(&p, pos2(screen.center().x, hint_y - 22.0), Align2::CENTER_CENTER, ph::CARET_UP, 18.0, dim);
            p.text(pos2(screen.center().x, hint_y), Align2::CENTER_CENTER, "GESER KE ATAS UNTUK MEMBUKA", fonts::condensed(16.0), dim);
        });
        if unlock {
            crate::bridge::bg(platform::lock_dismiss);
        }
        if sleep {
            // double tap: screen off again, through the accessibility service when it is on
            crate::bridge::bg(|| {
                platform::lock_screen();
            });
        }
        if let Some(cur) = self.lock.as_mut() {
            cur.pull = l.pull;
            cur.back = l.back;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
}
