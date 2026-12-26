use crate::Parameters;
use egui::{Color32 as C, *};
use nice_plug::context::gui::GuiContext;
use nice_plug_egui::{NiceEguiApp, baseview};
use std::sync::Arc;
pub const WIDTH: f32 = 520.;
pub const HEIGHT: f32 = 370.;
const INK: C = C::from_rgb(22, 25, 28);
const PANEL: C = C::from_rgb(40, 44, 48);
const PAPER: C = C::from_rgb(232, 235, 236);
const BLUE: C = C::from_rgb(145, 193, 220);
const DIM: C = C::from_rgb(166, 175, 182);
const GOLD: C = C::from_rgb(242, 188, 115);
fn setup(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    if let Some(root) = std::env::var_os("WINDIR")
        && let Ok(data) =
            std::fs::read(std::path::PathBuf::from(root).join("Fonts/bahnschrift.ttf"))
    {
        defs.font_data
            .insert("Bahnschrift".into(), Arc::new(FontData::from_owned(data)));
        defs.families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "Bahnschrift".into());
    }
    ctx.set_fonts(defs);
}
pub struct Panel {
    params: Arc<Parameters>,
    host: Option<GuiContext>,
    active: Option<usize>,
}
impl Panel {
    pub fn new(params: Arc<Parameters>) -> Self {
        Self {
            params,
            host: None,
            active: None,
        }
    }
}
impl NiceEguiApp for Panel {
    fn build(
        &mut self,
        ctx: Context,
        host: GuiContext,
        _: &mut nice_plug_egui::Frame,
    ) -> Result<(), baseview::HandlerError> {
        setup(&ctx);
        self.host = Some(host);
        Ok(())
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut nice_plug_egui::Frame) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
        let Some(host) = self.host.as_ref() else {
            return;
        };
        let setter = host.param_setter();
        let params = self.params.values();
        let meters = self
            .params
            .meters
            .each_ref()
            .map(|v| f32::from_bits(v.load(crate::Relaxed)));
        draw(ui, params.map(|p| p.value()), meters, |idx, v, drag| {
            if self.active != Some(idx) {
                if let Some(last) = self.active.take() {
                    setter.end_set_parameter(params[last]);
                }
                setter.begin_set_parameter(params[idx]);
                self.active = Some(idx);
            }
            setter.set_parameter(params[idx], v);
            if !drag {
                setter.end_set_parameter(params[idx]);
                self.active = None;
            }
        });
        if !ui.input(|i| i.pointer.primary_down())
            && let Some(last) = self.active.take()
        {
            setter.end_set_parameter(params[last]);
        }
    }
    fn editor_closed(&mut self) {
        if let Some(i) = self.active.take()
            && let Some(host) = &self.host
        {
            host.param_setter()
                .end_set_parameter(self.params.values()[i]);
        }
        self.host = None;
    }
}
const GREEN: C = C::from_rgb(134, 211, 174);
const DARK: C = C::from_rgb(13, 17, 20);
fn draw(ui: &mut Ui, mut v: [f32; 2], m: [f32; 3], mut set: impl FnMut(usize, f32, bool)) {
    let base = ui.max_rect().min;
    let pos = |x, y| base + vec2(x, y);
    let rect = |x, y, w, h| Rect::from_min_size(pos(x, y), vec2(w, h));
    let p = ui.painter().clone();
    let label = |x, y, align, s: &str, size, color| {
        p.text(pos(x, y), align, s, FontId::proportional(size), color);
    };
    let left = Align2::LEFT_CENTER;
    let right = Align2::RIGHT_CENTER;
    let mid = Align2::CENTER_CENTER;
    p.rect_filled(ui.max_rect(), 0., INK);
    p.rect_filled(rect(0., 0., WIDTH, 49.), 0., PANEL);
    for (i, h) in [5., 10., 7., 4., 8.].iter().enumerate() {
        let x = 18. + i as f32 * 4.;
        p.line_segment([pos(x, 24. - h), pos(x, 24. + h)], Stroke::new(2.5, BLUE));
    }
    label(44., 24., left, "FreeDenoise", 20., PAPER);
    label(
        502.,
        24.,
        right,
        concat!("v", env!("CARGO_PKG_VERSION")),
        13.,
        DIM,
    );

    p.rect_filled(rect(14., 62., 492., 145.), 6., DARK);
    let status = if v[0] == 0. {
        "Bypassed"
    } else if m[0] < -85. {
        "No signal"
    } else {
        "Adaptive"
    };
    p.circle_filled(
        pos(32., 83.),
        3.,
        if status == "Adaptive" { GREEN } else { DIM },
    );
    label(44., 83., left, status, 15., PAPER);
    label(490., 83., right, "0 samples added", 14., DIM);
    label(488., 111., right, "dB RMS", 12., DIM);
    let x = |db: f32| 68. + (db.clamp(-60., 0.) + 60.) * 6.;
    for j in 0..=10 {
        let db = j * 6 - 60;
        label(x(db as f32), 111., mid, &db.to_string(), 12., DIM);
    }
    for i in 0..2 {
        let y = 144. + i as f32 * 34.;
        label(21., y, left, ["IN", "OUT"][i], 13., PAPER);
        let s = if m[i] <= -89. {
            "--".into()
        } else {
            format!("{:.1}", m[i])
        };
        label(
            489.,
            y,
            right,
            &s,
            16.,
            if m[i] >= 0. { C::LIGHT_RED } else { PAPER },
        );
        for j in 0..90 {
            let db = -60. + j as f32 / 1.5;
            let c = if db >= m[i] {
                C::from_rgb(37, 44, 48)
            } else if db >= -3. {
                C::LIGHT_RED
            } else if db >= -9. {
                GOLD
            } else if i == 0 {
                BLUE
            } else {
                GREEN
            };
            p.rect_filled(rect(68. + j as f32 * 4., y - 8., 3., 16.), 0., c);
        }
    }

    ui.spacing_mut().interact_size = vec2(70., 24.);
    ui.visuals_mut().widgets.inactive.weak_bg_fill = DARK;
    ui.visuals_mut().override_text_color = Some(PAPER);
    for i in 0..2 {
        let a = 14.;
        let w = 492.;
        let y = 218. + 52. * i as f32;
        let (min, max) = (0., [36., 100.][i]);
        let color = [BLUE, GOLD][i];
        p.rect_filled(rect(a, y, w, 46.), 4., PANEL);
        label(
            26.,
            y + 23.,
            left,
            ["Reduction", "Sensitivity"][i],
            16.,
            color,
        );
        let (start, end, cy) = (152., 390., y + 23.);
        let r = ui
            .interact(
                rect(start - 10., y + 3., end - start + 20., 40.),
                ui.scope_id().with(("control", i)),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if r.double_clicked() {
            v[i] = [15., 50.][i];
            set(i, v[i], false);
        } else if (r.clicked() || r.dragged())
            && let Some(pt) = r.interact_pointer_pos()
        {
            v[i] = ((pt.x - base.x - start) / (end - start) * max).clamp(min, max);
            set(i, v[i], r.dragged());
        }
        let knob = start + (end - start) * v[i] / max;
        p.rect_filled(rect(start, cy - 2., end - start, 4.), 2., DARK);
        p.rect_filled(rect(start, cy - 2., knob - start, 4.), 2., color);
        p.rect_filled(rect(knob - 8., cy - 14., 16., 28.), 3., INK);
        p.rect_filled(rect(knob - 7., cy - 13., 14., 25.), 2., color);
        for j in -1..=1 {
            p.rect_filled(
                rect(knob - 0.5 + j as f32 * 3., cy - 6., 1., 12.),
                0.,
                PANEL,
            );
        }
        let r = ui.put(
            rect(a + w - 96., y + 9., 86., 27.),
            DragValue::new(&mut v[i])
                .range(min..=max)
                .speed(if i == 1 { 1. } else { 0.5 })
                .fixed_decimals(if i == 1 { 0 } else { 1 })
                .suffix(if i == 1 { " %" } else { " dB" })
                .custom_parser(|s| {
                    s.trim()
                        .trim_end_matches("dB")
                        .trim_end_matches("%")
                        .trim()
                        .replace(',', ".")
                        .replace('−', "-")
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite())
                }),
        );
        if r.changed() {
            set(i, v[i], r.dragged());
        }
    }

    label(
        260.,
        344.,
        mid,
        "Raise sensitivity for steady noise. Lower it if speech sounds thin.",
        14.,
        DIM,
    );
}
#[cfg(test)]
#[test]
fn preview() {
    let ctx = Context::default();
    setup(&ctx);

    let (w, h) = (WIDTH as usize, HEIGHT as usize);
    let out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT))),
            ..Default::default()
        },
        |ui| {
            draw(ui, [15., 50.], [-21., -23., -36.], |_, _, _| {});
        },
    );
    let mut bytes = vec![0u8; 54 + 3 * w * h];
    bytes[..2].copy_from_slice(b"BM");
    for (i, v) in [
        (2, 54 + 3 * w * h),
        (10, 54),
        (14, 40),
        (18, w),
        (22, h),
        (26, 1),
        (28, 24),
    ] {
        bytes[i..i + 4].copy_from_slice(&(v as u32).to_le_bytes());
    }
    let egui::ImageData::Color(tex) = &out.textures_delta.set[&TextureId::Managed(0)][0].image;
    for item in ctx.tessellate(out.shapes, 1.) {
        let egui::epaint::Primitive::Mesh(mesh) = item.primitive else {
            continue;
        };
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[tri[i] as usize]);
            let bounds = Rect::from_points(&[a.pos, b.pos, c.pos]).intersect(item.clip_rect);
            let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
            let det = cross(b.pos - a.pos, c.pos - a.pos);
            if det.abs() < 1e-6 {
                continue;
            }
            for y in bounds.top() as usize..(bounds.bottom().ceil() as usize).min(h) {
                for x in bounds.left() as usize..(bounds.right().ceil() as usize).min(w) {
                    let p = pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                    let v = cross(p, c.pos - a.pos) / det;
                    let u = cross(b.pos - a.pos, p) / det;
                    let z = 1. - v - u;
                    if z < 0. || v < 0. || u < 0. {
                        continue;
                    }
                    let uv = a.uv.to_vec2() * z + b.uv.to_vec2() * v + c.uv.to_vec2() * u;
                    let alpha = tex.pixels[(uv.y * tex.size[1] as f32) as usize * tex.size[0]
                        + (uv.x * tex.size[0] as f32) as usize]
                        .a() as f32
                        / 255.;
                    let col = |i: usize| {
                        alpha
                            * (a.color[i] as f32 * z
                                + b.color[i] as f32 * v
                                + c.color[i] as f32 * u)
                    };
                    for j in 0..3 {
                        let k = 54 + ((h - 1 - y) * w + x) * 3 + j;
                        bytes[k] = (col(2 - j) + bytes[k] as f32 * (1. - col(3) / 255.)) as u8;
                    }
                }
            }
        }
    }
    std::fs::write("target/preview.bmp", bytes).unwrap();
}
#[test]
fn controls() {
    let ctx = Context::default();
    let mut values = [15., 50.];
    for events in [
        vec![],
        vec![
            Event::PointerMoved(pos2(271., 241.)),
            Event::PointerButton {
                pos: pos2(271., 241.),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        vec![Event::PointerMoved(pos2(390., 241.))],
    ] {
        let _ = ctx.run_ui(
            RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WIDTH, HEIGHT))),
                ..Default::default()
            },
            |ui| draw(ui, values, [-45., -59., -45.], |i, v, _| values[i] = v),
        );
    }
    assert_eq!(values, [36., 50.]);
}
