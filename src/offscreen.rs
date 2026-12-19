// CPU rasterizer for the same clipped triangles submitted by the desktop UI.
use egui::*;
#[test]
fn panels() {
    for page in 0..4 {
        let ctx = Context::default();
        crate::style(&ctx);
        let mut lab = crate::State::new();
        lab.page = page;

        lab.json = crate::profile::encode(lab.settings);
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 680.))),
                ..Default::default()
            },
            |c| {
                if page == 1 {
                    crate::boot::draw(c, 1.4)
                } else {
                    crate::ui(c, &mut lab)
                }
            },
        );
        let meshes = ctx.tessellate(out.shapes, 1.);
        assert!(!meshes.is_empty());
        let tex = &out.textures_delta.set[0].1.image;
        let ImageData::Font(font) = tex else { panic!() };
        let pixels: Vec<_> = font.srgba_pixels(None).collect();
        let mut rgb = vec![0u8; 960 * 680 * 3];
        for item in meshes {
            let epaint::Primitive::Mesh(m) = item.primitive else {
                continue;
            };
            for tri in m.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| m.vertices[tri[i] as usize]);
                let edge = |q: Pos2, r: Pos2, t: Pos2| {
                    (r.x - q.x) * (t.y - q.y) - (r.y - q.y) * (t.x - q.x)
                };
                let den = edge(a.pos, b.pos, c.pos);
                if den.abs() < 1e-6 {
                    continue;
                }
                let clip = Rect::from_points(&[a.pos, b.pos, c.pos])
                    .intersect(item.clip_rect)
                    .intersect(Rect::from_min_size(Pos2::ZERO, vec2(960., 680.)));
                for y in clip.top() as usize..(clip.bottom().ceil() as usize).min(680) {
                    for x in clip.left() as usize..(clip.right().ceil() as usize).min(960) {
                        let pt = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let u = edge(b.pos, c.pos, pt) / den;
                        let v = edge(c.pos, a.pos, pt) / den;
                        let w = 1. - u - v;
                        if u.min(v).min(w) < -0.00001 {
                            continue;
                        }
                        let uv = a.uv.to_vec2() * u + b.uv.to_vec2() * v + c.uv.to_vec2() * w;
                        let [width, height] = font.size;
                        let alpha = pixels[(uv.x * width as f32) as usize % width
                            + width * ((uv.y * height as f32) as usize % height)]
                            .a() as f32
                            / 255.;
                        let mix = |k: usize| {
                            (a.color[k] as f32 * u + b.color[k] as f32 * v + c.color[k] as f32 * w)
                                * alpha
                        };
                        for k in 0..3 {
                            let d = &mut rgb[(y * 960 + x) * 3 + k];
                            *d = (mix(k) + *d as f32 * (1. - mix(3) / 255.)) as u8;
                        }
                    }
                }
            }
        }
        assert!(rgb.chunks(3).filter(|p| p[2] > 200).count() > 30);
        if let Ok(path) = std::env::var("OBLIVION_RENDER") {
            std::fs::write(
                format!("{path}{page}.ppm"),
                [b"P6\n960 680\n255\n".as_slice(), &rgb].concat(),
            )
            .unwrap();
        }
    }
}

#[test]
fn narrow_and_scaled() {
    for width in [420., 768., 960., 1280.] {
        let ctx = Context::default();
        crate::style(&ctx);
        for page in [0, 2, 3] {
            let mut state = crate::State::new();
            state.page = page;
            state.armed = page == 0;
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 680.))),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(1.25);
            let out = ctx.run(input, |c| crate::ui(c, &mut state));
            assert_eq!(out.pixels_per_point, 1.25);
            assert!(!ctx.tessellate(out.shapes, 1.25).is_empty());
            assert_eq!(state.armed, page == 0);
        }
    }
}
