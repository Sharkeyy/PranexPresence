fn main() -> std::io::Result<()> {
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        const ICON: &str = "assets/pranex-presence.ico";
        println!("cargo:rerun-if-changed={ICON}");
        winresource::WindowsResource::new()
            .set("ProductName", "PranexPresence")
            .set("FileDescription", "PranexPresence")
            .set_icon(ICON)
            .compile_for("pranex-presence")?;
    }
    Ok(())
}
