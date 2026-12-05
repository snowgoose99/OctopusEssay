// src-tauri/src/lib.rs
mod fs_commands;
mod gemini_ai;
mod webdav_sync;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(gemini_ai::GeminiCancelState::default())
        .invoke_handler(tauri::generate_handler![
            fs_commands::get_platform_info,
            fs_commands::ensure_directory,
            fs_commands::list_directories,
            fs_commands::init_workspace,
            fs_commands::list_markdown_files,
            fs_commands::save_file_order,
            fs_commands::read_novel_file,
            fs_commands::atomic_save_file,
            fs_commands::create_snapshot,
            fs_commands::create_novel_file,
            fs_commands::duplicate_novel_file,
            fs_commands::rename_novel_file,
            fs_commands::delete_novel_file,
            fs_commands::list_trash_files,
            fs_commands::restore_trash_file,
            fs_commands::permanently_delete_trash_file,
            fs_commands::empty_trash,
            fs_commands::list_snapshots,
            fs_commands::save_binary_file,
            fs_commands::save_binary_file_base64,
            fs_commands::check_storage_permission,
            fs_commands::request_storage_permission,
            fs_commands::set_system_bars_theme,
            webdav_sync::get_webdav_config,
            webdav_sync::save_webdav_config,
            webdav_sync::test_webdav_connection,
            webdav_sync::sync_workspace_webdav,
            gemini_ai::get_gemini_config,
            gemini_ai::save_gemini_config,
            gemini_ai::test_gemini_connection,
            gemini_ai::stream_gemini_generate,
            gemini_ai::cancel_gemini_generate,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
