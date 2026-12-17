fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("../../data/icons/lekhani.ico");
        res.set("FileDescription", "Lekhani Bengali Text Input Processor");
        res.set("ProductName", "Lekhani");
        res.set("OriginalFilename", "lekhani_tsf.dll");
        res.set("LegalCopyright", "Copyright (C) 2026 Syntenieum");

        if let Err(e) = res.compile() {
            eprintln!(
                "cargo:warning=Failed to compile TSF Windows resources: {}",
                e
            );
        }
    }
}
