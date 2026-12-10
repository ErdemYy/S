//! Embeds the approved S icon (design/brand/final, logo A) and an asInvoker, per-monitor-DPI manifest.
fn main() {
    println!("cargo:rerun-if-changed=sbrowser.rc");
    println!("cargo:rerun-if-changed=sbrowser.manifest");
    embed_resource::compile("sbrowser.rc", embed_resource::NONE)
        .manifest_required()
        .expect("resource");
}
