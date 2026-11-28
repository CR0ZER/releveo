fn main() {
    // Sous Windows, le plugin de dialogue a besoin des contrôles communs v6,
    // déclarés dans le manifeste. tauri-build l'ajoute à l'exécutable de l'app,
    // mais pas aux exécutables de test (`cargo test`), qui sinon ne démarrent
    // pas (STATUS_ENTRYPOINT_NOT_FOUND).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-tests=/MANIFESTDEPENDENCY:type='win32' \
             name='Microsoft.Windows.Common-Controls' version='6.0.0.0' \
             processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
        );
    }
    tauri_build::build()
}
