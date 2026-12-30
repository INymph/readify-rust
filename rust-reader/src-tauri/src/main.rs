// Readify（Rust 版）桌面入口；iOS 入口由 lib.rs 的 mobile_entry_point 生成。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    readify_rust_lib::run()
}
