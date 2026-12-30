mod analysis_export;
mod assets;
mod bank_import;
mod bills;
mod commands;
mod dates;
mod db;
mod excel_import;
mod import_rules;
mod investments;
mod loans;
mod maintenance;
mod nbp;
mod net_worth;
mod profiles;
mod property_categories;
mod property_types;
mod recurring;
mod refunds;
mod trips;
mod updates;
mod vehicles;

use commands::Db;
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = match db::data_dir_override() {
                Some(dir) => dir,
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&dir)?;
            profiles::migrate_legacy(&dir, &maintenance::files_root(app.handle())?)?;
            app.manage(Db::new(dir));
            app.manage(excel_import::commands::ExcelImport::default());
            fit_main_window(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            updates::updates_allowed,
            updates::restart_app,
            vehicles::set_fuel_category,
            vehicles::set_vehicle_archived,
            vehicles::fuel::fuel_log,
            vehicles::detail::vehicle_detail,
            vehicles::reminders::list_vehicle_reminders,
            vehicles::reminders::save_vehicle_reminder,
            vehicles::reminders::delete_vehicle_reminder,
            vehicles::reminders::complete_vehicle_reminder,
            vehicles::reminders::undo_vehicle_reminder_done,
            vehicles::reminders::reminder_alerts,
            vehicles::reminders::mark_vehicle_reminders_seen,
            vehicles::comparison::vehicle_comparison,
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
            bank_import::account_number,
            bank_import::start_bank_import,
            bank_import::bank_import,
            bank_import::save_import_accounts,
            bank_import::change_import_row_account,
            bank_import::hidden_import_rows,
            bank_import::restore_import_row,
            bank_import::answer_import_overlap,
            bank_import::choose_import_opening,
            bank_import::choose_import_bank_category,
            bank_import::list_bank_categories,
            bank_import::update_bank_category,
            bank_import::delete_bank_category,
            bank_import::import_refund_options,
            bank_import::similar_import_rows,
            bank_import::save_rule_in_import,
            bank_import::save_bank_import,
            bank_import::cancel_bank_import,
            bank_import::list_bank_imports,
            bank_import::undo_bank_import,
            bank_import::transaction_bank_data,
            bank_import::refund_bank_data,
            import_rules::list_import_rules,
            import_rules::create_import_rules,
            import_rules::update_import_rule,
            import_rules::delete_import_rule,
            import_rules::suggest_import_rules,
            assets::list_assets,
            assets::create_asset,
            loans::list_loans,
            loans::create_loan,
            loans::forgive_loan,
            investments::types::list_investment_types,
            investments::types::save_investment_type,
            investments::types::delete_investment_type,
            investments::types::reorder_investment_types,
            investments::list_investments,
            investments::investment_detail,
            investments::create_investment,
            investments::update_investment,
            investments::buy_investment,
            investments::sell_investment,
            investments::undo_investment_close,
            investments::delete_investment,
            investments::invested_in_period,
            assets::update_asset,
            assets::dispose_property,
            assets::undo_property_disposal,
            assets::list_asset_valuations,
            assets::save_asset_valuation,
            assets::delete_asset_valuation,
            assets::property_month,
            assets::property_months,
            assets::property_detail,
            assets::asset_value_series,
            net_worth::net_worth_parts,
            bills::list_bill_schedules,
            bills::bill_average,
            bills::create_bill_schedule,
            bills::update_bill_schedule,
            bills::remove_bill_schedule,
            bills::bills_board,
            bills::bills_badge,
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
            commands::account_history,
            trips::list_trips,
            trips::get_trip,
            trips::create_trip,
            trips::update_trip,
            trips::set_trip_archived,
            trips::set_trip_note,
            trips::compare::compare_trips,
            trips::settlement::create_trip_repayment,
            trips::settlement::update_trip_repayment,
            trips::settlement::delete_trip_repayment,
            trips::delete_trip,
            trips::costs::create_trip_cost,
            trips::costs::create_trip_transaction,
            trips::costs::update_trip_cost,
            trips::costs::delete_trip_cost,
            trips::links::trip_candidates,
            trips::links::attach_trip_lines,
            trips::links::detach_trip_line,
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
            commands::range_total,
            commands::range_months,
            commands::first_month,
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
            analysis_export::pick_analysis_path,
            vehicles::vehicle_odometer,
            analysis_export::export_analysis,
            maintenance::fetch_nbp_rates,
            excel_import::commands::choose_excel_file,
            excel_import::commands::import_excel_file,
            excel_import::commands::cancel_excel_import,
            excel_import::commands::excel_import_report,
            excel_import::commands::save_excel_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
