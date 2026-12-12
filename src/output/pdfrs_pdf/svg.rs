//! SVG → PNG rasterization for `\includegraphics`.
//!
//! pdfrs embeds raster images; SVG sources are rendered through
//! resvg/usvg into a temp PNG that pdfrs can embed.

use std::path::PathBuf;

/// Rasterize an SVG file to a PNG temp file and return the temp path.
/// Returns the original path unchanged if it is not an SVG.
/// Uses a random UUID for the temp filename to avoid collisions under
/// parallel conversion.
pub(super) fn rasterize_svg_if_needed(path: &str, base_dir: Option<&std::path::Path>) -> String {
    let resolved = if std::path::Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else if let Some(base) = base_dir {
        base.join(path)
    } else {
        PathBuf::from(path)
    };

    let is_svg = resolved
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"));

    if !is_svg {
        return path.to_string();
    }

    let svg_data = match std::fs::read(&resolved) {
        Ok(d) => d,
        Err(_) => return path.to_string(),
    };

    let opt = usvg::Options::default();
    let tree = match usvg::Tree::from_data(&svg_data, &opt) {
        Ok(t) => t,
        Err(_) => return path.to_string(),
    };
    let size = tree.size();
    let width = size.width().ceil().max(1.0) as u32;
    let height = size.height().ceil().max(1.0) as u32;

    let mut pixmap = match resvg::tiny_skia::Pixmap::new(width, height) {
        Some(p) => p,
        None => return path.to_string(),
    };
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );

    let rgba = pixmap.data();
    let mut rgb = Vec::with_capacity((width * height * 3) as usize);
    for chunk in rgba.chunks_exact(4) {
        let a = chunk[3] as f32 / 255.0;
        rgb.push((chunk[0] as f32 * a + 255.0 * (1.0 - a)) as u8);
        rgb.push((chunk[1] as f32 * a + 255.0 * (1.0 - a)) as u8);
        rgb.push((chunk[2] as f32 * a + 255.0 * (1.0 - a)) as u8);
    }

    let mut png_buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_buf, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&rgb).unwrap();
    }

    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let tmp_path = std::env::temp_dir().join(format!(
        "rtex_svg_{}_{}.png",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&tmp_path, &png_buf).is_err() {
        return path.to_string();
    }
    tmp_path.to_string_lossy().into_owned()
}
