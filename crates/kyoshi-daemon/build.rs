use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=proto/stream_list.proto");
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rerun-if-changed=../../overlay/dist");

    // rust-embed needs the folder to exist; a fresh clone has no Vue build yet.
    let dist = Path::new("../../overlay/dist");
    if !dist.exists() {
        std::fs::create_dir_all(dist).unwrap();
        std::fs::write(
            dist.join("index.html"),
            "<!doctype html><meta charset=\"utf-8\"><p>Overlays not built. Run `pnpm build` in overlay/.</p>",
        )
        .unwrap();
    }

    tonic_prost_build::configure()
        .build_server(false)
        .compile_protos(
            &["proto/stream_list.proto"],
            &["proto", "/opt/homebrew/include"],
        )
        .unwrap();
}
