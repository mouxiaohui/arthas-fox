fn main() {
    #[cfg(all(windows, feature = "desktop"))]
    {
        println!("cargo:rerun-if-changed=assets/arthas-fox.rc");
        println!("cargo:rerun-if-changed=assets/arthas-fox.ico");
        embed_resource::compile_for("assets/arthas-fox.rc", ["arthas-fox"], embed_resource::NONE)
            .manifest_required()
            .expect("无法将 Arthas Fox 图标嵌入 Windows 程序");
    }
}
