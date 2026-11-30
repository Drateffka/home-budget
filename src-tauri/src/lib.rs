mod assets;
mod bills;
mod commands;
mod dates;
mod db;
mod maintenance;
mod profiles;
mod property_categories;
mod property_types;
mod recurring;
mod refunds;

use commands::Db;
use std::sync::Mutex;
use tauri::{LogicalSize, Manager, PhysicalPosition};

const WINDOW_MARGIN: f64 = 16.0;

fn fit_main_window(app: &tauri::App) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let Some(config) = app.config().app.windows.first() else {
        return window.show();
    };
    let monitor = match window.current_monitor()? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    };
    if let Some(monitor) = monitor {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let outer = window.outer_size()?;
        let inner = window.inner_size()?;
        let frame_width = outer.width.saturating_sub(inner.width) as f64 / scale;
        let frame_height = outer.height.saturating_sub(inner.height) as f64 / scale;
        let max_width = area.size.width as f64 / scale - frame_width;
        let max_height = area.size.height as f64 / scale - frame_height;
        let min_width = config.min_width.unwrap_or(0.0);
        let min_height = config.min_height.unwrap_or(0.0);
        let width = config.width.min((max_width - WINDOW_MARGIN).max(min_width));
        let height = config.height.min((max_height - WINDOW_MARGIN).max(min_height));
        window.set_size(LogicalSize::new(width, height))?;
        let outer_width = (width + frame_width) * scale;
        let outer_height = (height + frame_height) * scale;
        let x = area.position.x as f64 + (area.size.width as f64 - outer_width) / 2.0;
        let y = area.position.y as f64 + (area.size.height as f64 - outer_height) / 2.0;
        let top = y.round().max(area.position.y as f64);
        window.set_position(PhysicalPosition::new(x.round() as i32, top as i32))?;
        if max_width < min_width || max_height < min_height {
            window.maximize()?;
        }
    }
    window.show()
}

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
            profiles::migrate_legacy(&dir, &maintenance::files_root(app.handle())?)?;
            app.manage(Db { base: dir, active: Mutex::new(None), undo: Mutex::new(Default::default()) });
            fit_main_window(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            profiles::list_profiles,
            profiles::create_profile,
            profiles::open_profile,
            profiles::rename_profile,
            profiles::set_show_picker,
            profiles::export_profile,
            profiles::pick_import_file,
            profiles::import_profile,
            profiles::delete_profile,
            profiles::close_profile,
            commands::app_state,
            commands::set_setting,
            commands::list_currencies,
            property_types::list_property_types,
            property_types::create_property_type,
            property_types::rename_property_type,
            property_types::delete_property_type,
            commands::add_currency,
            commands::delete_currency,
            commands::set_rate,
            commands::set_base_currency,
            commands::complete_onboarding,
            commands::list_accounts,
            commands::create_account,
            commands::update_account,
            commands::set_account_archived,
            commands::delete_account,
            assets::list_assets,
            assets::create_asset,
            assets::update_asset,
            assets::dispose_property,
            assets::undo_property_disposal,
            assets::list_asset_valuations,
            assets::save_asset_valuation,
            assets::delete_asset_valuation,
            assets::property_month,
            assets::property_detail,
            bills::list_bill_schedules,
            bills::bill_average,
            bills::create_bill_schedule,
            bills::update_bill_schedule,
            bills::remove_bill_schedule,
            bills::bills_board,
            bills::set_bill_skip,
            bills::acknowledge_bill_problems,
            bills::set_bill_payment_period,
            bills::bill_trend,
            bills::bill_history,
            commands::list_categories,
            commands::create_category,
            commands::update_category,
            commands::set_category_archived,
            commands::delete_category,
            commands::merge_category,
            commands::list_transactions,
            commands::search_transactions,
            commands::get_transaction,
            commands::create_transaction,
            commands::update_transaction,
            commands::delete_transaction,
            commands::undo_delete,
            refunds::create_refund,
            refunds::delete_refund,
            refunds::list_refunds,
            refunds::purchase_refunds,
            commands::suggest,
            commands::month_summary,
            commands::year_total,
            commands::year_summary,
            commands::category_months,
            commands::budget,
            commands::year_budget,
            commands::set_budget,
            commands::copy_budget,
            recurring::list_recurring,
            recurring::pending_recurring,
            recurring::run_auto_recurring,
            recurring::confirm_recurring,
            recurring::skip_recurring,
            recurring::create_recurring,
            recurring::update_recurring,
            recurring::update_recurring_rule,
            recurring::catch_up_recurring,
            recurring::delete_recurring,
            maintenance::backup_now,
            maintenance::list_backups,
            maintenance::restore_backup,
            maintenance::open_folder,
            maintenance::backup_folder,
            maintenance::export_csv,
            maintenance::fetch_nbp_rates,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
