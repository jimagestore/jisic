//! `rust-embed` needs `svelte/dist` to exist at compile time. A fresh clone has
//! no build output yet, so create an empty folder to keep `cargo test` working.
fn main() {
    let _ = std::fs::create_dir_all("../svelte/dist");
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=../svelte/dist");
}
