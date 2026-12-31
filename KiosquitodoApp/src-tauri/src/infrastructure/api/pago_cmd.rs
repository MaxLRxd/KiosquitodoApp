//! Commands Tauri de pagos importados de Mercado Pago (`mp_pagos`).

use crate::domain::pago::PagoMp;
use crate::infrastructure::db::{repos::PagoSqlite, DbConn};
use crate::ports::pago_repo::PagoRepo;
use chrono::NaiveDate;
use tauri::State;

/// Valida una fecha local `YYYY-MM-DD` opcional y devuelve el extremo inferior
/// del rango como timestamp local naive. Vacío = sin límite inferior.
fn extremo_desde(fecha: &str) -> Result<String, String> {
    let fecha = fecha.trim();
    if fecha.is_empty() {
        return Ok("0001-01-01T00:00:00".to_string());
    }
    NaiveDate::parse_from_str(fecha, "%Y-%m-%d")
        .map_err(|_| "La fecha desde debe tener formato YYYY-MM-DD".to_string())?;
    Ok(format!("{fecha}T00:00:00"))
}

/// Valida una fecha local `YYYY-MM-DD` opcional y devuelve el extremo superior
/// del rango como timestamp local naive. Vacío = sin límite superior.
fn extremo_hasta(fecha: &str) -> Result<String, String> {
    let fecha = fecha.trim();
    if fecha.is_empty() {
        return Ok("9999-12-31T23:59:59".to_string());
    }
    NaiveDate::parse_from_str(fecha, "%Y-%m-%d")
        .map_err(|_| "La fecha hasta debe tener formato YYYY-MM-DD".to_string())?;
    Ok(format!("{fecha}T23:59:59"))
}

/// Lista los pagos/transferencias de Mercado Pago en un rango de fechas
/// locales (`YYYY-MM-DD`), inclusive. Un extremo vacío = sin límite.
#[tauri::command(rename_all = "snake_case")]
pub fn listar_pagos_mp(
    db: State<'_, DbConn>,
    desde: String,
    hasta: String,
) -> Result<Vec<PagoMp>, String> {
    let d = desde.trim();
    let h = hasta.trim();
    if !d.is_empty() && !h.is_empty() && d > h {
        return Err("La fecha desde no puede ser posterior a la fecha hasta".to_string());
    }
    let desde_ts = extremo_desde(d)?;
    let hasta_ts = extremo_hasta(h)?;
    PagoSqlite::new(db.inner().clone())
        .pagos_en_rango(&desde_ts, &hasta_ts)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extremos_vacios_no_limitan() {
        assert_eq!(extremo_desde("").unwrap(), "0001-01-01T00:00:00");
        assert_eq!(extremo_hasta("  ").unwrap(), "9999-12-31T23:59:59");
    }

    #[test]
    fn fecha_valida_se_convierte_en_inicio_y_fin_del_dia() {
        assert_eq!(extremo_desde("2026-09-07").unwrap(), "2026-09-07T00:00:00");
        assert_eq!(extremo_hasta("2026-09-07").unwrap(), "2026-09-07T23:59:59");
    }

    #[test]
    fn fecha_invalida_se_rechaza() {
        assert!(extremo_desde("07/09/2026").is_err());
        assert!(extremo_hasta("2026-13-01").is_err());
    }
}
