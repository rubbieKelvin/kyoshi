fn main() {
    println!("cargo:rerun-if-changed=proto/stream_list.proto");
    tonic_prost_build::configure()
        .build_server(false)
        .compile_protos(&["proto/stream_list.proto"], &["proto", "/opt/homebrew/include"])
        .unwrap();
}
