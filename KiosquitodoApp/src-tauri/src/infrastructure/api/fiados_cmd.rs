//! Commands Tauri del módulo de fiados.

use crate::application::cierre_service::CierreService;
use crate::application::fiados_service::FiadosService;
use crate::domain::fiados::{
    Fiado, FiadoConPagos, NuevoFiado, NuevoPagoFiado, Persona, PersonaFiados,
};
use crate::infrastructure::db::repos::{CierreSqlite, FiadosSqlite};
use crate::infrastructure::db::DbConn;
use tauri::State;

/// Catálogo de personas disponibles para fiados.
#[tauri::command]
pub fn listar_personas(db: State<'_, DbConn>) -> Result<Vec<Persona>, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .listar_personas()
        .map_err(|e| e.to_string())
}

/// Crea una persona o devuelve la existente si el nombre normalizado coincide.
#[tauri::command]
pub fn crear_persona(db: State<'_, DbConn>, nombre: String) -> Result<Persona, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .crear_persona(&nombre)
        .map_err(|e| e.to_string())
}

/// Cambia el nombre visible de una persona existente.
#[tauri::command]
pub fn renombrar_persona(
    db: State<'_, DbConn>,
    id: i64,
    nombre: String,
) -> Result<Persona, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .renombrar_persona(id, &nombre)
        .map_err(|e| e.to_string())
}

/// Une dos personas: los fiados de la duplicada pasan a la principal.
#[tauri::command]
pub fn unificar_personas(
    db: State<'_, DbConn>,
    principal_id: i64,
    duplicada_id: i64,
) -> Result<Persona, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .unificar_personas(principal_id, duplicada_id)
        .map_err(|e| e.to_string())
}

/// Listado agrupado por persona (vista previa con el total adeudado).
#[tauri::command]
pub fn listar_fiados(db: State<'_, DbConn>) -> Result<Vec<PersonaFiados>, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .listar()
        .map_err(|e| e.to_string())
}

/// Registra un fiado nuevo vinculado a un producto del inventario.
#[tauri::command]
pub fn crear_fiado(db: State<'_, DbConn>, nuevo: NuevoFiado) -> Result<Fiado, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .crear(nuevo)
        .map_err(|e| e.to_string())
}

/// Registra varios fiados en una sola transacción (carrito del POS).
#[tauri::command]
pub fn crear_fiados(db: State<'_, DbConn>, nuevos: Vec<NuevoFiado>) -> Result<Vec<Fiado>, String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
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
    FiadosService::new(repo, cierre(&db))
        .registrar_pago(pago)
        .map_err(|e| e.to_string())
}

/// Elimina un fiado junto con sus pagos.
#[tauri::command]
pub fn eliminar_fiado(db: State<'_, DbConn>, id: i64) -> Result<(), String> {
    let repo = FiadosSqlite::new(db.inner().clone());
    FiadosService::new(repo, cierre(&db))
        .eliminar(id)
        .map_err(|e| e.to_string())
}

fn cierre(db: &State<'_, DbConn>) -> CierreService<CierreSqlite> {
    CierreService::new(CierreSqlite::new(db.inner().clone()))
}
