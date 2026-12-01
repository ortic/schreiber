//! Embeds the icon and version information in schreiber.exe (`schreiber.rc`).

fn main() {
    println!("cargo:rerun-if-changed=schreiber.rc");
    println!("cargo:rerun-if-changed=../../assets/icon/schreiber.ico");
    let macros = [
        concat!("SCHREIBER_VERSION=\"", env!("CARGO_PKG_VERSION"), "\""),
        concat!("SCHREIBER_VERSION_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
        concat!("SCHREIBER_VERSION_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
        concat!("SCHREIBER_VERSION_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
    ];
    // Not built for Windows: nothing to do. A cross build without a resource
    // compiler only warns.
    let result = embed_resource::compile("schreiber.rc", macros);
    if let embed_resource::CompilationResult::NotAttempted(missing) = &result {
        println!("cargo:warning=schreiber.exe is built without its icon: no {missing}");
    }
    result.manifest_optional().unwrap();
}
