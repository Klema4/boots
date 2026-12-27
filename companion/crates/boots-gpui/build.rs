fn main() {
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
