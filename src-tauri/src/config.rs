//! 应用配置文件
//!
//! 设置只读写用户目录 `.ytools/config.json`。

use std::path::PathBuf;

/// 配置文件：`~/.ytools/config.json`
pub fn config_file_path() -> Result<PathBuf, String> {
    Ok(crate::notes::get_ytools_dir()?.join("config.json"))
}

/// 给前端 Store.load 用的配置文件绝对路径
#[tauri::command]
pub fn config_store_path() -> Result<String, String> {
    config_file_path().map(|path| path.to_string_lossy().into_owned())
}
