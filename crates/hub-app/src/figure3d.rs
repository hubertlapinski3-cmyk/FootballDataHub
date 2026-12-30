//! The figure of the character designer, live: the same meshes, shaders and light as the recap videos, taken from the
//! video engine by `video/tools/bake_designer.mjs` (`assets/designer/`). Nothing about its looks is written here: this
//! file unpacks the data, sets the colours a look asks for and draws.

use crate::stage3d::{Canvas, buffer, f32s, program, version_head};
use crate::style;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::Color32;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

/// (8 MB that the Android version, which has no designer, does without)
#[cfg(not(target_os = "android"))]
static PACKED: &[u8] = include_bytes!("../assets/designer/figure.bin.gz");
#[cfg(target_os = "android")]
static PACKED: &[u8] = &[];
/// The small pictures of the pickers, ten to a row: bald, the haircuts, the older ones, clean-shaven, the beards.
#[cfg(not(target_os = "android"))]
static TILES: &[u8] = include_bytes!("../assets/designer/tiles.jpg");
#[cfg(target_os = "android")]
static TILES: &[u8] = &[];
pub const TILES_ACROSS: usize = 10;

type M4 = [f32; 16];

struct Mesh {
    n: usize,
    /// (faces it belongs to, one bit each; how many indices)
    groups: Vec<(u64, i32)>,
    pos: Vec<f32>,
    nor: Vec<u8>,
    rest: Option<Vec<f32>>,
    part: Option<Vec<f32>>,
    idx: Vec<u8>,
}

pub struct Data {
    meta: Value,
    meshes: HashMap<String, Mesh>,
}

impl Data {
    fn unpack(packed: &[u8]) -> Result<Data, String> {
        let mut raw = vec![];
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(packed), &mut raw).map_err(|e| e.to_string())?;
        let len = u32::from_le_bytes(raw.get(..4).and_then(|b| b.try_into().ok()).ok_or("empty figure file")?) as usize;
        let mut meta: Value = serde_json::from_slice(raw.get(4..4 + len).ok_or("short figure file")?).map_err(|e| e.to_string())?;
        let bin = &raw[4 + len..];
        let bytes = |at: &Value, n: usize| at.as_u64().and_then(|a| bin.get(a as usize..a as usize + n)).ok_or("short figure file");
        let shorts = |b: &[u8]| b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>();
        let mut meshes = HashMap::new();
        for (name, p) in meta["parts"].as_object().ok_or("no meshes")? {
            let (n, i) = (p["n"].as_u64().unwrap_or(0) as usize, p["i"].as_u64().unwrap_or(0) as usize);
            // column by column, each value as the step from the one before
            let steps = shorts(bytes(&p["pos"], n * 6)?);
            let mut pos = vec![0.0; n * 3];
            for (c, col) in steps.chunks_exact(n).enumerate() {
                let mut v = 0i16;
                for (k, s) in col.iter().enumerate() {
                    v = v.wrapping_add(*s);
                    pos[k * 3 + c] = v as f32 / 8192.0;
                }
            }
            let cols = bytes(&p["nor"], n * 3)?;
            let mut nor = vec![0u8; n * 4];
            for k in 0..n {
                for c in 0..3 {
                    nor[k * 4 + c] = cols[c * n + k];
                }
            }
            let steps = bytes(&p["idx"], i * 4)?;
            let mut idx = vec![0u8; i * 4];
            let (mut v, third) = (0i32, i / 3);
            for (k, s) in steps.chunks_exact(4).enumerate() {
                v = v.wrapping_add(i32::from_le_bytes([s[0], s[1], s[2], s[3]]));
                if v < 0 || v as usize >= n {
                    return Err(format!("{name}: a corner outside the mesh"));
                }
                let at = (k % third) * 3 + k / third;
                idx[at * 4..at * 4 + 4].copy_from_slice(&(v as u32).to_ne_bytes());
            }
            let rest = if p["rest"].is_null() { None } else { Some(shorts(bytes(&p["rest"], n * 6)?).iter().map(|v| *v as f32 / 8192.0).collect()) };
            let part = if p["part"].is_null() { None } else { Some(bytes(&p["part"], n)?.iter().map(|v| *v as f32).collect()) };
            let groups = p["groups"].as_array().ok_or("no groups")?.iter().map(|g| (g[0].as_u64().unwrap_or(0), g[1].as_i64().unwrap_or(0) as i32)).collect();
            meshes.insert(name.clone(), Mesh { n, groups, pos, nor, rest, part, idx });
        }
        meta["parts"] = Value::Null;
        Ok(Data { meta, meshes })
    }
}

static DATA: OnceLock<Result<Data, String>> = OnceLock::new();
static SHEET: OnceLock<Option<egui::ColorImage>> = OnceLock::new();

/// The small pictures in one image, once `prepare` has unpacked them.
pub fn sheet() -> Option<&'static egui::ColorImage> {
    SHEET.get()?.as_ref()
}

/// Unpacks the figure on a worker thread, once.
pub fn prepare(ctx: &egui::Context) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let ctx = ctx.clone();
    ONCE.call_once(|| {
        std::thread::spawn(move || {
            SHEET.get_or_init(|| {
                let i = image::load_from_memory(TILES).ok()?.to_rgb8();
                Some(egui::ColorImage::from_rgb([i.width() as usize, i.height() as usize], i.as_raw()))
            });
            ctx.request_repaint();
            DATA.get_or_init(|| Data::unpack(PACKED));
            ctx.request_repaint();
        });
    });
}

pub fn ready() -> bool {
    DATA.get().is_some()
}

/// One thing the designer offers.
pub struct Style {
    pub id: String,
    pub label: String,
    pub group: String,
    /// its place among the small pictures
    pub tile: usize,
}

pub struct Styles {
    /// bald first, then the fifty
    pub hair: Vec<Style>,
    /// first haircuts that known players still wear
    pub older: Vec<Style>,
    /// clean-shaven first, then the ten
    pub beards: Vec<Style>,
    pub faces: Vec<Style>,
    pub tiles: usize,
}

/// The list the video engine and the designer share (`video/src/stage/styles.json`).
pub static STYLES: LazyLock<Styles> = LazyLock::new(|| {
    let v: Value = serde_json::from_str(matchhub::characters::STYLES).expect("styles.json");
    let mut tile = 0;
    let mut take = |first: &Value, list: &Value| {
        let one = first.is_object().then_some(first);
        one.into_iter()
            .chain(list.as_array().into_iter().flatten())
            .map(|e| {
                let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
                tile += 1;
                Style { id: s("id"), label: s("label"), group: s("group"), tile: tile - 1 }
            })
            .collect::<Vec<_>>()
    };
    let (hair, older, beards) = (take(&v["bald"], &v["hair"]), take(&Value::Null, &v["older"]), take(&v["clean"], &v["beards"]));
    let tiles = hair.len() + older.len() + beards.len();
    Styles { hair, older, beards, faces: take(&Value::Null, &v["faces"]), tiles }
});

// ---------------------------------------------------------------- what a look asks for

fn linear(c: Color32) -> [f32; 3] {
    let f = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    [f(c.r()), f(c.g()), f(c.b())]
}

/// `litSkin` of figure.ts: the floodlights brighten a measured tone and push it towards orange, so both come out first.
fn lit_skin(c: Color32) -> [f32; 3] {
    let c = linear(c);
    let l = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let t = ((l - 0.05) / 0.4).clamp(0.0, 1.0);
    let k = 0.62 + (0.92 - 0.62) * t * t * (3.0 - 2.0 * t);
    c.map(|v| (v + (l - v) * 0.24) * k)
}

/// A face between two of the engine's expressions, with a blink and a direction to look in.
#[derive(Clone)]
pub struct Mood {
    pub name: &'static str,
    /// 1 open, 0 shut
    pub lids: f32,
    pub gaze: [f32; 2],
}

/// One picture of the figure.
#[derive(Clone)]
pub struct Portrait {
    pub look: Map<String, Value>,
    pub mood: Mood,
    /// how far he is turned, in radians
    pub yaw: f32,
    /// 0 the face, 1 the whole man
    pub whole: f32,
}

fn hex_of(look: &Map<String, Value>, k: &str) -> Option<Color32> {
    Color32::from_hex(look.get(k)?.as_str()?).ok()
}

/// A mesh of the picture: its name, whether it hangs on the head, the shader and what is set in it.
struct Draw<'a> {
    mesh: String,
    head: bool,
    shader: usize,
    base: &'a Value,
    set: Vec<(&'static str, Vec<f32>)>,
}

impl Data {
    fn draws(&self, p: &Portrait) -> (usize, Vec<Draw<'_>>) {
        let m = &self.meta;
        let look = &p.look;
        let text = |k: &str, or: &'static str| look.get(k).and_then(Value::as_str).unwrap_or(or).to_string();
        let face = STYLES.faces.iter().position(|f| Some(f.id.as_str()) == look.get("face").and_then(Value::as_str)).unwrap_or(0);
        // the same fall-backs as the engine: an unknown haircut is a short one
        let mut hair = text("hair", "short");
        if m["hair"].get(&hair).is_none() {
            hair = "short".into();
        }
        let mut beard = text("beardStyle", "none");
        if m["beards"].get(&beard).is_none() {
            beard = "none".into();
        }
        let skin = hex_of(look, "skin").map(lit_skin).unwrap_or_else(|| linear(Color32::from_hex(m["toySkin"].as_str().unwrap_or("")).unwrap_or(style::STAGE_SKIN)));
        let hair_c = linear(hex_of(look, "hairColor").unwrap_or(style::CHAR_HAIR));
        let tips = hex_of(look, "hairTips").map(linear).unwrap_or(hair_c);
        let b = |k: &str| look.get("build").and_then(|b| b[k].as_f64()).unwrap_or(0.0).clamp(-2.0, 2.6) as f32;
        let expr = &m["faces"][p.mood.name];
        let four = |k: &str| -> Vec<f32> { (0..4).map(|i| expr[k][i].as_f64().unwrap_or(0.0) as f32).collect() };
        let mut eye = four("eye");
        eye[0] *= p.mood.lids;
        eye[1] = (eye[1] + p.mood.gaze[0]).clamp(-1.0, 1.0);
        eye[2] = (eye[2] + p.mood.gaze[1]).clamp(-1.0, 1.0);
        let num = |v: &Value| v.as_f64().unwrap_or(0.0) as f32;
        let bu = &m["beards"][&beard]["uniforms"];
        let brows = look.get("brows").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.6, 1.7) as f32;
        let glasses = look.get("glasses").and_then(Value::as_bool).unwrap_or(false);
        let sh = |v: &Value| v["shader"].as_u64().unwrap_or(0) as usize;
        let plain = |k: &str| (sh(&m["plain"][k]), &m["plain"][k]["uniforms"]);
        let mut out = vec![Draw {
            mesh: "head".into(),
            head: true,
            shader: m["skinShader"].as_u64().unwrap_or(0) as usize,
            base: &m["faceUniforms"],
            set: vec![
                ("uSkin", skin.to_vec()),
                ("uHair", hair_c.to_vec()),
                ("uIris", linear(hex_of(look, "eyes").unwrap_or(style::CHAR_IRIS)).to_vec()),
                ("uFeat", vec![b("eyes").min(2.0), b("eyeSize").min(2.0), b("brow").min(2.0), b("mouth").min(2.0)]),
                ("uLips", vec![b("lips")]),
                ("uBeard", vec![num(&bu["uBeard"])]),
                ("uChin", vec![num(&bu["uChin"])]),
                ("uTache", vec![num(&bu["uTache"])]),
                ("uGlasses", vec![glasses as u8 as f32]),
                ("uBrowW", vec![brows]),
                ("uEye", eye),
                ("uMouth", four("mouth")),
                ("uBrow", four("brow")),
                ("uFlush", vec![num(&expr["flush"])]),
            ],
        }];
        let h = &m["hair"][&hair];
        if h.is_object() {
            out.push(Draw { mesh: format!("hair/{hair}"), head: true, shader: sh(h), base: &h["uniforms"], set: vec![("uC", hair_c.to_vec()), ("uTips", tips.to_vec()), ("uSkin", skin.to_vec())] });
        }
        if m["beards"][&beard]["mesh"] == true {
            let (s, base) = plain("beard");
            out.push(Draw { mesh: format!("beard/{beard}"), head: true, shader: s, base, set: vec![("uC", hair_c.to_vec())] });
        }
        if let Some(c) = hex_of(look, "headband") {
            let (s, base) = plain("band");
            out.push(Draw { mesh: format!("band{}", h["band"].as_u64().unwrap_or(0)), head: true, shader: s, base, set: vec![("uC", linear(c).to_vec())] });
        }
        let (s, base) = plain("body");
        out.push(Draw { mesh: "body".into(), head: false, shader: s, base, set: vec![("uSkin", skin.to_vec())] });
        for i in 0..2 {
            let (s, base) = plain("hand");
            out.push(Draw { mesh: format!("hand{i}"), head: false, shader: s, base, set: vec![("uC", skin.to_vec())] });
            let (s, base) = plain("boot");
            out.push(Draw { mesh: format!("boot{i}"), head: false, shader: s, base, set: vec![] });
        }
        (face, out)
    }
}

// ---------------------------------------------------------------- matrices, column by column

fn mul(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum())
}
fn look_at(eye: [f32; 3], at: [f32; 3]) -> M4 {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let norm = |a: [f32; 3]| a.map(|v| v / dot(a, a).sqrt().max(1e-6));
    let z = norm(sub(eye, at));
    let x = norm(cross([0.0, 1.0, 0.0], z));
    let y = cross(z, x);
    [x[0], y[0], z[0], 0.0, x[1], y[1], z[1], 0.0, x[2], y[2], z[2], 0.0, -dot(x, eye), -dot(y, eye), -dot(z, eye), 1.0]
}
fn perspective(fov: f32, aspect: f32, n: f32, f: f32) -> M4 {
    let e = 1.0 / (fov / 2.0).tan();
    [e / aspect, 0.0, 0.0, 0.0, 0.0, e, 0.0, 0.0, 0.0, 0.0, (f + n) / (n - f), -1.0, 0.0, 0.0, 2.0 * f * n / (n - f), 0.0]
}
/// turned about the upright axis and set down at `at`
fn placed(yaw: f32, at: [f32; 3]) -> M4 {
    let (s, c) = yaw.sin_cos();
    let p = [c * at[0] + s * at[2], at[1], -s * at[0] + c * at[2]];
    [c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, p[0], p[1], p[2], 1.0]
}

// ---------------------------------------------------------------- GPU side

const VS: &str = r#"
layout(location=0) in vec3 aPos; layout(location=1) in vec3 aNor; layout(location=2) in vec3 aRest; layout(location=3) in float aPart;
uniform mat4 uVP, uModel; uniform vec2 uInkPx; uniform float uInk;
out vec3 vP, vN, vW; out vec2 vUv; out float vPart;
void main() {
  vP = aRest; vUv = vec2(0.0); vPart = aPart;
  vec4 wp = uModel * vec4(aPos, 1.0); vW = wp.xyz;
  vN = normalize(mat3(uModel) * aNor);
  gl_Position = uVP * wp;
  if (uInk > 0.0) { vec2 nn = (uVP * vec4(vN, 0.0)).xy; nn /= max(length(nn), 1e-4); gl_Position.xy += nn * uInkPx * uInk * gl_Position.w; gl_Position.z += 0.0004 * gl_Position.w; }
}"#;
const INK_FS: &str = "in vec3 vP; out vec4 o; uniform vec3 uCol; void main() { o = vec4(uCol, 1.0); }";
const DEPTH_FS: &str = "in vec3 vP; out vec4 o; void main() { o = vec4(gl_FragCoord.z, 0.0, 0.0, 1.0); }";
/// a soft dark spot under the feet
const SPOT_VS: &str = "layout(location=0) in vec2 v; uniform mat4 uVP; out vec2 q; void main() { q = v; gl_Position = uVP * vec4(v.x * 0.55, 0.0, v.y * 0.42, 1.0); }";
const SPOT_FS: &str = "in vec2 q; out vec4 o; void main() { o = vec4(0.0, 0.0, 0.0, 0.55 * smoothstep(1.0, 0.1, length(q))); }";
const SHADOW: i32 = 1024;

struct Part {
    vao: glow::VertexArray,
    /// (faces, where its indices start in bytes, how many)
    groups: Vec<(u64, i32, i32)>,
    bufs: Vec<glow::Buffer>,
}

struct Gpu {
    canvas: Canvas,
    ink: glow::Program,
    depth: glow::Program,
    spot: glow::Program,
    quad: glow::VertexArray,
    skins: HashMap<usize, glow::Program>,
    parts: HashMap<String, Part>,
    /// 1 by 1: nothing in the way of the light, and no shirt number
    white: glow::Texture,
    empty: glow::Texture,
    shadow: Option<(glow::Framebuffer, glow::Texture)>,
}

unsafe fn pixel(gl: &glow::Context, c: [u8; 4]) -> Result<glow::Texture, String> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, 1, 1, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&c)));
        for k in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::NEAREST as i32);
        }
        Ok(t)
    }
}

/// The shadow map, or None where the driver cannot draw into floats: the figure then goes without cast shadows.
unsafe fn shadow_map(gl: &glow::Context) -> Option<(glow::Framebuffer, glow::Texture)> {
    unsafe {
        let t = gl.create_texture().ok()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::R32F as i32, SHADOW, SHADOW, 0, glow::RED, glow::FLOAT, glow::PixelUnpackData::Slice(None));
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::NEAREST), (glow::TEXTURE_MAG_FILTER, glow::NEAREST), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        let d = gl.create_renderbuffer().ok()?;
        gl.bind_renderbuffer(glow::RENDERBUFFER, Some(d));
        gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, SHADOW, SHADOW);
        let f = gl.create_framebuffer().ok()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
        gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(d));
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE {
            return Some((f, t));
        }
        gl.delete_framebuffer(f);
        gl.delete_renderbuffer(d);
        gl.delete_texture(t);
        None
    }
}

unsafe fn set(gl: &glow::Context, p: glow::Program, name: &str, v: &[f32]) {
    unsafe {
        let Some(at) = gl.get_uniform_location(p, name) else { return };
        match v.len() {
            1 => gl.uniform_1_f32(Some(&at), v[0]),
            2 => gl.uniform_2_f32(Some(&at), v[0], v[1]),
            3 => gl.uniform_3_f32(Some(&at), v[0], v[1], v[2]),
            4 => gl.uniform_4_f32(Some(&at), v[0], v[1], v[2], v[3]),
            16 => gl.uniform_matrix_4_f32_slice(Some(&at), false, v),
            _ => {}
        }
    }
}
unsafe fn set_all(gl: &glow::Context, p: glow::Program, all: &Value) {
    for (k, v) in all.as_object().into_iter().flatten() {
        let v: Vec<f32> = match v {
            Value::Array(a) => a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect(),
            v => vec![v.as_f64().unwrap_or(0.0) as f32],
        };
        unsafe { set(gl, p, k, &v) };
    }
}

impl Gpu {
    unsafe fn new(gl: &glow::Context) -> Result<Gpu, String> {
        unsafe {
            let head = version_head(gl)?;
            let canvas = Canvas::new(gl)?;
            let quad = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(quad));
            buffer(gl, glow::ARRAY_BUFFER, f32s(&[-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0]))?;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            gl.bind_vertex_array(None);
            Ok(Gpu {
                canvas,
                ink: program(gl, head, VS, INK_FS)?,
                depth: program(gl, head, VS, DEPTH_FS)?,
                spot: program(gl, head, SPOT_VS, SPOT_FS)?,
                quad,
                skins: HashMap::new(),
                parts: HashMap::new(),
                white: pixel(gl, [255; 4])?,
                empty: pixel(gl, [0; 4])?,
                shadow: shadow_map(gl),
            })
        }
    }

    /// A shader of the engine: written for the three.js dialect, which a few lines in front translate.
    unsafe fn skin(&mut self, gl: &glow::Context, d: &Data, i: usize) -> Result<glow::Program, String> {
        if let Some(p) = self.skins.get(&i) {
            return Ok(*p);
        }
        let src = d.meta["shaders"][i].as_str().ok_or("no such shader")?;
        let fs = format!("precision highp float;\nprecision highp sampler2D;\n#define varying in\n#define texture2D texture\nout vec4 fragOut;\n#define gl_FragColor fragOut\nuniform vec3 cameraPosition;\n{src}");
        let p = unsafe { program(gl, version_head(gl)?, VS, &fs)? };
        self.skins.insert(i, p);
        Ok(p)
    }

    unsafe fn part(&mut self, gl: &glow::Context, d: &Data, name: &str) -> Result<(), String> {
        if self.parts.contains_key(name) {
            return Ok(());
        }
        let m = d.meshes.get(name).ok_or_else(|| format!("no mesh {name}"))?;
        // leafing through all the haircuts should not fill the graphics card
        if self.parts.len() > 40 {
            for (_, p) in self.parts.drain() {
                unsafe {
                    gl.delete_vertex_array(p.vao);
                    p.bufs.into_iter().for_each(|b| gl.delete_buffer(b));
                }
            }
        }
        unsafe {
            let vao = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vao));
            let mut bufs = vec![buffer(gl, glow::ARRAY_BUFFER, f32s(&m.pos))?];
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 12, 0);
            if m.rest.is_none() {
                gl.enable_vertex_attrib_array(2);
                gl.vertex_attrib_pointer_f32(2, 3, glow::FLOAT, false, 12, 0);
            }
            bufs.push(buffer(gl, glow::ARRAY_BUFFER, &m.nor)?);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::BYTE, true, 4, 0);
            if let Some(r) = &m.rest {
                bufs.push(buffer(gl, glow::ARRAY_BUFFER, f32s(r))?);
                gl.enable_vertex_attrib_array(2);
                gl.vertex_attrib_pointer_f32(2, 3, glow::FLOAT, false, 12, 0);
            }
            if let Some(r) = &m.part {
                bufs.push(buffer(gl, glow::ARRAY_BUFFER, f32s(r))?);
                gl.enable_vertex_attrib_array(3);
                gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, 4, 0);
            }
            bufs.push(buffer(gl, glow::ELEMENT_ARRAY_BUFFER, &m.idx)?);
            gl.bind_vertex_array(None);
            let mut at = 0;
            let groups = m.groups.iter().map(|(f, n)| { at += n * 4; (*f, at - n * 4, *n) }).collect();
            log::debug!("{name}: {} points", m.n);
            self.parts.insert(name.to_string(), Part { vao, groups, bufs });
            Ok(())
        }
    }

    unsafe fn draw(&mut self, gl: &glow::Context, d: &Data, p: &Portrait, w: i32, h: i32) -> Result<(), String> {
        unsafe {
            self.canvas.resize(gl, w, h)?;
            let (face, draws) = d.draws(p);
            for x in &draws {
                self.part(gl, d, &x.mesh)?;
                self.skin(gl, d, x.shader)?;
            }
            let num = |k: &str| d.meta[k].as_f64().unwrap_or(0.0) as f32;
            let head_at = [0.0, num("headY"), num("headZ")];
            let aspect = w as f32 / h as f32;
            // the lens moves back from the face to the whole man
            let k = p.whole.clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| a + (b - a) * k;
            // a narrow card needs a wider lens for the same shoulders
            let half = mix(0.74, 1.22) * (mix(0.85, 0.62) / aspect).max(1.0);
            let (far, mid) = (7.0, mix(1.54, 1.02));
            let eye = [0.0, mid + 0.35, far];
            let vp = mul(&perspective(2.0 * (half / far).atan(), aspect, 1.0, 30.0), &look_at(eye, [0.0, mid, 0.0]));
            let (body, head) = (placed(p.yaw, [0.0; 3]), placed(p.yaw, head_at));
            let key: Vec<f32> = d.meta["light"]["uKeyDir"].as_array().into_iter().flatten().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect();
            let key = [key[0], key[1], key[2]];
            // the shadow box holds the figure and nothing else
            let (r, dist) = (1.35f32, 20.0f32);
            let view = look_at([key[0] * dist, 1.0 + key[1] * dist, key[2] * dist], [0.0, 1.0, 0.0]);
            let (n, f) = (1.0f32, 40.0f32);
            let light = mul(&[1.0 / r, 0.0, 0.0, 0.0, 0.0, 1.0 / r, 0.0, 0.0, 0.0, 0.0, -2.0 / (f - n), 0.0, 0.0, 0.0, -(f + n) / (f - n), 1.0], &view);

            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.front_face(glow::CCW);
            gl.clear_depth_f32(1.0);
            let show = |gl: &glow::Context, q: &Part| {
                gl.bind_vertex_array(Some(q.vao));
                for (faces, at, n) in &q.groups {
                    if faces >> face & 1 == 1 {
                        gl.draw_elements(glow::TRIANGLES, *n, glow::UNSIGNED_INT, *at);
                    }
                }
            };
            if let Some((fbo, _)) = self.shadow {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.viewport(0, 0, SHADOW, SHADOW);
                gl.disable(glow::CULL_FACE);
                gl.clear_color(1.0, 1.0, 1.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
                gl.use_program(Some(self.depth));
                set(gl, self.depth, "uVP", &light);
                set(gl, self.depth, "uInk", &[0.0]);
                for x in &draws {
                    set(gl, self.depth, "uModel", if x.head { &head } else { &body });
                    show(gl, &self.parts[&x.mesh]);
                }
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.canvas.target()?.ms));
            gl.viewport(0, 0, w, h);
            let back = style::BG_CONTROL;
            gl.clear_color(back.r() as f32 / 255.0, back.g() as f32 / 255.0, back.b() as f32 / 255.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.disable(glow::CULL_FACE);
            gl.depth_mask(false);
            gl.use_program(Some(self.spot));
            set(gl, self.spot, "uVP", &vp);
            gl.bind_vertex_array(Some(self.quad));
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.enable(glow::CULL_FACE);

            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.empty));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.shadow.map_or(self.white, |s| s.1)));
            gl.cull_face(glow::BACK);
            for x in &draws {
                let s = self.skins[&x.shader];
                gl.use_program(Some(s));
                set_all(gl, s, x.base);
                set_all(gl, s, &d.meta["light"]);
                for (k, v) in &x.set {
                    set(gl, s, k, v);
                }
                set(gl, s, "uVP", &vp);
                set(gl, s, "uInk", &[0.0]);
                set(gl, s, "uModel", if x.head { &head } else { &body });
                set(gl, s, "cameraPosition", &eye);
                set(gl, s, "uShadowM", &light);
                set(gl, s, "uShadowPx", &[1.0 / SHADOW as f32]);
                gl.uniform_1_i32(gl.get_uniform_location(s, "uShadow").as_ref(), 0);
                gl.uniform_1_i32(gl.get_uniform_location(s, "uNum").as_ref(), 1);
                show(gl, &self.parts[&x.mesh]);
            }
            // the drawn outline: every part once more, a little larger and inside out
            gl.cull_face(glow::FRONT);
            gl.use_program(Some(self.ink));
            set(gl, self.ink, "uVP", &vp);
            set(gl, self.ink, "uInkPx", &[2.0 / w as f32, 2.0 / h as f32]);
            set(gl, self.ink, "uInk", &[(h as f32 / 1080.0 * 2.2).max(1.0)]);
            let c = style::CHAR_INK;
            set(gl, self.ink, "uCol", &[c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0]);
            for x in &draws {
                set(gl, self.ink, "uModel", if x.head { &head } else { &body });
                show(gl, &self.parts[&x.mesh]);
            }
            gl.disable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.disable(glow::DEPTH_TEST);
            self.canvas.resolve(gl)?;
            gl.bind_vertex_array(None);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            Ok(())
        }
    }
}

/// The live figure; lives as long as the app and builds its GPU side on first use.
#[derive(Clone, Default)]
pub struct Studio {
    gpu: Arc<Mutex<Option<Gpu>>>,
    error: Arc<Mutex<Option<String>>>,
}

impl Studio {
    /// Why this computer cannot draw the figure, once it has been tried.
    pub fn error(&self) -> Option<String> {
        if let Some(Err(e)) = DATA.get() {
            return Some(e.clone());
        }
        self.error.lock().unwrap().clone()
    }

    pub fn retry(&self) {
        *self.error.lock().unwrap() = None;
    }

    /// The paint command for `rect`; the picture is made when egui paints.
    pub fn paint(&self, rect: egui::Rect, p: Portrait, radius: f32, opacity: f32) -> egui::Shape {
        let me = self.clone();
        let cb = egui_glow::CallbackFn::new(move |info, painter| {
            let Some(Ok(data)) = DATA.get() else { return };
            if me.error.lock().unwrap().is_some() {
                return;
            }
            let gl = painter.gl();
            let px = info.viewport_in_pixels();
            let step = |v: i32| (v.max(2) + 63) / 64 * 64;
            let (w, h) = (step(px.width_px), step(px.height_px));
            let mut g = me.gpu.lock().unwrap();
            // SAFETY: egui calls this with its GL context current; egui sets its own state again afterwards
            let r = unsafe {
                (|| {
                    if g.is_none() {
                        *g = Some(Gpu::new(gl)?);
                    }
                    let gpu = g.as_mut().ok_or("no GPU")?;
                    let r = gpu.draw(gl, data, &p, w, h);
                    gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo());
                    r?;
                    gpu.canvas.show(gl, &info, radius * info.pixels_per_point, opacity);
                    Ok::<(), String>(())
                })()
            };
            if let Err(e) = r {
                // SAFETY: as above; leave egui's own buffer bound whatever went wrong
                unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo()) };
                *g = None;
                log::warn!("character figure: {e}");
                *me.error.lock().unwrap() = Some(e);
            }
        });
        egui::Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(cb) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The baked file goes with the list: a haircut added to styles.json without running bake_designer.mjs again fails here.
    #[test]
    fn everything_offered_can_be_drawn() {
        let d = Data::unpack(PACKED).unwrap();
        let s = &STYLES;
        assert_eq!((s.hair.len(), s.beards.len(), s.faces.len()), (51, 11, 4));
        for st in s.hair.iter().chain(&s.older).chain(&s.beards) {
            let beard = s.beards.iter().any(|b| std::ptr::eq(b, st));
            assert!(d.meta[if beard { "beards" } else { "hair" }].get(&st.id).is_some(), "{} is not in the baked file", st.id);
        }
        for face in &s.faces {
            for h in s.hair.iter().chain(&s.older) {
                for b in if h.id == "short" { &s.beards[..] } else { &s.beards[..1] } {
                    let look = serde_json::json!({ "hair": h.id, "beardStyle": b.id, "face": face.id, "headband": "#ffffff" }).as_object().unwrap().clone();
                    let (f, draws) = d.draws(&Portrait { look, mood: Mood { name: "calm", lids: 1.0, gaze: [0.0; 2] }, yaw: 0.0, whole: 0.0 });
                    assert_eq!(s.faces[f].id, face.id);
                    for x in &draws {
                        let m = d.meshes.get(&x.mesh).unwrap_or_else(|| panic!("{} is missing", x.mesh));
                        assert!(m.groups.iter().any(|g| g.0 >> f & 1 == 1 && g.1 > 0), "{} has nothing for a {} face", x.mesh, face.id);
                        assert!(d.meta["shaders"][x.shader].is_string());
                    }
                }
            }
        }
        let t = image::load_from_memory(TILES).unwrap();
        assert_eq!((t.width(), t.height()), (1920, s.tiles.div_ceil(TILES_ACROSS) as u32 * 192));
    }

    #[test]
    fn unknown_names_fall_back_like_the_engine() {
        let d = Data::unpack(PACKED).unwrap();
        let look = serde_json::json!({ "hair": "from the future", "beardStyle": "also", "face": 3 }).as_object().unwrap().clone();
        let (f, draws) = d.draws(&Portrait { look, mood: Mood { name: "joy", lids: 1.0, gaze: [0.0; 2] }, yaw: 0.0, whole: 0.0 });
        assert_eq!(f, 0);
        assert!(draws.iter().any(|x| x.mesh == "hair/short") && !draws.iter().any(|x| x.mesh.starts_with("beard")));
    }
}
