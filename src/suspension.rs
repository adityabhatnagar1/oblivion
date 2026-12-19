// egui adaptations of the supplied Uiverse controls by uiverse-astronaut
// and suleymanlaarabidev. Native icon based on vinodjangid07's toggle.
use super::*;
use stabilization::{COLORS, NAMES};
fn check(u: &mut Ui, text: &str, v: &mut bool, c: Color32) {
    let width = u
        .painter()
        .layout_no_wrap(text.into(), FontId::proportional(15.), WHITE)
        .size()
        .x;
    let (r, mut hit) = u.allocate_exact_size(vec2(width + 34., 26.), Sense::click());
    if hit.clicked() {
        *v = !*v;
        hit.mark_changed();
    }
    let t = u.ctx().animate_bool_with_time(hit.id, *v, 0.22);
    let p = u.painter();
    let mid = r.left_center() + vec2(11., 0.);
    let b = Rect::from_center_size(mid, Vec2::splat(20.));
    if hit.has_focus() {
        p.rect_filled(b.expand(3.), 10., c.gamma_multiply(0.32));
    }
    p.rect_filled(b, 8., PANEL);
    p.rect_filled(b, 8., c.gamma_multiply(t));
    p.rect_stroke(
        b,
        8.,
        (1.5, if hit.hovered() || *v { c } else { MUTED }),
        StrokeKind::Inside,
    );
    let k = 0.6 + 0.4 * t;
    let ink = Color32::BLACK.linear_multiply(t);
    for (a, z) in [
        (vec2(-5., 0.), vec2(-1., 4.)),
        (vec2(-1., 4.), vec2(6., -4.)),
    ] {
        p.line_segment([mid + a * k, mid + z * k], (2., ink));
    }
    p.text(
        r.left_center() + vec2(33., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(15.),
        WHITE,
    );
}
fn cards(u: &mut Ui, mode: &mut usize) {
    u.columns(3, |cols| {
        for (i, col) in cols.iter_mut().enumerate() {
            let c = COLORS[i];
            let (r, h) = col.allocate_exact_size(vec2(col.available_width(), 88.), Sense::click());
            if h.clicked() {
                *mode = i;
            }
            let t = col
                .ctx()
                .animate_bool_with_time(h.id, h.hovered() || h.has_focus(), 0.4);
            let p = col.painter();
            let b = r.shrink(4. - 4. * t);
            let rad = (10. + 5. * t) as u8;
            p.rect_filled(b, rad, PANEL);
            p.rect_filled(
                b,
                rad,
                c.gamma_multiply(if i == *mode { 0.17 } else { 0.055 * t }),
            );
            p.rect_stroke(
                b,
                rad,
                (
                    if i == *mode { 2. } else { 1. },
                    if i == *mode || h.hovered() {
                        c
                    } else {
                        Color32::from_gray(50)
                    },
                ),
                StrokeKind::Inside,
            );
            let label = |y: f32, text: &str, size: f32, color: Color32| {
                p.text(
                    b.center() + vec2(0., y),
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(size),
                    color,
                );
            };
            label(-11., NAMES[i], 18. + t, c);
            label(
                13. - 5. * t,
                ["Flicks and general aim", "AR tracking", "Sniper scope"][i],
                13.,
                WHITE.linear_multiply(1. - t),
            );
            label(
                18. - 5. * t,
                [
                    "Quick turns",
                    "Heavy smoothing",
                    "Fine corrections",
                ][i],
                13.,
                WHITE.linear_multiply(t),
            );
        }
    });
}
fn graph(u: &mut Ui, cfg: stabilization::Config) {
    let trace = stabilization::preview(cfg);
    let color = COLORS[cfg.mode];
    let (r, _) = u.allocate_exact_size(vec2(u.available_width(), 155.), Sense::hover());
    let p = u.painter();
    p.rect_filled(r, 12., PANEL);
    let x = r.left() + 52.;
    let y = r.center().y + 10.;
    let left = x + 51.;
    let width = r.right() - left - 18.;
    let now = u.input(|i| i.time);
    let id = Id::new("graph_anim");
    let key = [
        cfg.mode as u8,
        cfg.strength[cfg.mode],
        cfg.reach[cfg.mode],
        cfg.smooth[cfg.mode],
        cfg.prediction as u8,
    ];
    let (old, mut t0): ([u8; 5], f64) = u.data(|d| d.get_temp(id)).unwrap_or(([255; 5], -99.));
    if old != key {
        t0 = now;
        u.data_mut(|d| d.insert_temp(id, (key, t0)));
    }
    let live = stabilization::focused();
    let progress = if live {
        ((now - t0) / 1.8).clamp(0., 1.) as f32
    } else {
        1.
    };
    let settle = ((progress - 0.85) / 0.15).clamp(0., 1.);
    let n = (progress * 191.) as usize;
    let point =
        |i: usize, j: usize| pos2(left + width * i as f32 / 191., y - trace[i * 2 + j] * 3.2);
    for j in -2..=2 {
        let yy = y + 24. * j as f32;
        p.line_segment(
            [pos2(left, yy), pos2(left + width, yy)],
            (1., Color32::from_gray(43)),
        );
    }
    for (j, ink) in [MUTED, color].into_iter().enumerate() {
        for i in 1..192 {
            p.line_segment([point(i - 1, j), point(i, j)], (1. + j as f32, ink));
        }
    }
    p.text(
        pos2(left, r.top() + 16.),
        Align2::LEFT_CENTER,
        "250 Hz replay    /    raw",
        FontId::proportional(13.),
        MUTED,
    );
    p.text(
        pos2(left + 155., r.top() + 16.),
        Align2::LEFT_CENTER,
        "filtered",
        FontId::proportional(13.),
        color,
    );
    let mut tip = point(n, 1);
    tip.y = y + (tip.y - y) * (1. - settle);
    p.circle_filled(tip, 7., color.gamma_multiply(0.2));
    p.circle_filled(tip, 3.5, WHITE);
    // Damper rod, coil and lower mount follow the same replay sample.
    let top = r.top() + 18.;
    let low = y + 17. + (tip.y - y) * 0.61;
    let bar = |yy: f32, w: f32, ink: Color32| {
        p.rect_filled(Rect::from_center_size(pos2(x, yy), vec2(w, 6.)), 3., ink);
    };
    bar(top, 50., MUTED);
    p.line_segment([pos2(x, top), pos2(x, low)], (5., MUTED));
    p.line_segment(
        [pos2(x, low - 28.), pos2(x, low)],
        (12., Color32::from_gray(70)),
    );
    for i in 0..96 {
        let coil = |j: i32| {
            let t = j as f32 / 96.;
            let a = t * std::f32::consts::TAU * 7.;
            pos2(
                x + 17. * a.sin(),
                top + 6. + (low - top - 12.) * t + 3. * a.cos(),
            )
        };
        let line = [coil(i), coil(i + 1)];
        p.line_segment(line, (7., color.gamma_multiply(0.09)));
        p.line_segment(
            line,
            (
                2.6,
                color.gamma_multiply(if coil(i).x < coil(i + 1).x { 1. } else { 0.48 }),
            ),
        );
    }
    bar(low, 50., color);
    if progress < 1. && live {
        u.ctx().request_repaint_after(Duration::from_millis(16));
    }
}
pub fn page(u: &mut Ui, s: &mut State) {
    let a = &mut s.stab;
    let c = COLORS[a.cfg.mode];
    u.horizontal_wrapped(|u| {
        check(u, "Enable stabilization", &mut a.on, c);
        check(u, "Left edge light", &mut a.cfg.light, c);
        check(u, "Right edge light", &mut s.settings.edge_light, c);
        let pred = a.cfg.prediction;
        if u.radio(pred, "Movement prediction")
            .on_hover_text("Click again to disable Kalman extrapolation")
            .clicked()
        {
            a.cfg.prediction = !pred;
        }
    });
    cards(u, &mut a.cfg.mode);
    let i = a.cfg.mode;
    u.horizontal_wrapped(|u| {
        u.colored_label(COLORS[i], "Strength");
        u.spacing_mut().slider_width = (u.available_width() - 180.).clamp(112., 490.);
        u.visuals_mut().selection.bg_fill = COLORS[i];
        u.add(Slider::new(&mut a.cfg.strength[i], 0..=100).suffix("%"));
        u.colored_label(
            MUTED,
            if a.cfg.strength[i] == 0 {
                "Passthrough"
            } else if a.on {
                "Enabled"
            } else {
                "Off"
            },
        );
    });
    u.horizontal_wrapped(|u| {
        u.colored_label(COLORS[i], "Smoothing");
        u.add(Slider::new(&mut a.cfg.smooth[i], 0..=100).suffix("%"));
        u.colored_label(COLORS[i], "Max lag");
        u.add(Slider::new(&mut a.cfg.reach[i], 1..=100).suffix(" px"));
    });
    graph(u, a.cfg);
    u.horizontal_wrapped(|u| {
        for (j, name) in ["Activation", "Cycle mode"].iter().enumerate() {
            let id = 3 + j as u8;
            u.label(*name);
            let key = if s.capture == id {
                "Press key...".into()
            } else {
                keys::name(a.cfg.keys[j])
            };
            if u.add_enabled(!s.armed, Button::new(key)).clicked() {
                s.capture = id;
                a.note = "A-Z, 0-9 or F1-F11. Esc cancels.".into();
            }
        }
        if u.button("Reset defaults").clicked() {
            a.reset(s.settings);
            s.capture = 0;
        }
    });
    u.horizontal_wrapped(|u| {
        u.colored_label(MUTED, "F12 stops both");
        if s.armed {
            u.colored_label(INDIGO, "Motion armed. Pause to rebind.");
        }
        u.label(a.note.as_str());
    });
}