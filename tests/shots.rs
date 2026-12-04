//! Renders the launcher on a desktop and writes PNGs to /tmp/lumen-shots, so every preset can be looked at
//! without a phone. Run: cargo test --test shots -- --nocapture

use egui::{vec2, Event, PointerButton, Pos2};
use egui_kittest::Harness;
use lumen::{Config, Lumen, Preset};

const OUT: &str = "/tmp/lumen-shots";

fn make(preset: Preset, setup: impl Fn(&mut Config)) -> Harness<'static, Option<Lumen>> {
    make_sized(preset, setup, vec2(412.0, 915.0), 2.625)
}

fn make_sized(preset: Preset, setup: impl Fn(&mut Config), size: egui::Vec2, ppp: f32) -> Harness<'static, Option<Lumen>> {
    let dir = format!("/tmp/lumen-test-{:?}-{}", preset, std::process::id());
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut cfg = Config::default();
    cfg.apply_preset(preset);
    setup(&mut cfg);
    cfg.save(&dir);
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(ppp)
        .with_context_setup(|ctx| lumen::install_fonts(ctx))
        .wgpu()
        .build_ui_state(
            move |ui, state: &mut Option<Lumen>| {
                let l = state.get_or_insert_with(|| Lumen::new(ui.ctx(), dir.clone()));
                paint_wallpaper(ui, preset);
                l.frame(ui);
            },
            None,
        );
    settle(&mut h);
    h
}

fn paint_wallpaper(ui: &egui::Ui, preset: Preset) {
    let r = ui.ctx().content_rect();
    let (a, b) = match preset {
        Preset::Nothing => (egui::Color32::from_rgb(38, 38, 40), egui::Color32::from_rgb(4, 4, 4)),
        Preset::Pixel => (egui::Color32::from_rgb(70, 110, 170), egui::Color32::from_rgb(20, 32, 70)),
        Preset::Mono => (egui::Color32::from_rgb(120, 130, 140), egui::Color32::from_rgb(20, 24, 30)),
        _ => (egui::Color32::from_rgb(250, 140, 80), egui::Color32::from_rgb(90, 50, 170)),
    };
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), a);
    m.colored_vertex(r.right_top(), a);
    m.colored_vertex(r.right_bottom(), b);
    m.colored_vertex(r.left_bottom(), b);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    ui.ctx().layer_painter(egui::LayerId::background()).add(egui::Shape::mesh(m));
}

fn settle(h: &mut Harness<'_, Option<Lumen>>) {
    for _ in 0..24 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

fn shot(h: &mut Harness<'_, Option<Lumen>>, name: &str) {
    std::fs::create_dir_all(OUT).unwrap();
    let img = h.render().expect("render");
    img.save(format!("{OUT}/{name}.png")).unwrap();
    println!("wrote {OUT}/{name}.png");
}

fn lumen<'a>(h: &'a mut Harness<'_, Option<Lumen>>) -> &'a mut Lumen {
    h.state_mut().as_mut().unwrap()
}

fn touch_down(h: &Harness<'_, Option<Lumen>>, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
}
fn touch_move(h: &Harness<'_, Option<Lumen>>, p: Pos2) {
    h.event(Event::PointerMoved(p));
}
fn touch_up(h: &Harness<'_, Option<Lumen>>, p: Pos2) {
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
}

#[test]
fn home_screens() {
    for (p, name) in [(Preset::Nothing, "nothing"), (Preset::Pixel, "pixel"), (Preset::Ios, "ios"), (Preset::Mono, "mono")] {
        let mut h = make(p, |_| {});
        shot(&mut h, &format!("{name}-home"));
    }
}

#[test]
fn drawers_and_more() {
    for (p, name) in [(Preset::Nothing, "nothing"), (Preset::Pixel, "pixel"), (Preset::Mono, "mono")] {
        let mut h = make(p, |_| {});
        lumen(&mut h).drawer_open = true;
        settle(&mut h);
        shot(&mut h, &format!("{name}-drawer"));
    }
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).page_target = 1.0;
    settle(&mut h);
    shot(&mut h, "ios-library");
    lumen(&mut h).page_target = 0.0;
    lumen(&mut h).edit = true;
    settle(&mut h);
    shot(&mut h, "ios-edit");
}

#[test]
fn settings_pages() {
    for (p, name) in [(Preset::Nothing, "nothing"), (Preset::Pixel, "pixel"), (Preset::Ios, "ios"), (Preset::Mono, "mono")] {
        let mut h = make(p, |_| {});
        lumen(&mut h).open_settings();
        settle(&mut h);
        shot(&mut h, &format!("{name}-settings"));
    }
}

#[test]
fn drag_and_drop() {
    let mut h = make(Preset::Pixel, |_| {});
    // press and hold on an icon, move it, look at it mid-drag, drop it
    let start = Pos2::new(120.0, 250.0);
    touch_down(&h, start);
    for _ in 0..8 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    shot(&mut h, "pixel-lift");
    touch_move(&h, Pos2::new(250.0, 330.0));
    for _ in 0..4 {
        h.step();
    }
    touch_move(&h, Pos2::new(260.0, 335.0));
    h.step();
    shot(&mut h, "pixel-drag");
    touch_up(&h, Pos2::new(260.0, 335.0));
    settle(&mut h);
    shot(&mut h, "pixel-dropped");
}

#[test]
fn folders_menu_picker_search() {
    // merge two apps into a folder by dragging one onto the other and waiting
    let mut h = make(Preset::Ios, |_| {});
    let a = Pos2::new(60.0, 285.0); // Photos
    let b = Pos2::new(150.0, 285.0); // Maps
    touch_down(&h, a);
    for _ in 0..8 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    shot(&mut h, "ios-menu");
    touch_move(&h, Pos2::new(100.0, 290.0));
    h.step();
    touch_move(&h, b);
    for _ in 0..10 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    shot(&mut h, "ios-merge-hover");
    touch_up(&h, b);
    settle(&mut h);
    shot(&mut h, "ios-folder-made");
    // open the folder
    touch_down(&h, b);
    h.step();
    touch_up(&h, b);
    for _ in 0..10 {
        h.step();
    }
    shot(&mut h, "ios-folder-open");

    let mut h = make(Preset::Pixel, |_| {});
    lumen(&mut h).widget_picker = true;
    settle(&mut h);
    shot(&mut h, "pixel-widgets");

    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).search_open = true;
    lumen(&mut h).query = "ma".into();
    settle(&mut h);
    shot(&mut h, "ios-search");

    let mut h = make(Preset::Pixel, |c| c.mode = lumen::Mode::Light);
    shot(&mut h, "pixel-light-home");
}

#[test]
fn settings_subpages() {
    use lumen::SettingsPage as P;
    for (page, name) in [(P::Look, "look"), (P::Motion, "motion"), (P::Layout, "layout"), (P::Behavior, "behavior"), (P::Drawer, "drawer")] {
        let mut h = make(Preset::Ios, |_| {});
        lumen(&mut h).open_settings();
        lumen(&mut h).settings_stack.push(page);
        settle(&mut h);
        shot(&mut h, &format!("settings-{name}"));
    }
}

static FRAME_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static FRAMES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Measures what one launcher frame costs on this machine. Run with --release.
#[test]
fn perf() {
    use std::sync::atomic::Ordering::Relaxed;
    for (p, name) in [(Preset::Pixel, "pixel"), (Preset::Ios, "ios"), (Preset::Nothing, "nothing")] {
        let dir = format!("/tmp/lumen-perf-{name}-{}", std::process::id());
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = Config::default();
        cfg.apply_preset(p);
        cfg.save(&dir);
        let mut h = Harness::builder()
            .with_size(vec2(412.0, 915.0))
            .with_pixels_per_point(2.625)
            .with_context_setup(|ctx| lumen::install_fonts(ctx))
            .build_ui_state(
                move |ui, state: &mut Option<Lumen>| {
                    let t = std::time::Instant::now();
                    let l = state.get_or_insert_with(|| Lumen::new(ui.ctx(), dir.clone()));
                    l.frame(ui);
                    FRAME_NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
                    FRAMES.fetch_add(1, Relaxed);
                },
                None,
            );
        for _ in 0..30 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        for (label, setup) in [("home", 0), ("drawer", 1), ("drag", 2)] {
            if setup == 1 {
                lumen(&mut h).drawer_open = true;
                for _ in 0..30 { h.step(); }
            }
            if setup == 2 {
                lumen(&mut h).drawer_open = false;
                for _ in 0..30 { h.step(); }
                touch_down(&h, Pos2::new(120.0, 250.0));
                for _ in 0..10 { h.step(); std::thread::sleep(std::time::Duration::from_millis(50)); }
                touch_move(&h, Pos2::new(250.0, 330.0));
            }
            FRAME_NS.store(0, Relaxed);
            FRAMES.store(0, Relaxed);
            for _ in 0..120 {
                h.step();
            }
            let n = FRAMES.load(Relaxed).max(1);
            println!("{name} {label}: {:.2} ms/frame over {n} frames", FRAME_NS.load(Relaxed) as f64 / n as f64 / 1e6);
        }
    }
}

#[test]
fn transitions() {
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).open_settings();
    for _ in 0..2 {
        h.step();
    }
    shot(&mut h, "ios-settings-opening");
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).page_target = 1.0;
    for _ in 0..1 {
        h.step();
    }
    h.step();
    shot(&mut h, "ios-page-moving");
}

#[test]
fn small_and_odd_screens() {
    for (w, h, ppp, name) in [(360.0, 760.0, 2.0, "360x760"), (320.0, 570.0, 1.5, "320x570"), (411.0, 914.0, 1.75, "g22-like"), (800.0, 1280.0, 1.5, "tablet-ish")] {
        for (p, pn) in [(Preset::Pixel, "pixel"), (Preset::Ios, "ios")] {
            let mut h2 = make_sized(p, |_| {}, vec2(w, h), ppp);
            shot(&mut h2, &format!("size-{name}-{pn}"));
        }
    }
}

#[test]
fn tablet() {
    for (p, pn) in [(Preset::Pixel, "pixel"), (Preset::Ios, "ios"), (Preset::Nothing, "nothing")] {
        let mut h = make_sized(p, |_| {}, vec2(1280.0, 800.0), 1.5);
        shot(&mut h, &format!("tablet-land-{pn}"));
        lumen(&mut h).drawer_open = true;
        settle(&mut h);
        shot(&mut h, &format!("tablet-land-drawer-{pn}"));
    }
    let mut h = make_sized(Preset::Pixel, |_| {}, vec2(800.0, 1280.0), 1.5);
    shot(&mut h, "tablet-port-pixel");
}

#[test]
fn scrubber() {
    let mut h = make(Preset::Pixel, |c| c.drawer_scrubber = true);
    lumen(&mut h).drawer_open = true;
    settle(&mut h);
    touch_down(&h, Pos2::new(394.0, 300.0));
    for _ in 0..4 {
        h.step();
    }
    touch_move(&h, Pos2::new(394.0, 420.0));
    for _ in 0..8 {
        h.step();
    }
    shot(&mut h, "scrubber");
    touch_up(&h, Pos2::new(394.0, 420.0));
}

#[test]
fn whats_new() {
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).show_current_notes();
    settle(&mut h);
    shot(&mut h, "whats-new");
}

#[test]
fn frost_fallback() {
    let mut h = make(Preset::Ios, |c| c.real_glass = false);
    settle(&mut h);
    shot(&mut h, "frost-home");
    lumen(&mut h).edit = true;
    for _ in 0..30 {
        h.step();
    }
    shot(&mut h, "frost-edit");
}

/// Film strip: renders one frame every `gap_ms` after `go` has been triggered and tiles them (a third of the size)
/// into one sheet, so a transition can be checked frame by frame for pops, overlaps and double images.
fn strip(h: &mut Harness<'_, Option<Lumen>>, name: &str, frames: usize, gap_ms: u64) {
    let cols = 8usize;
    let first = h.render().expect("render");
    let (tw, th) = (first.width() as usize / 3, first.height() as usize / 3);
    let rows = frames.div_ceil(cols);
    let mut sheet = image::RgbaImage::new((tw * cols) as u32, (th * rows) as u32);
    for i in 0..frames {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(gap_ms));
        let img = h.render().expect("render");
        let (ox, oy) = ((i % cols) * tw, (i / cols) * th);
        for y in 0..th {
            for x in 0..tw {
                let p = img.get_pixel((x * 3) as u32, (y * 3) as u32);
                sheet.put_pixel((ox + x) as u32, (oy + y) as u32, *p);
            }
        }
    }
    std::fs::create_dir_all(OUT).unwrap();
    sheet.save(format!("{OUT}/strip-{name}.png")).unwrap();
}

#[test]
fn filmstrips() {
    // drawer-ish: iOS swipe-down search
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).search_open = true;
    strip(&mut h, "ios-search-open", 16, 22);
    lumen(&mut h).search_open = false;
    strip(&mut h, "ios-search-close", 16, 22);
    // edit mode in and out
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).edit = true;
    strip(&mut h, "ios-edit-in", 16, 22);
    lumen(&mut h).edit = false;
    strip(&mut h, "ios-edit-out", 16, 22);
    // page change
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).page_target = 1.0;
    strip(&mut h, "ios-page", 16, 22);
    // pixel drawer
    let mut h = make(Preset::Pixel, |_| {});
    lumen(&mut h).drawer_open = true;
    strip(&mut h, "pixel-drawer-open", 16, 22);
    lumen(&mut h).drawer_open = false;
    strip(&mut h, "pixel-drawer-close", 16, 22);
}

#[test]
fn filmstrips_more() {
    // long-press menu
    let mut h = make(Preset::Ios, |_| {});
    touch_down(&h, Pos2::new(60.0, 285.0));
    strip(&mut h, "ios-menu-open", 24, 30);
    touch_up(&h, Pos2::new(60.0, 285.0));
    lumen(&mut h).menu = None;
    strip(&mut h, "ios-menu-close", 16, 22);
    // widget picker
    let mut h = make(Preset::Pixel, |_| {});
    lumen(&mut h).widget_picker = true;
    strip(&mut h, "pixel-widgets-open", 16, 22);
    lumen(&mut h).widget_picker = false;
    strip(&mut h, "pixel-widgets-close", 16, 22);
    // settings in and out
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).open_settings();
    strip(&mut h, "ios-settings-open", 16, 22);
    { let ctx = h.ctx.clone(); lumen(&mut h).go_home(&ctx); }
    strip(&mut h, "ios-settings-close", 16, 22);
}

#[test]
fn recovers_after_a_frame_panic() {
    let mut h = make(Preset::Ios, |_| {});
    // what a panic in the middle of painting leaves behind
    lumen(&mut h).icons = None;
    let ctx = h.ctx.clone();
    lumen(&mut h).recover(&ctx);
    settle(&mut h);
    let l = lumen(&mut h);
    assert!(l.icons.is_some(), "the icon atlas must be rebuilt");
    shot(&mut h, "after-recover");
}

#[test]
fn wiggle_actually_moves() {
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).edit = true;
    for _ in 0..40 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let a = h.render().expect("render");
    let mut moved = 0usize;
    for _ in 0..6 {
        for _ in 0..3 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        let b = h.render().expect("render");
        let diff: u64 = a.pixels().zip(b.pixels()).map(|(p, q)| (p.0[0] as i32 - q.0[0] as i32).unsigned_abs() as u64).sum();
        println!("diff vs first frame: {diff}");
        if diff > 2000 {
            moved += 1;
        }
    }
    assert!(moved >= 4, "icons do not move in edit mode");
}

#[test]
fn filmstrips_rest() {
    use lumen::Dialog;
    // folder: a folder with four apps opens out of its icon and folds back into it
    let mut h = make(Preset::Ios, |_| {});
    {
        let l = lumen(&mut h);
        let pkgs: Vec<String> = l.apps.iter().take(4).map(|a| a.pkg.clone()).collect();
        let id = l.cfg.new_id();
        l.cfg.place(0, 0, 5, lumen::Item::Folder { id, name: "Fun".into(), apps: pkgs });
        l.open_folder = Some(id);
    }
    strip(&mut h, "ios-folder-open", 16, 22);
    lumen(&mut h).open_folder = None;
    strip(&mut h, "ios-folder-close", 16, 22);
    // library page and back
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).page_target = 1.0;
    strip(&mut h, "ios-to-library", 16, 22);
    lumen(&mut h).page_target = 0.0;
    strip(&mut h, "ios-from-library", 16, 22);
    // iOS app drawer
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).drawer_open = true;
    strip(&mut h, "ios-drawer-open", 16, 22);
    lumen(&mut h).drawer_open = false;
    strip(&mut h, "ios-drawer-close", 16, 22);
    // what's new sheet
    let mut h = make(Preset::Ios, |_| {});
    lumen(&mut h).show_current_notes();
    strip(&mut h, "ios-notes-open", 16, 22);
    lumen(&mut h).whats_new = None;
    strip(&mut h, "ios-notes-close", 16, 22);
    // dialog + toast
    let mut h = make(Preset::Ios, |_| {});
    let ctx = h.ctx.clone();
    lumen(&mut h).dialog = Some(Dialog::RenameFolder { id: 1, text: "Fun".into() });
    lumen(&mut h).toast(&ctx, "Widget added");
    strip(&mut h, "ios-dialog-toast", 16, 30);
    // the other presets: search and drawer
    for (p, n) in [(Preset::Nothing, "nothing"), (Preset::Pixel, "pixel")] {
        let mut h = make(p, |_| {});
        lumen(&mut h).search_open = true;
        strip(&mut h, &format!("{n}-search-open"), 16, 22);
        lumen(&mut h).search_open = false;
        lumen(&mut h).drawer_open = true;
        strip(&mut h, &format!("{n}-drawer-open2"), 16, 22);
    }
}

#[test]
fn long_press_on_empty_space_in_ios() {
    let mut h = make(Preset::Ios, |_| {});
    let p = Pos2::new(330.0, 700.0);
    touch_down(&h, p);
    for _ in 0..14 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let l = lumen(&mut h);
    println!("menu: {:?}, edit: {}, action {:?}", l.menu.as_ref().map(|m| format!("{:?}", m.target)), l.edit, l.cfg.long_press_empty);
    shot(&mut h, "ios-empty-longpress");
}

#[test]
fn widget_dropdowns() {
    let mut h = make(Preset::Pixel, |_| {});
    lumen(&mut h).widget_picker = true;
    lumen(&mut h).picker_open.insert("com.example.notes".into());
    settle(&mut h);
    shot(&mut h, "widget-dropdowns");
}

/// With a widget on the page, a long press must still open a menu: the widget's own on a widget, the home menu on empty space.
#[test]
fn long_press_with_widget_on_page() {
    use lumen::{Item, Placed};
    let mut h = make(Preset::Mono, |c| {
        c.seeded = true;
        c.pages[0].items.clear();
        c.pages[0].items.push(Placed { item: Item::AppWidget { id: 900, wid: 7, pkg: "com.example".into(), cls: "W".into(), w: 4, h: 2 }, col: 0, row: 0 });
    });
    settle(&mut h);
    let hold = |h: &mut Harness<'_, Option<Lumen>>, p: Pos2| {
        touch_down(h, p);
        for _ in 0..14 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        touch_up(h, p);
        h.step();
    };
    hold(&mut h, Pos2::new(200.0, 160.0));
    let t = lumen(&mut h).menu.as_ref().map(|m| format!("{:?}", m.target));
    assert!(t.as_deref().is_some_and(|t| t.contains("AppWidget")), "widget menu expected, got {t:?}");
    lumen(&mut h).menu = None;
    settle(&mut h);
    hold(&mut h, Pos2::new(200.0, 640.0));
    let t = lumen(&mut h).menu.as_ref().map(|m| format!("{:?}", m.target));
    assert!(t.as_deref().is_some_and(|t| t.contains("Home")), "home menu expected, got {t:?}");
}

/// Mono's big date is decoration: a long press on it is a long press on empty space (menu with Settings).
#[test]
fn long_press_on_mono_date_opens_home_menu() {
    let mut h = make(Preset::Mono, |_| {});
    settle(&mut h);
    let p = Pos2::new(150.0, 100.0);
    touch_down(&h, p);
    for _ in 0..14 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let t = lumen(&mut h).menu.as_ref().map(|m| format!("{:?}", m.target));
    assert!(t.as_deref().is_some_and(|t| t.contains("Home")), "home menu expected, got {t:?}");
}

#[test]
fn mono_widgets_in_picker() {
    let mut h = make(Preset::Mono, |_| {});
    lumen(&mut h).widget_picker = true;
    lumen(&mut h).picker_tab = 0;
    settle(&mut h);
    shot(&mut h, "mono-widget-picker");
}

/// After a long press on empty space opens the menu, tapping an item must run it (2.2 regression: nothing happened).
#[test]
fn long_press_menu_item_click() {
    for preset in [Preset::Pixel, Preset::Mono] {
        let mut h = make(preset, |c| c.long_press_empty = lumen::Action::Menu);
        let p = Pos2::new(200.0, 500.0);
        touch_down(&h, p);
        for _ in 0..14 {
            h.step();
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        touch_up(&h, p);
        settle(&mut h);
        assert!(lumen(&mut h).menu.is_some(), "{preset:?}: menu should be open");
        // third row of the home menu is "Lumen settings": 14 below the anchor, 6 margin, 50 per row
        let item = Pos2::new(200.0, 505.0 + 14.0 + 6.0 + 25.0 + 100.0);
        if preset == Preset::Mono {
            // a quick tap on a busy phone: press, release and pointer-gone all land in one frame
            touch_down(&h, item);
            touch_up(&h, item);
            h.event(Event::PointerGone);
        } else {
            touch_down(&h, item);
            h.step();
            h.step();
            touch_up(&h, item);
        }
        settle(&mut h);
        assert!(lumen(&mut h).menu.is_none(), "{preset:?}: menu should close");
        assert!(lumen(&mut h).screen == lumen::Screen::Settings, "{preset:?}: settings should open");
    }
}

fn notif(key: &str, title: &str) -> lumen::Notif {
    lumen::Notif { key: key.into(), pkg: "com.whatsapp".into(), title: title.into(), text: "Pesan baru".into(), when: 0, clearable: true }
}

/// Swipe down on home opens Lumen's panel; a tap opens (and closes) a notification; a sideways swipe dismisses one.
#[test]
fn swipe_down_panel() {
    let mut h = make(Preset::Mono, |c| c.swipe_down = lumen::Action::Panel);
    settle(&mut h);
    {
        let l = lumen(&mut h);
        l.notif_access = true;
        l.notifs = vec![notif("a", "Andi"), notif("b", "Budi"), notif("c", "Citra")];
    }
    let p = Pos2::new(200.0, 300.0);
    touch_down(&h, p);
    h.step();
    for i in 1..=8 {
        touch_move(&h, Pos2::new(200.0, 300.0 + i as f32 * 25.0));
        h.step();
    }
    touch_up(&h, Pos2::new(200.0, 500.0));
    settle(&mut h);
    assert!(lumen(&mut h).panel, "swipe down should open the panel");
    shot(&mut h, "panel-mono");
    // swipe the second row away
    let y2 = 162.0 + 74.0 + 37.0;
    touch_down(&h, Pos2::new(100.0, y2));
    h.step();
    for i in 1..=10 {
        touch_move(&h, Pos2::new(100.0 + i as f32 * 25.0, y2));
        h.step();
    }
    touch_up(&h, Pos2::new(350.0, y2));
    settle(&mut h);
    let keys: Vec<String> = lumen(&mut h).notifs.iter().map(|n| n.key.clone()).collect();
    assert_eq!(keys, vec!["a".to_string(), "c".to_string()], "swiped row should be dismissed");
    // tap the first row: it opens and the panel closes
    let y1 = 162.0 + 37.0;
    touch_down(&h, Pos2::new(150.0, y1));
    h.step();
    touch_up(&h, Pos2::new(150.0, y1));
    settle(&mut h);
    assert!(!lumen(&mut h).panel, "tapping a notification closes the panel");
    assert!(!lumen(&mut h).notifs.iter().any(|n| n.key == "a"));
}

#[test]
fn lock_screen_shot() {
    let mut h = make(Preset::Mono, |c| {
        c.lumen_lock = true;
        c.seeded = true;
    });
    settle(&mut h);
    {
        let l = lumen(&mut h);
        l.notif_access = true;
        l.notifs = vec![notif("a", "Andi"), notif("b", "Budi")];
        l.lock = Some(Default::default());
    }
    settle(&mut h);
    shot(&mut h, "lock-mono");
    assert!(lumen(&mut h).lock.is_some());
}
