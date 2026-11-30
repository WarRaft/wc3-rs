//! `wc3 rmbg`: background removal for the extension (`rmbg_rs`), over
//! stdin and stdout until stdin closes.
//!
//! A request: a `u32` (little-endian) length and that much JSON, then a
//! `u32` length and the picture's bytes (anything the image viewer reads:
//! `wc3_server::texture`). The JSON: `runtime` (ONNX Runtime's library
//! file), `model` (the network's `.onnx`), `name` (the picture's path:
//! what it is), how the network is fed (`size`, `mean`, `std`, `sigmoid`:
//! `rmbg_rs::Preprocess`), how its mask is cut (`threshold`, `binary`),
//! `sticker` (`width`, `feather`, `color` [r, g, b], `pad`:
//! `rmbg_rs::Sticker`; none without it), `raw` (RGBA instead of PNG) and
//! `key`: the picture and its mask kept under it, with the network, so
//! asking again with other cuts (the viewer's sliders) runs no network
//! (the bytes may then be empty). The answer, the same way: JSON
//! (`error`, or `width`, `height`, `ms`: the network's, 0 when kept),
//! then the picture without its background as PNG, or RGBA (empty on
//! error).
//!
//! A network opened stays open while the process lives: a folder of
//! pictures opens it once. One runtime per process: the first one asked.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;

use serde_json::{Value, json};

fn read_frame(input: &mut impl Read) -> Option<Vec<u8>> {
    let mut len = [0u8; 4];
    input.read_exact(&mut len).ok()?;
    let mut buf = vec![0u8; u32::from_le_bytes(len) as usize];
    input.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn write_frame(out: &mut impl Write, bytes: &[u8]) -> std::io::Result<()> {
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(bytes)
}

struct State {
    runtime: Option<(PathBuf, rmbg_rs::Runtime)>,
    models: HashMap<PathBuf, rmbg_rs::Model>,
    /// Pictures and their masks by network and key, the last first.
    kept: Vec<(PathBuf, String, image::RgbaImage, image::GrayImage)>,
}

/// How many pictures and masks are kept.
const KEPT: usize = 4;

pub fn run() {
    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut state = State { runtime: None, models: HashMap::new(), kept: Vec::new() };
    while let (Some(head), Some(bytes)) = (read_frame(&mut input), read_frame(&mut input)) {
        let (answer, png) = match serde_json::from_slice::<Value>(&head).map_err(|e| e.to_string()).and_then(|req| remove(&mut state, &req, &bytes)) {
            Ok((answer, png)) => (answer, png),
            Err(error) => (json!({"error": error}), Vec::new()),
        };
        if write_frame(&mut out, answer.to_string().as_bytes()).and_then(|()| write_frame(&mut out, &png)).and_then(|()| out.flush()).is_err() {
            return;
        }
    }
}

fn remove(state: &mut State, req: &Value, bytes: &[u8]) -> Result<(Value, Vec<u8>), String> {
    let text = |k: &str| req.get(k).and_then(Value::as_str).ok_or(format!("`{k}` is missing"));
    let triple = |k: &str| -> Result<[f32; 3], String> {
        let v: Vec<f32> = req.get(k).and_then(Value::as_array).ok_or(format!("`{k}` is missing"))?.iter().filter_map(Value::as_f64).map(|f| f as f32).collect();
        v.try_into().map_err(|_| format!("`{k}` is three numbers"))
    };
    let runtime_file = PathBuf::from(text("runtime")?);
    let runtime = match &state.runtime {
        Some((file, rt)) if *file == runtime_file => *rt,
        Some((file, _)) => return Err(format!("this process has ONNX Runtime {} loaded, not {}", file.display(), runtime_file.display())),
        None => {
            let rt = rmbg_rs::Runtime::load(&runtime_file)?;
            state.runtime = Some((runtime_file, rt));
            rt
        }
    };
    let model_file = PathBuf::from(text("model")?);
    if !state.models.contains_key(&model_file) {
        let m = rmbg_rs::Model::open(&runtime, &model_file)?;
        state.models.insert(model_file.clone(), m);
    }
    let pre = rmbg_rs::Preprocess {
        size: req.get("size").and_then(Value::as_u64).filter(|s| (16..=4096).contains(s)).ok_or("`size` is 16 to 4096")? as u32,
        mean: triple("mean")?,
        std: triple("std")?,
        sigmoid: req.get("sigmoid").and_then(Value::as_bool).unwrap_or(false),
    };
    let how = rmbg_rs::Cutout {
        threshold: req.get("threshold").and_then(Value::as_u64).unwrap_or(0).min(255) as u8,
        binary: req.get("binary").and_then(Value::as_bool).unwrap_or(false),
    };
    let sticker = match req.get("sticker").filter(|v| v.is_object()) {
        None => None,
        Some(st) => {
            let num = |k: &str, d: f64| st.get(k).and_then(Value::as_f64).unwrap_or(d).clamp(0.0, 256.0) as f32;
            let c: Vec<u8> = st.get("color").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).map(|v| v.min(255) as u8).collect()).unwrap_or_default();
            Some(rmbg_rs::Sticker { width: num("width", 6.0), feather: num("feather", 1.5), color: c.try_into().unwrap_or([255, 255, 255]), pad: st.get("pad").and_then(Value::as_bool).unwrap_or(true) })
        }
    };
    let key = req.get("key").and_then(Value::as_str).map(str::to_string);
    let started = std::time::Instant::now();
    let mut ran = false;
    let at = key.as_ref().and_then(|k| state.kept.iter().position(|(m, kk, _, _)| *m == model_file && kk == k));
    let (picture, mask) = match at {
        Some(i) => {
            let kept = state.kept.remove(i);
            (kept.2, kept.3)
        }
        None => {
            let name = req.get("name").and_then(Value::as_str).unwrap_or("picture.png");
            let t = wc3_server::texture::decode_file(name, bytes);
            let mip = t.mips.iter().find(|m| !m.rgba.is_empty()).filter(|_| t.error.is_empty()).ok_or_else(|| if t.error.is_empty() { "no mip of it decodes".to_string() } else { t.error.clone() })?;
            let picture = image::RgbaImage::from_raw(mip.width, mip.height, mip.rgba.clone()).ok_or("its pixels don't fit its size")?;
            let model = state.models.get_mut(&model_file).expect("opened above");
            let mask = model.mask(&picture, &pre)?;
            ran = true;
            (picture, mask)
        }
    };
    let ms = if ran { started.elapsed().as_millis() as u64 } else { 0 };
    let mut cut = rmbg_rs::cut(&picture, &mask, &how);
    if let Some(st) = &sticker {
        cut = rmbg_rs::outline(&cut, st);
    }
    if let Some(k) = key {
        state.kept.insert(0, (model_file, k, picture, mask));
        state.kept.truncate(KEPT);
    }
    let out = if req.get("raw").and_then(Value::as_bool).unwrap_or(false) {
        cut.as_raw().clone()
    } else {
        let mut png = Vec::new();
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(&mut png).write_image(cut.as_raw(), cut.width(), cut.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
        png
    };
    Ok((json!({"width": cut.width(), "height": cut.height(), "ms": ms}), out))
}
