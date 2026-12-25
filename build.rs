fn main() {
    println!("cargo:rerun-if-changed=assets/pranex-presence.ico");
    println!("cargo:rerun-if-changed=assets/pranex-presence.png");
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=guides");
    tauri_build::build();
}
