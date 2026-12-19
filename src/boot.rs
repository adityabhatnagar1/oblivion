// Native adaptation of the supplied Stivium star field and Nawsome's
// Banter loader (Uiverse.io). Cells 0..8 count from top left.
use super::*;
const CELLS: [[u8; 12]; 9] = [
    [1, 0, 1, 1, 2, 5, 5, 5, 2, 1, 0, 1],
    [1, 1, 2, 1, 2, 5, 5, 5, 5, 4, 4, 1],
    [8, 7, 7, 8, 7, 7, 7, 7, 7, 4, 5, 8],
    [4, 3, 3, 0, 1, 4, 1, 1, 1, 0, 3, 4],
    [4, 4, 4, 4, 5, 5, 5, 5, 5, 2, 1, 4],
    [5, 5, 4, 4, 5, 5, 5, 5, 8, 7, 4, 5],
    [6, 7, 7, 7, 6, 3, 4, 3, 3, 6, 7, 6],
    [7, 7, 6, 3, 4, 4, 4, 4, 4, 5, 8, 7],
    [8, 7, 7, 8, 7, 8, 8, 7, 7, 6, 7, 8],
];
fn grid(n: u8) -> Vec2 {
    vec2((n % 3) as f32, (n / 3) as f32) * 26.
}
pub fn draw(ctx: &Context, t: f32) {
    CentralPanel::default()
        .frame(Frame::new().fill(Color32::from_rgb(3, 4, 6)))
        .show(ctx, |u| {
            let r = u.max_rect();
            let p = u.painter();
            let c = r.center() - vec2(0., r.height() * 0.08);
            let fade = ((4. - t) / 0.38).clamp(0., 1.);
            let mut seed = 141u32;
            let mut rand = || {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                seed as f32 / u32::MAX as f32
            };
            for _ in 0..340 {
                let z = 0.25 + (rand() + 1. - t * 0.069).rem_euclid(1.);
                let q = c + vec2((rand() - 0.5) * r.width(), (rand() - 0.5) * r.height()) / z;
                if q.distance(c) > 86. {
                    p.circle_filled(
                        q,
                        0.48 / z + 0.12,
                        Color32::from_rgb(184, 201, 241)
                            .gamma_multiply((0.16 + rand() * 0.64) * fade),
                    );
                }
            }
            for i in 0..2 {
                let a = t - i as f32 * 1.92;
                for j in 0..38 {
                    let k = a - j as f32 * 0.006;
                    let q = r.min
                        + vec2(
                            r.width() * (0.95 - k * 0.52),
                            r.height() * (0.06 + k * 0.18 + 0.05 * k * k + i as f32 * 0.34),
                        );
                    p.circle_filled(q, 1.4, INDIGO.gamma_multiply(fade * (1. - j as f32 / 38.)));
                }
            }
            let a = (t * 2.75).clamp(0., 10.9999);
            let k = a as usize;
            let f = a.fract();
            let f = f * f * (3. - 2. * f);
            for row in CELLS {
                let offset = grid(row[k]) * (1. - f) + grid(row[k + 1]) * f;
                p.rect_filled(
                    Rect::from_min_size(c - vec2(36., 36.) + offset, vec2(20., 20.)),
                    1.,
                    WHITE.gamma_multiply(fade),
                );
            }
            p.text(
                c + vec2(0., 78.),
                Align2::CENTER_CENTER,
                "Oblivion",
                FontId::new(27., FontFamily::Name("Title".into())),
                WHITE.gamma_multiply(fade),
            );
        });
}
#[test]
fn loader_loops() {
    for row in CELLS {
        assert_eq!(row[0], row[11]);
        assert!(row.iter().all(|&n| n < 9));
    }
}
