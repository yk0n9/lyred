fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=resources/lyre.ico");
        println!("cargo:rerun-if-changed=resources/lyred.exe.manifest");
        embed_resource::compile("resources/icon.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
