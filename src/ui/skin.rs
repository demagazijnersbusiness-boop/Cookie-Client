//! Draws heads, capes and a turnable 3D player, one quad per skin pixel, so the
//! picture is always sharp and never depends on texture filtering.

use egui::{Color32, ColorImage, Mesh, Painter, Pos2, Rect, Sense, Ui, pos2, vec2};

fn pixel(image: &ColorImage, x: usize, y: usize) -> Color32 {
    let [w, h] = image.resolution();
    if x < w && y < h {
        image.pixels()[y * w + x]
    } else {
        Color32::TRANSPARENT
    }
}

fn flat(painter: &Painter, image: &ColorImage, at: Rect, u: usize, v: usize, w: usize, h: usize) {
    let step = vec2(at.width() / w as f32, at.height() / h as f32);
    let mut mesh = Mesh::default();
    for y in 0..h {
        for x in 0..w {
            let color = pixel(image, u + x, v + y);
            if color.a() > 8 {
                let min = at.min + vec2(x as f32 * step.x, y as f32 * step.y);
                mesh.add_colored_rect(Rect::from_min_size(min, step), color);
            }
        }
    }
    painter.add(mesh);
}

/// Face plus hat layer.
pub fn head(painter: &Painter, skin: &ColorImage, at: Rect) {
    flat(painter, skin, at, 8, 8, 8, 8);
    flat(painter, skin, at, 40, 8, 8, 8);
}

/// The outside of a cape, 10×16 cape pixels.
pub fn cape(ui: &mut Ui, image: &ColorImage, scale: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 16.0) * scale, Sense::hover());
    let k = (image.resolution()[0] / 64).max(1);
    flat(ui.painter(), image, rect, k, k, 10 * k, 16 * k);
}

type V = [f32; 3];

struct Box3 {
    min: V,
    size: V,
    uv: (usize, usize),
    inflate: f32,
}

fn rotate(p: V, yaw: f32, pitch: f32) -> V {
    let (s, c) = yaw.sin_cos();
    let (x, z) = (p[0] * c + p[2] * s, -p[0] * s + p[2] * c);
    let (s, c) = pitch.sin_cos();
    [x, p[1] * c - z * s, p[1] * s + z * c]
}

struct View {
    yaw: f32,
    pitch: f32,
    center: Pos2,
    scale: f32,
}

impl View {
    fn project(&self, p: V) -> Pos2 {
        let r = rotate([p[0], p[1] - 16.0, p[2]], self.yaw, self.pitch);
        self.center + vec2(r[0], -r[1]) * self.scale
    }

    /// Adds the faces of one box that look towards (`front`) or away from the camera.
    fn faces(&self, mesh: &mut Mesh, image: &ColorImage, b: &Box3, front: bool) {
        let k = (image.resolution()[0] / 64).max(1);
        let [w, h, d] = b.size.map(|v| v as usize);
        let (u, v) = b.uv;
        let lo = b.min.map(|c| c - b.inflate);
        let hi = [0, 1, 2].map(|i| b.min[i] + b.size[i] + b.inflate);
        let [x0, y0, z0] = lo;
        let [x1, y1, z1] = hi;
        // (top-left corner, right edge, down edge, normal, texture origin, texels)
        let faces: [(V, V, V, V, (usize, usize), (usize, usize)); 6] = [
            (
                [x0, y1, z1],
                [x1 - x0, 0.0, 0.0],
                [0.0, y0 - y1, 0.0],
                [0.0, 0.0, 1.0],
                (u + d, v + d),
                (w, h),
            ),
            (
                [x1, y1, z0],
                [x0 - x1, 0.0, 0.0],
                [0.0, y0 - y1, 0.0],
                [0.0, 0.0, -1.0],
                (u + 2 * d + w, v + d),
                (w, h),
            ),
            (
                [x0, y1, z0],
                [0.0, 0.0, z1 - z0],
                [0.0, y0 - y1, 0.0],
                [-1.0, 0.0, 0.0],
                (u, v + d),
                (d, h),
            ),
            (
                [x1, y1, z1],
                [0.0, 0.0, z0 - z1],
                [0.0, y0 - y1, 0.0],
                [1.0, 0.0, 0.0],
                (u + d + w, v + d),
                (d, h),
            ),
            (
                [x0, y1, z0],
                [x1 - x0, 0.0, 0.0],
                [0.0, 0.0, z1 - z0],
                [0.0, 1.0, 0.0],
                (u + d, v),
                (w, d),
            ),
            (
                [x0, y0, z1],
                [x1 - x0, 0.0, 0.0],
                [0.0, 0.0, z0 - z1],
                [0.0, -1.0, 0.0],
                (u + d + w, v),
                (w, d),
            ),
        ];
        let mut faces = faces;
        if b.size[2] < 2.0 {
            // A cape: its painted side is the back one.
            let front = faces[0].4;
            faces[0].4 = faces[1].4;
            faces[1].4 = front;
        }
        for (origin, right, down, normal, (tu, tv), (tw, th)) in faces {
            let n = rotate(normal, self.yaw, self.pitch);
            if (n[2] > 0.0) != front {
                continue;
            }
            let shade = (0.66 + 0.34 * n[2].abs() + 0.14 * n[1]).clamp(0.45, 1.0);
            let (nx, ny) = (tw * k, th * k);
            let at = |x: usize, y: usize| {
                let (a, c) = (x as f32 / nx as f32, y as f32 / ny as f32);
                self.project([0, 1, 2].map(|i| origin[i] + right[i] * a + down[i] * c))
            };
            for y in 0..ny {
                for x in 0..nx {
                    let color = pixel(image, tu * k + x, tv * k + y);
                    if color.a() <= 8 {
                        continue;
                    }
                    let lit = |c: u8| (f32::from(c) * shade) as u8;
                    let color = Color32::from_rgb(lit(color.r()), lit(color.g()), lit(color.b()));
                    let base = mesh.vertices.len() as u32;
                    for corner in [at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)] {
                        mesh.colored_vertex(corner, color);
                    }
                    mesh.add_triangle(base, base + 1, base + 2);
                    mesh.add_triangle(base, base + 2, base + 3);
                }
            }
        }
    }
}

fn part(min: V, size: V, uv: (usize, usize), inflate: f32) -> Box3 {
    Box3 {
        min,
        size,
        uv,
        inflate,
    }
}

/// Base and outer layer of every body part.
fn model(modern: bool, slim: bool) -> Vec<(Box3, Option<Box3>)> {
    let a = if slim && modern { 3.0 } else { 4.0 };
    let pair =
        |min: V, size: V, base: (usize, usize), over: Option<(usize, usize)>, inflate: f32| {
            (
                part(min, size, base, 0.0),
                over.map(|uv| part(min, size, uv, inflate)),
            )
        };
    let layer = |uv| modern.then_some(uv);
    // Old 64×32 skins reuse the right arm and leg on the left.
    let left_arm = if modern { (32, 48) } else { (40, 16) };
    let left_leg = if modern { (16, 48) } else { (0, 16) };
    vec![
        pair(
            [-4.0, 24.0, -4.0],
            [8.0, 8.0, 8.0],
            (0, 0),
            Some((32, 0)),
            0.5,
        ),
        pair(
            [-4.0, 12.0, -2.0],
            [8.0, 12.0, 4.0],
            (16, 16),
            layer((16, 32)),
            0.25,
        ),
        pair(
            [-4.0 - a, 12.0, -2.0],
            [a, 12.0, 4.0],
            (40, 16),
            layer((40, 32)),
            0.25,
        ),
        pair(
            [4.0, 12.0, -2.0],
            [a, 12.0, 4.0],
            left_arm,
            layer((48, 48)),
            0.25,
        ),
        pair(
            [-4.0, 0.0, -2.0],
            [4.0, 12.0, 4.0],
            (0, 16),
            layer((0, 32)),
            0.25,
        ),
        pair(
            [0.0, 0.0, -2.0],
            [4.0, 12.0, 4.0],
            left_leg,
            layer((0, 48)),
            0.25,
        ),
    ]
}

/// A player you can drag around. `turn` is (yaw, pitch) in radians.
pub fn player(
    ui: &mut Ui,
    skin: &ColorImage,
    cape: Option<&ColorImage>,
    slim: bool,
    size: egui::Vec2,
    turn: &mut (f32, f32),
) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::drag());
    if response.dragged() {
        let drag = response.drag_delta();
        turn.0 += drag.x * 0.012;
        turn.1 = (turn.1 + drag.y * 0.006).clamp(-0.5, 0.5);
    }
    response.on_hover_cursor(egui::CursorIcon::Grab);
    let view = View {
        yaw: turn.0,
        pitch: turn.1,
        center: rect.center(),
        scale: (size.y / 37.0).min(size.x / 20.0),
    };
    let shadow = pos2(rect.center().x, view.project([0.0, -0.8, 0.0]).y);
    ui.painter().add(egui::Shape::ellipse_filled(
        shadow,
        vec2(9.0, 1.6) * view.scale,
        Color32::from_black_alpha(70),
    ));

    let modern = skin.resolution()[1] >= skin.resolution()[0];
    let mut parts: Vec<(f32, Box3, Option<Box3>, Option<&ColorImage>)> = model(modern, slim)
        .into_iter()
        .map(|(base, over)| (0.0, base, over, None))
        .collect();
    if let Some(cape) = cape {
        // The cape's outside faces backwards: texture (1,1) is its back face.
        parts.push((
            0.0,
            part([-5.0, 8.0, -3.2], [10.0, 16.0, 1.0], (0, 0), 0.0),
            None,
            Some(cape),
        ));
    }
    for item in &mut parts {
        let c = [0, 1, 2].map(|i| item.1.min[i] + item.1.size[i] / 2.0);
        item.0 = rotate([c[0], c[1] - 16.0, c[2]], view.yaw, view.pitch)[2];
    }
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut mesh = Mesh::default();
    for (_, base, over, own) in &parts {
        match own {
            Some(cape) => view.faces(&mut mesh, cape, base, true),
            None => {
                if let Some(over) = over {
                    view.faces(&mut mesh, skin, over, false);
                }
                view.faces(&mut mesh, skin, base, true);
                if let Some(over) = over {
                    view.faces(&mut mesh, skin, over, true);
                }
            }
        }
    }
    ui.painter().add(mesh);
}
