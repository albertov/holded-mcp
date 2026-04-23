fn main() {
    println!("cargo:rerun-if-env-changed=PDFIUM_LIB_PATH");

    if let Ok(pdfium_lib_path) = std::env::var("PDFIUM_LIB_PATH") {
        let trimmed = pdfium_lib_path.trim();
        if !trimmed.is_empty() {
            println!("cargo:rustc-env=HOLDED_PDFIUM_LIB_PATH={trimmed}");
        }
    }
}
