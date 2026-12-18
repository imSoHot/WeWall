fn main() {
    // 前端产物通过 generate_context! 在编译期嵌入，但 tauri-build 不会为 dist 目录
    // 声明依赖，导致「只改前端、不碰 Rust」时 cargo 认为无需重编、exe 仍是旧界面。
    // 这里显式声明依赖，任何 dist 变动都会触发重编。
    println!("cargo:rerun-if-changed=../dist");
    println!("cargo:rerun-if-changed=../dist/index.html");
    println!("cargo:rerun-if-changed=../dist/assets");

    tauri_build::build()
}
