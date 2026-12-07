use std::path::PathBuf;

fn main() {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../proto");
    let ficheros = ["common", "entities", "orders", "events", "battle", "session", "world"]
        .map(|f| raiz.join(format!("bronzeage/v1/{f}.proto")));
    std::env::set_var("PROTOC", protoc_bin_vendored::protoc_bin_path().unwrap());
    // El descriptor va al lado: con él `campos` nombra los campos de cada entidad (el desglose por campo del modo tráfico del servidor).
    let descriptor = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("descriptor.bin");
    prost_build::Config::new().btree_map(["."]).file_descriptor_set_path(&descriptor).compile_protos(&ficheros, &[raiz]).unwrap();
    println!("cargo:rerun-if-changed=../../proto");
}
