fn main() {
    println!("cargo:rustc-check-cfg=cfg(bundled_tabler)");
    println!("cargo:rerun-if-env-changed=BOOTS_TABLER_DIR");
    if let Some(dir) = std::env::var_os("BOOTS_TABLER_DIR") {
        bundle_icons(std::path::Path::new(&dir));
    }
    println!("cargo:rerun-if-changed=assets/boots.rc");
    println!("cargo:rerun-if-changed=assets/boots.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile(
            "assets/boots.rc",
            embed_resource::ParamsIncludeDirs(["assets"]),
        )
        .manifest_required()
        .expect("embed the Boots application icon");
    }
}

// The standalone Windows download has no assets folder or Cargo checkout.
fn bundle_icons(dir: &std::path::Path) {
    use std::{fs, path::PathBuf};
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).expect("Tabler icon directory") {
        let file = entry.unwrap().path();
        if file.file_name().unwrap() == "TABLER_ICONS_LICENSE"
            || file.extension().is_some_and(|ext| ext == "svg")
        {
            let name = file.file_name().unwrap().to_str().unwrap();
            files.push(format!("({name:?}, include_bytes!({file:?})),\n"));
        }
    }
    assert!(!files.is_empty(), "No Tabler icons found");
    files.sort_unstable();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("icons.rs"), format!("&[{}]", files.concat())).unwrap();
    println!("cargo:rustc-cfg=bundled_tabler");
}
