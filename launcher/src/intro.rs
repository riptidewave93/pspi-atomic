use glow::HasContext;

const LENGTH: f32 = 1.6;
const VS: &str = "
attribute vec2 p;
void main() { gl_Position = vec4(p, 0.0, 1.0); }
";
const FS: &str = "
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 res; uniform sampler2D tex; uniform float scale; uniform float light;
void main() {
    vec2 p = vec2(gl_FragCoord.x, res.y - gl_FragCoord.y) - res * 0.5;
    gl_FragColor = vec4(texture2D(tex, p / scale / vec2(800.0, 480.0) + 0.5).rgb * light, 1.0);
}
";

pub struct Intro {
    time: f32,
    waited: f32,
    frames: u32,
    rush: bool,
    pub hidden: bool,
    program: glow::Program,
    tri: glow::Buffer,
    logo: glow::Texture,
}

fn marker() -> String {
    format!("{}/run/pspi/launcher-up", std::env::var("PSPI_ROOT").unwrap_or_default())
}

pub fn shown() {
    let _ = std::fs::write(marker(), "");
}

fn ramp(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Intro {
    pub fn new(gl: &glow::Context, wanted: bool, res: (u32, u32)) -> Option<Intro> {
        if !wanted || std::path::Path::new(&marker()).exists() {
            return None;
        }
        let root = std::env::var("PSPI_ROOT").unwrap_or_default();
        let splash = image::open(format!("{root}/usr/share/plymouth/themes/pspi/splash.png")).ok()?.to_rgb8();
        let intro = unsafe {
            let program = gl.create_program().ok()?;
            for (kind, src) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
                let s = gl.create_shader(kind).ok()?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                gl.attach_shader(program, s);
            }
            gl.bind_attrib_location(program, 0, "p");
            gl.link_program(program);
            let failed = !gl.get_program_link_status(program);
            if failed {
                eprintln!("no intro: {}", gl.get_program_info_log(program));
                return None;
            }
            let tri = gl.create_buffer().ok()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(tri));
            let corners: Vec<u8> = [-1.0f32, -1.0, 3.0, -1.0, -1.0, 3.0].iter().flat_map(|v| v.to_ne_bytes()).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &corners, glow::STATIC_DRAW);
            let logo = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(logo));
            for (p, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
            }
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let (w, h) = splash.dimensions();
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGB as i32, w as i32, h as i32, 0, glow::RGB, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&splash)));
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            Intro { time: 0.0, waited: 0.0, frames: 0, rush: false, hidden: true, program, tri, logo }
        };
        intro.draw(gl, res);
        Some(intro)
    }

    pub fn done(&self) -> bool {
        self.time >= LENGTH
    }

    pub fn step(&mut self, dt: f32, pressed: bool, ready: bool, verts: &mut [f32]) -> [f32; 2] {
        self.rush |= pressed;
        self.waited += dt;
        self.hidden = !ready && self.waited < 2.0 && !self.rush;
        if !self.hidden {
            self.frames += 1;
        }
        if self.frames > 2 {
            self.time += dt.min(1.0 / 30.0) * if self.rush { 8.0 } else { 1.0 };
        }
        let t = self.time;
        for quad in verts.chunks_mut(48) {
            let y = (quad[1] + quad[17]) / 2.0;
            let a = ramp(t, 0.95 + y / 480.0 * 0.25, 1.3 + y / 480.0 * 0.3);
            for v in quad.chunks_mut(8) {
                v[1] += (1.0 - a) * 12.0;
                v[7] *= a;
            }
        }
        [ramp(t, 0.3, 0.85), ramp(t, 0.65, 1.2)]
    }

    pub fn draw(&self, gl: &glow::Context, res: (u32, u32)) {
        unsafe {
            gl.viewport(0, 0, res.0 as i32, res.1 as i32);
            gl.enable(glow::BLEND);
            gl.blend_func_separate(glow::ONE, glow::ONE, glow::ZERO, glow::ONE);
            gl.use_program(Some(self.program));
            gl.uniform_2_f32(gl.get_uniform_location(self.program, "res").as_ref(), res.0 as f32, res.1 as f32);
            gl.uniform_1_f32(gl.get_uniform_location(self.program, "scale").as_ref(), res.1 as f32 / 480.0);
            gl.uniform_1_f32(gl.get_uniform_location(self.program, "light").as_ref(), 1.0 - ramp(self.time, 0.0, 0.45));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.logo));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.tri));
            gl.enable_vertex_attrib_array(0);
            gl.disable_vertex_attrib_array(1);
            gl.disable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.blend_func_separate(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE);
        }
    }

    pub fn finish(self, gl: &glow::Context) {
        unsafe {
            gl.delete_texture(self.logo);
            gl.delete_buffer(self.tri);
            gl.delete_program(self.program);
        }
    }
}
