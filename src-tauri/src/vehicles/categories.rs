use crate::property_categories::{Mover, move_expenses};
use rusqlite::{Connection, OptionalExtension, params};

pub const MIGRATION_VERSION: usize = 15;
pub const IS_VEHICLE_ASSET: &str = "role = 'vehicle'";

const GROUP_PL: &str = "Pojazdy";
const GROUP_EN: &str = "Vehicles";
const DEFAULTS_PL: [&str; 6] = ["Paliwo", "Ubezpieczenie", "Serwis", "Opony", "Parkingi", "Autostrady"];
const DEFAULTS_EN: [&str; 6] = ["Fuel", "Insurance", "Service", "Tyres", "Parking", "Motorways"];

pub fn seed(conn: &Connection, locale: &str) -> rusqlite::Result<()> {
    let (group, defaults) = if locale == "en" { (GROUP_EN, DEFAULTS_EN) } else { (GROUP_PL, DEFAULTS_PL) };
    conn.execute("INSERT INTO categories (kind, expense_class, name, sort_order, scope) VALUES ('expense', NULL, ?1, -1, 'vehicle_group')", params![group])?;
    for (order, name) in defaults.iter().enumerate() {
        conn.execute(
            "INSERT INTO categories (kind, expense_class, name, sort_order, scope, fuel) VALUES ('expense', 'operating', ?1, ?2, 'vehicle', ?3)",
            params![name, order as i64, order == 0],
        )?;
    }
    Ok(())
}

pub fn is_vehicle(conn: &Connection, asset_id: i64) -> rusqlite::Result<bool> {
    conn.query_row(&format!("SELECT EXISTS (SELECT 1 FROM assets WHERE id = ?1 AND {IS_VEHICLE_ASSET})"), params![asset_id], |r| r.get(0))
}

pub fn migrate_existing(conn: &Connection) -> rusqlite::Result<()> {
    let categories: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
    let seeded: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM categories WHERE scope = 'vehicle_group')", [], |r| r.get(0))?;
    if categories == 0 || seeded {
        return Ok(());
    }
    let locale: Option<String> = conn.query_row("SELECT value FROM settings WHERE key = 'locale'", [], |r| r.get(0)).optional()?;
    conn.execute("UPDATE categories SET fuel = 0 WHERE fuel = 1", [])?;
    seed(conn, locale.as_deref().unwrap_or("pl"))?;
    let mut mover = Mover::new(conn, "vehicle");
    move_expenses(conn, &mut mover, IS_VEHICLE_ASSET)
}
