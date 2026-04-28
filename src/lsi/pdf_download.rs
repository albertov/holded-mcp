// PDF download — fetches document PDFs into quarterly folders.

use std::path::{Path, PathBuf};

use tracing::{info, warn};

use crate::holded::client::HoldedClient;
use crate::lsi::classify::sanitize_filename;
use crate::lsi::types::PdfJob;
use crate::lsi::xlsx::format_date_es;

/// Report of PDF download outcomes.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PdfDownloadReport {
    pub downloaded: usize,
    pub failed: usize,
    pub failures: Vec<PdfFailure>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PdfFailure {
    pub document_id: String,
    pub error: String,
}

/// Create the folder structure for PDF downloads:
/// base_dir/expedidas/{1T,2T,3T,4T}/
/// base_dir/recibidas/{1T,2T,3T,4T}/
pub fn create_folder_structure(base_dir: &Path) -> Result<(), std::io::Error> {
    for folder in &["expedidas", "recibidas"] {
        for quarter in &["1T", "2T", "3T", "4T"] {
            std::fs::create_dir_all(base_dir.join(folder).join(quarter))?;
        }
    }
    Ok(())
}

/// Download all PDFs into the folder structure. Fail-soft: logs errors, continues.
pub async fn download_all_pdfs(
    client: &HoldedClient,
    jobs: &[PdfJob],
    base_dir: &Path,
) -> PdfDownloadReport {
    let mut downloaded = 0;
    let mut failures = Vec::new();
    let total = jobs.len();

    for (i, job) in jobs.iter().enumerate() {
        let filename = pdf_filename(job);
        let target_path = base_dir
            .join(&job.folder)
            .join(job.quarter.label())
            .join(&filename);

        match client
            .get_document_pdf(&job.doc_type, &job.document_id)
            .await
        {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(&target_path, &bytes) {
                    warn!(
                        document_id = %job.document_id,
                        path = %target_path.display(),
                        error = %e,
                        "Failed to write PDF"
                    );
                    failures.push(PdfFailure {
                        document_id: job.document_id.clone(),
                        error: format!("write failed: {}", e),
                    });
                } else {
                    downloaded += 1;
                    if (i + 1) % 10 == 0 || i + 1 == total {
                        info!(
                            progress = format!("{}/{}", i + 1, total),
                            "PDF download progress"
                        );
                    }
                }
            }
            Err(e) => {
                warn!(
                    document_id = %job.document_id,
                    error = %e,
                    "Failed to download PDF"
                );
                failures.push(PdfFailure {
                    document_id: job.document_id.clone(),
                    error: e.to_string(),
                });
            }
        }
    }

    let failed = failures.len();
    info!(downloaded, failed, total, "PDF download complete");

    PdfDownloadReport {
        downloaded,
        failed,
        failures,
    }
}

/// Generate the PDF filename: YYYYmmdd_docNumber.pdf
fn pdf_filename(job: &PdfJob) -> String {
    let date_str = format_date_es(job.date).replace('/', "");
    // format_date_es returns dd/mm/yyyy → ddmmyyyy, but we need yyyymmdd
    let yyyymmdd = if date_str.len() == 8 {
        format!("{}{}{}", &date_str[4..8], &date_str[2..4], &date_str[0..2])
    } else {
        date_str
    };
    let safe_num = sanitize_filename(&job.doc_number);
    format!("{}_{}.pdf", yyyymmdd, safe_num)
}

/// Get the output path for a PDF job.
pub fn pdf_output_path(job: &PdfJob, base_dir: &Path) -> PathBuf {
    let filename = pdf_filename(job);
    base_dir
        .join(&job.folder)
        .join(job.quarter.label())
        .join(filename)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::IsoDate;
    use crate::lsi::types::{PdfJob, Quarter};

    #[test]
    fn pdf_filename_format() {
        let ts = IsoDate::parse("2025-04-15").unwrap().to_timestamp();
        let job = PdfJob {
            doc_type: "invoice".to_string(),
            document_id: "abc".to_string(),
            folder: "expedidas".to_string(),
            quarter: Quarter::Q2,
            date: ts,
            doc_number: "F2025-042".to_string(),
        };
        assert_eq!(pdf_filename(&job), "20250415_F2025-042.pdf");
    }

    #[test]
    fn create_folder_structure_works() {
        let tmp = tempfile::tempdir().unwrap();
        create_folder_structure(tmp.path()).unwrap();

        assert!(tmp.path().join("expedidas/1T").exists());
        assert!(tmp.path().join("expedidas/4T").exists());
        assert!(tmp.path().join("recibidas/1T").exists());
        assert!(tmp.path().join("recibidas/4T").exists());
    }
}
