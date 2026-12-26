//! Detect image format from file.

use foodshare_image::detect_format;
use std::path::PathBuf;

#[allow(clippy::needless_pass_by_value)]
/// Run the detect command.
pub fn run(path: PathBuf) -> anyhow::Result<()> {
    let data = std::fs::read(&path)?;
    match detect_format(&data) {
        Ok(format) => {
            println!("Format: {format:?}");
            println!("MIME: {}", format.mime_type());
            println!("Extensions: {:?}", format.extensions());
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }

    Ok(())
}
