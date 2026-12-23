//! Fields, forms, dialogs and title bars: values and selections survive focus changes, and
//! the keyboard reaches what it should.
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect};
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

fn context(l: Look) -> egui::Context {
    let ctx = egui::Context::default();
    look::install(&ctx, look::Theme::new(l));
    ctx.set_theme(egui::Theme::Light);
    ctx.enable_accesskit();
    ctx
}
fn run_full(
    ctx: &egui::Context,
    size: egui::Vec2,
    focused: bool,
    events: Vec<Event>,
    mut add: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            focused,
            ..Default::default()
        },
        |ui| add(ui),
    );
    out.textures_delta.clear();
    out
}
fn run(
    ctx: &egui::Context,
    events: Vec<Event>,
    add: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    run_full(ctx, egui::vec2(400.0, 700.0), true, events, add)
}
fn key(key: Key) -> Vec<Event> {
    vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]
}
fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ]
}
fn focus(ctx: &egui::Context) -> Option<egui::Id> {
    ctx.memory(|m| m.focused())
}
fn node_centre(out: &egui::FullOutput, label: &str) -> Pos2 {
    let nodes = &out.platform_output.accesskit_update.as_ref().unwrap().nodes;
    let b = nodes
        .iter()
        .find(|(_, n)| n.label() == Some(label))
        .and_then(|(_, n)| n.bounds())
        .unwrap_or_else(|| panic!("no {label}"));
    egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
}
fn galleys(out: &egui::FullOutput) -> Vec<std::sync::Arc<egui::Galley>> {
    fn walk(s: &egui::Shape, out: &mut Vec<std::sync::Arc<egui::Galley>>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut v = vec![];
    out.shapes.iter().for_each(|s| walk(&s.shape, &mut v));
    v
}

fn visit_number(l: Look, start: f64, decimals: Option<usize>, press: Option<Key>) -> f64 {
    let ctx = context(l);
    let mut v = start;
    let mut id = None;
    let mut frame = |events: Vec<Event>| {
        run(&ctx, events, |ui| {
            let mut f = look::NumberField::new(&mut v).steppers(false);
            if let Some(d) = decimals {
                f = f.max_decimals(d);
            }
            id = Some(ui.add(f).id);
        });
        id.unwrap()
    };
    let id = frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(id));
    frame(vec![]);
    if let Some(k) = press {
        frame(key(k));
    }
    ctx.memory_mut(|m| m.surrender_focus(id));
    frame(vec![]);
    frame(vec![]);
    v
}
#[test]
fn focus_visit_keeps_value_gtk() {
    assert_eq!(
        visit_number(Look::Gtk, 1234567.891, None, None),
        1234567.891
    );
}
#[test]
fn focus_visit_keeps_value_gtk_decimals() {
    assert_eq!(visit_number(Look::Gtk, 1.23456, Some(2), None), 1.23456);
}
#[test]
fn arrow_steps_from_value_gtk() {
    assert_eq!(
        visit_number(Look::Gtk, 0.123456789012, None, Some(Key::ArrowUp)),
        1.123456789012
    );
}

fn menu_command(select_all: bool, range: (usize, usize), label: &str, event: Event) -> String {
    let ctx = context(Look::Windows);
    let mut text = "hello world".to_owned();
    let mut id = None;
    let mut rect = Rect::NOTHING;
    let mut frame = |events: Vec<Event>| {
        let out = run(&ctx, events, |ui| {
            let r = ui.add(
                look::TextField::new(&mut text)
                    .id_salt("f")
                    .select_all_on_focus(select_all),
            );
            id = Some(r.id);
            rect = r.rect;
        });
        (out, id.unwrap(), rect, text.clone())
    };
    let (_, id, rect, _) = frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(id));
    frame(vec![]);
    frame(vec![]);
    let mut s = egui::TextEdit::load_state(&ctx, id).unwrap();
    s.cursor.set_char_range(Some(egui::text::CCursorRange::two(
        egui::text::CCursor::new(range.0),
        egui::text::CCursor::new(range.1),
    )));
    s.store(&ctx, id);
    // Past the end of the text, so an empty selection keeps its caret at the end.
    let at = egui::pos2(rect.left() + 200.0, rect.center().y);
    frame(button(at, PointerButton::Secondary, true));
    frame(button(at, PointerButton::Secondary, false));
    frame(vec![]);
    let (out, ..) = frame(vec![]);
    let item = node_centre(&out, label);
    frame(vec![Event::PointerMoved(item)]);
    frame(button(item, PointerButton::Primary, true));
    let (out, ..) = frame(button(item, PointerButton::Primary, false));
    let asked = out
        .viewport_output
        .values()
        .flat_map(|v| &v.commands)
        .any(|c| {
            matches!(
                c,
                egui::ViewportCommand::RequestCut | egui::ViewportCommand::RequestPaste
            )
        });
    assert!(asked, "the menu sent no command");
    frame(vec![event]);
    frame(vec![]).3
}
#[test]
fn control_menu_without_select_all() {
    assert_eq!(menu_command(false, (0, 5), "Cut", Event::Cut), " world");
    assert_eq!(
        menu_command(false, (11, 11), "Paste", Event::Paste("!".into())),
        "hello world!"
    );
}
#[test]
fn menu_cut_keeps_selection_with_select_all() {
    assert_eq!(menu_command(true, (0, 5), "Cut", Event::Cut), " world");
}
#[test]
fn menu_paste_keeps_caret_with_select_all() {
    assert_eq!(
        menu_command(true, (11, 11), "Paste", Event::Paste("!".into())),
        "hello world!"
    );
}

fn escapes_to_close(l: Look, wide: bool) -> Option<usize> {
    let ctx = context(l);
    let mut open = true;
    let (mut a, mut b) = (5u64, 5.0f64);
    let mut id = None;
    let mut frame = |events: Vec<Event>| {
        run(&ctx, events, |ui| {
            look::Dialog::new("d", "D").show(
                ui.ctx(),
                &mut open,
                |ui| {
                    id = Some(if wide {
                        ui.add(look::NumberField::new(&mut a)).id
                    } else {
                        ui.add(look::NumberField::new(&mut b)).id
                    });
                },
                |_| {},
            );
        });
        (open, id.unwrap())
    };
    frame(vec![]);
    let (_, id) = frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(id));
    frame(vec![]);
    frame(vec![]);
    for n in 1..=5 {
        if !frame(key(Key::Escape)).0 {
            return Some(n);
        }
        frame(vec![]);
    }
    None
}
#[test]
fn escape_leaves_wide_integer_field_and_dialog() {
    let bad: Vec<_> = LOOKS
        .into_iter()
        .filter(|l| escapes_to_close(*l, true).is_none())
        .map(|l| l.label())
        .collect();
    assert!(bad.is_empty(), "five Escapes do not close: {bad:?}");
}
#[test]
fn first_escape_belongs_to_number_editor() {
    let bad: Vec<_> = LOOKS
        .into_iter()
        .filter(|l| *l != Look::Gtk && escapes_to_close(*l, false) == Some(1))
        .map(|l| l.label())
        .collect();
    assert!(bad.is_empty(), "closed while editing: {bad:?}");
}

fn bar(ui: &mut egui::Ui) -> Option<look::WindowAction> {
    look::TitleBar::new("Editor")
        .window_buttons(true, true)
        .show(ui, Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 47.0)))
}
#[test]
fn title_bar_drag_area_is_not_a_tab_stop() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        let f = |e| {
            run(&ctx, e, |ui| {
                bar(ui);
            })
        };
        f(vec![]);
        f(key(Key::Tab));
        f(vec![]);
        if focus(&ctx)
            .and_then(|id| ctx.read_response(id))
            .is_some_and(|r| r.rect.width() > 399.0)
        {
            bad.push(l.label());
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
#[test]
fn focused_window_buttons_show_it() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        let mut action = None;
        let mut f = |e| {
            let o = run(&ctx, e, |ui| action = bar(ui).or(action));
            (o, action)
        };
        f(vec![]);
        let plain = format!("{:?}", f(vec![]).0.shapes);
        f(key(Key::Tab));
        f(key(Key::Tab));
        f(vec![]);
        let shown = format!("{:?}", f(vec![]).0.shapes);
        let (_, action) = f(key(Key::Space));
        if action.is_some() && plain == shown {
            bad.push((l.label(), action));
        }
    }
    assert!(bad.is_empty(), "invisible focus, Space acts: {bad:?}");
}

#[test]
fn mac_list_stays_emphasized_while_window_moves() {
    let ctx = context(Look::Mac);
    let mut id = None;
    let mut start = false;
    let mut active = false;
    let mut f = |focused, s: bool| {
        start = s;
        let mut text = egui::Color32::TRANSPARENT;
        run_full(&ctx, egui::vec2(400.0, 300.0), focused, vec![], |ui| {
            if start {
                look::start_window_move(ui.ctx());
            }
            id = Some(ui.add(look::ListRow::new(true)).id);
            text = look::picked_text(ui);
            active = look::colors(ui.ctx()).active;
        });
        (id.unwrap(), text, active)
    };
    let (id, ..) = f(true, false);
    ctx.memory_mut(|m| m.request_focus(id));
    f(true, false);
    let before = f(true, true).1;
    let (_, during, active) = f(false, false);
    assert!(active, "control: the palette is active");
    assert_eq!(before, during, "the selection went grey during the move");
}

#[test]
fn form_settles() {
    let mut bad = vec![];
    for l in [Look::Plain, Look::Mac, Look::Windows, Look::Material] {
        let ctx = context(l);
        let mut passes = 0;
        for _ in 0..6 {
            let o = run(&ctx, vec![], |ui| {
                ui.set_max_width(200.0);
                look::Form::new("f").show(ui, |form| {
                    form.row("A", |ui| ui.add(look::Button::new("wide").width(300.0)));
                    form.row("A rather long label that is cut", |ui| {
                        ui.add(look::Button::new("B"))
                    });
                });
            });
            passes = o.platform_output.num_completed_passes;
        }
        if passes != 1 {
            bad.push((l.label(), passes));
        }
    }
    assert!(bad.is_empty(), "passes in frame 6: {bad:?}");
}
#[test]
fn boxed_label_beside_filling_field_is_whole() {
    let mut bad = vec![];
    for l in [Look::Gtk, Look::Ios] {
        for w in 300..380 {
            for label in ["Name", "Address", "E-mail"] {
                let ctx = context(l);
                let mut t = String::new();
                let mut o = None;
                for _ in 0..4 {
                    o = Some(run(&ctx, vec![], |ui| {
                        ui.set_max_width(w as f32 + 0.3);
                        look::Form::new("f").show(ui, |form| {
                            form.row(label, |ui| ui.add(look::TextField::new(&mut t)))
                        });
                    }));
                }
                if galleys(&o.unwrap()).iter().any(|g| g.elided) {
                    bad.push((l.label(), w, label));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} cut, first {:?}", bad.len(), bad[0]);
}

fn dialog_rects(ctx: &egui::Context, labels: &[&str], frames: usize) -> (Vec<Rect>, bool) {
    let mut rects = vec![];
    let mut cut = false;
    let mut open = true;
    for _ in 0..frames {
        let o = run(ctx, vec![], |ui| {
            rects.clear();
            look::Dialog::new("d", "D").size([320.0, 80.0]).show(
                ui.ctx(),
                &mut open,
                |ui| {
                    ui.label("x");
                },
                |ui| {
                    for l in labels {
                        rects.push(ui.add(look::Button::new(*l)).rect);
                    }
                },
            );
        });
        cut = galleys(&o).iter().any(|g| g.elided);
    }
    (rects, cut)
}
#[test]
fn stacked_shared_actions_are_not_cut() {
    let mut bad = vec![];
    for l in LOOKS {
        let (r, cut) = dialog_rects(
            &context(l),
            &["Save changes to the document", "Discard unsaved changes"],
            4,
        );
        if cut {
            bad.push((l.label(), r[0].width()));
        }
    }
    assert!(bad.is_empty(), "stacked but cut: {bad:?}");
}
#[test]
fn actions_unstack_when_labels_shorten() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        dialog_rects(
            &ctx,
            &["Save changes to the document", "Discard unsaved changes"],
            4,
        );
        let (r, _) = dialog_rects(&ctx, &["OK", "Cancel"], 4);
        if (r[0].center().y - r[1].center().y).abs() > 1.0 {
            bad.push(l.label());
        }
    }
    assert!(bad.is_empty(), "still stacked: {bad:?}");
}
#[test]
fn three_short_actions_share_the_row() {
    let mut bad = vec![];
    for l in LOOKS {
        let (r, _) = dialog_rects(&context(l), &["A", "B", "C"], 4);
        if (r[0].center().y - r[2].center().y).abs() > 1.0 {
            bad.push(l.label());
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn radio_group_with_disabled_choice_is_reachable() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        let mut v = 0;
        let mut f = |e| {
            run(&ctx, e, |ui| {
                look::RadioGroup::new("g", &mut v).show(ui, |g| {
                    g.option_enabled(false, 0, "a");
                    g.option(1, "b");
                    g.option(2, "c");
                });
            })
        };
        f(vec![]);
        f(vec![]);
        f(key(Key::Tab));
        f(vec![]);
        if focus(&ctx).is_none() {
            bad.push(l.label());
        }
    }
    assert!(bad.is_empty(), "no Tab stop: {bad:?}");
}

fn dialog_with_inner(nested: bool) -> (bool, bool) {
    let ctx = context(Look::Windows);
    let mut open = true;
    let mut t = String::new();
    let mut clicked = false;
    let mut id = None;
    let mut f = |e| {
        run(&ctx, e, |ui| {
            look::Dialog::new("d", "D").show(
                ui.ctx(),
                &mut open,
                |ui| {
                    if nested {
                        look::window_actions(
                            ui,
                            |ui| id = Some(ui.add(look::TextField::new(&mut t)).id),
                            |_| {},
                        );
                    } else {
                        id = Some(ui.add(look::TextField::new(&mut t)).id);
                    }
                },
                |ui| {
                    clicked |= ui.add(look::Button::new("OK").default_action()).clicked();
                },
            );
        });
        (id.unwrap(), clicked)
    };
    for _ in 0..3 {
        f(vec![]);
    }
    let id = f(vec![]).0;
    let focused = focus(&ctx) == Some(id);
    ctx.memory_mut(|m| m.request_focus(id));
    f(vec![]);
    (focused, f(key(Key::Enter)).1)
}
#[test]
fn window_actions_inside_dialog_keep_its_keyboard() {
    assert_eq!(dialog_with_inner(false), (true, true), "control");
    assert_eq!(dialog_with_inner(true), (true, true), "(focus, Enter)");
}

fn nested_dialog_button(l: Look, inside_actions: bool) -> f32 {
    let ctx = context(l);
    let (mut open, mut inner_open) = (true, true);
    let mut h = 0.0;
    for _ in 0..4 {
        run(&ctx, vec![], |ui| {
            let c = ui.ctx().clone();
            let mut inner = || {
                look::Dialog::new("inner", "I").show(
                    &c,
                    &mut inner_open,
                    |ui| h = ui.add(look::Button::new("Choose")).rect.height(),
                    |_| {},
                )
            };
            look::Dialog::new("outer", "O").show(
                &c,
                &mut open,
                |_| {},
                |ui| {
                    ui.add(look::Button::new("Delete"));
                    if inside_actions {
                        inner();
                    }
                },
            );
            if !inside_actions {
                inner();
            }
        });
    }
    h
}
#[test]
fn body_button_of_dialog_opened_from_actions_is_ordinary() {
    for l in [Look::Gtk, Look::Ios] {
        assert_eq!(
            nested_dialog_button(l, true),
            nested_dialog_button(l, false),
            "{}",
            l.label()
        );
    }
}
#[test]
fn form_row_label_does_not_name_fields_of_a_dialog() {
    let ctx = context(Look::Gtk);
    let mut open = true;
    let mut t = String::new();
    let mut id = None;
    let mut o = None;
    for _ in 0..3 {
        o = Some(run(&ctx, vec![], |ui| {
            look::Form::new("f").show(ui, |form| {
                form.row("Server", |ui| {
                    ui.add(look::Button::new("Edit"));
                    look::Dialog::new("d", "D").show(
                        ui.ctx(),
                        &mut open,
                        |ui| id = Some(ui.add(look::TextField::new(&mut t)).id),
                        |_| {},
                    );
                })
            });
        }));
    }
    let o = o.unwrap();
    let nodes = &o.platform_output.accesskit_update.as_ref().unwrap().nodes;
    let n = nodes
        .iter()
        .find(|(i, _)| *i == id.unwrap().accesskit_id())
        .unwrap();
    assert_eq!(n.1.label(), None);
}

#[test]
fn touch_text_field_is_one_tab_stop() {
    let ctx = context(Look::Ios);
    let (mut a, mut b) = (String::new(), String::new());
    let mut ids = vec![];
    let mut f = |e| {
        run(&ctx, e, |ui| {
            ids = vec![
                ui.add(look::TextField::new(&mut a).id_salt("a")).id,
                ui.add(look::TextField::new(&mut b).id_salt("b")).id,
            ];
        });
        ids.clone()
    };
    let touch = |phase| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(0),
        phase,
        pos: egui::pos2(200.0, 600.0),
        force: None,
    };
    f(vec![touch(egui::TouchPhase::Start)]);
    f(vec![touch(egui::TouchPhase::End)]);
    f(vec![]);
    let ids = f(vec![]);
    ctx.memory_mut(|m| m.request_focus(ids[0]));
    f(vec![]);
    f(key(Key::Tab));
    f(vec![]);
    assert_eq!(focus(&ctx), Some(ids[1]), "Tab stopped between the fields");
}

#[test]
fn focused_clear_button_shows_it() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        let mut t = "abc".to_owned();
        let mut id = None;
        let mut f = |e| {
            let o = run(&ctx, e, |ui| {
                id = Some(
                    ui.add(look::TextField::new(&mut t).id_salt("s").search())
                        .id,
                )
            });
            (format!("{:?}", o.shapes), id.unwrap())
        };
        f(vec![]);
        let (plain, id) = f(vec![]);
        ctx.memory_mut(|m| m.request_focus(id.with("clear")));
        f(vec![]);
        let (shown, _) = f(vec![]);
        if focus(&ctx) == Some(id.with("clear")) && plain == shown {
            bad.push(l.label());
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn integer_stays_inside_fractional_range() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        let mut v = 9u8;
        run(&ctx, vec![], |ui| {
            ui.add(look::NumberField::new(&mut v).range(0.0..=2.5));
        });
        if f64::from(v) > 2.5 {
            bad.push((l.label(), v));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn gtk_number_accepts_accessible_text_value() {
    let set = |wide: bool| {
        let ctx = context(Look::Gtk);
        let (mut a, mut b) = (1.0f64, 1u64);
        let mut id = None;
        let mut f = |e| {
            run(&ctx, e, |ui| {
                id = Some(if wide {
                    ui.add(look::NumberField::new(&mut b)).id
                } else {
                    ui.add(look::NumberField::new(&mut a)).id
                })
            });
            id.unwrap()
        };
        let id = f(vec![]);
        f(vec![Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::SetValue,
                target_tree: egui::accesskit::TreeId::ROOT,
                target_node: id.accesskit_id(),
                data: Some(egui::accesskit::ActionData::Value("7".into())),
            },
        )]);
        if wide {
            b as f64
        } else {
            a
        }
    };
    assert_eq!(set(true), 7.0, "control: wide integers take text");
    assert_eq!(set(false), 7.0);
}

#[test]
fn clear_during_composition_is_safe() {
    for l in LOOKS {
        let ctx = context(l);
        let mut t = "abc".to_owned();
        let mut id = None;
        let mut f = |e| {
            run(&ctx, e, |ui| {
                id = Some(
                    ui.add(look::TextField::new(&mut t).id_salt("s").search())
                        .id,
                )
            });
            (id.unwrap(), t.clone())
        };
        let (id, _) = f(vec![]);
        ctx.memory_mut(|m| m.request_focus(id));
        f(vec![]);
        f(vec![Event::Ime(egui::ImeEvent::Preedit {
            text: "かな".into(),
            active_range_chars: None,
        })]);
        let at = ctx.read_response(id.with("clear")).unwrap().rect.center();
        f(button(at, PointerButton::Primary, true));
        f(button(at, PointerButton::Primary, false));
        f(vec![]);
        let (_, t) = f(vec![Event::Ime(egui::ImeEvent::Commit("仮名".into()))]);
        assert!(t == "仮名" || t.is_empty(), "{} {t:?}", l.label());
    }
}

#[test]
fn integer_stays_above_fractional_lower_bound() {
    let mut bad = vec![];
    for l in LOOKS {
        let ctx = context(l);
        let mut v = 0u8;
        run(&ctx, vec![], |ui| {
            ui.add(look::NumberField::new(&mut v).range(1.5..=5.0));
        });
        if f64::from(v) < 1.5 {
            bad.push((l.label(), v));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
#[test]
fn shared_actions_keep_one_row_at_any_width() {
    let mut bad = vec![];
    for l in [Look::Windows, Look::Ios] {
        for n in 2..=4 {
            for w in 280..360 {
                let ctx = context(l);
                let mut open = true;
                let mut r: Vec<Rect> = vec![];
                for _ in 0..3 {
                    run(&ctx, vec![], |ui| {
                        r.clear();
                        look::Dialog::new("d", "D").size([w as f32, 80.0]).show(
                            ui.ctx(),
                            &mut open,
                            |_| {},
                            |ui| {
                                for _ in 0..n {
                                    r.push(ui.add(look::Button::new("A")).rect);
                                }
                            },
                        );
                    });
                }
                if (r[0].center().y - r[n - 1].center().y).abs() > 1.0 {
                    bad.push((l.label(), n, w));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} of 480 stacked, {:?}",
        bad.len(),
        &bad[..bad.len().min(12)]
    );
}
#[test]
fn mac_tool_window_close_shows_focus() {
    let ctx = context(Look::Mac);
    let mut open = true;
    let mut f = |e| {
        let o = run(&ctx, e, |ui| {
            look::ToolWindow::new("t", "T").show(ui.ctx(), &mut open, |_| {});
        });
        (format!("{:?}", o.shapes), open)
    };
    // Let the window finish fading in.
    for _ in 0..60 {
        f(vec![]);
    }
    let plain = f(vec![]).0;
    assert!(plain == f(vec![]).0, "control: settled");
    f(key(Key::Tab));
    for _ in 0..60 {
        f(vec![]);
    }
    let shown = f(vec![]).0;
    assert!(focus(&ctx).is_some(), "control: focusable");
    assert!(plain != shown, "focus is invisible");
}
