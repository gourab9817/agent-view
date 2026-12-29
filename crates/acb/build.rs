//! Re-embed the page when Vite changes its hashed asset names.
fn main() {
    println!("cargo:rerun-if-changed=../../web/dist");
}
