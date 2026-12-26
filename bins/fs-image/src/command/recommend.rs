//! Calculate recommended resize for image.

use foodshare_image::{calculate_target_width, extract_metadata};
use std::path::PathBuf;

#[allow(clippy::needless_pass_by_value)]
/// Run the recommend command.
pub fn run(path: PathBuf) -> anyhow::Result<()> {
    let data = std::fs::read(&path)?;
    if let Some(meta) = extract_metadata(&data) {
        let target = calculate_target_width(meta.size_bytes, meta.width, meta.height);
        if target > 0 {
            println!(
                "Recommended resize: {} -> {} pixels wide",
                meta.width, target
            );
            let (_, new_height) =
                foodshare_image::smart_width::calculate_dimensions(meta.width, meta.height, target);
            println!("New dimensions: {target}x{new_height}");
        } else {
            println!("No resize needed - image is already optimized");
        }
    } else {
        eprintln!("Could not analyze image");
        std::process::exit(1);
    }

    Ok(())
}
