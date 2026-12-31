//! Commands Tauri del módulo de ventas (POS local, R9).

use crate::application::cierre_service::CierreService;
use crate::application::venta_service::VentaService;
use crate::domain::venta::{DevolucionRegistrada, NuevaVenta, Venta, VentaItem};
use crate::infrastructure::db::{
    repos::{CierreSqlite, ProductoSqlite, VentaSqlite},
    DbConn,
};
use crate::ports::venta_repo::VentaRepo;
use tauri::State;

/// Registra una venta descontando stock y validando el medio de pago (R9).
#[tauri::command]
pub fn registrar_venta(db: State<'_, DbConn>, nueva: NuevaVenta) -> Result<Venta, String> {
    let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();
    CierreService::new(CierreSqlite::new(db.inner().clone()))
        .validar_caja_abierta(&hoy)
        .map_err(|e| e.to_string())?;

    let venta_repo = VentaSqlite::new(db.inner().clone());
    let producto_repo = ProductoSqlite::new(db.inner().clone());
    let venta = VentaService::new(venta_repo, producto_repo)
        .registrar_venta(&nueva)
        .map_err(|e| e.to_string())?;

    log::info!(
        "Venta {} registrada: {} ítems, total {} centavos, medio {:?}",
        venta.id,
        venta.items.len(),
        venta.total,
        venta.medio_pago
    );
    Ok(venta)
}

/// Obtiene una venta completa (con ítems) por id.
#[tauri::command]
pub fn obtener_venta(db: State<'_, DbConn>, id: i64) -> Result<Option<Venta>, String> {
    let venta_repo = VentaSqlite::new(db.inner().clone());
    let producto_repo = ProductoSqlite::new(db.inner().clone());
    VentaService::new(venta_repo, producto_repo)
        .obtener_venta(id)
        .map_err(|e| e.to_string())
}

/// Lista las ventas de un día (`YYYY-MM-DD`).
#[tauri::command]
pub fn listar_ventas_dia(db: State<'_, DbConn>, fecha: String) -> Result<Vec<Venta>, String> {
    let venta_repo = VentaSqlite::new(db.inner().clone());
    let producto_repo = ProductoSqlite::new(db.inner().clone());
    VentaService::new(venta_repo, producto_repo)
        .listar_ventas_dia(&fecha)
        .map_err(|e| e.to_string())
}

/// Lista las ventas en un rango de fechas locales (`YYYY-MM-DD`), inclusive.
/// Un extremo vacío significa sin límite en ese lado.
#[tauri::command(rename_all = "snake_case")]
pub fn listar_ventas_rango(
    db: State<'_, DbConn>,
    desde: String,
    hasta: String,
) -> Result<Vec<Venta>, String> {
    let venta_repo = VentaSqlite::new(db.inner().clone());
    let producto_repo = ProductoSqlite::new(db.inner().clone());
    VentaService::new(venta_repo, producto_repo)
        .listar_ventas_rango(&desde, &hasta)
        .map_err(|e| e.to_string())
}

/// Registra una devolución y repone el stock de los ítems devueltos.
#[tauri::command(rename_all = "snake_case")]
pub fn registrar_devolucion(
    db: State<'_, DbConn>,
    venta_id: i64,
    items: Vec<VentaItem>,
    motivo: Option<String>,
) -> Result<(), String> {
    let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();
    CierreService::new(CierreSqlite::new(db.inner().clone()))
        .validar_caja_abierta_para_devolucion(&hoy)
        .map_err(|e| e.to_string())?;

    let venta_repo = VentaSqlite::new(db.inner().clone());
    let producto_repo = ProductoSqlite::new(db.inner().clone());
    VentaService::new(venta_repo, producto_repo)
        .registrar_devolucion(venta_id, &items, motivo.as_deref())
        .map_err(|e| e.to_string())
}

/// Lista las devoluciones registradas, más recientes primero.
#[tauri::command]
pub fn listar_devoluciones(db: State<'_, DbConn>) -> Result<Vec<DevolucionRegistrada>, String> {
    let venta_repo = VentaSqlite::new(db.inner().clone());
    venta_repo.listar_devoluciones().map_err(|e| e.to_string())
}
