use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let locale = out.join("locale");
    for language in ["en", "pt_BR"] {
        let source = root.join("../po").join(format!("{language}.po"));
        println!("cargo:rerun-if-changed={}", source.display());
        let directory = locale.join(language).join("LC_MESSAGES");
        fs::create_dir_all(&directory).unwrap();
        let status = Command::new("msgfmt")
            .arg("--check")
            .arg(&source)
            .arg("-o")
            .arg(directory.join("fedplay.mo"))
            .status()
            .expect("Instale gettext para compilar as traduções");
        assert!(status.success(), "Falha ao compilar {}", source.display());
    }
    println!("cargo:rustc-env=FEDPLAY_BUILD_LOCALE={}", locale.display());
    let profile = out.ancestors().nth(3).unwrap();
    println!(
        "cargo:rustc-env=FEDPLAY_BUILD_PROFILE={}",
        profile.display()
    );
}
