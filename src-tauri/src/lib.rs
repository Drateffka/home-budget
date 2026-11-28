mod commands;
mod dates;
mod db;
mod maintenance;
mod recurring;

use commands::Db;
use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = match db::data_dir_override() {
                Some(dir) => dir,
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("budget.db");
            let conn = db::open(&path)?;
            let _ = maintenance::daily_backup(app.handle(), &conn);
            app.manage(Db { conn: Mutex::new(conn), path });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::initialize,
            commands::set_setting,
            commands::list_currencies,
            commands::set_rate,
            commands::list_accounts,
            commands::create_account,
            commands::update_account,
            commands::set_account_archived,
            commands::list_categories,
            commands::create_category,
            commands::update_category,
            commands::set_category_archived,
            commands::delete_category,
            commands::merge_category,
            commands::list_transactions,
            commands::create_transaction,
            commands::update_transaction,
            commands::delete_transaction,
            commands::suggest,
            commands::month_summary,
            commands::year_summary,
            commands::category_months,
            commands::budget,
            commands::set_budget,
            commands::copy_budget,
            recurring::list_recurring,
            recurring::pending_recurring,
            recurring::run_auto_recurring,
            recurring::confirm_recurring,
            recurring::skip_recurring,
            recurring::create_recurring,
            recurring::update_recurring,
            recurring::delete_recurring,
            maintenance::backup_now,
            maintenance::list_backups,
            maintenance::restore_backup,
            maintenance::open_folder,
            maintenance::export_csv,
            maintenance::fetch_nbp_rates,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
