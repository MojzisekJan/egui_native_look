//! What the theme takes from the desktop, through a stand-in `gsettings`, and how it reaches the colours.
#![cfg(target_os = "linux")]
#![allow(missing_docs)]

use egui_native_look as look;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A fake `gsettings` in front of PATH; the environment is process-wide, so one at a time.
struct Desktop {
    dir: PathBuf,
    path: std::ffi::OsString,
    _lock: MutexGuard<'static, ()>,
}
static ENV: Mutex<()> = Mutex::new(());
impl Desktop {
    fn new(desktop: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let dir =
            std::env::temp_dir().join(format!("egui-native-look-desktop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let script = format!(
            "#!/bin/sh\nd='{}'\necho \"$2 $3\" >> \"$d/log\"\n[ -e \"$d/slow\" ] && exec sleep 5\n[ -e \"$d/$2.$3\" ] && exec cat \"$d/$2.$3\"\nexit 1\n",
            dir.display()
        );
        let bin = dir.join("gsettings");
        std::fs::write(&bin, script).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var_os("PATH").unwrap();
        let mut new = dir.clone().into_os_string();
        new.push(":");
        new.push(&path);
        std::env::set_var("PATH", new);
        std::env::set_var("XDG_CURRENT_DESKTOP", desktop);
        Desktop {
            dir,
            path,
            _lock: lock,
        }
    }
    fn set(&self, schema: &str, key: &str, value: &str) {
        std::fs::write(
            self.dir.join(format!("{schema}.{key}")),
            format!("'{value}'\n"),
        )
        .unwrap();
    }
    fn gnome(&self, key: &str, value: &str) {
        self.set("org.gnome.desktop.interface", key, value);
    }
    fn slow(&self) {
        std::fs::write(self.dir.join("slow"), "").unwrap();
    }
    fn calls(&self) -> usize {
        std::fs::read_to_string(self.dir.join("log")).map_or(0, |s| s.lines().count())
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        std::env::set_var("PATH", &self.path);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn frame<R>(
    ctx: &egui::Context,
    events: Vec<egui::Event>,
    add: impl FnMut(&mut egui::Ui) -> R,
) -> (R, Vec<egui::epaint::ClippedShape>) {
    let mut add = add;
    let mut result = None;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(340.0, 600.0),
        )),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| result = Some(add(ui)));
    output.textures_delta.clear();
    (result.unwrap(), output.shapes)
}

fn follow_for(ctx: &egui::Context, time: Duration) {
    let end = Instant::now() + time;
    while Instant::now() < end {
        frame(ctx, vec![], |ui| look::follow_system(ui.ctx()));
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_timed_out_accent_query_keeps_the_last_accent() {
    let desktop = Desktop::new("GNOME");
    desktop.gnome("accent-color", "red");
    desktop.gnome("color-scheme", "default");
    let ctx = egui::Context::default();
    look::install(&ctx, look::Theme::new(look::Look::Gtk));
    follow_for(&ctx, Duration::from_millis(400));
    assert_eq!(
        look::theme(&ctx).accent,
        Some([0xe62d42; 2]),
        "precondition"
    );
    desktop.slow();
    frame(&ctx, vec![egui::Event::WindowFocused(true)], |ui| {
        look::follow_system(ui.ctx())
    });
    follow_for(&ctx, Duration::from_millis(1500));
    assert_eq!(look::theme(&ctx).accent, Some([0xe62d42; 2]));
}

#[test]
fn a_look_changed_during_the_read_still_takes_the_scheme() {
    let desktop = Desktop::new("GNOME");
    desktop.gnome("color-scheme", "default");
    for change in [false, true] {
        let ctx = egui::Context::default();
        look::install(&ctx, look::Theme::new(look::Look::Gtk));
        frame(&ctx, vec![], |ui| look::follow_system(ui.ctx()));
        if change {
            look::install(&ctx, look::Theme::new(look::Look::Windows));
        }
        follow_for(&ctx, Duration::from_millis(500));
        assert_eq!(
            ctx.options(|o| o.fallback_theme),
            egui::Theme::Light,
            "look changed while reading: {change}"
        );
    }
}

#[test]
fn resizing_a_kept_theme_does_not_query_the_system_again() {
    let desktop = Desktop::new("GNOME");
    desktop.gnome("accent-color", "red");
    let ctx = egui::Context::default();
    look::install(&ctx, look::Theme::new(look::Look::Gtk));
    let before = desktop.calls();
    for step in 0..10 {
        let metrics = look::Metrics::of(look::Look::Gtk).scaled(1.0 + step as f32 / 10.0);
        let _ = look::set_theme(&ctx, look::theme(&ctx).metrics(metrics));
    }
    assert_eq!(
        desktop.calls() - before,
        0,
        "processes for ten size changes"
    );
}

#[test]
fn cinnamon_dark_mode_is_dark() {
    // As read on Linux Mint 22 with a dark desktop.
    let desktop = Desktop::new("X-Cinnamon");
    desktop.gnome("color-scheme", "default");
    desktop.set("org.x.apps.portal", "color-scheme", "prefer-dark");
    desktop.set(
        "org.cinnamon.desktop.interface",
        "gtk-theme",
        "Mint-Y-Dark-Blue",
    );
    assert_eq!(look::system_scheme(), Some(egui::Theme::Dark));
}

#[test]
fn a_font_setting_with_a_style_keeps_its_family() {
    let desktop = Desktop::new("GNOME");
    let load = |name: &str| {
        desktop.gnome("font-name", name);
        let fonts = look::system_fonts(look::Look::Gtk).expect("fc-match");
        (*fonts.regular.font).as_ref().to_vec()
    };
    let plain = load("DejaVu Serif 11");
    assert!(
        load("DejaVu Serif Bold 11") != load("Surely Not Installed 11"),
        "got the fallback face"
    );
    assert!(!plain.is_empty());
}

#[test]
fn the_bold_family_takes_a_later_successful_install() {
    let desktop = Desktop::new("GNOME");
    desktop.gnome("font-name", "DejaVu Serif 11");
    let mut fonts = egui::FontDefinitions::default();
    assert!(!look::install_fonts(&mut fonts, look::Look::Mac));
    assert!(look::install_fonts(&mut fonts, look::Look::Gtk));
    assert_eq!(
        fonts.families[&look::bold_family()]
            .first()
            .map(String::as_str),
        Some("egui_native_look-semibold")
    );
}

#[test]
fn accent_none_uses_the_palette_in_every_look() {
    let red = egui::Color32::from_rgb(200, 0, 0);
    let mut wrong = vec![];
    for chosen in [
        look::Look::Plain,
        look::Look::Mac,
        look::Look::Windows,
        look::Look::Gtk,
        look::Look::Ios,
        look::Look::Material,
    ] {
        let mut theme = look::Theme::new(chosen).accent(None);
        theme.schemes.light.accent = red;
        if look::Colors::resolve(&theme, false).accent != red {
            wrong.push(chosen);
        }
    }
    assert!(wrong.is_empty(), "palette accent ignored by {wrong:?}");
}

#[test]
fn a_fixed_accent_reaches_every_look() {
    let mut wrong = vec![];
    for chosen in [
        look::Look::Plain,
        look::Look::Mac,
        look::Look::Windows,
        look::Look::Gtk,
        look::Look::Ios,
        look::Look::Material,
    ] {
        let theme = look::Theme::new(chosen).accent(Some([0xc80000; 2]));
        if look::Colors::resolve(&theme, false).accent != egui::Color32::from_rgb(200, 0, 0) {
            wrong.push(chosen);
        }
    }
    assert!(wrong.is_empty(), "Theme::accent ignored by {wrong:?}");
}

#[test]
fn centred_text_of_several_lines_is_centred() {
    let ctx = egui::Context::default();
    look::install(&ctx, look::Theme::new(look::Look::Plain));
    let (rect, _) = frame(&ctx, vec![], |ui| {
        look::text(
            ui.painter(),
            egui::pos2(100.0, 100.0),
            egui::Align2::CENTER_CENTER,
            "one\ntwo\nthree",
            egui::FontId::proportional(13.0),
            egui::Color32::WHITE,
        )
    });
    assert!(
        (rect.center().y - 100.0).abs() < 4.0,
        "{rect:?} is not centred on y = 100"
    );
}

#[test]
fn a_painted_button_keeps_its_label_inside() {
    let ctx = egui::Context::default();
    look::install(&ctx, look::Theme::new(look::Look::Plain));
    let button = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(60.0, 28.0));
    let (_, shapes) = frame(&ctx, vec![], |ui| {
        let response = ui.interact(button, egui::Id::unique("b"), egui::Sense::click());
        look::paint_button(
            ui.painter(),
            button,
            &response,
            "Save all documents",
            egui::FontId::proportional(13.0),
            true,
            false,
        );
    });
    for shape in shapes {
        if let egui::Shape::Text(text) = &shape.shape {
            let bounds = text.visual_bounding_rect();
            assert!(
                button.expand(1.0).contains_rect(bounds),
                "label {bounds:?} leaves {button:?}"
            );
        }
    }
}
