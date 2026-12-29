// SQLx embeds migrations. Adding a new file must rebuild the store too.
fn main() {
    println!("cargo:rerun-if-changed=../../instruction/db/migrations");
}
