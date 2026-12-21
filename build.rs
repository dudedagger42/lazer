fn main() {
    println!("cargo:rerun-if-changed=lazer.rc");
    println!("cargo:rerun-if-changed=assets/lazer.ico");
    embed_resource::compile("lazer.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
