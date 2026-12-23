//! Renders UI without a window for tests and saves PNGs (needs a Vulkan/DX12 adapter; llvmpipe and WARP are fine).
/// Folder for test screenshots: `rusty/target/shots`.
pub fn shot_dir() -> std::path::PathBuf { let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/shots"); let _ = std::fs::create_dir_all(&d); d }
