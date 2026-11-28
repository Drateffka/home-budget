mod commands;
mod db;

use commands::Db;
use std::sync::Mutex;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("budget.db"))?;
            app.manage(Db(Mutex::new(conn)));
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
