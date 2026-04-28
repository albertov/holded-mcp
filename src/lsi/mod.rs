pub mod classify;
pub mod package;
pub mod pdf_download;
pub mod transform;
pub mod types;
pub mod xlsx;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum LsiError {
    #[error("API error: {0}")]
    Api(String),

    #[error("XLSX generation error: {0}")]
    Xlsx(#[from] rust_xlsxwriter::XlsxError),

    #[error("Zip error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Data error: {0}")]
    Data(String),

    #[error("Contact not found: {0}")]
    ContactNotFound(String),

    #[error("Tax not found: {0}")]
    TaxNotFound(String),
}

impl From<crate::holded::error::HoldedError> for LsiError {
    fn from(e: crate::holded::error::HoldedError) -> Self {
        LsiError::Api(e.to_string())
    }
}
