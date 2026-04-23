use pdfium_render::prelude::*;
use thiserror::Error;

const COMPILED_PDFIUM_LIB_PATH: Option<&str> = option_env!("HOLDED_PDFIUM_LIB_PATH");

#[derive(Error, Debug)]
pub enum PdfErrorWrapper {
    #[error("Pdfium error: {0}")]
    Pdfium(#[from] PdfiumError),

    #[error("Failed to bind Pdfium using configured library paths: {details}")]
    PdfiumConfiguredPaths { details: String },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image encoding error: {0}")]
    Image(#[source] Box<dyn std::error::Error + Send + Sync>),

    #[error("File is not a valid PDF")]
    InvalidPdf,
}

fn configured_pdfium_library_paths() -> Vec<String> {
    let mut paths = Vec::new();

    if let Some(path) = std::env::var_os("PDFIUM_LIB_PATH") {
        let path = path.to_string_lossy().trim().to_string();
        if !path.is_empty() {
            paths.push(path);
        }
    }

    if let Some(path) = COMPILED_PDFIUM_LIB_PATH {
        let path = path.trim().to_string();
        if !path.is_empty() && !paths.iter().any(|existing| existing == &path) {
            paths.push(path);
        }
    }

    paths
}

fn init_pdfium() -> Result<Pdfium, PdfErrorWrapper> {
    let configured_paths = configured_pdfium_library_paths();

    let bindings = if configured_paths.is_empty() {
        Pdfium::bind_to_system_library().map_err(PdfErrorWrapper::Pdfium)?
    } else {
        let mut attempts = Vec::with_capacity(configured_paths.len());
        let mut bindings = None;

        for path in configured_paths {
            let library_path = Pdfium::pdfium_platform_library_name_at_path(&path);
            match Pdfium::bind_to_library(&library_path) {
                Ok(value) => {
                    bindings = Some(value);
                    break;
                }
                Err(error) => {
                    attempts.push(format!("{} ({})", library_path.display(), error));
                }
            }
        }

        bindings.ok_or_else(|| PdfErrorWrapper::PdfiumConfiguredPaths {
            details: attempts.join("; "),
        })?
    };

    Ok(Pdfium::new(bindings))
}

pub fn render_pdf_to_png(pdf_bytes: &[u8], dpi: u16) -> Result<Vec<Vec<u8>>, PdfErrorWrapper> {
    let pdfium = init_pdfium()?;

    let document = pdfium
        .load_pdf_from_byte_vec(pdf_bytes.to_vec(), None)
        .map_err(|e| {
            if e.to_string().contains("invalid") || e.to_string().contains("not a PDF") {
                PdfErrorWrapper::InvalidPdf
            } else {
                PdfErrorWrapper::Pdfium(e)
            }
        })?;

    let page_count = document.pages().len() as usize;
    let mut pages = Vec::with_capacity(page_count);

    let scale = dpi as f32 / 72.0;

    for page in document.pages().iter() {
        let width = (page.width().value * scale) as i32;
        let height = (page.height().value * scale) as i32;

        let bitmap = page
            .render(width, height, None)
            .map_err(PdfErrorWrapper::Pdfium)?;
        let img = bitmap.as_image();

        let mut buf = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .map_err(|e| PdfErrorWrapper::Image(e.into()))?;

        pages.push(buf);
    }

    Ok(pages)
}

pub fn verify_pdfium() -> Result<(), PdfErrorWrapper> {
    let _pdfium = init_pdfium()?;
    Ok(())
}
