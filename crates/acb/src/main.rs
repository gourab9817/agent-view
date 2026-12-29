//! Board CLI and embedded web assets.
use rust_embed::RustEmbed;
use std::process::ExitCode;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct Page;

fn main() -> ExitCode {
    if !std::env::args_os().skip(1).eq(["version"]) {
        eprintln!("Usage: acb version");
        return ExitCode::from(2);
    }
    if Page::get("index.html").is_none() {
        eprintln!("Missing board assets. Run make build.");
        return ExitCode::FAILURE;
    }
    println!("acb {}", env!("CARGO_PKG_VERSION"));
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn bundled_page_includes_its_script_and_styles() {
        let index = Page::get("index.html").unwrap();
        let html = std::str::from_utf8(&index.data).unwrap();
        for suffix in [".js", ".css"] {
            let path = html
                .split('"')
                .find(|s| s.starts_with("/assets/") && s.ends_with(suffix))
                .unwrap();
            assert!(Page::get(&path[1..]).is_some(), "missing {path}");
        }
    }
}
