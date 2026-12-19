use super::*;
const EDGE: Color32 = Color32::from_rgb(40, 40, 44);
const BRAND: Color32 = Color32::from_rgb(94, 106, 210);
fn title(label: &str, size: f32) -> RichText {
    RichText::new(label)
        .font(FontId::new(size, FontFamily::Name("Title".into())))
        .color(WHITE)
}
fn muted(u: &mut Ui, t: impl Into<String>) {
    u.label(RichText::new(t).size(13.).color(MUTED));
}
fn block(u: &mut Ui, name: &str, f: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke((1., EDGE))
        .corner_radius(12.)
        .inner_margin(18)
        .show(u, |u| {
            u.set_width(u.available_width());
            u.horizontal(|u| {
                let (r, _) = u.allocate_exact_size(vec2(18., 18.), Sense::hover());
                let p = u.painter();
                let c = r.center();
                let pen = Stroke::new(1.6, INDIGO);
                match name {
                    "Display & mouse" => {
                        p.rect_stroke(r.shrink2(vec2(1., 3.)), 2., pen, StrokeKind::Inside);
                        p.line_segment([c + vec2(-4., 8.), c + vec2(4., 8.)], pen);
                    }
                    "Motion" => {
                        for i in 0..3 {
                            let x = r.left() + 3. + 6. * i as f32;
                            p.line_segment([pos2(x, r.top() + 2.), pos2(x, r.bottom() - 2.)], pen);
                            p.circle_filled(pos2(x, c.y + [2., -3., 1.][i]), 2.4, INDIGO);
                        }
                    }
                    "Oblivion.json" => {
                        p.text(
                            c,
                            Align2::CENTER_CENTER,
                            "{}",
                            FontId::monospace(16.),
                            INDIGO,
                        );
                    }
                    _ => {
                        p.add(Shape::line(
                            vec![
                                r.left_bottom() - vec2(0., 3.),
                                c - vec2(3., 2.),
                                c + vec2(2., 1.),
                                r.right_top() + vec2(0., 3.),
                            ],
                            pen,
                        ));
                    }
                }
                u.label(title(name, 17.));
            });
            u.add_space(4.);
            f(u);
        });
}
fn field<N: egui::emath::Numeric>(
    u: &mut Ui,
    label: &str,
    v: &mut N,
    range: std::ops::RangeInclusive<N>,
    unit: &str,
    tip: &str,
) {
    u.horizontal(|u| {
        u.add_sized([104., 28.], Label::new(label).halign(Align::Min))
            .on_hover_text(tip);
        u.spacing_mut().slider_width = (u.available_width() - 107.).clamp(42., 420.);
        u.add(Slider::new(v, range.clone()).show_value(false))
            .on_hover_text(tip);
        u.add_sized(
            [86., 28.],
            DragValue::new(v)
                .range(range)
                .max_decimals(if N::INTEGRAL { 0 } else { 3 })
                .suffix(unit),
        )
        .on_hover_text(tip);
    });
}
fn graph(u: &mut Ui, c: Settings) {
    let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 178.), Sense::hover());
    let p = u.painter();
    p.rect_filled(r, 8., BG);
    let g = r.shrink2(vec2(18., 22.));
    for i in 0..=4 {
        let t = i as f32 / 4.;
        p.vline(g.left() + t * g.width(), g.y_range(), (1., EDGE));
        p.hline(g.x_range(), g.top() + t * g.height(), (1., EDGE));
    }
    let end = c.path(1000.);
    let max = end[0].abs().max(end[1].abs()).max(1.);
    let blue = Color32::from_rgb(78, 167, 252);
    for axis in 0..2 {
        let col = if axis == 0 { blue } else { INDIGO };
        let points: Vec<_> = (0..=80)
            .map(|i| {
                let t = i as f64 / 80.;
                let y = 0.5 + 0.46 * c.path(t * 1000.)[axis] / max;
                pos2(
                    g.left() + t as f32 * g.width(),
                    g.top() + y as f32 * g.height(),
                )
            })
            .collect();
        p.circle_filled(points[80], 4., col);
        p.add(Shape::line(points, (2., col)));
    }
    for (i, t) in ["0", "250", "500", "750", "1s"].iter().enumerate() {
        p.text(
            pos2(g.left() + g.width() * i as f32 / 4., g.bottom() + 10.),
            Align2::CENTER_CENTER,
            t,
            FontId::monospace(11.),
            MUTED,
        );
    }
    {
        u.horizontal_wrapped(|u| {
            u.colored_label(blue, format!("X  {:+.2}", end[0]));
            u.colored_label(INDIGO, format!("Y  {:+.2}", end[1]));
            muted(u, "units after 1 s");
        });
    }
}
fn motion(u: &mut Ui, s: &mut State) {
    block(u, "Motion", |u| {
        u.horizontal(|u| {
            let (r, _) = u.allocate_exact_size(vec2(34., 34.), Sense::hover());
            let p = u.painter();
            p.rect_filled(r, 8., Color32::from_rgb(31, 33, 51));
            let dy = vec2(0., 8. * s.settings.vertical.signum() as f32);
            if s.settings.vertical != 0. {
                p.arrow(r.center() - dy, dy * 2., (2., INDIGO));
            }
            u.label(title(s.settings.direction(), 20.));
            u.with_layout(Layout::right_to_left(Align::Center), |u| {
                if u.button(format!("Reverse    {}", keys::name(s.settings.hotkey)))
                    .clicked()
                {
                    s.reverse();
                }
            });
        });
        u.separator();
        u.add_enabled_ui(!s.armed, |u| {
            let c = &mut s.settings;
            field(
                u,
                "Vertical",
                &mut c.vertical,
                -600.0..=600.,
                " u/s",
                "Positive moves down. Negative moves up.",
            );
            field(
                u,
                "Horizontal",
                &mut c.horizontal,
                -600.0..=600.,
                " u/s",
                "Positive moves right. Zero keeps X unchanged.",
            );
            field(
                u,
                "Ramp",
                &mut c.ramp_ms,
                0.0..=2000.,
                " ms",
                "Time from rest to full speed.",
            );
            u.separator();
            u.horizontal_wrapped(|u| {
                for (id, label, key) in [(1, "Toggle", c.toggle), (2, "Reverse", c.hotkey)] {
                    u.label(label);
                    let text = if s.capture == id {
                        "Press key".into()
                    } else {
                        keys::name(key)
                    };
                    if u.add_sized([76., 30.], Button::new(text))
                        .on_hover_text("Click, then press a key. Esc cancels.")
                        .clicked()
                    {
                        s.capture = id;
                        s.status = "Press a key, or Esc to cancel.".into();
                    }
                }
            });
        });
    });
}
fn plan(u: &mut Ui, s: &mut State) {
    block(u, "Planned movement", |u| graph(u, s.settings));
}
fn commit(s: &mut State) {
    match profile::file().and_then(|p| profile::save(s.settings, &p)) {
        Ok(()) => {
            s.status = "Saved to Oblivion.json".into();
        }
        Err(e) => s.status = format!("Save failed: {e}"),
    }
}
fn editor(u: &mut Ui, s: &mut State) {
    block(u, "Oblivion.json", |u| {
        u.horizontal_wrapped(|u| {
            if u.button("Apply & save").clicked() {
                match profile::decode(s.json.as_bytes()) {
                    Ok(c) if s.stab.cfg.conflicts(c) => {
                        s.status = "Key assigned to stabilization".into()
                    }
                    Ok(c) => {
                        s.settings = c;
                        commit(s);
                        s.json = profile::encode(c);
                    }
                    Err(e) => s.status = format!("Rejected: {e}"),
                }
            }
            if u.button("Load current").clicked() {
                s.json = profile::encode(s.settings);
            }
            if u.button("Read file").clicked() {
                match profile::read() {
                    Ok(c) => s.json = profile::encode(c),
                    Err(e) => s.status = e.to_string(),
                }
            }
            muted(u, "Paste a profile here. Motion stays off. F12 stops both.");
        });
        ScrollArea::vertical().max_height(325.).show(u, |u| {
            u.add(
                TextEdit::multiline(&mut s.json)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .char_limit(16384),
            );
        });
    });
}
pub(super) fn ui(ctx: &Context, s: &mut State) {
    CentralPanel::default()
        .frame(Frame::new().inner_margin(24).fill(BG))
        .show(ctx, |u| {
            ScrollArea::both()
                .auto_shrink([false, false])
                .show(u, |u| content(u, s));
        });
}
const TIPS: [&str; 6] = [
    "Click any number to type an exact value.",
    "F12 stops motion immediately.",
    "Use a fresh left press outside Oblivion to move the visible cursor.",
    "Click a binding, then press its replacement. Esc cancels.",
    "Positive Y moves down. Negative Y moves up.",
    "Set tips to false in JSON to hide these hints.",
];
fn surprise(s: &mut State) {
    if s.armed {
        return;
    }
    s.seed = s.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    let n = s.seed >> 32;
    let (from, ramp, name) = match n % 3 {
        0 => (24, 160, "Glide"),
        1 => (54, 80, "Cruise"),
        _ => (92, 20, "Quick"),
    };
    let c = &mut s.settings;
    let mut rate = (from + (n / 5) % 24) as f64;
    if rate == c.vertical.abs() {
        rate += 1.;
    }
    c.vertical = rate * c.vertical.signum();
    c.horizontal = 0.;
    c.ramp_ms = (ramp + (n / 131) % 51) as f64;
    s.status = format!("{name}   ·   Save to keep");
}
fn content(u: &mut Ui, s: &mut State) {
    #[cfg(windows)]
    if let Some((time, start)) = s.probe {
        if time.elapsed() >= Duration::from_millis(160) {
            s.probe = None;
            s.status = probe_report(start, platform::position());
        }
    }
    u.set_min_width(340.);
    u.horizontal_wrapped(|u| header(u, s));
    u.add_space(6.);
    u.separator();
    u.add_space(6.);
    if s.page == 3 {
        suspension::page(u, s);
        return;
    }
    if s.page == 2 {
        editor(u, s);
    } else {
        if u.available_width() >= 780. {
            u.columns(2, |cols| {
                motion(&mut cols[0], s);
                plan(&mut cols[1], s);
            });
        } else {
            motion(u, s);
            plan(u, s);
        }
        u.add_space(6.);
        u.horizontal_wrapped(|u| {
            if u.add_enabled(
                s.capture == 0 && s.probe.is_none(),
                Button::new(title(
                    &format!(
                        "{}    {}",
                        if s.armed { "Pause" } else { "Start" },
                        keys::name(s.settings.toggle)
                    ),
                    14.,
                ))
                .fill(if s.armed {
                    Color32::from_rgb(145, 60, 67)
                } else {
                    BRAND
                })
                .corner_radius(9.)
                .min_size(vec2(135., 38.)),
            )
            .clicked()
            {
                if s.armed {
                    s.stop("Paused");
                } else {
                    s.arm();
                }
            }
            u.add_enabled_ui(!s.armed && s.capture == 0, |u| {
                u.spacing_mut().interact_size.y = 38.;
                if u.button("Surprise me")
                    .on_hover_text(
                        "Try a new vertical speed and ramp. Keeps direction and clears X.",
                    )
                    .clicked()
                {
                    surprise(s);
                }
                if u.button("Save").clicked() {
                    commit(s);
                }
                if u.button("Reset").clicked() {
                    if s.stab.cfg.conflicts(Settings::default()) {
                        s.status = "Rebind stabilization away from F8 and 8 first.".into();
                        return;
                    }
                    s.settings = Settings {
                        burst_ms: 0.,
                        ..Default::default()
                    };
                    s.status = "Defaults restored".into();
                }
                if u.add_enabled(s.probe.is_none(), Button::new("Check cursor"))
                    .on_hover_text("Send 24 relative units down once. Keep the mouse still.")
                    .clicked()
                {
                    #[cfg(windows)]
                    {
                        match platform::check() {
                            Ok(start) => {
                                s.probe = Some((Instant::now(), start));
                                s.status = "Accepted. Checking movement...".into();
                            }
                            Err(e) => s.status = e,
                        }
                    }
                }
            });
        });
    }
    u.add_space(4.);
    u.horizontal_wrapped(|u| {
        if s.armed {
            u.colored_label(INDIGO, s.live);
            muted(u, "F12 to stop");
        } else {
            muted(u, &s.status);
        }
    });
    if s.settings.tips {
        u.separator();
        let i =
            (s.seed as usize % TIPS.len() + s.born.elapsed().as_secs() as usize / 12) % TIPS.len();
        muted(u, TIPS[i]);
    }
}
#[test]
fn presets() {
    let mut s = State::new();
    s.settings.vertical = -38.;
    for _ in 0..1000 {
        let old = s.settings;
        surprise(&mut s);
        assert!(
            s.settings.valid()
                && s.settings.vertical < 0.
                && s.settings.vertical != old.vertical
                && !s.armed
        );
    }
}
fn header(u: &mut Ui, s: &mut State) {
    let (r, _) = u.allocate_exact_size(vec2(40., 40.), Sense::hover());
    let p = u.painter();
    let purple = Color32::from_rgb(42, 27, 94);
    p.rect_filled(r, 6., purple);
    p.circle_filled(r.center(), 14., WHITE);
    p.circle_filled(r.center() + vec2(6.72, -6.72), 11.48, purple);
    p.circle_filled(r.center() + vec2(10., -10.), 2.1, WHITE);
    p.circle_filled(r.min + vec2(9., 8.), 1.3, INDIGO);
    u.vertical(|u| {
        u.spacing_mut().item_spacing.y = 0.;
        u.label(title("Oblivion", 23.));
        u.colored_label(INDIGO, "Discord  @sternenasche");
    });
    u.add_space(10.);
    for (i, name) in [(0, "Motion"), (3, "Stabilization"), (2, "JSON")] {
        if u.add_enabled(
            i != 2 || !s.armed,
            Button::new(name).selected(s.page == i).corner_radius(8.),
        )
        .clicked()
        {
            if i == 2 && s.page != 2 {
                s.json = profile::encode(s.settings);
            }
            s.capture = 0;
            s.page = i;
        }
    }
}

fn probe_report(start: [i32; 2], end: Option<[i32; 2]>) -> String {
    match end {
        None => "Accepted. Cursor position unavailable.".into(),
        Some(p) if p == start => {
            "Accepted, no visible travel. Try away from the screen edge.".into()
        }
        Some(p) => format!(
            "Observed  X {:+}   Y {:+} px",
            i64::from(p[0]) - i64::from(start[0]),
            i64::from(p[1]) - i64::from(start[1])
        ),
    }
}
#[test]
fn probe_reports_observation() {
    assert!(probe_report([0, 0], None).contains("unavailable"));
    assert!(probe_report([3, 4], Some([3, 4])).contains("no visible travel"));
    assert!(probe_report([3, 4], Some([3, 28])).contains("+24"));
}
