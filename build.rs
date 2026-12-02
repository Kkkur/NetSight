fn main() {
    embed_resource::compile("assets/netsight.rc", embed_resource::NONE).manifest_optional().unwrap();
    println!("cargo:rerun-if-changed=assets/netsight.ico");
}
