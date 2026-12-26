//! Extract metadata from image.

use foodshare_image::extract_metadata;
use std::path::PathBuf;

#[allow(clippy::needless_pass_by_value)]
/// Run the metadata command.
pub fn run(path: PathBuf, json: bool) -> anyhow::Result<()> {
    let data = std::fs::read(&path)?;
    if let Some(meta) = extract_metadata(&data) {
        if json {
            println!("{}", serde_json::to_string_pretty(&meta)?);
        } else {
            println!("Format: {:?}", meta.format);
            println!("Dimensions: {}x{}", meta.width, meta.height);
            println!("Aspect Ratio: {:.2}", meta.aspect_ratio());
            println!("Size: {} bytes", meta.size_bytes);
            println!(
                "Orientation: {}",
                if meta.is_landscape() {
                    "Landscape"
                } else if meta.is_portrait() {
                    "Portrait"
                } else {
                    "Square"
                }
            );
        }
    } else {
        eprintln!("Could not extract metadata");
        std::process::exit(1);
    }

    Ok(())
}
