use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

// ── preset config ────────────────────────────────────────────────────────────

struct PresetConfig {
    start_quality:   u8,
    min_quality:     u8,
    start_max_dim:   u32,
    min_max_dim:     u32,
}

fn preset_config(preset: &str) -> PresetConfig {
    match preset {
        "inline" => PresetConfig {
            start_quality:  75,
            min_quality:    30,
            start_max_dim:  1600,
            min_max_dim:    600,
        },
        _ => PresetConfig { // "attachments" default
            start_quality:  88,
            min_quality:    40,
            start_max_dim:  2400,
            min_max_dim:    800,
        },
    }
}

// ── response payload ─────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct CompressResult {
    pub image_count:         usize,
    pub original_total_mb:   String,
    pub compressed_total_mb: String,
    pub final_quality:       u8,
    pub final_max_dimension: u32,
    pub output_folder:       String,
}

// ── helpers ───────────────────────────────────────────────────────────────────

fn collect_jpegs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                    if matches!(ext.to_lowercase().as_str(), "jpg" | "jpeg") {
                        out.push(p);
                    }
                }
            }
        }
    }
    out.sort();
    out
}

fn total_bytes(paths: &[PathBuf]) -> u64 {
    paths.iter().filter_map(|p| fs::metadata(p).ok()).map(|m| m.len()).sum()
}

fn compress_image(
    src: &Path,
    dst: &Path,
    quality: u8,
    max_dim: u32,
) -> Result<(), String> {
    let img = image::open(src)
        .map_err(|e| format!("Failed to open {:?}: {e}", src))?;

    let img = if img.width() > max_dim || img.height() > max_dim {
        img.thumbnail(max_dim, max_dim)
    } else {
        img
    };

    let mut buf: Vec<u8> = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut buf),
        image::ImageFormat::Jpeg,
    )
    .map_err(|e| format!("Failed to encode {:?}: {e}", src))?;

    // Re-encode with quality using the jpeg encoder directly.
    use image::codecs::jpeg::JpegEncoder;
    let final_img = image::load_from_memory(&buf)
        .map_err(|e| format!("Re-load failed: {e}"))?;
    let rgb = final_img.to_rgb8();
    let mut out_buf: Vec<u8> = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(
        &mut std::io::Cursor::new(&mut out_buf),
        quality,
    );
    enc.encode_image(&rgb)
        .map_err(|e| format!("JPEG encode failed: {e}"))?;

    fs::write(dst, &out_buf)
        .map_err(|e| format!("Failed to write {:?}: {e}", dst))?;

    Ok(())
}

fn compress_pass(
    sources: &[PathBuf],
    out_dir: &Path,
    quality: u8,
    max_dim: u32,
) -> Result<Vec<PathBuf>, String> {
    let mut outputs = Vec::new();
    for src in sources {
        let fname = src.file_name().ok_or("Bad filename")?;
        let dst = out_dir.join(fname);
        compress_image(src, &dst, quality, max_dim)?;
        outputs.push(dst);
    }
    Ok(outputs)
}

// ── Tauri command ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CompressArgs {
    #[serde(rename = "sourceFolder")]
    pub source_folder: String,
    #[serde(rename = "targetMb")]
    pub target_mb: f64,
    pub preset: String,
}

#[tauri::command]
pub fn compress_folder(args: CompressArgs) -> Result<CompressResult, String> {
    let src_dir = PathBuf::from(&args.source_folder);
    if !src_dir.is_dir() {
        return Err(format!("{:?} is not a directory", src_dir));
    }

    let sources = collect_jpegs(&src_dir);
    if sources.is_empty() {
        return Err("No JPG/JPEG files found in the selected folder.".into());
    }

    let original_bytes = total_bytes(&sources);
    let target_bytes = (args.target_mb * 1_000_000.0) as u64;

    let out_dir = src_dir.join("compressed");
    if out_dir.exists() {
        fs::remove_dir_all(&out_dir)
            .map_err(|e| format!("Could not clear output folder: {e}"))?;
    }
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Could not create output folder: {e}"))?;

    let cfg = preset_config(&args.preset);

    let mut quality   = cfg.start_quality;
    let mut max_dim   = cfg.start_max_dim;
    let mut last_quality = quality;
    let mut last_dim  = max_dim;

    // Quality reduction pass first.
    while quality >= cfg.min_quality {
        let outputs = compress_pass(&sources, &out_dir, quality, max_dim)?;
        let total = total_bytes(&outputs);
        last_quality = quality;
        last_dim     = max_dim;
        if total <= target_bytes {
            return Ok(CompressResult {
                image_count:         sources.len(),
                original_total_mb:   format!("{:.1} MB", original_bytes as f64 / 1_000_000.0),
                compressed_total_mb: format!("{:.1} MB", total as f64 / 1_000_000.0),
                final_quality:       quality,
                final_max_dimension: max_dim,
                output_folder:       out_dir.to_string_lossy().into(),
            });
        }
        if quality < 10 { break; }
        quality = quality.saturating_sub(8);
    }

    // Dimension reduction pass if quality alone wasn't enough.
    max_dim = cfg.start_max_dim;
    while max_dim >= cfg.min_max_dim {
        let outputs = compress_pass(&sources, &out_dir, cfg.min_quality, max_dim)?;
        let total = total_bytes(&outputs);
        last_quality = cfg.min_quality;
        last_dim     = max_dim;
        if total <= target_bytes {
            return Ok(CompressResult {
                image_count:         sources.len(),
                original_total_mb:   format!("{:.1} MB", original_bytes as f64 / 1_000_000.0),
                compressed_total_mb: format!("{:.1} MB", total as f64 / 1_000_000.0),
                final_quality:       cfg.min_quality,
                final_max_dimension: max_dim,
                output_folder:       out_dir.to_string_lossy().into(),
            });
        }
        if max_dim < 200 { break; }
        max_dim = max_dim.saturating_sub(200);
    }

    // Return best-effort result even if target wasn't reached.
    let outputs: Vec<PathBuf> = out_dir
        .read_dir()
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    let total = total_bytes(&outputs);

    Ok(CompressResult {
        image_count:         sources.len(),
        original_total_mb:   format!("{:.1} MB", original_bytes as f64 / 1_000_000.0),
        compressed_total_mb: format!("{:.1} MB", total as f64 / 1_000_000.0),
        final_quality:       last_quality,
        final_max_dimension: last_dim,
        output_folder:       out_dir.to_string_lossy().into(),
    })
}

#[tauri::command]
pub fn open_output_folder(path: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg(&path)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ── app entry ─────────────────────────────────────────────────────────────────

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            compress_folder,
            open_output_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
