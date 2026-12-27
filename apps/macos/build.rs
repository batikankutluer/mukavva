use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=core/dist/core.js");
    if !Path::new("core/dist/core.js").exists() {
        panic!(
            "core/dist/core.js is missing; run `npm ci && npm run build:macos-core` in the repository root"
        );
    }
}
