//! Sliders, lists, drop-downs, toasts, spinners and colour wells: input within one frame,
//! models left alone until used, and repaints only when something moves.
use egui::{Event, Key};
use egui_native_look as look;
use look::Look;

const LOOKS: [Look; 6] = [
    Look::Plain,
    Look::Mac,
    Look::Windows,
    Look::Gtk,
    Look::Ios,
    Look::Material,
];

fn context(chosen: Look) -> egui::Context {
    let ctx = egui::Context::default();
    look::install(&ctx, look::Theme::new(chosen));
    ctx.set_theme(egui::Theme::Light);
    ctx
}

fn run<R>(
    ctx: &egui::Context,
    time: Option<f64>,
    events: Vec<Event>,
    mut add: impl FnMut(&mut egui::Ui) -> R,
) -> (R, egui::FullOutput) {
    let mut result = None;
    let input = egui::RawInput {
        time,
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(340.0, 600.0),
        )),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| result = Some(add(ui)));
    output.textures_delta.clear();
    (result.unwrap(), output)
}

fn frame<R>(ctx: &egui::Context, events: Vec<Event>, add: impl FnMut(&mut egui::Ui) -> R) -> R {
    run(ctx, None, events, add).0
}

fn key_with(key: Key, modifiers: egui::Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}
fn key(k: Key) -> Event {
    key_with(k, egui::Modifiers::NONE)
}

fn click(at: egui::Pos2) -> Vec<Vec<Event>> {
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    vec![
        vec![Event::PointerMoved(at)],
        vec![press(true)],
        vec![press(false)],
    ]
}

fn popup_rect(ctx: &egui::Context) -> egui::Rect {
    ctx.memory(|m| {
        let layer = m
            .layer_ids()
            .filter(|l| l.order == egui::Order::Foreground)
            .last()
            .expect("open popup");
        m.area_rect(layer.id).unwrap()
    })
}

/// Every text shape, with the clip rectangle it is painted under.
fn texts(output: &egui::FullOutput) -> Vec<(String, egui::Rect, egui::Rect)> {
    fn walk(
        shape: &egui::Shape,
        clip: egui::Rect,
        out: &mut Vec<(String, egui::Rect, egui::Rect)>,
    ) {
        match shape {
            egui::Shape::Text(t) => out.push((
                t.galley.text().to_string(),
                egui::Rect::from_min_size(t.pos, t.galley.size()),
                clip,
            )),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in &output.shapes {
        walk(&s.shape, s.clip_rect, &mut out);
    }
    out
}

/// A toast asked for between frames after the app was idle must still be shown.
#[test]
fn toast_after_idle_is_shown() {
    let ctx = context(Look::Gtk);
    run(&ctx, Some(0.0), vec![], |ui| look::show_toasts(ui.ctx()));
    // The app sleeps for ten seconds; a worker thread finishes and reports.
    look::toast(&ctx, "Export finished");
    let (_, output) = run(&ctx, Some(10.0), vec![], |ui| look::show_toasts(ui.ctx()));
    let mut seen = texts(&output).iter().any(|t| t.0 == "Export finished");
    for t in [10.3, 11.0, 12.0] {
        let (_, output) = run(&ctx, Some(t), vec![], |ui| look::show_toasts(ui.ctx()));
        seen |= texts(&output).iter().any(|t| t.0 == "Export finished");
    }
    assert!(seen, "the toast never appeared");
}

/// A toast that stands still must not redraw the window continuously.
#[test]
fn still_toast_lets_the_app_sleep() {
    let ctx = context(Look::Gtk);
    run(&ctx, Some(0.0), vec![], |ui| look::show_toasts(ui.ctx()));
    look::toast(&ctx, "Saved");
    let mut last = None;
    for i in 1..10 {
        let (_, o) = run(&ctx, Some(0.2 * f64::from(i)), vec![], |ui| {
            look::show_toasts(ui.ctx())
        });
        last = Some(o.viewport_output[&egui::ViewportId::ROOT].repaint_delay);
    }
    assert!(last.unwrap() > std::time::Duration::ZERO, "{last:?}");
}

/// macOS's spokes step eight times a second, so frames between steps are identical.
#[test]
fn mac_spinner_repaints_only_when_it_steps() {
    let ctx = context(Look::Mac);
    let mut delay = None;
    for i in 0..10 {
        let (_, o) = run(&ctx, Some(1.0 + 0.001 * f64::from(i)), vec![], |ui| {
            ui.add(look::Spinner::new())
        });
        delay = Some(o.viewport_output[&egui::ViewportId::ROOT].repaint_delay);
    }
    assert!(delay.unwrap() > std::time::Duration::ZERO, "{delay:?}");
}

/// Edits clamping leaves the model alone until the user edits it.
#[test]
fn edits_clamping_with_a_value_field_keeps_the_model() {
    let mut failed = vec![];
    for chosen in LOOKS {
        let ctx = context(chosen);
        let mut value = 42.0_f64;
        let r = frame(&ctx, vec![], |ui| {
            ui.add(
                look::Slider::new(&mut value, 0.0..=10.0)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(true),
            )
        });
        if value != 42.0 || r.changed() {
            failed.push((chosen, value, r.changed()));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// Right must never lower the value of a stepped logarithmic slider.
#[test]
fn logarithmic_step_never_moves_backwards() {
    let ctx = context(Look::Windows);
    let mut value = 14.0_f64;
    let mut draw = |events| {
        let r = frame(&ctx, events, |ui| {
            ui.add(
                look::Slider::new(&mut value, 1.0..=1000.0)
                    .logarithmic(true)
                    .step_by(10.0),
            )
        });
        (r, value)
    };
    let (r, _) = draw(vec![]);
    ctx.memory_mut(|m| m.request_focus(r.id));
    draw(vec![]);
    let (_, after) = draw(vec![key(Key::ArrowRight)]);
    assert!(after > 14.0, "ArrowRight moved 14 to {after}");
}

/// Two arrow presses delivered in one frame are two steps.
#[test]
fn slider_counts_every_press_in_a_frame() {
    let mut failed = vec![];
    for chosen in LOOKS {
        let ctx = context(chosen);
        let mut value = 5_i32;
        let mut draw = |events| {
            let r = frame(&ctx, events, |ui| {
                ui.add(look::Slider::new(&mut value, 0..=10))
            });
            (r, value)
        };
        let (r, _) = draw(vec![]);
        ctx.memory_mut(|m| m.request_focus(r.id));
        draw(vec![]);
        let (_, after) = draw(vec![key(Key::ArrowRight), key(Key::ArrowRight)]);
        if after != 7 {
            failed.push((chosen, after));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// The dots under a stepped macOS slider are where the knob stops.
#[test]
fn mac_step_marks_sit_where_the_knob_stops() {
    let ctx = context(Look::Mac);
    let mut value = 0.0_f64;
    let (r, output) = run(&ctx, None, vec![], |ui| {
        ui.add(
            look::Slider::new(&mut value, 0.0..=10.0)
                .step_by(4.0)
                .width(200.0),
        )
    });
    let mut dots: Vec<f32> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(q) if q.rect.size() == egui::Vec2::splat(2.0) => {
                Some(q.rect.center().x)
            }
            _ => None,
        })
        .collect();
    dots.sort_by(f32::total_cmp);
    let (left, right) = (r.rect.left() + 10.0, r.rect.right() - 10.0);
    let want: Vec<f32> = [0.0, 0.4, 0.8, 1.0]
        .iter()
        .map(|t| egui::lerp(left..=right, *t))
        .collect();
    assert!(
        dots.len() == want.len() && dots.iter().zip(&want).all(|(a, b)| (a - b).abs() <= 1.5),
        "dots {dots:?}, stops {want:?}"
    );
}

/// A SetValue request lands on a step, as dragging and egui's slider do.
#[test]
fn accessible_set_value_lands_on_a_step() {
    let ctx = context(Look::Gtk);
    ctx.enable_accesskit();
    let mut value = 0.0_f64;
    let mut draw = |events| {
        let r = frame(&ctx, events, |ui| {
            ui.add(look::Slider::new(&mut value, 0.0..=10.0).step_by(1.0))
        });
        (r, value)
    };
    let (r, _) = draw(vec![]);
    let (_, after) = draw(vec![Event::AccessKitActionRequest(
        egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::SetValue,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: r.id.accesskit_id(),
            data: Some(egui::accesskit::ActionData::NumericValue(3.3)),
        },
    )]);
    assert_eq!(after, 3.0);
}

const LONG: &str = "A longer choice than the first";

fn clipped_row(ctx: &egui::Context, mut draw: impl FnMut(&mut egui::Ui)) -> Option<String> {
    for events in click(egui::pos2(20.0, 12.0)) {
        frame(ctx, events, &mut draw);
    }
    let mut out = None;
    for _ in 0..3 {
        out = Some(run(ctx, None, vec![], &mut draw).1);
    }
    let texts = texts(&out.unwrap());
    let Some(row) = texts.iter().find(|t| t.0 == LONG) else {
        return Some(format!("row not drawn whole: {texts:?}"));
    };
    let popup = popup_rect(ctx);
    (row.1.right() > row.2.right().min(popup.right()) + 0.5)
        .then(|| format!("text ends at {}, popup at {}", row.1.right(), popup.right()))
}

/// A dropdown narrower than its items must not cut them off in its list.
#[test]
fn narrow_dropdown_shows_its_items_whole() {
    let mut failed = vec![];
    for chosen in LOOKS {
        let ctx = context(chosen);
        let mut selected = 0;
        if let Some(why) = clipped_row(&ctx, |ui| {
            ui.add(look::Dropdown::new("d", &mut selected, &["A", LONG]).width(90.0));
        }) {
            failed.push((chosen, why));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// The same in a libadwaita boxed row, where no width was asked for at all.
#[test]
fn boxed_row_dropdown_shows_its_items_whole() {
    let ctx = context(Look::Gtk);
    let mut selected = 0;
    let mut at = egui::Pos2::ZERO;
    let mut draw = |ui: &mut egui::Ui| {
        look::Form::new("form").show(ui, |form| {
            form.row("Unit", |ui| {
                at = ui
                    .add(look::Dropdown::new("d", &mut selected, &["A", LONG]))
                    .rect
                    .center();
            });
        });
        at
    };
    let at = frame(&ctx, vec![], &mut draw);
    for events in click(at) {
        frame(&ctx, events, &mut draw);
    }
    let mut out = None;
    for _ in 0..3 {
        out = Some(run(&ctx, None, vec![], &mut draw).1);
    }
    let texts = texts(&out.unwrap());
    let row = texts.iter().find(|t| t.0 == LONG).expect("open list");
    let popup = popup_rect(&ctx);
    assert!(
        row.1.right() <= row.2.right().min(popup.right()) + 0.5,
        "text ends at {}, popup at {}",
        row.1.right(),
        popup.right()
    );
}

/// A closed dropdown with a fixed width need not lay out its items every frame.
#[test]
fn closed_dropdown_does_not_lay_out_its_items() {
    let ctx = context(Look::Gtk);
    let names: Vec<String> = (0..2000).map(|i| format!("Item {i}")).collect();
    let items: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut selected = 0;
    let mut time = std::time::Duration::ZERO;
    for _ in 0..20 {
        let start = std::time::Instant::now();
        frame(&ctx, vec![], |ui| {
            ui.add(look::Dropdown::new("d", &mut selected, &items).width(120.0))
        });
        time = start.elapsed();
    }
    let galleys = ctx.fonts(|f| f.num_galleys_in_cache());
    assert!(galleys < 50, "{galleys} galleys, last frame {time:?}");
}

/// Scrolling a long macOS pop-up menu scrolls its rows; the menu itself stays put.
#[test]
fn mac_popup_menu_stays_put_while_it_scrolls() {
    let ctx = context(Look::Mac);
    let mut value = 3;
    let mut at = egui::Pos2::ZERO;
    let mut draw = |ui: &mut egui::Ui| {
        ui.add_space(300.0);
        at = look::PopupButton::new("p", "Item")
            .show(ui, |ui| {
                for i in 0..60 {
                    look::menu_value(ui, &mut value, i, format!("Item {i}"));
                }
            })
            .response
            .rect
            .center();
        at
    };
    let at = frame(&ctx, vec![], &mut draw);
    for events in click(at) {
        frame(&ctx, events, &mut draw);
    }
    for _ in 0..5 {
        frame(&ctx, vec![], &mut draw);
    }
    let before = popup_rect(&ctx);
    let row_top = |out: &egui::FullOutput| {
        texts(out)
            .iter()
            .find(|t| t.0 == "Item 5")
            .map(|t| t.1.top())
    };
    let row_before = row_top(&run(&ctx, None, vec![], &mut draw).1);
    let mut tops = vec![];
    let over = before.center();
    frame(&ctx, vec![Event::PointerMoved(over)], &mut draw);
    for _ in 0..12 {
        frame(
            &ctx,
            vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -12.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            }],
            &mut draw,
        );
        tops.push(popup_rect(&ctx).top());
    }
    assert!(
        tops.iter().all(|t| (t - before.top()).abs() < 1.0),
        "menu top {} moved to {tops:?}",
        before.top()
    );
    let row_after = row_top(&run(&ctx, None, vec![], &mut draw).1);
    assert_ne!(
        row_before, row_after,
        "the rows did not scroll, so this proves nothing"
    );
}

/// Disabling focused tabs stops their keyboard.
#[test]
fn disabled_tabs_ignore_the_keyboard() {
    let mut failed = vec![];
    for chosen in LOOKS {
        let ctx = context(chosen);
        let mut selected = 0;
        frame(&ctx, vec![], |ui| {
            ui.add(look::Tabs::new("t", &mut selected, &["A", "B", "C"]))
        });
        frame(&ctx, vec![key(Key::Tab)], |ui| {
            ui.add(look::Tabs::new("t", &mut selected, &["A", "B", "C"]))
        });
        frame(&ctx, vec![], |ui| {
            ui.add(look::Tabs::new("t", &mut selected, &["A", "B", "C"]))
        });
        assert!(ctx.memory(|m| m.focused()).is_some(), "{chosen}");
        frame(&ctx, vec![key(Key::ArrowRight)], |ui| {
            ui.add_enabled(false, look::Tabs::new("t", &mut selected, &["A", "B", "C"]))
        });
        if selected != 0 {
            failed.push(chosen);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// Merely opening a colour well must not change the colour.
#[test]
fn opening_a_colour_well_keeps_the_colour() {
    for (color, alpha) in [
        (egui::Color32::from_rgb(12, 130, 77), false),
        (egui::Color32::from_rgb(201, 3, 254), true),
        (
            egui::Color32::from_rgba_unmultiplied(200, 100, 50, 128),
            true,
        ),
        (
            egui::Color32::from_rgba_unmultiplied(200, 100, 50, 128),
            false,
        ),
    ] {
        let ctx = context(Look::Gtk);
        let mut now = color;
        let mut changed = false;
        let mut events = click(egui::pos2(20.0, 12.0));
        events.extend(vec![vec![]; 3]);
        for e in events {
            changed |= frame(&ctx, e, |ui| {
                ui.add(look::ColorWell::new(&mut now).alpha(alpha))
            })
            .changed();
        }
        assert!(egui::Popup::is_any_open(&ctx));
        assert!(
            now == color && !changed,
            "alpha {alpha}: {color:?} became {now:?}, changed {changed}"
        );
    }
}

/// Widgets that fill the available width stay finite in a horizontal scroll area.
#[test]
fn available_width_controls_survive_a_horizontal_scroll_area() {
    let mut failed = vec![];
    for chosen in LOOKS {
        for which in 0..3 {
            let result = std::panic::catch_unwind(|| {
                let ctx = context(chosen);
                let mut rect = egui::Rect::NAN;
                for _ in 0..2 {
                    rect = frame(&ctx, vec![], |ui| {
                        look::ScrollArea::horizontal()
                            .show(ui, |ui| {
                                let mut n = 0;
                                match which {
                                    0 => ui.add(look::ProgressBar::new(0.5)).rect,
                                    1 => {
                                        ui.add(look::Segmented::new("s", &mut n, &["A", "B"])).rect
                                    }
                                    _ => {
                                        look::ListBox::new("l", &mut n)
                                            .show(ui, |l| l.item(0, "A"))
                                            .inner
                                            .rect
                                    }
                                }
                            })
                            .inner
                    });
                }
                rect
            });
            let name = ["ProgressBar", "Segmented", "ListBox"][which];
            match result {
                Ok(r) if r.is_finite() => {}
                Ok(r) => failed.push(format!("{chosen} {name}: {r:?}")),
                Err(_) => failed.push(format!("{chosen} {name}: panic")),
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

/// Two Down presses in one frame move a list by two.
#[test]
fn list_counts_every_press_in_a_frame() {
    let ctx = context(Look::Gtk);
    let mut selected = 0;
    let mut draw = |events| {
        let id = frame(&ctx, events, |ui| {
            look::ListBox::new("l", &mut selected)
                .show(ui, |l| {
                    for i in 0..6 {
                        l.item(i, format!("{i}"));
                    }
                })
                .response
                .id
        });
        (id, selected)
    };
    let (id, _) = draw(vec![]);
    ctx.memory_mut(|m| m.request_focus(id));
    draw(vec![]);
    let (_, after) = draw(vec![key(Key::ArrowDown), key(Key::ArrowDown)]);
    assert_eq!(after, 2);
}

/// End then Up in one frame is the last but one, not the last.
#[test]
fn list_applies_keys_in_the_order_they_came() {
    let ctx = context(Look::Gtk);
    let mut selected = 0;
    let mut draw = |events| {
        let id = frame(&ctx, events, |ui| {
            look::ListBox::new("l", &mut selected)
                .show(ui, |l| {
                    for i in 0..6 {
                        l.item(i, format!("{i}"));
                    }
                })
                .response
                .id
        });
        (id, selected)
    };
    let (id, _) = draw(vec![]);
    ctx.memory_mut(|m| m.request_focus(id));
    draw(vec![]);
    let (_, after) = draw(vec![key(Key::End), key(Key::ArrowUp)]);
    assert_eq!(after, 4);
}

/// The GTK scroll area's own wheel setting must not reach the contents' style.
#[test]
fn gtk_scroll_area_leaves_the_contents_style_alone() {
    let ctx = context(Look::Gtk);
    frame(&ctx, vec![], |ui| {
        ui.style_mut().always_scroll_the_only_direction = true;
        let inner = look::ScrollArea::vertical()
            .show(ui, |ui| ui.style().always_scroll_the_only_direction)
            .inner;
        assert!(inner);
    });
}

/// A space typed while searching belongs to the search.
#[test]
fn dropdown_search_accepts_a_space() {
    let ctx = context(Look::Gtk);
    let mut selected = 0;
    let mut draw = |events| {
        frame(&ctx, events, |ui| {
            ui.add(look::Dropdown::new(
                "d",
                &mut selected,
                &["Berlin", "New Orleans", "New York"],
            ))
        });
        selected
    };
    draw(vec![]);
    draw(vec![key(Key::Tab)]);
    draw(vec![key(Key::Enter)]);
    draw(vec![]);
    for t in ["n", "e", "w"] {
        draw(vec![Event::Text(t.into())]);
    }
    let after = draw(vec![key(Key::Space), Event::Text(" ".into())]);
    assert_eq!(after, 0, "the space chose a row in the middle of typing");
}

/// Two Down presses in one frame move a dropdown's highlight by two, as do two in Tabs.
#[test]
fn dropdown_and_tabs_count_every_press_in_a_frame() {
    let ctx = context(Look::Windows);
    let mut selected = 0;
    let mut draw = |events| {
        frame(&ctx, events, |ui| {
            ui.add(look::Dropdown::new(
                "d",
                &mut selected,
                &["A", "B", "C", "D"],
            ))
        });
        selected
    };
    draw(vec![]);
    draw(vec![key(Key::Tab)]);
    draw(vec![key(Key::Enter)]);
    draw(vec![]);
    draw(vec![key(Key::ArrowDown), key(Key::ArrowDown)]);
    draw(vec![]);
    let dropdown = draw(vec![key(Key::Enter)]);

    let ctx = context(Look::Windows);
    let mut selected = 0;
    let mut draw = |events| {
        frame(&ctx, events, |ui| {
            ui.add(look::Tabs::new("t", &mut selected, &["A", "B", "C", "D"]))
        });
        selected
    };
    draw(vec![]);
    draw(vec![key(Key::Tab)]);
    draw(vec![]);
    let tabs = draw(vec![key(Key::ArrowRight), key(Key::ArrowRight)]);
    assert_eq!((dropdown, tabs), (2, 2));
}

/// The same promise of Edits for an integer too wide for f64.
#[test]
fn edits_clamping_keeps_a_wide_integer() {
    let mut failed = vec![];
    for chosen in LOOKS {
        let ctx = context(chosen);
        let mut value = -5_i64;
        frame(&ctx, vec![], |ui| {
            ui.add(
                look::Slider::new(&mut value, 0..=1_i64 << 60)
                    .clamping(egui::SliderClamping::Edits)
                    .show_value(true),
            )
        });
        if value != -5 {
            failed.push((chosen, value));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// After two weeks of uptime the arc still moves on every frame.
#[test]
fn spinner_stays_smooth_after_a_long_uptime() {
    let ctx = context(Look::Gtk);
    let arc = |time| {
        let (_, o) = run(&ctx, Some(time), vec![], |ui| ui.add(look::Spinner::new()));
        o.shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Path(p) => Some(p.points.clone()),
                _ => None,
            })
            .expect("arc")
    };
    let start = 14.0 * 86_400.0;
    let mut same = 0;
    let mut last = arc(start);
    for i in 1..=60 {
        let now = arc(start + f64::from(i) / 60.0);
        same += u32::from(now == last);
        last = now;
    }
    assert_eq!(same, 0, "{same} of 60 frames did not move");
}
