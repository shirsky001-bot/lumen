#![allow(deprecated)]

mod anim;
mod appwidgets;
mod app;
mod bridge;
mod cards;
mod clock;
mod config;
mod drawer;
mod fonts;
mod glass;
mod home;
mod icons;
mod menu;
mod notes;
mod perf;
mod phosphor;
mod scroll;
mod platform;
mod settings;
mod theme;
mod widgets;

pub use app::Lumen;
pub use app::{Dialog, Screen};
pub use config::{Action, AnimStyle, Config, Item, Mode, Placed, Preset};
pub use platform::files_dir;
#[cfg(not(target_os = "android"))]
pub use platform::panel_opens;
pub use settings::SettingsPage;

#[cfg(target_os = "android")]
mod entry {
    use super::*;

    struct Root(Lumen);

    /// Frames drawn in this run; the start-up guard below watches it.
    static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static MARKER: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

    /// Start-up guard. A marker file says "a start is under way". It is removed 2 s after the first frame.
    /// If the next start still finds it, the last one never got there (black, stuck): this run starts in safe mode,
    /// without the Lumen panel and widget pictures. And if no frame appears within 12 s, the process is
    /// ended so Android starts it again (into safe mode) instead of leaving a black screen. At most 3 tries.
    fn start_guard(dir: &str) {
        let marker = std::path::Path::new(dir).join("boot-pending");
        let tries: u32 = std::fs::read_to_string(&marker).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        if tries >= 1 {
            crate::bridge::SAFE.store(true, std::sync::atomic::Ordering::Relaxed);
            log::warn!("previous start never drew a frame: safe start (try {tries})");
        }
        let _ = std::fs::write(&marker, (tries + 1).to_string());
        let _ = MARKER.set(marker);
        std::thread::spawn(move || {
            // A start counts as good once a frame has been drawn and the app has then stayed up for 2 s (egui only
            // repaints when something changes, so counting frames could leave the marker behind on an idle home screen).
            let t0 = std::time::Instant::now();
            let mut first: Option<std::time::Instant> = None;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let frames = FRAMES.load(std::sync::atomic::Ordering::Relaxed);
                if frames > 0 && first.is_none() {
                    first = Some(std::time::Instant::now());
                }
                if let Some(f) = first {
                    if f.elapsed() >= std::time::Duration::from_secs(2) {
                        if let Some(m) = MARKER.get() {
                            let _ = std::fs::remove_file(m);
                        }
                        if crate::bridge::SAFE.load(std::sync::atomic::Ordering::Relaxed) {
                            platform::toast("Mode aman: Lumen gagal mulai tadi, panel Lumen dan gambar widget dimatikan sementara. Buka ulang Lumen untuk kembali normal.");
                        }
                        return;
                    }
                } else if t0.elapsed() >= std::time::Duration::from_secs(12) && tries < 3 {
                    log::error!("no frame after 12 s: ending the process so Android restarts it");
                    platform::kill_self();
                    return;
                }
            }
        });
    }

    impl eframe::App for Root {
        fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
            [0.0, 0.0, 0.0, 0.0] // see-through, so the system wallpaper shows
        }

        fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            if let Some(c) = frame.info().cpu_usage {
                self.0.note_cpu(c);
            }
            FRAMES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            // a bug must never take the home screen down with it: skip the frame, reset what was in flight
            let l = &mut self.0;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| l.frame(ui))).is_err() {
                l.recover(ui.ctx());
            } else {
                l.panics = 0;
            }
        }
    }

    #[unsafe(no_mangle)]
    fn android_main(app: android_activity::AndroidApp) {
        android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("lumen"));
        platform::init(&app);
        let crash_dir = platform::files_dir();
        let _ = app::FILES_DIR.set(crash_dir.clone());
        std::panic::set_hook(Box::new(move |i| {
            log::error!("panic: {i}");
            let bt = std::backtrace::Backtrace::force_capture().to_string();
            let text = format!("rust panic: {i}\n{}", &bt[..bt.len().min(1200)]);
            let _ = std::fs::write(std::path::Path::new(&crash_dir).join("last-crash.txt"), text);
        }));

        let options = eframe::NativeOptions {
            android_app: Some(app),
            viewport: egui::ViewportBuilder::default().with_transparent(true),
            ..Default::default()
        };
        let dir = platform::files_dir();
        start_guard(&dir);
        let r = eframe::run_native(
            "Lumen",
            options,
            Box::new(move |cc| {
                fonts::install(&cc.egui_ctx, 0);
                let mut l = Lumen::new(&cc.egui_ctx, dir);
                if let Some(gl) = cc.gl.as_ref() {
                    use eframe::glow::HasContext;
                    let renderer = unsafe { gl.get_parameter_string(eframe::glow::RENDERER) };
                    let version = unsafe { gl.get_parameter_string(eframe::glow::VERSION) };
                    log::info!("gl: {renderer} / {version}");
                    l.set_gpu(&cc.egui_ctx, &format!("{renderer} ({version})"));
                }
                Ok(Box::new(Root(l)))
            }),
        );
        if let Err(e) = r {
            log::error!("exit: {e}");
        }
    }
}

/// For tests and screenshots on a desktop.
pub fn install_fonts(ctx: &egui::Context) {
    fonts::install(ctx, 0);
}
