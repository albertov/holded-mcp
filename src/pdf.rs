use pdfium_render::prelude::*;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PdfErrorWrapper {
    #[error("Pdfium error: {0}")]
    Pdfium(#[from] PdfiumError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image encoding error: {0}")]
    Image(#[source] Box<dyn std::error::Error + Send + Sync>),

    #[error("File is not a valid PDF")]
    InvalidPdf,
}

fn init_pdfium() -> Result<Pdfium, PdfErrorWrapper> {
    let bindings = Pdfium::bind_to_system_library().map_err(PdfErrorWrapper::Pdfium)?;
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
