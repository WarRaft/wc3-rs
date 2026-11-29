//! `wc3 rmbg`: background removal for the extension (`rmbg_rs`), over
//! stdin and stdout until stdin closes.
//!
//! A request: a `u32` (little-endian) length and that much JSON, then a
//! `u32` length and the picture's bytes (anything the image viewer reads:
//! `wc3_server::texture`). The JSON: `runtime` (ONNX Runtime's library
//! file), `model` (the network's `.onnx`), `name` (the picture's path:
//! what it is), how the network is fed (`size`, `mean`, `std`, `sigmoid`:
//! `rmbg_rs::Preprocess`) and how its mask is cut (`threshold`, `binary`).
//! The answer, the same way: JSON (`error`, or `width`, `height`, `ms`),
//! then the picture without its background as PNG (empty on error).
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
}

pub fn run() {
    let (mut input, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut state = State { runtime: None, models: HashMap::new() };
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
    let name = req.get("name").and_then(Value::as_str).unwrap_or("picture.png");
    let t = wc3_server::texture::decode_file(name, bytes);
    let mip = t.mips.iter().find(|m| !m.rgba.is_empty()).filter(|_| t.error.is_empty()).ok_or_else(|| if t.error.is_empty() { "no mip of it decodes".to_string() } else { t.error.clone() })?;
    let picture = image::RgbaImage::from_raw(mip.width, mip.height, mip.rgba.clone()).ok_or("its pixels don't fit its size")?;
    let started = std::time::Instant::now();
    let model = state.models.get_mut(&model_file).expect("opened above");
    let mask = model.mask(&picture, &pre)?;
    let cut = rmbg_rs::cut(&picture, &mask, &how);
    let mut png = Vec::new();
    {
        use image::ImageEncoder;
        image::codecs::png::PngEncoder::new(&mut png).write_image(cut.as_raw(), cut.width(), cut.height(), image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
    }
    Ok((json!({"width": cut.width(), "height": cut.height(), "ms": started.elapsed().as_millis() as u64}), png))
}
