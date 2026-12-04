//! Every control in every look: `cargo run --example gallery [mac|windows|gtk|ios|material|plain] [light]`.
//! The look and the scheme can be switched in the window too; `dialog` opens the dialog, `toast` shows a toast, `window` the tool window, `contrast` asks for more contrast, `decorated` keeps the system's window decorations instead of the look's title bar. With `GALLERY_SHOT=file.png`
//! it saves its window to that file and quits. In the browser (`web/build.sh`) the same words go in the page's query: `?mac&light`.

use eframe::egui;
use egui_native_look as look;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shot = std::env::var_os("GALLERY_SHOT").map(Into::into);
    eframe::run_native(
        "egui_native_look gallery",
        eframe::NativeOptions {
            // The gallery draws its own title bar in the chosen look unless asked for the
            // system's (`decorated`).
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1040.0, 800.0])
                .with_min_inner_size([360.0, 240.0])
                .with_decorations(args.iter().any(|a| a == "decorated"))
                // See-through, so the libadwaita look can round its corners and cast its
                // shadow; the other looks fill the whole window.
                .with_transparent(!args.iter().any(|a| a == "decorated")),
            ..Default::default()
        },
        Box::new(move |cc| Ok(Box::new(Gallery::new(cc, &args, shot)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    let window = web_sys::window().expect("a window");
    let query = window.location().search().unwrap_or_default();
    let args: Vec<String> = query
        .trim_start_matches('?')
        .split('&')
        .filter(|a| !a.is_empty())
        .map(String::from)
        .collect();
    let canvas = window
        .document()
        .and_then(|d| d.get_element_by_id("gallery"))
        .expect("the page has a #gallery canvas");
    let canvas = canvas
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .expect("#gallery is a canvas");
    wasm_bindgen_futures::spawn_local(async move {
        eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(move |cc| Ok(Box::new(Gallery::new(cc, &args, None)))),
            )
            .await
            .expect("started the gallery");
    });
}

/// Whether the gallery was asked for more contrast (the word `contrast`).
static CONTRAST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `look` with its system's sizes and, where the system has it, its semibold; with more
/// contrast when asked.
fn theme(look: look::Look) -> look::Theme {
    let metrics = look::Metrics::system(look);
    let metrics = if look::system_fonts(look).is_some() {
        metrics.system_bold()
    } else {
        metrics
    };
    look::Theme::new(look)
        .schemes(look::Schemes::system(look))
        .metrics(metrics)
        .high_contrast(CONTRAST.load(std::sync::atomic::Ordering::Relaxed))
}

#[derive(Default)]
struct Gallery {
    /// Whether the gallery draws the window's title bar and edges itself (client-side).
    csd: bool,
    /// Whether the window was made see-through, which rounded windows need:
    /// only when the gallery starts with its own title bar.
    see_through: bool,
    look: usize,
    light: bool,
    on: bool,
    checked: bool,
    mixed: bool,
    mode: usize,
    size: usize,
    tab: usize,
    language: usize,
    delay: f64,
    volume: f64,
    name: String,
    invalid_name: bool,
    query: String,
    picked: usize,
    added_items: Vec<String>,
    last_action: String,
    dialog: bool,
    details: bool,
    notifications: bool,
    tool: usize,
    retries: u32,
    startup: usize,
    tint: egui::Color32,
    units: usize,
    page: usize,
    speed: f32,
    items: u32,
    limits: [f32; 3],
    interval: f64,
    tool_window: bool,
    #[cfg_attr(
        target_arch = "wasm32",
        expect(dead_code, reason = "the browser takes no shots")
    )]
    shot: Option<std::path::PathBuf>,
    #[cfg_attr(
        target_arch = "wasm32",
        expect(dead_code, reason = "the browser takes no shots")
    )]
    frames: u32,
}

impl Gallery {
    /// The gallery as `args` ask for it: a look's name, `light`, `dialog`, `toast`, `window`.
    fn new(
        cc: &eframe::CreationContext,
        args: &[String],
        shot: Option<std::path::PathBuf>,
    ) -> Self {
        let has = |word: &str| args.iter().any(|a| a == word);
        CONTRAST.store(has("contrast"), std::sync::atomic::Ordering::Relaxed);
        let chosen = args
            .first()
            .and_then(|name| look::Look::from_name(name))
            .unwrap_or_else(|| {
                if look::touch_screen() {
                    look::Look::touch()
                } else {
                    look::Look::system()
                }
            });
        let light = has("light");
        let mut fonts = egui::FontDefinitions::default();
        look::install_fonts(&mut fonts, chosen);
        cc.egui_ctx.set_fonts(fonts);
        look::install(&cc.egui_ctx, theme(chosen));
        cc.egui_ctx.set_theme(if light {
            egui::Theme::Light
        } else {
            egui::Theme::Dark
        });
        if has("toast") {
            look::toast(&cc.egui_ctx, "Example notification");
        }
        Gallery {
            csd: cfg!(not(target_arch = "wasm32")) && !has("decorated"),
            see_through: cfg!(not(target_arch = "wasm32")) && !has("decorated"),
            look: LOOKS.iter().position(|l| *l == chosen).unwrap_or(0),
            light,
            shot,
            delay: 8.0,
            volume: 40.0,
            retries: 4,
            details: true,
            tint: egui::Color32::from_rgb(0xe0, 0x8a, 0x3c),
            speed: 1.0,
            items: 16,
            limits: [0.0, 100.0, 1.0],
            interval: 250.0,
            tool_window: has("window"),
            dialog: has("dialog"),
            ..Default::default()
        }
    }
}

const LOOKS: [look::Look; 6] = [
    look::Look::Mac,
    look::Look::Windows,
    look::Look::Gtk,
    look::Look::Ios,
    look::Look::Material,
    look::Look::Plain,
];

/// Custom widgets allocate complete rectangles, so narrow rows stack explicitly.
/// A vertical scroll area that a touch screen scrolls by dragging from its first touch.
/// egui enables dragging only once it has seen a touch, which would leave the first
/// swipe on a phone without effect.
fn scroll_area(id: &str, touch: bool) -> look::ScrollArea {
    let drag = if touch {
        egui::scroll_area::DragScroll::Always
    } else {
        egui::scroll_area::DragScroll::OnTouch
    };
    look::ScrollArea::vertical()
        .id_salt(id)
        .scroll_source(egui::scroll_area::ScrollSource {
            drag,
            ..Default::default()
        })
}

fn responsive_row<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    if ui.available_width() < 560.0 {
        ui.vertical(add)
    } else {
        ui.horizontal(add)
    }
}

// egui 0.37 creates an unnamed AccessKit root even when the native window has
// a title. Publish the title every pass so screen readers can identify the app.
fn accessible_window_title(ctx: &egui::Context) {
    let title = ctx
        .input(|input| input.viewport().title.clone())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "egui_native_look gallery".into());
    ctx.accesskit_node_builder(egui::accesskit_root_id(), |node| node.set_label(title));
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        accessible_window_title(&ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.save_shot(&ctx);
        look::follow_system(&ctx);
        let window = ui.max_rect();
        let c = look::colors(&ctx);
        // A libadwaita or Windows 11 window that is neither maximised nor fullscreen rounds
        // its corners, which the see-through window leaves clear; libadwaita's also casts its
        // shadow in a margin of the window.
        let may_round = self.csd && self.see_through && !maximized(&ctx);
        let chosen = LOOKS[self.look];
        let shadowed = may_round && chosen == look::Look::Gtk;
        let radius = match chosen {
            look::Look::Gtk if may_round => ADW_RADIUS,
            look::Look::Windows if may_round => WIN_RADIUS,
            _ => 0.0,
        };
        let frame = if shadowed {
            window.shrink(ADW_SHADOW.len() as f32 + 1.0)
        } else {
            window
        };
        if shadowed {
            adwaita_shadow(ui.painter(), frame, c.active);
        }
        // The panels leave their fill to this, so the window's corners can be round.
        ui.painter()
            .rect_filled(frame, radius, ctx.global_style().visuals.panel_fill);
        let panel =
            egui::Frame::central_panel(&ctx.global_style()).fill(egui::Color32::TRANSPARENT);
        ui.scope_builder(egui::UiBuilder::new().max_rect(frame), |ui| {
            if self.csd {
                self.title_bar(ui, radius);
            }
            let compact = ui.available_width() < 960.0;
            if !compact {
                egui::Panel::right("more")
                    .exact_size(400.0)
                    .frame(panel)
                    .show(ui, |ui| {
                        scroll_area("more-scroll", look::touch_screen()).show(ui, |ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);
                            self.more(ui);
                        });
                    });
            }
            look::show_toasts(&ctx);
            egui::CentralPanel::default().frame(panel).show(ui, |ui| {
                scroll_area("gallery-scroll", look::touch_screen()).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);
                    self.controls(ui);
                    if compact {
                        ui.separator();
                        self.more(ui);
                    }
                });
            });
        });
        if shadowed && c.dark {
            // libadwaita's dark windows keep a faint light outline inside their edge.
            ui.painter().rect_stroke(
                frame,
                radius,
                egui::Stroke::new(1.0, egui::Color32::from_white_alpha(18)),
                egui::StrokeKind::Inside,
            );
        }
        if self.csd {
            window_edges(ui, window, if shadowed { frame } else { window }, radius);
        }
    }

    // The window is see-through where nothing is drawn: libadwaita's shadow margin.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

/// Whether the window fills the screen or its work area, where it has no rounding,
/// shadow or resize edges.
fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| {
        i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
    })
}

/// The rounding of a libadwaita window's corners, as measured on GNOME's own windows.
const ADW_RADIUS: f32 = 15.0;

/// The rounding of a Windows 11 window's corners (DWM's `DWMWCP_ROUND`).
const WIN_RADIUS: f32 = 8.0;

/// The opacity of a libadwaita window's shadow, pixel by pixel outwards from its edge, in
/// an active and an inactive window, read from GNOME's own windows at 1x.
const ADW_SHADOW: [u8; 21] = [
    55, 39, 34, 28, 24, 20, 17, 14, 12, 10, 8, 7, 5, 4, 3, 3, 2, 1, 1, 1, 1,
];
const ADW_SHADOW_INACTIVE: [u8; 21] = [
    29, 15, 14, 13, 11, 9, 8, 6, 5, 4, 3, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0,
];

/// The points round `rect` with its corners rounded by `radius`, the same number for any
/// radius so that two outlines can be joined point to point.
fn rounded_outline(rect: egui::Rect, radius: f32) -> Vec<egui::Pos2> {
    const STEPS: usize = 16;
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (egui::pos2(rect.right() - r, rect.top() + r), -90.0_f32),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (egui::pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut points = Vec::with_capacity(4 * (STEPS + 1));
    for (centre, start) in corners {
        for step in 0..=STEPS {
            let angle = (start + 90.0 * step as f32 / STEPS as f32).to_radians();
            points.push(centre + r * egui::vec2(angle.cos(), angle.sin()));
        }
    }
    points
}

/// libadwaita's window shadow round `window`: a mesh of rounded outlines, one through each
/// row of pixels outside the edge with that row's measured opacity, so the pixels between
/// take exactly the measured values.
fn adwaita_shadow(painter: &egui::Painter, window: egui::Rect, active: bool) {
    let table = if active {
        &ADW_SHADOW
    } else {
        &ADW_SHADOW_INACTIVE
    };
    let mut mesh = egui::Mesh::default();
    // The first outline sits on the edge, under the window, then one through each row's
    // pixel centres, and a last, clear one beyond.
    let mut rings: Vec<(f32, u8)> = vec![(0.0, table[0])];
    rings.extend(table.iter().enumerate().map(|(i, a)| (i as f32 + 0.5, *a)));
    rings.push((table.len() as f32 + 0.5, 0));
    let mut previous: Option<u32> = None;
    for (offset, alpha) in rings {
        let outline = rounded_outline(window.expand(offset), ADW_RADIUS + offset);
        let start = mesh.vertices.len() as u32;
        for point in &outline {
            mesh.colored_vertex(*point, egui::Color32::from_black_alpha(alpha));
        }
        if let Some(inner) = previous {
            let n = outline.len() as u32;
            for i in 0..n {
                let j = (i + 1) % n;
                mesh.add_triangle(inner + i, inner + j, start + i);
                mesh.add_triangle(inner + j, start + j, start + i);
            }
        }
        previous = Some(start);
    }
    painter.add(mesh);
}

/// The title bar's height in each look: macOS's 28, WinUI's 32, GTK's 39-point default
/// decoration, and 44 for the looks whose systems have no window title bar.
fn title_bar_height(chosen: look::Look) -> f32 {
    match chosen {
        look::Look::Mac => 28.0,
        look::Look::Windows => 32.0,
        // GTK's default decoration: the gallery's bar holds only the title and buttons.
        look::Look::Gtk => look::TitleBar::gtk_height(true),
        _ => 44.0,
    }
}

impl Gallery {
    /// The window's title bar, drawn by the gallery in the chosen look, its top corners
    /// rounded by `radius` as the window's.
    fn title_bar(&self, ui: &mut egui::Ui, radius: f32) {
        let ctx = ui.ctx().clone();
        let chosen = LOOKS[self.look];
        let c = look::colors(&ctx);
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let height = title_bar_height(chosen).max(if look::touch_screen() { 48.0 } else { 0.0 });
        // libadwaita's header bar has its own fill and no line; neither has WinUI's.
        let separator = !matches!(chosen, look::Look::Windows | look::Look::Gtk);
        let fill = if chosen == look::Look::Gtk {
            egui::Color32::TRANSPARENT
        } else {
            c.bg
        };
        egui::Panel::top("csd-title-bar")
            .exact_size(height)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::NONE
                    .fill(fill)
                    .corner_radius(egui::CornerRadius {
                        nw: radius as u8,
                        ne: radius as u8,
                        sw: 0,
                        se: 0,
                    }),
            )
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let action = look::TitleBar::new("egui_native_look gallery")
                    .maximized(maximized)
                    // GNOME's own layout here: minimise, maximise and close.
                    .window_buttons(true, true)
                    .corner_radius(radius)
                    .compact(true)
                    .show(ui, rect);
                // On a Mac the system keeps its traffic lights over an app's own title bar;
                // elsewhere the gallery draws them, as the Mac look would show them.
                let action = if chosen == look::Look::Mac {
                    traffic_lights(ui, rect, c.active, c.dark).or(action)
                } else {
                    action
                };
                if separator {
                    ui.painter().hline(
                        rect.x_range(),
                        rect.bottom() - 0.5,
                        egui::Stroke::new(1.0, c.border),
                    );
                }
                match action {
                    Some(look::WindowAction::Close) => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Some(look::WindowAction::Minimize) => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }
                    Some(look::WindowAction::ToggleMaximize) => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                    }
                    None => {}
                }
            });
    }
}

/// macOS's close, minimise and zoom buttons at the left of `rect`, grey in an inactive
/// window, showing their glyphs while the pointer is over the group.
fn traffic_lights(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    active: bool,
    dark: bool,
) -> Option<look::WindowAction> {
    use look::WindowAction::{Close, Minimize, ToggleMaximize};
    let buttons = [
        (Close, "Close", 0xff5f57, 0xe0443e),
        (Minimize, "Minimize", 0xfebc2e, 0xdea123),
        (ToggleMaximize, "Zoom", 0x28c840, 0x1aab29),
    ];
    let rgb = |v: u32| egui::Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let group = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.center().y - 10.0),
        egui::vec2(56.0, 20.0),
    );
    let hovered = ui.rect_contains_pointer(group);
    let mut action = None;
    for (i, (what, label, fill, edge)) in buttons.into_iter().enumerate() {
        let centre = egui::pos2(rect.left() + 14.0 + 20.0 * i as f32, rect.center().y);
        let r = egui::Rect::from_center_size(centre, egui::vec2(16.0, 16.0));
        let response = ui
            .interact(
                r,
                ui.scope_id().with(("traffic-light", i)),
                egui::Sense::click(),
            )
            .on_hover_text(label);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let (fill, edge) = if active || hovered {
            (rgb(fill), rgb(edge))
        } else if dark {
            (rgb(0x4d4d4d), rgb(0x4d4d4d))
        } else {
            (rgb(0xcfcfcf), rgb(0xbdbdbd))
        };
        let fill = if response.is_pointer_button_down_on() {
            fill.lerp_to_gamma(egui::Color32::BLACK, 0.2)
        } else {
            fill
        };
        let painter = ui.painter();
        painter.circle(centre, 6.0, fill, egui::Stroke::new(0.5, edge));
        if hovered {
            let glyph = egui::Stroke::new(1.2, egui::Color32::from_black_alpha(150));
            let d = 2.8;
            match what {
                Close => {
                    painter.line_segment(
                        [centre - egui::vec2(d, d), centre + egui::vec2(d, d)],
                        glyph,
                    );
                    painter.line_segment(
                        [centre + egui::vec2(-d, d), centre + egui::vec2(d, -d)],
                        glyph,
                    );
                }
                Minimize => {
                    painter.line_segment(
                        [
                            centre - egui::vec2(d + 0.5, 0.0),
                            centre + egui::vec2(d + 0.5, 0.0),
                        ],
                        glyph,
                    );
                }
                ToggleMaximize => {
                    let k = egui::Color32::from_black_alpha(150);
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            centre + egui::vec2(-3.2, -3.2),
                            centre + egui::vec2(1.6, -3.2),
                            centre + egui::vec2(-3.2, 1.6),
                        ],
                        k,
                        egui::Stroke::NONE,
                    ));
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            centre + egui::vec2(3.2, 3.2),
                            centre + egui::vec2(-1.6, 3.2),
                            centre + egui::vec2(3.2, -1.6),
                        ],
                        k,
                        egui::Stroke::NONE,
                    ));
                }
            }
        }
        if response.clicked() {
            action = Some(what);
        }
    }
    action
}

/// The edges of an undecorated window, unless it is maximised: strips that resize it when
/// dragged, in the shadow round `frame` where it has one, else along the inside of `window`,
/// outlined by a hairline rounded by `radius`.
fn window_edges(ui: &mut egui::Ui, window: egui::Rect, frame: egui::Rect, radius: f32) {
    use egui::viewport::ResizeDirection as D;
    use egui::CursorIcon as C;
    let ctx = ui.ctx().clone();
    if maximized(&ctx) {
        return;
    }
    let c = look::colors(&ctx);
    // A window with a shadow resizes from its shadow, as GTK's do; a square one from a strip
    // inside its edge, outlined.
    let inset = frame.left() - window.left();
    if inset == 0.0 {
        // Windows 11 outlines its windows in a gray lighter than its dark backgrounds and
        // darker than its light ones; the other looks in their separator colour.
        let outline = if look::look(&ctx) == look::Look::Windows {
            egui::Color32::from_gray(128).gamma_multiply(0.3)
        } else {
            c.border
        };
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("csd-edge"),
        ))
        .rect_stroke(
            window,
            radius,
            egui::Stroke::new(1.0, outline),
            egui::StrokeKind::Inside,
        );
    }
    let edge = if inset > 0.0 { inset } else { 5.0 };
    let corner = if inset > 0.0 {
        inset + ADW_RADIUS
    } else {
        14.0
    };
    let (l, r, t, b) = (window.left(), window.right(), window.top(), window.bottom());
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    };
    // Corners first, so they win over the sides they overlap.
    let zones = [
        (
            rect(l, t, l + corner, t + corner),
            D::NorthWest,
            C::ResizeNorthWest,
        ),
        (
            rect(r - corner, t, r, t + corner),
            D::NorthEast,
            C::ResizeNorthEast,
        ),
        (
            rect(l, b - corner, l + corner, b),
            D::SouthWest,
            C::ResizeSouthWest,
        ),
        (
            rect(r - corner, b - corner, r, b),
            D::SouthEast,
            C::ResizeSouthEast,
        ),
        (rect(l, t, r, t + edge), D::North, C::ResizeNorth),
        (rect(l, b - edge, r, b), D::South, C::ResizeSouth),
        (rect(l, t, l + edge, b), D::West, C::ResizeWest),
        (rect(r - edge, t, r, b), D::East, C::ResizeEast),
    ];
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let Some(pointer) = pointer else { return };
    // Corners take only the outer edge strip of their square, so a window button near a
    // corner stays clickable.
    let near_edge =
        |p: egui::Pos2| p.x < l + edge || p.x > r - edge || p.y < t + edge || p.y > b - edge;
    if !near_edge(pointer) {
        return;
    }
    if let Some((_, direction, cursor)) = zones.iter().find(|(z, _, _)| z.contains(pointer)) {
        ctx.set_cursor_icon(*cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(*direction));
        }
    }
}

impl Gallery {
    fn notify(&mut self, ctx: &egui::Context, message: impl Into<String>) {
        self.last_action = message.into();
        look::toast(ctx, self.last_action.clone());
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        responsive_row(ui, |ui| {
            let labels: Vec<&str> = LOOKS.iter().map(|l| l.label()).collect();
            let changed = if ui.available_width() < 620.0 {
                ui.add(look::Dropdown::new("look", &mut self.look, &labels).width(180.0))
                    .changed()
            } else {
                ui.add(look::Segmented::new("look", &mut self.look, &labels).width(500.0))
                    .changed()
            };
            if changed {
                let mut fonts = egui::FontDefinitions::default();
                look::install_fonts(&mut fonts, LOOKS[self.look]);
                ctx.set_fonts(fonts);
                look::install(&ctx, theme(LOOKS[self.look]));
            }
            if ui
                .add(look::Switch::new(&mut self.light).accessible_label("Light"))
                .changed()
            {
                ctx.set_theme(if self.light {
                    egui::Theme::Light
                } else {
                    egui::Theme::Dark
                });
            }
            ui.label("Light");
        });
        // The window's own title bar or the system's, switched while the gallery runs.
        #[cfg(not(target_arch = "wasm32"))]
        ui.horizontal(|ui| {
            if ui
                .add(look::Switch::new(&mut self.csd).accessible_label("Custom title bar"))
                .changed()
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(!self.csd));
            }
            ui.label("Custom title bar");
        });
        ui.heading(LOOKS[self.look].label());
        responsive_row(ui, |ui| {
            if ui.add(look::Button::new("Button")).clicked() {
                self.notify(&ctx, "Button activated");
            }
            ui.add_enabled(false, look::Button::new("Disabled"));
            if ui.add(look::Button::new("Delete").destructive()).clicked() {
                self.notify(&ctx, "Destructive action activated");
            }
            if ui.add(look::Button::new("Default").accent()).clicked() {
                self.notify(&ctx, "Primary action activated");
            }
        });
        responsive_row(ui, |ui| {
            let font = egui::FontId::proportional(16.0);
            if ui
                .add(look::Button::new("Add item").icon("+", font.clone()))
                .clicked()
            {
                let item = format!("Item {}", self.added_items.len() + 4);
                self.picked = self.added_items.len() + 3;
                self.added_items.push(item.clone());
                self.notify(&ctx, format!("Added {item}"));
            }
            if ui
                .add(look::Button::new("Save").icon("💾", font.clone()).accent())
                .clicked()
            {
                self.notify(&ctx, "Save activated");
            }
            ui.add_enabled(false, look::Button::new("Refresh").icon("🔄", font));
        });
        if !self.last_action.is_empty() {
            ui.label(format!("Last action: {}", self.last_action));
        }
        responsive_row(ui, |ui| {
            ui.add(look::Switch::new(&mut self.on).accessible_label("Switch"));
            ui.label("Switch");
            ui.add(look::Checkbox::new(&mut self.checked, "Check box"));
            let mixed = !self.mixed;
            ui.add(look::Checkbox::new(&mut self.mixed, "Mixed").indeterminate(mixed));
        });
        responsive_row(ui, |ui| {
            look::RadioGroup::new("mode", &mut self.mode)
                .accessible_label("Mode")
                .show(ui, |group| {
                    group.option(0, "Automatic");
                    group.option(1, "Manual");
                    group.option(2, "Custom");
                });
        });
        ui.add(
            look::Segmented::new("size", &mut self.size, &["Small", "Medium", "Large"])
                .width(240.0),
        );
        if ui.available_width() < 360.0 {
            ui.add(
                look::Dropdown::new(
                    "tabs",
                    &mut self.tab,
                    &["General", "Appearance", "Shortcuts"],
                )
                .width(240.0),
            );
        } else {
            ui.add(look::Tabs::new(
                "tabs",
                &mut self.tab,
                &["General", "Appearance", "Shortcuts"],
            ));
        }
        responsive_row(ui, |ui| {
            ui.add(
                look::Dropdown::new(
                    "language",
                    &mut self.language,
                    &["English", "Deutsch", "Français", "Čeština"],
                )
                .width(180.0),
            );
            ui.add(
                look::NumberField::new(&mut self.delay)
                    .range(0.0..=1024.0)
                    .accessible_label("Delay"),
            );
        });
        responsive_row(ui, |ui| {
            ui.add(
                look::Slider::new(&mut self.volume, 0.0..=100.0)
                    .width(200.0)
                    .accessible_label("Volume"),
            );
            ui.add(look::ProgressBar::new((self.volume / 100.0) as f32).width(140.0));
            ui.add(look::Spinner::new());
        });
        responsive_row(ui, |ui| {
            ui.add(
                look::TextField::new(&mut self.name)
                    .hint("Name")
                    .invalid(self.invalid_name)
                    .width(260.0),
            );
            ui.add(look::Checkbox::new(
                &mut self.invalid_name,
                "Show validation error",
            ));
            if ui.add(look::Button::new("Dialog…")).clicked() {
                self.dialog = true;
            }
        });
        let mut save_confirmed = false;
        look::Dialog::new("dialog", "Save changes?")
            .size([
                380.0_f32.min((ctx.content_rect().width() - 32.0).max(0.0)),
                160.0,
            ])
            .show(
                &ctx,
                &mut self.dialog,
                |ui| {
                    ui.label("Save your changes before closing this dialog?");
                },
                |ui| {
                    let save = ui
                        .add(look::Button::new("Save").accent().default_action())
                        .clicked();
                    let cancel = ui.add(look::Button::new("Cancel")).clicked();
                    save_confirmed |= save;
                    if save || cancel {
                        ui.close();
                    }
                },
            );
        if save_confirmed {
            self.notify(&ctx, "Save confirmed");
        }
        responsive_row(ui, |ui| {
            let search = ui.add(
                look::TextField::new(&mut self.query)
                    .id_salt("gallery-search")
                    .accessible_label("Search items")
                    .hint("Search items")
                    .search()
                    .width(260.0),
            );
            if ui
                .add_enabled(!self.query.is_empty(), look::Button::new("Clear search"))
                .clicked()
            {
                self.query.clear();
                search.request_focus();
            }
        });
        let query = self.query.trim().to_lowercase();
        let items: Vec<_> = ["First row", "Second row", "Third row"]
            .into_iter()
            .map(String::from)
            .chain(self.added_items.iter().cloned())
            .enumerate()
            .filter(|(_, item)| item.to_lowercase().contains(&query))
            .collect();
        look::section(ui, "section", "Items", true, |ui| {
            if items.is_empty() {
                ui.label("No matching items");
            }
            let result = look::ListBox::new("gallery-items", &mut self.picked)
                .accessible_label("Items")
                .show(ui, |list| {
                    for (id, label) in &items {
                        list.item(*id, label);
                    }
                });
            if let Some(id) = result.activated {
                self.notify(&ctx, format!("Opened item {}", id + 1));
            }
        });
    }
}

impl Gallery {
    /// The toolbar, a form, a colour well and a toast.
    fn more(&mut self, ui: &mut egui::Ui) {
        ui.heading("Toolbar");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, (glyph, tip)) in [
                ("📂", "Open"),
                ("💾", "Save"),
                ("🔄", "Refresh"),
                ("…", "More"),
            ]
            .into_iter()
            .enumerate()
            {
                if ui
                    .add(
                        look::IconButton::new(glyph)
                            .selected(self.tool == i)
                            .tooltip(tip),
                    )
                    .clicked()
                {
                    self.tool = i;
                }
            }
            ui.add_space(8.0);
            if ui
                .add(
                    look::IconButton::new("#")
                        .selected(self.details)
                        .tooltip("Show details"),
                )
                .clicked()
            {
                self.details = !self.details;
            }
        });
        ui.heading("Form");
        look::Form::new("form").show(ui, |form| {
            let width = form.control_width();
            form.row("Delay", |ui| {
                ui.add(
                    look::NumberField::new(&mut self.delay)
                        .range(0.0..=1024.0)
                        .width(width),
                )
            });
            form.row("Retries", |ui| {
                ui.add(
                    look::NumberField::new(&mut self.retries)
                        .range(1.0..=64.0)
                        .width(width),
                )
            });
            form.row_with_tip(
                "On startup",
                "Choose what opens when the application starts",
                |ui| {
                    ui.add(
                        look::Dropdown::new(
                            "startup",
                            &mut self.startup,
                            &["Last session", "Home", "Blank document", "File picker"],
                        )
                        .width(width),
                    )
                },
            );
            form.row("Colour", |ui| ui.add(look::ColorWell::new(&mut self.tint)));
            form.row("Notifications", |ui| {
                ui.add(look::Switch::new(&mut self.notifications))
            });
        });
        responsive_row(ui, |ui| {
            if ui.add(look::Button::new("Show a toast")).clicked() {
                look::toast(ui.ctx(), "Example notification");
            }
            if ui.add(look::Button::new("Tool window")).clicked() {
                self.tool_window = !self.tool_window;
            }
        });
        ui.heading("Menus and lists");
        responsive_row(ui, |ui| {
            let names = ["Seconds", "Minutes", "Hours"];
            let units = &mut self.units;
            look::PopupButton::new("units", names[*units])
                .width(120.0)
                .show(ui, |ui| {
                    for (i, name) in names.into_iter().enumerate() {
                        look::menu_value(ui, units, i, name);
                    }
                });
            look::PopupButton::new("menu", "Menu").show(ui, |ui| {
                let icons = look::theme(ui.ctx()).metrics.body;
                if ui
                    .add(
                        look::MenuItem::new("Save")
                            .icon("💾", icons.clone())
                            .shortcut(look::shortcut_text(
                                look::look(ui.ctx()),
                                &egui::KeyboardShortcut::new(
                                    egui::Modifiers::COMMAND,
                                    egui::Key::S,
                                ),
                            )),
                    )
                    .clicked()
                {
                    self.notify(ui.ctx(), "Save activated");
                }
                look::MenuItem::new("Save as")
                    .icon("📄", icons)
                    .submenu(ui, |ui| {
                        for format in ["Text document", "PDF document"] {
                            if ui.add(look::MenuItem::new(format)).clicked() {
                                self.notify(ui.ctx(), format!("{format} selected"));
                            }
                        }
                    });
            });
            egui::ComboBox::new("egui-combo", "Time units")
                .selected_text(names[self.units])
                .icon(look::combo_icon)
                .show_ui(ui, |ui| {
                    for (i, name) in names.into_iter().enumerate() {
                        ui.selectable_value(&mut self.units, i, name);
                    }
                });
        });
        look::TabBar::new().show(ui, |bar| {
            for (i, name) in ["Overview", "Activity", "Settings"].into_iter().enumerate() {
                if bar.tab(name, self.page == i).clicked() {
                    self.page = i;
                }
            }
        });
        ui.add(
            look::Slider::new(&mut self.speed, 0.01..=100.0)
                .logarithmic(true)
                .width(160.0)
                .text("Speed"),
        );
        ui.add(
            look::Slider::new(&mut self.items, 1..=64)
                .accessible_label("Item count")
                .width(160.0)
                .show_value(true)
                .suffix(" items"),
        );
        ui.add(
            look::NumberField::new(&mut self.interval)
                .range(0.0..=10_000.0)
                .step(10.0)
                .suffix(" ms")
                .width(160.0),
        );
        ui.horizontal(|ui| {
            for (label, value) in ["Min ", "Max ", "Step "].into_iter().zip(&mut self.limits) {
                ui.add(
                    look::NumberField::new(value)
                        .steppers(false)
                        .prefix(label)
                        .width(70.0),
                );
            }
        });
        let ctx = ui.ctx().clone();
        look::ToolWindow::new("tool", "Preferences")
            .default_pos([660.0, 470.0])
            .show(&ctx, &mut self.tool_window, |ui| {
                look::Form::new("tool-form").show(ui, |form| {
                    form.row("Delay", |ui| {
                        ui.add(look::NumberField::new(&mut self.delay).range(0.0..=1024.0))
                    });
                    form.row("Retries", |ui| {
                        ui.add(look::NumberField::new(&mut self.retries).range(1.0..=64.0))
                    });
                });
            });
    }

    /// Saves the window to `shot` and quits; the browser has no files to save to.
    #[cfg(not(target_arch = "wasm32"))]
    fn save_shot(&mut self, ctx: &egui::Context) {
        let Some(path) = &self.shot else { return };
        self.frames += 1;
        ctx.request_repaint();
        if self.frames == 10 {
            let (path, ctx2) = (path.clone(), ctx.clone());
            ctx.request_screenshot(move |image| {
                let [w, h] = image.size;
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
                image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8)
                    .expect("saved the shot");
                ctx2.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install_gallery_theme(ctx: &egui::Context, chosen: look::Look) {
        let mut fonts = egui::FontDefinitions::default();
        look::install_fonts(&mut fonts, chosen);
        ctx.set_fonts(fonts);
        look::install(ctx, theme(chosen));
    }

    fn interactive_gallery(
        chosen: look::Look,
        controls: bool,
    ) -> egui_kittest::Harness<'static, Gallery> {
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(800.0, 1400.0))
            .with_context_setup(move |ctx| install_gallery_theme(ctx, chosen))
            .build_ui_state(
                move |ui, gallery: &mut Gallery| {
                    if controls {
                        gallery.controls(ui);
                    } else {
                        gallery.more(ui);
                    }
                },
                Gallery {
                    look: LOOKS.iter().position(|look| *look == chosen).unwrap(),
                    ..Default::default()
                },
            )
    }

    #[test]
    fn gallery_icon_actions_add_select_and_report_without_changing_other_controls() {
        use egui_kittest::kittest::Queryable;
        for chosen in LOOKS {
            let mut harness = interactive_gallery(chosen, true);
            harness.run_steps(3);
            harness.get_by_label("Add item").click();
            harness.run_steps(3);
            assert_eq!(harness.state().added_items, ["Item 4"]);
            assert_eq!(harness.state().picked, 3);
            assert_eq!(harness.state().last_action, "Added Item 4");
            harness.get_by_label("Add item").click();
            harness.run_steps(3);
            assert_eq!(harness.state().added_items, ["Item 4", "Item 5"]);
            assert_eq!(harness.state().picked, 4);
            harness.get_by_label("Save").click();
            harness.run_steps(3);
            assert_eq!(harness.state().last_action, "Save activated");
            assert_eq!(harness.state().added_items.len(), 2);
            assert!(!harness.state().checked);
        }
    }

    #[test]
    fn gallery_dialog_cancel_escape_and_enter_have_distinct_results() {
        use egui_kittest::kittest::Queryable;
        for chosen in LOOKS {
            let mut harness = interactive_gallery(chosen, true);
            harness.run_steps(3);
            harness.get_by_label("Dialog…").click();
            harness.run_steps(3);
            assert!(harness.state().dialog);
            harness.get_by_label("Cancel").click();
            harness.run_steps(3);
            assert!(!harness.state().dialog);
            assert!(harness.state().last_action.is_empty());
            harness.get_by_label("Dialog…").click();
            harness.run_steps(3);
            harness.key_press(egui::Key::Escape);
            harness.run_steps(3);
            assert!(!harness.state().dialog);
            assert!(harness.state().last_action.is_empty());
            harness.get_by_label("Dialog…").click();
            harness.run_steps(3);
            harness.key_press(egui::Key::Enter);
            harness.run_steps(3);
            assert!(!harness.state().dialog, "{chosen}");
            assert_eq!(harness.state().last_action, "Save confirmed", "{chosen}");
        }
    }

    #[test]
    fn gallery_menu_actions_report_selection_and_close_the_menu_chain() {
        use egui_kittest::kittest::Queryable;
        for chosen in LOOKS {
            let mut harness = interactive_gallery(chosen, false);
            harness.run_steps(3);
            harness.get_by_label("Menu").click();
            harness.run_steps(3);
            harness
                .get_by_role_and_label(egui::accesskit::Role::MenuItem, "Save")
                .click();
            harness.run_steps(3);
            assert_eq!(harness.state().last_action, "Save activated");
            assert!(!egui::Popup::is_any_open(&harness.ctx));
            for format in ["Text document", "PDF document"] {
                harness.get_by_label("Menu").click();
                harness.run_steps(3);
                harness.get_by_label("Save as").click();
                harness.run_steps(3);
                harness.get_by_label(format).click();
                harness.run_steps(3);
                assert_eq!(harness.state().last_action, format!("{format} selected"));
                assert!(!egui::Popup::is_any_open(&harness.ctx), "{chosen}");
            }
        }
    }

    #[test]
    fn gallery_search_filters_typed_text_and_keeps_row_identity_and_selection() {
        use egui_kittest::kittest::{NodeT, Queryable};
        for chosen in LOOKS {
            let mut harness = interactive_gallery(chosen, true);
            harness.run_steps(3);
            let second = harness.get_by_label("Second row").accesskit_node().id();
            harness.get_by_label("Search items").click();
            harness.run_steps(3);
            harness.event(egui::Event::Text("  sEcOnD  ".into()));
            harness.run_steps(3);
            assert_eq!(harness.state().query, "  sEcOnD  ");
            assert!(harness.query_by_label("First row").is_none());
            assert!(harness.query_by_label("Third row").is_none());
            assert_eq!(
                harness.get_by_label("Second row").accesskit_node().id(),
                second
            );
            assert_eq!(harness.state().picked, 0);
            harness.get_by_label("Second row").click();
            harness.run_steps(3);
            assert_eq!(harness.state().picked, 1);
            harness.get_by_label("Clear search").click();
            harness.run_steps(3);
            assert!(harness.state().query.is_empty());
            assert!(harness
                .get_by_label("Search items")
                .accesskit_node()
                .is_focused());
            assert!(harness.query_by_label("First row").is_some());
            assert_eq!(
                harness.get_by_label("Second row").accesskit_node().id(),
                second
            );
            assert_eq!(harness.state().picked, 1);
        }
    }

    #[test]
    fn gallery_search_handles_unicode_empty_results_and_added_items() {
        use egui_kittest::kittest::Queryable;
        for chosen in LOOKS {
            let mut harness = interactive_gallery(chosen, true);
            harness.state_mut().added_items = vec!["Žlutý dokument".into(), "Invoice 2026".into()];
            harness.state_mut().picked = 4;
            harness.state_mut().query = "  ŽLUTÝ ".into();
            harness.run_steps(3);
            assert!(harness.query_by_label("Žlutý dokument").is_some());
            assert!(harness.query_by_label("Invoice 2026").is_none());
            assert_eq!(harness.state().picked, 4);
            harness.get_by_label("Žlutý dokument").click();
            harness.run_steps(3);
            assert_eq!(harness.state().picked, 3);
            harness.state_mut().query = "no such item".into();
            harness.run_steps(3);
            assert!(harness.query_by_label("No matching items").is_some());
            assert!(harness.query_by_label("Žlutý dokument").is_none());
            assert_eq!(harness.state().picked, 3);
            harness.state_mut().query = "   ".into();
            harness.run_steps(3);
            assert!(harness.query_by_label("No matching items").is_none());
            assert!(harness.query_by_label("First row").is_some());
            assert!(harness.query_by_label("Invoice 2026").is_some());
            assert_eq!(harness.state().picked, 3);
        }
    }

    #[test]
    fn adding_an_item_updates_active_search_results() {
        use egui_kittest::kittest::Queryable;
        for chosen in LOOKS {
            let mut harness = interactive_gallery(chosen, true);
            harness.state_mut().query = "Item".into();
            harness.run_steps(3);
            assert!(harness.query_by_label("No matching items").is_some());
            harness.get_by_label("Add item").click();
            harness.run_steps(3);
            assert_eq!(harness.state().query, "Item");
            assert_eq!(harness.state().picked, 3);
            assert!(harness.query_by_label("Item 4").is_some());
            assert!(harness.query_by_label("No matching items").is_none());
        }
    }

    #[test]
    fn gallery_sections_fit_phone_widths() {
        for touch_mode in [false, true] {
            for width in [288.0, 320.0, 360.0, 390.0, 768.0] {
                for chosen in LOOKS {
                    let ctx = egui::Context::default();
                    install_gallery_theme(&ctx, chosen);
                    let mut gallery = Gallery {
                        look: LOOKS.iter().position(|l| *l == chosen).unwrap(),
                        ..Default::default()
                    };
                    if touch_mode {
                        let pos = egui::pos2(1000.0, 1000.0);
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                events: [egui::TouchPhase::Start, egui::TouchPhase::End]
                                    .into_iter()
                                    .map(|phase| egui::Event::Touch {
                                        device_id: egui::TouchDeviceId(1),
                                        id: egui::TouchId(1),
                                        phase,
                                        pos,
                                        force: None,
                                    })
                                    .collect(),
                                ..Default::default()
                            },
                            |_| {},
                        );
                        output.textures_delta.clear();
                    }
                    for _ in 0..3 {
                        let mut output = ctx.run_ui(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, 640.0),
                                )),
                                ..Default::default()
                            },
                            |ui| {
                                look::ScrollArea::vertical().show(ui, |ui| {
                                    let available = ui.available_width();
                                    gallery.controls(ui);
                                    assert!(
                                        ui.min_rect().width() <= available + 1.0,
                                        "controls {chosen:?} at {width}: {}",
                                        ui.min_rect().width()
                                    );
                                    gallery.more(ui);
                                    assert!(
                                        ui.min_rect().width() <= available + 1.0,
                                        "{chosen:?} at {width}: content {} > {available}",
                                        ui.min_rect().width()
                                    );
                                });
                            },
                        );
                        output.textures_delta.clear();
                    }
                }
            }
        }
    }
    #[test]
    fn the_first_swipe_on_a_touch_screen_scrolls_the_phone_gallery() {
        use egui_kittest::kittest::Queryable;
        for chosen in LOOKS {
            // The harness also checks that every control in the phone layout has a name.
            let mut harness = egui_kittest::Harness::builder()
                .with_size(egui::vec2(390.0, 844.0))
                .with_context_setup(move |ctx| install_gallery_theme(ctx, chosen))
                .build_ui_state(
                    |ui, gallery: &mut Gallery| {
                        scroll_area("gallery-scroll", true).show(ui, |ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);
                            gallery.controls(ui);
                            ui.separator();
                            gallery.more(ui);
                        });
                    },
                    Gallery {
                        look: LOOKS.iter().position(|look| *look == chosen).unwrap(),
                        ..Default::default()
                    },
                );
            harness.run_steps(3);
            let before = harness.get_by_label("Button").rect().top();
            let x = 360.0;
            let touch = |phase, y: f32| egui::Event::Touch {
                device_id: egui::TouchDeviceId(1),
                id: egui::TouchId(1),
                phase,
                pos: egui::pos2(x, y),
                force: None,
            };
            let button = |y: f32, pressed| egui::Event::PointerButton {
                pos: egui::pos2(x, y),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            harness.input_mut().events.extend([
                touch(egui::TouchPhase::Start, 700.0),
                egui::Event::PointerMoved(egui::pos2(x, 700.0)),
                button(700.0, true),
            ]);
            harness.step();
            for step in 1..=10 {
                let y = 700.0 - 40.0 * step as f32;
                harness.input_mut().events.extend([
                    touch(egui::TouchPhase::Move, y),
                    egui::Event::PointerMoved(egui::pos2(x, y)),
                ]);
                harness.step();
            }
            harness.input_mut().events.extend([
                touch(egui::TouchPhase::End, 300.0),
                button(300.0, false),
                egui::Event::PointerGone,
            ]);
            harness.run_steps(3);
            let after = harness.get_by_label("Button").rect().top();
            assert!(
                before - after > 200.0,
                "{chosen}: the first swipe moved the content from {before} to {after}"
            );
        }
    }
    #[test]
    fn gallery_window_accessibility_name_follows_the_native_title() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        for (title, expected) in [
            (Some("Gallery window"), "Gallery window"),
            (Some("Renamed č window"), "Renamed č window"),
            (None, "egui_native_look gallery"),
        ] {
            let input = egui::RawInput {
                viewports: [(
                    egui::ViewportId::ROOT,
                    egui::ViewportInfo {
                        title: title.map(str::to_owned),
                        ..Default::default()
                    },
                )]
                .into_iter()
                .collect(),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| accessible_window_title(ui.ctx()));
            output.textures_delta.clear();
            let tree = output.platform_output.accesskit_update.unwrap();
            let root = tree
                .nodes
                .iter()
                .find(|(id, _)| *id == egui::accesskit_root_id().accesskit_id())
                .unwrap();
            assert_eq!(root.1.role(), egui::Role::Window);
            assert_eq!(root.1.label(), Some(expected));
        }
    }
}
