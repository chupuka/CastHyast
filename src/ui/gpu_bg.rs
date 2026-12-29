use super::theme::{lerp_color, CARD_R};
use eframe::egui_glow::{glow, CallbackFn};
use egui::{Color32, CornerRadius, Painter, Rect};
use glow::HasContext;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

const VERTEX_SRC: &str = r#"#version 330 core
void main() {
    vec2 p = vec2(float((gl_VertexID << 1) & 3), float(gl_VertexID & 2));
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

pub const ARC_FRAG: &str = r#"#version 330 core
uniform vec2 u_resolution;
uniform float u_time;
uniform float u_radius;
uniform float u_noise_amp;
uniform float u_bevel_strength;
uniform float u_glow_intensity;
uniform float u_elevation;
uniform vec2 u_pointer;
uniform float u_hover_mix;
uniform float u_pulse;
uniform float u_focus;
uniform float u_dust;
uniform float u_scale;
uniform vec3 u_pal_0;
uniform vec3 u_pal_1;
uniform vec3 u_pal_2;
uniform vec3 u_pal_3;
uniform vec3 u_pal_4;
uniform vec4 u_rect;
out vec4 frag_color;
float sd_round_box(vec2 p, vec2 half_size, float radius) {
    vec2 q = abs(p) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}
float ign_value(vec2 px) {
    return fract(52.9829189 * fract(dot(px, vec2(0.06711056, 0.00583715)))) - 0.5;
}
float hash12(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
vec3 linear_srgb_to_oklab(vec3 c) {
    float l = 0.4122214708 * c.r + 0.5363325363 * c.g + 0.0514459929 * c.b;
    float m = 0.2119034982 * c.r + 0.6806995451 * c.g + 0.1073969566 * c.b;
    float s = 0.0883024619 * c.r + 0.2817188376 * c.g + 0.6299787005 * c.b;
    float l_ = pow(max(l, 0.0), 1.0 / 3.0);
    float m_ = pow(max(m, 0.0), 1.0 / 3.0);
    float s_ = pow(max(s, 0.0), 1.0 / 3.0);
    return vec3(0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_, 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_, 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_);
}
vec3 oklab_to_linear_srgb(vec3 c) {
    float l_ = c.x + 0.3963377774 * c.y + 0.2158037573 * c.z;
    float m_ = c.x - 0.1055613458 * c.y - 0.0638541728 * c.z;
    float s_ = c.x - 0.0894841775 * c.y - 1.2914855480 * c.z;
    float l = l_ * l_ * l_;
    float m = m_ * m_ * m_;
    float s = s_ * s_ * s_;
    return vec3(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s);
}
vec3 mix_oklab(vec3 col_a, vec3 col_b, float t) {
    vec3 a_lin = pow(max(col_a, vec3(0.0)), vec3(2.2));
    vec3 b_lin = pow(max(col_b, vec3(0.0)), vec3(2.2));
    vec3 res_ok = mix(linear_srgb_to_oklab(a_lin), linear_srgb_to_oklab(b_lin), clamp(t, 0.0, 1.0));
    return pow(max(oklab_to_linear_srgb(res_ok), vec3(0.0)), vec3(1.0 / 2.2));
}
void main() {
    float s = max(u_scale, 0.5);
    vec2 px = gl_FragCoord.xy - u_rect.xy;
    vec2 res = max(u_resolution, vec2(1.0));
    vec2 lpx = px / s;
    float res_lw = res.x / s;
    float top_lpx = (res.y - px.y) / s;
    float d = sd_round_box(px - res * 0.5, res * 0.5, min(u_radius, min(res.x, res.y) * 0.5));
    float mask = 1.0 - smoothstep(-0.75, 0.75, d);
    vec2 grain_cell = floor(px * 0.5);
    vec2 grain_off = vec2(hash12(grain_cell), hash12(grain_cell + vec2(19.19, 7.31))) - 0.5;
    grain_off += vec2(ign_value(px), ign_value(px + vec2(37.0, 17.0))) * 0.7;
    float grain_strength = 0.042 + clamp(u_noise_amp, 0.0, 0.08) * 0.5;
    float fx = 0.5 + (u_focus - 0.5) * 0.24;
    float gu_x = lpx.x / max(res_lw, 1.0) + grain_off.x * grain_strength * 0.55;
    float gy = lpx.y + grain_off.y * grain_strength * 95.0;
    float breathe = sin(u_time * 1.25) * 3.0;
    vec2 fan_p = vec2((gu_x - fx) * res_lw * 0.42, gy + 48.0 + breathe);
    float fan_r = length(fan_p);
    float t = clamp((fan_r - 34.0 + 9.0 * u_pulse) / 86.0, 0.0, 1.0);
    vec3 col = u_pal_4;
    col = mix_oklab(col, u_pal_3, smoothstep(0.0, 0.3, t));
    col = mix_oklab(col, u_pal_2, smoothstep(0.24, 0.56, t));
    col = mix_oklab(col, u_pal_1, smoothstep(0.5, 0.8, t));
    col = mix_oklab(col, u_pal_0, smoothstep(0.75, 1.0, t));
    float sand = hash12(floor(px * 0.6)) - 0.5;
    float fan_glow = 1.0 - smoothstep(0.35, 1.0, t);
    col *= 1.0 + sand * (0.14 + 0.16 * fan_glow);
    col += u_pal_3 * sand * 0.06 * fan_glow;
    float lower_warmth = 1.0 - smoothstep(0.0, 44.0, lpx.y);
    col += u_pal_2 * lower_warmth * (0.08 + 0.1 * u_pulse) * (0.8 + 0.3 * u_hover_mix);
    float top_shade = 1.0 - (0.22 + 0.24 * u_dust) * exp(-pow((top_lpx - 13.0) / 20.0, 2.0));
    col *= top_shade * (1.0 + u_elevation * 0.03) * (1.0 + u_hover_mix * 0.04);
    float top_rim = 1.0 - smoothstep(0.0, 1.4, top_lpx * s);
    col += u_pal_3 * top_rim * u_bevel_strength * 0.18;
    float bot_rim = 1.0 - smoothstep(0.0, 1.4, px.y);
    col += u_pal_4 * bot_rim * u_bevel_strength * 0.24;
    col += vec3(ign_value(px)) * u_noise_amp * 0.6;
    col *= 0.86;
    col = clamp(col, vec3(0.0), vec3(1.0));
    frag_color = vec4(col * mask, mask);
}
"#;

pub const GLOW_FRAG: &str = r#"#version 330 core
uniform vec2 u_resolution;
uniform float u_time;
uniform float u_radius;
uniform float u_noise_amp;
uniform float u_bevel_strength;
uniform float u_glow_intensity;
uniform float u_elevation;
uniform vec2 u_pointer;
uniform float u_hover_mix;
uniform float u_pulse;
uniform float u_focus;
uniform float u_dust;
uniform float u_scale;
uniform vec3 u_pal_0;
uniform vec3 u_pal_1;
uniform vec3 u_pal_2;
uniform vec3 u_pal_3;
uniform vec3 u_pal_4;
uniform vec4 u_rect;
out vec4 frag_color;
float sd_round_box(vec2 p, vec2 half_size, float radius) {
    vec2 q = abs(p) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}
float ign_value(vec2 px) {
    return fract(52.9829189 * fract(dot(px, vec2(0.06711056, 0.00583715)))) - 0.5;
}
vec3 linear_srgb_to_oklab(vec3 c) {
    float l = 0.4122214708 * c.r + 0.5363325363 * c.g + 0.0514459929 * c.b;
    float m = 0.2119034982 * c.r + 0.6806995451 * c.g + 0.1073969566 * c.b;
    float s = 0.0883024619 * c.r + 0.2817188376 * c.g + 0.6299787005 * c.b;
    float l_ = pow(max(l, 0.0), 1.0 / 3.0);
    float m_ = pow(max(m, 0.0), 1.0 / 3.0);
    float s_ = pow(max(s, 0.0), 1.0 / 3.0);
    return vec3(0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_, 1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_, 0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_);
}
vec3 oklab_to_linear_srgb(vec3 c) {
    float l_ = c.x + 0.3963377774 * c.y + 0.2158037573 * c.z;
    float m_ = c.x - 0.1055613458 * c.y - 0.0638541728 * c.z;
    float s_ = c.x - 0.0894841775 * c.y - 1.2914855480 * c.z;
    float l = l_ * l_ * l_;
    float m = m_ * m_ * m_;
    float s = s_ * s_ * s_;
    return vec3(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s);
}
vec3 mix_oklab(vec3 col_a, vec3 col_b, float t) {
    vec3 a_lin = pow(max(col_a, vec3(0.0)), vec3(2.2));
    vec3 b_lin = pow(max(col_b, vec3(0.0)), vec3(2.2));
    vec3 res_ok = mix(linear_srgb_to_oklab(a_lin), linear_srgb_to_oklab(b_lin), clamp(t, 0.0, 1.0));
    return pow(max(oklab_to_linear_srgb(res_ok), vec3(0.0)), vec3(1.0 / 2.2));
}
void main() {
    float s = max(u_scale, 0.5);
    vec2 px = gl_FragCoord.xy - u_rect.xy;
    vec2 res = max(u_resolution, vec2(1.0));
    vec2 uv = px / res;
    float lh = px.y / s;
    float top_lpx = (res.y - px.y) / s;
    float d = sd_round_box(px - res * 0.5, res * 0.5, min(u_radius, min(res.x, res.y) * 0.5));
    float mask = 1.0 - smoothstep(-0.75, 0.75, d);
    vec3 col = u_pal_0;
    float reach = 106.0 + 10.0 * u_pulse;
    float band = pow(clamp(1.0 - lh / reach, 0.0, 1.0), 1.85);
    float fx = mix(0.5, u_focus, 0.55);
    float spot = exp(-pow((uv.x - fx) * 1.85, 2.0));
    float breath = 0.93 + 0.07 * sin(u_time * 1.1);
    float pulse_boost = 1.0 + (0.28 + 0.18 * u_dust) * u_pulse;
    float glow = band * (0.5 + 0.5 * spot) * pulse_boost * breath * clamp(0.85 + 0.3 * u_glow_intensity, 0.6, 1.6);
    col = mix_oklab(col, u_pal_1, clamp(glow * 0.85, 0.0, 1.0));
    col = mix_oklab(col, u_pal_2, clamp(pow(glow, 1.45) * 0.85, 0.0, 1.0));
    col = mix_oklab(col, u_pal_3, clamp(pow(glow, 2.4) * 0.7, 0.0, 0.85));
    col = mix_oklab(col, u_pal_4, clamp(pow(glow, 4.5) * 0.32, 0.0, 0.5));
    float text_shade = 1.0 - (0.16 + 0.2 * u_dust) * exp(-pow((top_lpx - 12.0) / 19.0, 2.0));
    col *= text_shade * (1.0 + u_hover_mix * 0.04);
    float rim = 1.0 - smoothstep(0.0, 1.3, -d);
    col += u_pal_3 * rim * u_bevel_strength * 0.22;
    float top_rim = 1.0 - smoothstep(0.0, 1.3, top_lpx * s);
    col += u_pal_4 * top_rim * u_bevel_strength * 0.12;
    col += vec3(ign_value(px)) * u_noise_amp * 0.65;
    col *= 0.86;
    col = clamp(col, vec3(0.0), vec3(1.0));
    frag_color = vec4(col * mask, mask);
}
"#;

#[derive(Clone, Copy)]
pub struct ShaderFrameData {
    pub time: f32,
    pub hover_mix: f32,
    pub pulse: f32,
    pub focus: f32,
    pub dust: f32,
    pub radius: f32,
    pub noise_amp: f32,
    pub bevel_strength: f32,
    pub glow_intensity: f32,
    pub elevation: f32,
    pub scale: f32,
    pub pal: [[f32; 3]; 5],
}

struct SharedGl {
    programs: HashMap<&'static str, glow::NativeProgram>,
    failed: HashSet<&'static str>,
    vao: Option<glow::NativeVertexArray>,
}

pub struct GpuShaderStage {
    gl: Arc<glow::Context>,
    shared: Arc<Mutex<SharedGl>>,
}

impl GpuShaderStage {
    pub fn new(gl: Arc<glow::Context>) -> Self {
        Self {
            gl,
            shared: Arc::new(Mutex::new(SharedGl {
                programs: HashMap::new(),
                failed: HashSet::new(),
                vao: None,
            })),
        }
    }

    pub fn draw(&self, painter: &Painter, rect: Rect, id: &'static str, frag: &'static str, frame: ShaderFrameData) {
        if rect.width() < 4.0 || rect.height() < 4.0 {
            return;
        }
        let gl = self.gl.clone();
        let shared = self.shared.clone();
        let cb = CallbackFn::new(move |info: egui::PaintCallbackInfo, _p: &eframe::egui_glow::Painter| {
            let handles = {
                let mut guard = shared.lock().unwrap_or_else(|err| err.into_inner());
                ensure_program(&gl, &mut guard, id, frag);
                ensure_vao(&gl, &mut guard);
                let prog = guard.programs.get(id).copied();
                let vao = guard.vao;
                (prog, vao)
            };
            let (Some(program), Some(vao)) = handles else {
                return;
            };
            let vp = info.viewport_in_pixels();
            unsafe {
                gl.viewport(vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px);
                gl.enable(glow::BLEND);
                gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
                gl.blend_func_separate(
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE_MINUS_DST_ALPHA,
                    glow::ONE,
                );
                gl.disable(glow::DEPTH_TEST);
                gl.disable(glow::CULL_FACE);
                gl.use_program(Some(program));
                bind_uniforms(
                    &gl,
                    program,
                    &frame,
                    vp.width_px as f32,
                    vp.height_px as f32,
                    vp.left_px as f32,
                    vp.from_bottom_px as f32,
                );
                gl.bind_vertex_array(Some(vao));
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
                gl.bind_vertex_array(None);
                gl.use_program(None);
            }
        });
        painter.add(egui::PaintCallback {
            rect,
            callback: Arc::new(cb),
        });
    }
}

fn ensure_program(
    gl: &glow::Context,
    guard: &mut SharedGl,
    id: &'static str,
    frag: &str,
) {
    if guard.programs.contains_key(id) || guard.failed.contains(id) {
        return;
    }
    match compile_program(gl, frag) {
        Ok(program) => {
            guard.programs.insert(id, program);
        }
        Err(err) => {
            eprintln!("gpu background {id} compile failed: {err}");
            guard.failed.insert(id);
        }
    }
}

fn ensure_vao(gl: &glow::Context, guard: &mut SharedGl) {
    if guard.vao.is_some() {
        return;
    }
    if let Ok(vao) = unsafe { gl.create_vertex_array() } {
        guard.vao = Some(vao);
    }
}

fn compile_program(gl: &glow::Context, frag_src: &str) -> Result<glow::NativeProgram, String> {
    unsafe {
        let program = gl.create_program().map_err(|e| e.to_string())?;
        let vs = compile_shader(gl, glow::VERTEX_SHADER, VERTEX_SRC)?;
        let fs = compile_shader(gl, glow::FRAGMENT_SHADER, frag_src)?;
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.link_program(program);
        let linked = gl.get_program_link_status(program);
        gl.detach_shader(program, vs);
        gl.detach_shader(program, fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        if !linked {
            let log = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(log);
        }
        Ok(program)
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    kind: u32,
    src: &str,
) -> Result<glow::NativeShader, String> {
    unsafe {
        let shader = gl.create_shader(kind).map_err(|e| e.to_string())?;
        gl.shader_source(shader, src);
        gl.compile_shader(shader);
        if !gl.get_shader_compile_status(shader) {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            return Err(log);
        }
        Ok(shader)
    }
}

fn bind_uniforms(
    gl: &glow::Context,
    program: glow::NativeProgram,
    f: &ShaderFrameData,
    w_px: f32,
    h_px: f32,
    left_px: f32,
    bottom_px: f32,
) {
    let set1 = |name: &str, v: f32| unsafe {
        if let Some(loc) = gl.get_uniform_location(program, name) {
            gl.uniform_1_f32(Some(&loc), v);
        }
    };
    set1("u_time", f.time);
    set1("u_radius", f.radius);
    set1("u_noise_amp", f.noise_amp);
    set1("u_bevel_strength", f.bevel_strength);
    set1("u_glow_intensity", f.glow_intensity);
    set1("u_elevation", f.elevation);
    set1("u_hover_mix", f.hover_mix);
    set1("u_pulse", f.pulse);
    set1("u_focus", f.focus);
    set1("u_dust", f.dust);
    set1("u_scale", f.scale);
    unsafe {
        if let Some(loc) = gl.get_uniform_location(program, "u_resolution") {
            gl.uniform_2_f32(Some(&loc), w_px, h_px);
        }
        if let Some(loc) = gl.get_uniform_location(program, "u_rect") {
            gl.uniform_4_f32(Some(&loc), left_px, bottom_px, w_px, h_px);
        }
        if let Some(loc) = gl.get_uniform_location(program, "u_pointer") {
            gl.uniform_2_f32(Some(&loc), f.focus, 0.5);
        }
        for (i, c) in f.pal.iter().enumerate() {
            let name = format!("u_pal_{i}");
            if let Some(loc) = gl.get_uniform_location(program, &name) {
                gl.uniform_3_f32(Some(&loc), c[0], c[1], c[2]);
            }
        }
    }
}

pub fn arc_palette(primary: Color32, secondary: Color32, eq: Color32) -> [[f32; 3]; 5] {
    let dark = Color32::from_rgb(14, 11, 17);
    [
        rgbf(dark),
        rgbf(lerp_color(dark, secondary, 0.85)),
        rgbf(lerp_color(secondary, primary, 0.62)),
        rgbf(primary),
        rgbf(eq),
    ]
}

pub fn glow_palette() -> [[f32; 3]; 5] {
    [
        rgbf(Color32::from_rgb(6, 10, 20)),
        rgbf(Color32::from_rgb(15, 39, 107)),
        rgbf(Color32::from_rgb(29, 86, 216)),
        rgbf(Color32::from_rgb(72, 163, 255)),
        rgbf(Color32::from_rgb(223, 244, 255)),
    ]
}

fn rgbf(c: Color32) -> [f32; 3] {
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]
}

impl super::state::CastApp {
    pub(crate) fn draw_gpu_themed_background(&mut self, ui: &mut egui::Ui, rect: Rect, kind: &str) {
        self.sync_background_level();
        let primary = self.anim_primary;
        let secondary = self.anim_secondary;
        let eq = self.anim_eq;
        let dust_active = self.voice_dust_active();
        let pulse = if dust_active {
            self.voice_dust.envelope()
        } else if matches!(self.status, super::Status::Recording) {
            self.current_level
        } else {
            0.0
        };
        let focus = if dust_active { self.voice_dust.focus_x() } else { 0.5 };
        let hovered = ui
            .ctx()
            .input(|i| i.pointer.hover_pos())
            .map(|pos| rect.contains(pos))
            .unwrap_or(false);
        let hover_mix = ui
            .ctx()
            .animate_bool_with_time(egui::Id::unique("gpu_bg_hover").with(kind), hovered, 0.25);
        let time = ui.ctx().input(|i| i.time) as f32;
        let dust_mix = ui
            .ctx()
            .animate_bool_with_time(egui::Id::unique("gpu_bg_dust").with(kind), dust_active, 0.3);
        let ppp = ui.ctx().pixels_per_point();
        let (id, frag, pal) = if kind == "arc" {
            ("arc_fan_grain", ARC_FRAG, arc_palette(primary, secondary, eq))
        } else {
            ("underglow_card", GLOW_FRAG, glow_palette())
        };
        if let Some(gpu) = self.backgrounds.gpu.as_ref() {
            gpu.draw(
                ui.painter(),
                rect,
                id,
                frag,
                ShaderFrameData {
                    time,
                    hover_mix: if hovered { hover_mix } else { 0.0 },
                    pulse,
                    focus,
                    dust: dust_mix,
                    radius: CARD_R as f32 * ppp,
                    noise_amp: 0.02,
                    bevel_strength: 1.0,
                    glow_intensity: 0.85,
                    elevation: 0.6,
                    scale: ppp,
                    pal,
                },
            );
        } else {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(CARD_R),
                Color32::from_rgb(13, 14, 20),
            );
        }
    }
}
