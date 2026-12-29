use glow::HasContext;
use std::collections::HashMap;

pub const SIZES: [f32; 2] = [32.0, 17.0];
pub const HALO: f32 = 1.8;
const ICON: f32 = 76.0;

const UI_VS: &str = "
attribute vec2 p; attribute vec2 t; attribute vec4 c;
uniform vec2 view; varying vec2 vt; varying vec4 vc;
void main() { vt = t; vc = c; gl_Position = vec4(p.x / view.x * 2.0 - 1.0, 1.0 - p.y / view.y * 2.0, 0.0, 1.0); }
";
const UI_FS: &str = "
precision mediump float;
uniform sampler2D tex; varying vec2 vt; varying vec4 vc;
void main() { gl_FragColor = vec4(vc.rgb, vc.a * texture2D(tex, vt).r); }
";
const PIC_FS: &str = "
precision mediump float;
uniform sampler2D tex; uniform vec3 shape; varying vec2 vt; varying vec4 vc;
void main() {
    vec2 d = abs(vt - 0.5) * 2.0 * shape.xy - shape.xy + shape.z;
    gl_FragColor = vec4(texture2D(tex, vt).rgb, vc.a * clamp(shape.z + 0.5 - length(max(d, 0.0)), 0.0, 1.0));
}
";
const BG_VS: &str = "
attribute vec2 p;
void main() { gl_Position = vec4(p, 0.0, 1.0); }
";
const BG_FS: &str = "
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 res; uniform float time; uniform vec3 base; uniform float style; uniform float pic; uniform sampler2D photo; uniform vec2 reveal;
float motes(vec2 p, float t, float glint) {
    vec2 cell = floor(p);
    float h = fract(sin(dot(cell, vec2(127.1, 311.7))) * 43758.5453);
    vec2 o = vec2(h, fract(h * 17.13)) * 0.56 - 0.28 + 0.08 * vec2(sin(t * 0.36 + h * 40.0), cos(t * 0.28 + h * 30.0));
    float d = length(fract(p) - 0.5 - o);
    float flare = glint * pow(max(sin(t * 0.23 + h * 90.0), 0.0), 40.0);
    return ((1.0 - smoothstep(0.0, 0.05 + 0.07 * fract(h * 7.0), d)) * (0.55 + 0.45 * sin(t * 0.7 + h * 50.0) + flare * 2.0) + flare * exp(-d * d * 60.0)) * step(0.7, h);
}
void main() {
    vec2 uv = gl_FragCoord.xy / res;
    float x = uv.x * res.x / res.y;
    float t = time;
    vec3 col = mix(base * 0.22, base * 1.05 + 0.06, smoothstep(-0.1, 1.1, uv.y * 0.8 + uv.x * 0.25));
    col = mix(col, texture2D(photo, vec2(uv.x, 1.0 - uv.y)).rgb * 0.9, pic);
    vec3 plain = col;
    vec3 hue = base / max(max(base.r, base.g), max(base.b, 0.02));
    float light = 0.0;
    if (style == 1.0) {
        float mid = 0.43 + 0.08 * sin(x * 1.3 + t * 0.21) + 0.035 * sin(x * 3.1 - t * 0.17);
        float spread = 0.075 * sin(x * 0.9 - t * 0.13) + 0.02;
        float d = (uv.y - mid) / max(abs(spread), 0.004);
        float sheet = smoothstep(1.15, 0.9, abs(d)) * 0.09;
        float e1 = abs(uv.y - mid - spread);
        float e2 = abs(uv.y - mid + spread);
        float e3 = abs(uv.y - mid - spread * 0.35);
        float lines = exp(-e1 * e1 * 60000.0) * 0.55 + exp(-e2 * e2 * 60000.0) * 0.4 + exp(-e3 * e3 * 120000.0) * 0.22;
        float haze = exp(-(uv.y - mid) * (uv.y - mid) * 40.0) * 0.12;
        float mid2 = 0.36 + 0.06 * sin(x * 1.7 - t * 0.11 + 2.0);
        float e4 = abs(uv.y - mid2);
        float faint = exp(-e4 * e4 * 30000.0) * 0.25;
        float shimmer = 0.75 + 0.25 * sin(x * 2.2 + t * 0.29);
        light = (sheet + lines) * shimmer + haze + faint;
    }
    if (style == 2.0) {
        col *= 0.85 + 0.3 * uv.y;
        for (int i = 0; i < 6; i++) {
            float f = float(i);
            float e = uv.y - 0.18 - 0.03 * f - 0.05 * sin(x * (0.9 + 0.13 * f) + t * (0.12 + 0.02 * f) + f * 1.7) - 0.02 * sin(x * 2.3 - t * 0.2 + f);
            float fade = 0.5 + 0.5 * sin(x * 1.3 + f * 2.1 - t * 0.15);
            light += exp(-e * e * 50000.0) * (0.08 + 0.3 * fade * fade) + exp(-e * e * 2500.0) * 0.02 * fade;
        }
    }
    if (style == 3.0) {
        float e = uv.y - 0.36 - 0.07 * sin(x * 0.9 + t * 0.1) - 0.025 * sin(x * 2.1 - t * 0.14);
        float below = 1.0 - smoothstep(-0.003, 0.003, e);
        float lift = 0.45 + 0.5 * exp(e * 5.0);
        col = mix(col, mix(base * lift + 0.04, col * (lift + 0.1), pic), below * 0.85);
        light += exp(-e * e * 12000.0) * 0.2 + below * exp(e * 14.0) * 0.1;
    }
    if (style == 4.0) {
        float mid = 0.42 + 0.1 * sin(x * 1.1 + t * 0.19) + 0.03 * sin(x * 2.7 - t * 0.23);
        float twist = x * 2.1 - t * 0.27;
        float w = 0.11 * sin(twist);
        float bright = 0.06 + 0.26 * abs(sin(twist));
        for (int i = 0; i < 8; i++) {
            float k = float(i) / 7.0 - 0.5;
            float e = uv.y - mid - w * k - 0.006 * k * sin(x * 3.0 + t * 0.4);
            light += exp(-e * e * 80000.0) * bright * (0.7 + 0.6 * abs(k));
        }
        float dy = uv.y - mid;
        light += exp(-dy * dy * 120.0) * 0.07 + motes(gl_FragCoord.xy / res.y * 16.0 + vec2(t * 0.3, t * 0.1), t * 2.5, 0.0) * exp(-dy * dy * 60.0);
    }
    if (style == 5.0) {
        col = col * 0.8 + 0.12;
        for (int i = 0; i < 5; i++) {
            float f = float(i);
            float d = (uv.y - 0.12 - 0.15 * f - 0.08 * sin(x * (0.6 + 0.15 * f) + t * (0.07 + 0.03 * f) + f * 2.4)) / (0.07 + 0.03 * sin(x * 0.8 - t * 0.09 + f));
            light += (1.0 - smoothstep(0.7, 1.0, abs(d))) * (0.08 + 0.04 * sin(x * 1.1 + f + t * 0.1)) + exp(-(d - 1.0) * (d - 1.0) * 60.0) * 0.05;
        }
    }
    if (style == 6.0) {
        col *= 0.7;
        vec3 glow = vec3(0.0);
        for (int i = 0; i < 3; i++) {
            float f = float(i);
            vec2 q = vec2(x - (0.4 + 0.55 * f + 0.15 * sin(t * 0.05 + f)) * res.x / res.y, uv.y + 0.9 + 0.25 * f);
            float e = length(q) - 1.25 - 0.12 * f - 0.03 * sin(t * 0.13 + f * 2.0);
            glow += (exp(-e * e * 6000.0) * 0.7 + exp(-e * e * 600.0) * 0.15 + exp(-e * e * 60.0) * 0.06) * (0.6 + 0.4 * sin(x * 2.0 + t * 0.3 + f * 2.0));
        }
        col += mix(hue, vec3(1.0), 0.45) * glow;
    }
    if (style == 7.0) {
        light += motes(gl_FragCoord.xy / res.y * 12.0 + vec2(t * 0.08, -t * 0.05), t * 0.8, 1.0) * 0.4;
    }
    col = mix(plain, col + vec3(1.0, 0.98, 0.94) * light, reveal.y);
    vec2 v = uv - vec2(0.5, 0.55);
    col *= 1.0 - dot(v, v) * 0.55;
    col *= reveal.x;
    col += (fract(52.9829 * fract(dot(gl_FragCoord.xy, vec2(0.0671106, 0.0058372)))) - 0.5) / 255.0;
    gl_FragColor = vec4(col, 1.0);
}
";

pub struct Glyph {
    pub uv: [f32; 4],
    pub w: f32,
    pub h: f32,
    pub x: f32,
    pub y: f32,
    pub adv: f32,
}

pub struct Atlas {
    pub tex: glow::Texture,
    pub glyphs: Vec<HashMap<char, Glyph>>,
    pub caps: Vec<f32>,
    pub icons: HashMap<&'static str, ([f32; 4], [f32; 4])>,
    pub scale: f32,
    pub base: [f32; 3],
}

pub struct Picture {
    at: i32,
    tex: glow::Texture,
    size: f32,
    round: f32,
}

pub struct Gfx {
    pub gl: glow::Context,
    ui: glow::Program,
    pic: glow::Program,
    bg: glow::Program,
    vbo: glow::Buffer,
    tri: glow::Buffer,
    pub reveal: [f32; 2],
}

fn circle(x: f32, y: f32, r: f32) -> f32 {
    x.hypot(y) - r
}

fn rbox(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = x.abs() - w + r;
    let qy = y.abs() - h + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (px, py, bx, by) = (x - a.0, y - a.1, b.0 - a.0, b.1 - a.1);
    let h = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    (px - bx * h).hypot(py - by * h) - r
}

fn arc(x: f32, y: f32, r: f32) -> f32 {
    (circle(x, y, r).abs() - 0.07).max(y.abs() - x * 1.1)
}

type Sdf = fn(f32, f32) -> f32;

const ICONS: [(&str, Sdf); 43] = [
    ("gear", |x, y| {
        let k = std::f32::consts::TAU / 8.0;
        let a = y.atan2(x);
        let a = a - (a / k).round() * k;
        let r = x.hypot(y);
        circle(x, y, 0.6).min(rbox(r * a.cos() - 0.72, r * a.sin(), 0.17, 0.14, 0.05)).max(-circle(x, y, 0.24))
    }),
    ("pad", |x, y| {
        let body = rbox(x, y - 0.08, 0.9, 0.36, 0.3).min(circle(x - 0.52, y + 0.28, 0.32)).min(circle(x + 0.52, y + 0.28, 0.32));
        let dpad = rbox(x + 0.5, y - 0.04, 0.18, 0.06, 0.02).min(rbox(x + 0.5, y - 0.04, 0.06, 0.18, 0.02));
        let btn = circle(x - 0.42, y - 0.14, 0.08).min(circle(x - 0.6, y + 0.04, 0.08));
        body.max(-dpad).max(-btn)
    }),
    ("globe", |x, y| {
        let ring = circle(x, y, 0.8).abs() - 0.09;
        let meridian = ((x / 0.4).hypot(y / 0.8) - 1.0).abs() * 0.4 - 0.06;
        let lines = seg(x, y, (0.0, -0.8), (0.0, 0.8), 0.06).min(seg(x, y, (-0.8, 0.0), (0.8, 0.0), 0.06));
        ring.min(meridian.max(circle(x, y, 0.8))).min(lines)
    }),
    ("note", |x, y| {
        let heads = ((x + 0.42) / 1.25).hypot(y + 0.56).min(((x - 0.44) / 1.25).hypot(y + 0.4)) - 0.22;
        let stems = seg(x, y, (-0.2, -0.54), (-0.2, 0.52), 0.07).min(seg(x, y, (0.66, -0.38), (0.66, 0.7), 0.07));
        heads.min(stems).min(seg(x, y, (-0.2, 0.52), (0.66, 0.7), 0.14))
    }),
    ("film", |x, y| {
        let holes = rbox(x.abs() - 0.68, (y + 0.92).rem_euclid(0.46) - 0.23, 0.09, 0.1, 0.02);
        rbox(x, y, 0.9, 0.72, 0.1).max(-holes).max(-rbox(x, y, 0.44, 0.52, 0.04))
    }),
    ("shuffle", |x, y| {
        let tip = |y: f32| seg(x, y, (0.52, 0.24), (0.8, 0.0), 0.09).min(seg(x, y, (0.52, -0.24), (0.8, 0.0), 0.09));
        let line = |y: f32| seg(x, y, (-0.8, 0.45), (-0.42, 0.45), 0.09).min(seg(x, y, (-0.42, 0.45), (0.3, -0.45), 0.09)).min(seg(x, y, (0.3, -0.45), (0.76, -0.45), 0.09));
        line(y).min(line(-y)).min(tip(y - 0.45)).min(tip(y + 0.45))
    }),
    ("repeat", |x, y| {
        let half = |x: f32, y: f32| {
            let bar = seg(x, y, (-0.76, 0.05), (-0.76, 0.42), 0.09).min(seg(x, y, (-0.76, 0.42), (0.76, 0.42), 0.09));
            bar.min(seg(x, y, (0.5, 0.68), (0.78, 0.42), 0.09)).min(seg(x, y, (0.5, 0.16), (0.78, 0.42), 0.09))
        };
        half(x, y).min(half(-x, -y))
    }),
    ("user", |x, y| circle(x, y - 0.38, 0.36).min(rbox(x, y + 0.62, 0.66, 0.5, 0.4).max(-0.8 - y))),
    ("search", |x, y| (circle(x + 0.16, y - 0.16, 0.5).abs() - 0.1).min(seg(x, y, (0.24, -0.24), (0.74, -0.74), 0.12))),
    ("play", |x, y| (-0.5 - x).max((x - 0.7) * 0.5 + y.abs() * 0.866)),
    ("pause", |x, y| rbox(x.abs() - 0.32, y, 0.17, 0.62, 0.05)),
    ("cross", |x, y| seg(x, y, (-0.62, -0.62), (0.62, 0.62), 0.14).min(seg(x, y, (-0.62, 0.62), (0.62, -0.62), 0.14))),
    ("circle", |x, y| circle(x, y, 0.7).abs() - 0.14),
    ("square", |x, y| rbox(x, y, 0.64, 0.64, 0.04).abs() - 0.14),
    ("triangle", |x, y| seg(x, y, (0.0, 0.72), (0.76, -0.6), 0.14).min(seg(x, y, (0.76, -0.6), (-0.76, -0.6), 0.14)).min(seg(x, y, (-0.76, -0.6), (0.0, 0.72), 0.14))),
    ("clock", |x, y| {
        (circle(x, y, 0.8).abs() - 0.09).min(seg(x, y, (0.0, 0.0), (0.0, 0.5), 0.075)).min(seg(x, y, (0.0, 0.0), (0.34, -0.12), 0.075))
    }),
    ("power", |x, y| {
        (circle(x, y, 0.64).abs() - 0.1).max(-rbox(x, y - 0.6, 0.26, 0.5, 0.0)).min(seg(x, y, (0.0, 0.05), (0.0, 0.84), 0.1))
    }),
    ("disc", |x, y| circle(x, y, 0.86).max(-circle(x, y, 0.16)).max(-(circle(x, y, 0.42).abs() - 0.03))),
    ("cart", |x, y| {
        rbox(x, y, 0.64, 0.84, 0.1).max(-rbox(x - 0.64, y - 0.84, 0.18, 0.18, 0.0)).max(-(rbox(x, y - 0.12, 0.42, 0.4, 0.06).abs() - 0.04))
    }),
    ("screen", |x, y| {
        rbox(x, y - 0.14, 0.9, 0.6, 0.1).max(-rbox(x, y - 0.16, 0.74, 0.44, 0.03)).min(seg(x, y, (0.0, -0.5), (0.0, -0.72), 0.08)).min(seg(x, y, (-0.36, -0.76), (0.36, -0.76), 0.07))
    }),
    ("sound", |x, y| {
        let cone = (-0.62 - x).max(x + 0.12).max((y.abs() - 0.2 - (x + 0.62) * 0.75) * 0.8);
        cone.min(arc(x + 0.1, y, 0.42)).min(arc(x + 0.1, y, 0.74))
    }),
    ("wifi", |x, y| arc(y + 0.62, x, 0.5).min(arc(y + 0.62, x, 0.95)).min(circle(x, y + 0.56, 0.13))),
    ("bluetooth", |x, y| {
        let upper = seg(x, y, (-0.42, -0.42), (0.4, 0.42), 0.08).min(seg(x, y, (0.4, 0.42), (0.0, 0.84), 0.08));
        let lower = seg(x, y, (-0.42, 0.42), (0.4, -0.42), 0.08).min(seg(x, y, (0.4, -0.42), (0.0, -0.84), 0.08));
        upper.min(lower).min(seg(x, y, (0.0, -0.84), (0.0, 0.84), 0.08))
    }),
    ("headphones", |x, y| {
        let band = (circle(x, y + 0.06, 0.7).abs() - 0.08).max(-0.06 - y);
        band.min(rbox(x + 0.66, y + 0.34, 0.16, 0.34, 0.08)).min(rbox(x - 0.66, y + 0.34, 0.16, 0.34, 0.08))
    }),
    ("signal1", |x, y| circle(x, y + 0.55, 0.13).min(arc(y + 0.61, x, 0.45))),
    ("signal2", |x, y| circle(x, y + 0.55, 0.13).min(arc(y + 0.61, x, 0.45)).min(arc(y + 0.61, x, 0.85))),
    ("signal3", |x, y| circle(x, y + 0.55, 0.13).min(arc(y + 0.61, x, 0.45)).min(arc(y + 0.61, x, 0.85)).min(arc(y + 0.61, x, 1.25))),
    ("wifioff", |x, y| {
        let bars = circle(x, y + 0.55, 0.13).min(arc(y + 0.61, x, 0.45)).min(arc(y + 0.61, x, 0.85)).min(arc(y + 0.61, x, 1.25));
        bars.max(-seg(x, y, (-0.75, 0.65), (0.75, -0.85), 0.2)).min(seg(x, y, (-0.75, 0.65), (0.75, -0.85), 0.08))
    }),
    ("close", |x, y| (circle(x, y, 0.8).abs() - 0.08).min(seg(x, y, (-0.3, -0.3), (0.3, 0.3), 0.08)).min(seg(x, y, (-0.3, 0.3), (0.3, -0.3), 0.08))),
    ("info", |x, y| {
        (circle(x, y, 0.84).abs() - 0.08).min(circle(x, y - 0.38, 0.1)).min(seg(x, y, (0.0, -0.44), (0.0, 0.1), 0.085))
    }),
    ("folder", |x, y| rbox(x, y + 0.1, 0.86, 0.6, 0.1).min(rbox(x + 0.46, y - 0.52, 0.4, 0.16, 0.08))),
    ("moon", |x, y| circle(x, y, 0.74).max(-circle(x - 0.36, y - 0.3, 0.6))),
    ("restart", |x, y| {
        let ring = (circle(x, y, 0.64).abs() - 0.1).max(-rbox(x - 0.56, y - 0.6, 0.5, 0.45, 0.0));
        let head = (0.04 - x).max((x - 0.04) * 0.6 + (y - 0.64).abs() * 0.8 - 0.26);
        ring.min(head)
    }),
    ("plug", |x, y| rbox(x, y - 0.06, 0.5, 0.3, 0.12).min(rbox(x - 0.22, y - 0.56, 0.07, 0.22, 0.03)).min(rbox(x + 0.22, y - 0.56, 0.07, 0.22, 0.03)).min(seg(x, y, (0.0, -0.2), (0.0, -0.86), 0.09))),
    ("battery", |x, y| (rbox(x + 0.06, y, 0.8, 0.42, 0.1).abs() - 0.07).min(rbox(x - 0.86, y, 0.06, 0.16, 0.03))),
    ("solid", |x, y| rbox(x, y, 1.2, 1.2, 0.0)),
    ("swatch", |x, y| circle(x, y, 0.8)),
    ("round", |x, y| circle(x, y, 1.0)),
    ("usb", |x, y| {
        let head = (0.52 - y).max((x.abs() * 0.34 + (y - 0.52) * 0.2 - 0.068) / 0.39);
        let left = seg(x, y, (0.0, -0.3), (-0.4, 0.0), 0.07).min(seg(x, y, (-0.4, 0.0), (-0.4, 0.18), 0.07)).min(circle(x + 0.4, y - 0.3, 0.13));
        let right = seg(x, y, (0.0, -0.46), (0.4, -0.16), 0.07).min(seg(x, y, (0.4, -0.16), (0.4, 0.04), 0.07)).min(rbox(x - 0.4, y - 0.14, 0.12, 0.12, 0.02));
        seg(x, y, (0.0, -0.66), (0.0, 0.56), 0.07).min(head).min(circle(x, y + 0.74, 0.16)).min(left).min(right)
    }),
    ("palette", |x, y| {
        let holes = circle(x - 0.36, y + 0.34, 0.17).min(circle(x + 0.38, y - 0.2, 0.13)).min(circle(x - 0.02, y - 0.44, 0.13)).min(circle(x + 0.46, y + 0.24, 0.13));
        circle(x, y, 0.84).max(-holes)
    }),
    ("picture", |x, y| {
        let hills = (y + 0.5 - (x * 3.0).sin() * 0.14 - x * 0.12).max(rbox(x, y, 0.72, 0.52, 0.04));
        (rbox(x, y, 0.86, 0.66, 0.1).abs() - 0.08).min(hills).min(circle(x - 0.38, y - 0.24, 0.13))
    }),
    ("wave", |x, y| {
        let s = (x * 4.0).sin() * 0.16;
        ((y - 0.28 - s).abs().min((y + 0.02 - s).abs()).min((y + 0.32 - s).abs()) * 0.8 - 0.06).max(x.abs() - 0.84)
    }),
    ("handheld", |x, y| {
        let body = rbox(x, y, 0.92, 0.5, 0.22);
        let cut = rbox(x, y, 0.42, 0.3, 0.03).min(circle(x + 0.66, y, 0.09)).min(circle(x - 0.62, y - 0.1, 0.07)).min(circle(x - 0.74, y + 0.08, 0.07));
        body.max(-cut)
    }),
];

impl Gfx {
    pub fn new(gl: glow::Context) -> Gfx {
        unsafe {
            let link = |vs: &str, fs: &str, attrs: &[&str]| {
                let p = gl.create_program().unwrap();
                for (kind, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                    let s = gl.create_shader(kind).unwrap();
                    gl.shader_source(s, src);
                    gl.compile_shader(s);
                    assert!(gl.get_shader_compile_status(s), "{}", gl.get_shader_info_log(s));
                    gl.attach_shader(p, s);
                }
                for (i, a) in attrs.iter().enumerate() {
                    gl.bind_attrib_location(p, i as u32, a);
                }
                gl.link_program(p);
                assert!(gl.get_program_link_status(p), "{}", gl.get_program_info_log(p));
                p
            };
            let ui = link(UI_VS, UI_FS, &["p", "t", "c"]);
            let pic = link(UI_VS, PIC_FS, &["p", "t", "c"]);
            let bg = link(BG_VS, BG_FS, &["p"]);
            let tri = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(tri));
            let verts: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(&verts), glow::STATIC_DRAW);
            let vbo = gl.create_buffer().unwrap();
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
            Gfx { gl, ui, pic, bg, vbo, tri, reveal: [1.0, 1.0] }
        }
    }

    pub fn atlas(&self, font: &fontdue::Font, scale: f32) -> Atlas {
        let size = if scale > 1.1 { 4096 } else { 2048 };
        let mut px = vec![0u8; size * size];
        let (mut cx, mut cy, mut row) = (1, 1, 0);
        let mut place = |w: usize, h: usize, data: &[u8]| {
            if cx + w + 2 > size {
                cx = 1;
                cy += row + 2;
                row = 0;
            }
            for j in 0..h {
                px[(cy + j) * size + cx..][..w].copy_from_slice(&data[j * w..][..w]);
            }
            let f = size as f32;
            let uv = [cx as f32 / f, cy as f32 / f, (cx + w) as f32 / f, (cy + h) as f32 / f];
            cx += w + 2;
            row = row.max(h);
            uv
        };
        let mut glyphs = vec![];
        let mut caps = vec![];
        for sz in SIZES {
            let row: HashMap<char, Glyph> = (' '..='~')
                .chain('\u{a0}'..='\u{17f}')
                .chain('\u{370}'..='\u{45f}')
                .chain('\u{2010}'..='\u{2026}')
                .filter(|&c| font.lookup_glyph_index(c) > 0)
                .map(|c| {
                    let (m, bmp) = font.rasterize(c, sz * scale);
                    let uv = place(m.width, m.height, &bmp);
                    (c, Glyph { uv, w: m.width as f32, h: m.height as f32, x: m.xmin as f32, y: m.ymin as f32, adv: m.advance_width })
                })
                .collect();
            caps.push(font.metrics('H', sz * scale).height as f32);
            glyphs.push(row);
        }
        let mut icons = HashMap::new();
        for (name, sdf) in ICONS {
            let n = (ICON * scale).round() as usize;
            let g = (n as f32 * HALO * 0.6) as usize;
            let sharp: Vec<u8> = (0..n * n)
                .map(|i| {
                    let x = ((i % n) as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                    let y = 1.0 - ((i / n) as f32 + 0.5) / n as f32 * 2.0;
                    ((0.5 - sdf(x, y) * n as f32 / 2.0).clamp(0.0, 1.0) * 255.0) as u8
                })
                .collect();
            let halo: Vec<u8> = (0..g * g)
                .map(|i| {
                    let x = (((i % g) as f32 + 0.5) / g as f32 * 2.0 - 1.0) * HALO;
                    let y = (1.0 - ((i / g) as f32 + 0.5) / g as f32 * 2.0) * HALO;
                    let d = sdf(x, y).max(0.0);
                    ((-d * d * 5.0).exp() * 255.0) as u8
                })
                .collect();
            icons.insert(name, (place(n, n, &sharp), place(g, g, &halo)));
        }
        unsafe {
            let gl = &self.gl;
            let tex = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let fmt = glow::LUMINANCE;
            gl.tex_image_2d(glow::TEXTURE_2D, 0, fmt as i32, size as i32, size as i32, 0, fmt, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&px)));
            Atlas { tex, glyphs, caps, icons, scale, base: [0.0; 3] }
        }
    }

    pub fn texture(&self, img: &image::RgbImage) -> glow::Texture {
        let gl = &self.gl;
        unsafe {
            let t = gl.create_texture().unwrap();
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (p, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
            }
            let (w, h) = img.dimensions();
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB as i32, w as i32, h as i32, 0, glow::RGB, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(img)));
            t
        }
    }

    pub fn draw(&self, res: (u32, u32), view: (f32, f32), time: f32, base: [f32; 3], style: f32, photo: Option<glow::Texture>, tex: glow::Texture, verts: &[f32], pictures: &[Picture]) {
        let gl = &self.gl;
        unsafe {
            gl.viewport(0, 0, res.0 as i32, res.1 as i32);
            gl.use_program(Some(self.bg));
            gl.uniform_2_f32(gl.get_uniform_location(self.bg, "res").as_ref(), res.0 as f32, res.1 as f32);
            gl.uniform_1_f32(gl.get_uniform_location(self.bg, "time").as_ref(), time);
            gl.uniform_3_f32(gl.get_uniform_location(self.bg, "base").as_ref(), base[0], base[1], base[2]);
            gl.uniform_1_f32(gl.get_uniform_location(self.bg, "style").as_ref(), style);
            gl.uniform_1_f32(gl.get_uniform_location(self.bg, "pic").as_ref(), photo.is_some() as u8 as f32);
            gl.uniform_2_f32_slice(gl.get_uniform_location(self.bg, "reveal").as_ref(), &self.reveal);
            gl.bind_texture(glow::TEXTURE_2D, photo);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.tri));
            gl.enable_vertex_attrib_array(0);
            gl.disable_vertex_attrib_array(1);
            gl.disable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.use_program(Some(self.ui));
            gl.uniform_2_f32(gl.get_uniform_location(self.ui, "view").as_ref(), view.0, view.1);
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(verts), glow::STREAM_DRAW);
            for (i, (n, off)) in [(2, 0), (2, 8), (4, 16)].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, n, glow::FLOAT, false, 32, off);
            }
            let mut from = 0;
            for p in pictures {
                gl.draw_arrays(glow::TRIANGLES, from, p.at - from);
                gl.use_program(Some(self.pic));
                gl.uniform_2_f32(gl.get_uniform_location(self.pic, "view").as_ref(), view.0, view.1);
                gl.uniform_3_f32(gl.get_uniform_location(self.pic, "shape").as_ref(), p.size / 2.0, p.size / 2.0, p.round);
                gl.bind_texture(glow::TEXTURE_2D, Some(p.tex));
                gl.draw_arrays(glow::TRIANGLES, p.at, 6);
                gl.use_program(Some(self.ui));
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                from = p.at + 6;
            }
            gl.draw_arrays(glow::TRIANGLES, from, verts.len() as i32 / 8 - from);
        }
    }
}

fn bytes(v: &[f32]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4) }
}

pub fn quad(v: &mut Vec<f32>, r: [f32; 4], uv: [f32; 4], c: [f32; 4]) {
    let (x0, y0, x1, y1) = (r[0], r[1], r[0] + r[2], r[1] + r[3]);
    for (x, y, u, w) in [(x0, y0, uv[0], uv[1]), (x1, y0, uv[2], uv[1]), (x1, y1, uv[2], uv[3]), (x0, y0, uv[0], uv[1]), (x1, y1, uv[2], uv[3]), (x0, y1, uv[0], uv[3])] {
        v.extend_from_slice(&[x, y, u, w, c[0], c[1], c[2], c[3]]);
    }
}

pub fn picture(v: &mut Vec<f32>, list: &mut Vec<Picture>, tex: glow::Texture, x: f32, y: f32, size: f32, round: f32, k: f32) {
    list.push(Picture { at: v.len() as i32 / 8, tex, size, round });
    quad(v, [x, y, size, size], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, k]);
}

pub fn fit(a: &Atlas, s: &str, size: usize, k: f32, room: f32) -> String {
    let wide = |s: &str| text(&mut vec![], a, s, 0.0, 0.0, size, k, [0.0; 4], 0.0) > room;
    let mut out = s.to_string();
    let long = wide(s);
    while long && !out.is_empty() && wide(&format!("{out}…")) {
        out.pop();
    }
    if long {
        out.push('…');
    }
    out
}

pub fn accent(a: &Atlas, alpha: f32) -> [f32; 4] {
    [a.base[0] * 0.8, a.base[1] * 0.8, a.base[2] * 0.8, alpha]
}

pub fn rounded(v: &mut Vec<f32>, a: &Atlas, rect: [f32; 4], r: f32, c: [f32; 4]) {
    let [x, y, w, h] = rect;
    let [u0, v0, u1, v1] = a.icons["round"].0;
    let (um, vm) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
    let fill = [um, vm, um, vm];
    quad(v, [x + r, y, w - 2.0 * r, h], fill, c);
    quad(v, [x, y + r, r, h - 2.0 * r], fill, c);
    quad(v, [x + w - r, y + r, r, h - 2.0 * r], fill, c);
    quad(v, [x, y, r, r], [u0, v0, um, vm], c);
    quad(v, [x + w - r, y, r, r], [um, v0, u1, vm], c);
    quad(v, [x, y + h - r, r, r], [u0, vm, um, v1], c);
    quad(v, [x + w - r, y + h - r, r, r], [um, vm, u1, v1], c);
}

pub fn panel(v: &mut Vec<f32>, a: &Atlas, rect: [f32; 4], r: f32, k: f32) {
    let [x, y, w, h] = rect;
    for grow in [1.0, 3.0, 5.0, 7.0] {
        rounded(v, a, [x - grow, y - grow + 3.0, w + 2.0 * grow, h + 2.0 * grow], r + grow, [0.0, 0.0, 0.0, 0.05 * k]);
    }
    rounded(v, a, [x - 1.0, y - 1.0, w + 2.0, h + 2.0], r + 1.0, [0.24, 0.25, 0.27, k]);
    rounded(v, a, rect, r, [0.055, 0.063, 0.082, k]);
}

pub fn hints(v: &mut Vec<f32>, a: &Atlas, list: &[(&str, &str)], cx: f32, y: f32, k: f32) {
    let colors = [("cross", [0.56, 0.71, 1.0, k]), ("circle", [1.0, 0.6, 0.6, k]), ("square", [0.94, 0.63, 0.82, k]), ("triangle", [0.5, 0.88, 0.72, k])];
    let width = |s: &str| text(&mut vec![], a, s, 0.0, 0.0, 1, 0.85, [0.0; 4], 0.0);
    let color = |name: &str| colors.iter().find(|c| c.0 == name).map(|c| c.1);
    let key = |name: &str| if color(name).is_some() { 14.0 } else { width(name) + 14.0 };
    let total = list.iter().map(|(n, l)| key(n) + width(l) + 24.0).sum::<f32>() - 18.0;
    let mut x = cx - total / 2.0;
    for (name, label) in list {
        if let Some(c) = color(name) {
            icon(v, a, name, x + 7.0, y, 14.0, c, 0.0);
        }
        if color(name).is_none() {
            rounded(v, a, [x, y - 9.0, key(name), 18.0], 6.0, [1.0, 1.0, 1.0, 0.2 * k]);
            text(v, a, name, x + 7.0, y, 1, 0.85, [1.0, 1.0, 1.0, 0.9 * k], 0.0);
        }
        x += key(name) + 6.0;
        text(v, a, label, x, y, 1, 0.85, [1.0, 1.0, 1.0, 0.7 * k], 0.0);
        x += width(label) + 18.0;
    }
}

pub fn icon(v: &mut Vec<f32>, a: &Atlas, name: &str, x: f32, y: f32, size: f32, c: [f32; 4], glow: f32) {
    let (sharp, halo) = a.icons.get(name).or_else(|| a.icons.get("folder")).unwrap();
    let h = size * HALO;
    quad(v, [x - h / 2.0, y - h / 2.0, h, h], *halo, [1.0, 1.0, 1.0, glow]);
    quad(v, [x - size / 2.0, y - size / 2.0, size, size], *sharp, c);
}

pub fn text(v: &mut Vec<f32>, a: &Atlas, s: &str, x: f32, y: f32, size: usize, k: f32, c: [f32; 4], align: f32) -> f32 {
    let sc = k / a.scale;
    let glyph = |ch: char| a.glyphs[size].get(&ch).unwrap_or(&a.glyphs[size][&'?']);
    let width = s.chars().map(|ch| glyph(ch).adv).sum::<f32>() * sc;
    let base = y + a.caps[size] * sc * 0.5;
    for (dy, col) in [(1.2, [0.0, 0.0, 0.0, c[3] * 0.28]), (0.0, c)] {
        let mut pen = x - width * align;
        for ch in s.chars() {
            let g = glyph(ch);
            quad(v, [pen + g.x * sc, base + dy - (g.y + g.h) * sc, g.w * sc, g.h * sc], g.uv, col);
            pen += g.adv * sc;
        }
    }
    width
}
