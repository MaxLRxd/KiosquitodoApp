//! Commands Tauri del módulo de fiados.

use crate::application::fiados_service::FiadosService;
use crate::domain::fiados::{Fiado, FiadoConPagos, NuevoFiado, NuevoPagoFiado, PersonaFiados};
use crate::infrastructure::db::repos::FiadosSqlite;
use crate::infrastructure::db::DbConn;
use tauri::State;

/// Listado agrupado por persona (vista previa con el total adeudado).
#[tauri::command]
pub fn listar_fiados(db: State<'_, DbConn>) -> Result<Vec<PersonaFiados>, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo).listar().map_err(|e| e.to_string())
}

/// Registra un fiado nuevo vinculado a un producto del inventario.
#[tauri::command]
pub fn crear_fiado(db: State<'_, DbConn>, nuevo: NuevoFiado) -> Result<Fiado, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo)
        .crear(nuevo)
        .map_err(|e| e.to_string())
}

/// Registra varios fiados en una sola transacción (carrito del POS).
#[tauri::command]
pub fn crear_fiados(db: State<'_, DbConn>, nuevos: Vec<NuevoFiado>) -> Result<Vec<Fiado>, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo)
        .crear_varios(nuevos)
        .map_err(|e| e.to_string())
}

/// Registra un pago total o parcial sobre un fiado.
#[tauri::command]
pub fn registrar_pago_fiado(
    db: State<'_, DbConn>,
    pago: NuevoPagoFiado,
) -> Result<FiadoConPagos, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo)
        .registrar_pago(pago)
        .map_err(|e| e.to_string())
}

/// Elimina un fiado junto con sus pagos.
#[tauri::command]
pub fn eliminar_fiado(db: State<'_, DbConn>, id: i64) -> Result<(), String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo)
        .eliminar(id)
        .map_err(|e| e.to_string())
}
