//! Widgets that belong to other apps (KWGT and friends). Android keeps them as real Views in a hidden layer of
//! Lumen's window (NativeActivity owns the surface and the input, so they are never drawn on screen and never
//! touched directly). Lumen shows a picture of each one as a texture:
//! - a watcher thread asks Java which widgets changed (their parent notices invalidations) and takes a new picture
//!   of those, at most ~15 a second (~10 in light mode), only for widgets on screen right now; nothing on screen,
//!   no work. A slow safety refresh (every 3 s) covers widgets whose changes are not noticed.
//! - taps on the texture are mapped to the widget's own pixels and sent to the real view as down + up.

use crate::platform::{self, WidgetProvider};
use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

enum Req {
    Render { wid: i32, w: i32, h: i32 },
    Preview { pkg: String, cls: String },
    Providers,
}

enum Done {
    Image { wid: i32, img: ColorImage },
    Preview { key: String, img: ColorImage },
    Providers(Vec<WidgetProvider>),
}

/// Something the add-a-widget flow finished.
pub enum Event {
    Ready { wid: i32, provider: WidgetProvider },
    Failed(String),
}

pub struct AppWidgets {
    tx: Sender<Req>,
    rx: Receiver<Done>,
    tex: HashMap<i32, TextureHandle>,
    previews: HashMap<String, TextureHandle>,
    preview_asked: RefCell<std::collections::HashSet<String>>,
    asked: RefCell<HashMap<i32, (f64, i32, i32)>>,
    pub providers: Option<Vec<WidgetProvider>>,
    providers_asked: bool,
    pub events: Arc<Mutex<Vec<Event>>>,
    ctx: Context,
    /// widgets painted this frame, with their pixel size
    seen: RefCell<HashMap<i32, (i32, i32)>>,
    /// what the watcher keeps fresh: the widgets on screen
    visible: Arc<Mutex<HashMap<i32, (i32, i32)>>>,
}

impl AppWidgets {
    pub fn new(ctx: &Context) -> AppWidgets {
        let (tx, rx_req) = channel::<Req>();
        let (tx_done, rx) = channel::<Done>();
        let ctx2 = ctx.clone();
        // Pictures in flight and what the last one cost. Without these the watcher kept queueing a picture every
        // 66 ms even when one took longer (a big KWGT widget on a slow phone): the queue grew without end, the phone's
        // UI thread stayed busy drawing widgets, and taps reached Lumen late (a menu opened but its rows "did nothing").
        let inflight: Arc<Mutex<std::collections::HashSet<i32>>> = Default::default();
        let cost_ms = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let (inflight_w, cost_w) = (inflight.clone(), cost_ms.clone());
        std::thread::spawn(move || {
            while let Ok(req) = rx_req.recv() {
                match req {
                    Req::Render { wid, w, h } => {
                        let t0 = Instant::now();
                        let r = platform::widget_render(wid, w, h);
                        cost_w.store(t0.elapsed().as_millis() as u64, std::sync::atomic::Ordering::Relaxed);
                        if let Ok(mut f) = inflight_w.lock() {
                            f.remove(&wid);
                        }
                        if let Some(r) = r {
                            let hgt = r.rgba.len() / 4 / r.size.max(1);
                            if hgt > 0 {
                                let _ = tx_done.send(Done::Image { wid, img: ColorImage::from_rgba_premultiplied([r.size, hgt], &r.rgba) });
                            }
                        }
                    }
                    Req::Preview { pkg, cls } => {
                        if let Some(r) = platform::widget_preview(&pkg, &cls, 360) {
                            let hgt = r.rgba.len() / 4 / r.size.max(1);
                            if hgt > 0 {
                                let _ = tx_done.send(Done::Preview { key: format!("{pkg}/{cls}"), img: ColorImage::from_rgba_premultiplied([r.size, hgt], &r.rgba) });
                            }
                        }
                    }
                    Req::Providers => {
                        let mut v = platform::widget_providers();
                        v.sort_by(|a, b| a.pkg.cmp(&b.pkg).then(a.label.cmp(&b.label)));
                        let _ = tx_done.send(Done::Providers(v));
                    }
                }
                ctx2.request_repaint();
            }
        });
        let visible: Arc<Mutex<HashMap<i32, (i32, i32)>>> = Default::default();
        {
            let (visible, tx) = (visible.clone(), tx.clone());
            let (inflight, cost_ms) = (inflight.clone(), cost_ms.clone());
            std::thread::spawn(move || {
                platform::background_thread();
                let mut last: HashMap<i32, Instant> = HashMap::new();
                loop {
                    let vis = visible.lock().map(|v| v.clone()).unwrap_or_default();
                    if vis.is_empty() {
                        // nothing on screen: no JNI calls, just a slow look whether that changed
                        std::thread::sleep(Duration::from_millis(250));
                        continue;
                    }
                    let light = crate::perf::light();
                    let (frame, safety) = if light { (Duration::from_millis(100), Duration::from_secs(5)) } else { (Duration::from_millis(66), Duration::from_secs(3)) };
                    // never spend more than about a third of the time drawing widgets
                    let frame = frame.max(Duration::from_millis(3 * cost_ms.load(std::sync::atomic::Ordering::Relaxed)));
                    let changed = platform::widget_take_dirty();
                    let now = Instant::now();
                    for (wid, (w, h)) in &vis {
                        let since = last.get(wid).map(|t| now.duration_since(*t));
                        let due = match since {
                            None => true,
                            Some(s) => (changed.contains(wid) && s >= frame) || s >= safety,
                        };
                        let busy = inflight.lock().map(|f| f.contains(wid)).unwrap_or(false);
                        if due && !busy {
                            last.insert(*wid, now);
                            if let Ok(mut f) = inflight.lock() {
                                f.insert(*wid);
                            }
                            let _ = tx.send(Req::Render { wid: *wid, w: *w, h: *h });
                        }
                    }
                    last.retain(|w, _| vis.contains_key(w));
                    std::thread::sleep(frame);
                }
            });
        }
        AppWidgets { tx, rx, tex: HashMap::new(), previews: HashMap::new(), preview_asked: Default::default(), asked: Default::default(), providers: None, providers_asked: false, events: Arc::new(Mutex::new(vec![])), ctx: ctx.clone(), seen: Default::default(), visible }
    }

    pub fn pump(&mut self) {
        let mut n = 0;
        while n < 3 {
            let Ok(d) = self.rx.try_recv() else { break };
            n += 1;
            match d {
                Done::Image { wid, img } => match self.tex.get_mut(&wid) {
                    Some(t) => t.set(img, TextureOptions::LINEAR),
                    None => {
                        let t = self.ctx.load_texture(format!("awidget:{wid}"), img, TextureOptions::LINEAR);
                        self.tex.insert(wid, t);
                    }
                },
                Done::Preview { key, img } => {
                    let t = self.ctx.load_texture(format!("wpreview:{key}"), img, TextureOptions::LINEAR);
                    self.previews.insert(key, t);
                }
                Done::Providers(v) => self.providers = Some(v),
            }
        }
        if n == 3 {
            self.ctx.request_repaint();
        }
    }

    /// A widget is painted this frame: note it as on screen; a picture right away the first time or after a resize.
    /// Later pictures come from the watcher when the widget changes.
    pub fn request(&self, wid: i32, w_px: f32, h_px: f32, now: f64) {
        if crate::bridge::SAFE.load(std::sync::atomic::Ordering::Relaxed) {
            return; // safe start: no widget pictures this run
        }
        let (w, h) = (((w_px / 8.0).round() as i32 * 8).max(8), ((h_px / 8.0).round() as i32 * 8).max(8));
        self.seen.borrow_mut().insert(wid, (w, h));
        let mut asked = self.asked.borrow_mut();
        let due = match asked.get(&wid) {
            None => true,
            Some((_, aw, ah)) => *aw != w || *ah != h,
        };
        if due {
            asked.insert(wid, (now, w, h));
            let _ = self.tx.send(Req::Render { wid, w, h });
        }
    }

    /// End of a home frame: the widgets painted in it are the ones on screen. Not focused (another app on top,
    /// screen off) means none are.
    pub fn commit_visible(&self, focused: bool) {
        let seen = std::mem::take(&mut *self.seen.borrow_mut());
        let seen = if focused { seen } else { HashMap::new() };
        if let Ok(mut v) = self.visible.lock() {
            if *v != seen {
                *v = seen;
            }
        }
    }

    /// The home screen is covered (drawer, settings): no widget is on screen.
    pub fn hide_all(&self) {
        self.seen.borrow_mut().clear();
        if let Ok(mut v) = self.visible.lock() {
            v.clear();
        }
    }

    /// After a tap the widget usually changes: look again soon, even if the change is not noticed.
    pub fn refresh_soon(&self, wid: i32) {
        let size = self.asked.borrow().get(&wid).map(|e| (e.1, e.2));
        if let Some((w, h)) = size {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(180));
                let _ = tx.send(Req::Render { wid, w, h });
            });
        }
    }

    pub fn texture(&self, wid: i32) -> Option<TextureId> {
        self.tex.get(&wid).map(|t| t.id())
    }

    pub fn forget(&mut self, wid: i32) {
        self.tex.remove(&wid);
        self.asked.borrow_mut().remove(&wid);
    }

    pub fn load_providers(&mut self) {
        if !self.providers_asked {
            self.providers_asked = true;
            let _ = self.tx.send(Req::Providers);
        }
    }

    pub fn preview(&self, p: &WidgetProvider) -> Option<(TextureId, [usize; 2])> {
        let key = format!("{}/{}", p.pkg, p.cls);
        if let Some(t) = self.previews.get(&key) {
            return Some((t.id(), t.size()));
        }
        if self.preview_asked.borrow_mut().insert(key) {
            let _ = self.tx.send(Req::Preview { pkg: p.pkg.clone(), cls: p.cls.clone() });
        }
        None
    }

    /// Adds a widget: allocates an id, asks Android to bind it (the user may be asked), opens its
    /// configuration if it has one, and reports through `events`.
    pub fn add(&self, provider: WidgetProvider) {
        let events = self.events.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let fail = |msg: &str| {
                if let Ok(mut e) = events.lock() {
                    e.push(Event::Failed(msg.to_string()));
                }
                ctx.request_repaint();
            };
            let wid = platform::widget_allocate();
            if wid < 0 {
                return fail("Android would not make a widget");
            }
            // KWGT's setup screen is a full editor: give the user up to 10 minutes (it was 60 s, and a slow setup lost the widget)
            let wait_for = |prefix: &str| -> Option<bool> {
                for _ in 0..6000 {
                    let r = platform::take_widget_result();
                    if r.starts_with(prefix) {
                        return Some(r.ends_with(":ok"));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                None
            };
            match platform::widget_bind(wid, &provider.pkg, &provider.cls) {
                1 => {}
                0 => {
                    if wait_for("bind:") != Some(true) {
                        platform::widget_delete(wid);
                        return fail("The widget was not allowed");
                    }
                }
                _ => return fail("This widget cannot be added"),
            }
            if provider.configure && platform::widget_configure(wid) == 1 && wait_for("config:") != Some(true) {
                platform::widget_delete(wid);
                return fail("The widget was not set up");
            }
            if let Ok(mut e) = events.lock() {
                e.push(Event::Ready { wid, provider });
            }
            ctx.request_repaint();
        });
    }

    /// Sends a tap to the real view (down, a moment, up).
    pub fn tap(&self, wid: i32, x: f32, y: f32) {
        crate::bridge::bg(move || platform::widget_tap(wid, x, y));
        self.refresh_soon(wid);
    }

    pub fn delete(&mut self, wid: i32) {
        self.forget(wid);
        crate::bridge::bg(move || platform::widget_delete(wid));
    }
}
