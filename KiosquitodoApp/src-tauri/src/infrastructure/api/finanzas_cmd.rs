//! Commands Tauri del módulo de finanzas de caja.

use crate::application::finanzas_service::FinanzasService;
use crate::domain::finanzas::{
    Egreso, NuevoEgreso, Reposicion, ReposicionStock, ResultadoReposicion,
    ResultadoReversionReposicion, ResumenFinanzas, SaldoPeriodo, TipoPeriodo,
};
use crate::infrastructure::db::repos::FinanzasSqlite;
use crate::infrastructure::db::DbConn;
use tauri::State;

fn parsear_tipo(tipo: &str) -> Result<TipoPeriodo, String> {
    TipoPeriodo::desde_str(tipo).ok_or_else(|| {
        "Período inválido: usá dia, semana, mes, trimestre o cuatrimestre".to_string()
    })
}

/// Resumen calculado y real del período que contiene `referencia`.
#[tauri::command]
pub fn resumen_finanzas(
    db: State<'_, DbConn>,
    tipo: String,
    referencia: String,
) -> Result<ResumenFinanzas, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .resumen(parsear_tipo(&tipo)?, &referencia)
        .map_err(|e| e.to_string())
}

/// Guarda el saldo inicial y/o real de un período (upsert).
#[tauri::command]
pub fn guardar_saldo_periodo(
    db: State<'_, DbConn>,
    saldo: SaldoPeriodo,
) -> Result<SaldoPeriodo, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .guardar_saldo(saldo)
        .map_err(|e| e.to_string())
}

/// Lista los egresos del período que contiene `referencia`.
#[tauri::command]
pub fn listar_egresos_periodo(
    db: State<'_, DbConn>,
    tipo: String,
    referencia: String,
) -> Result<Vec<Egreso>, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .listar_egresos(parsear_tipo(&tipo)?, &referencia)
        .map_err(|e| e.to_string())
}

/// Crea un egreso manual. `permitir_duplicado` confirma el aviso de posible
/// duplicado con un egreso automático de reposición.
#[tauri::command(rename_all = "snake_case")]
pub fn crear_egreso(
    db: State<'_, DbConn>,
    nuevo: NuevoEgreso,
    permitir_duplicado: bool,
) -> Result<Egreso, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .crear_egreso(nuevo, permitir_duplicado)
        .map_err(|e| e.to_string())
}

/// Elimina un egreso manual. Los automáticos se rechazan con un mensaje claro.
#[tauri::command]
pub fn eliminar_egreso(db: State<'_, DbConn>, id: i64) -> Result<(), String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .eliminar_egreso(id)
        .map_err(|e| e.to_string())
}

/// Busca un egreso parecido por monto o detalle (aviso previo en la UI).
#[tauri::command]
pub fn buscar_egreso_similar(
    db: State<'_, DbConn>,
    monto: i64,
    fecha: String,
    detalle: Option<String>,
) -> Result<Option<Egreso>, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .buscar_egreso_similar(monto, &fecha, detalle.as_deref().unwrap_or(""))
        .map_err(|e| e.to_string())
}

/// Repone stock y genera el egreso automático vinculado (si hay costo).
#[tauri::command]
pub fn reponer_stock(
    db: State<'_, DbConn>,
    datos: ReposicionStock,
) -> Result<ResultadoReposicion, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .reponer_stock(datos)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn listar_reposiciones(
    db: State<'_, DbConn>,
    limite: Option<i64>,
) -> Result<Vec<Reposicion>, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .listar_reposiciones(limite.unwrap_or(50))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn revertir_reposicion(
    db: State<'_, DbConn>,
    movimiento_stock_id: i64,
) -> Result<ResultadoReversionReposicion, String> {
    let repo = FinanzasSqlite::new(db.inner().clone());
    FinanzasService::new(repo)
        .revertir_reposicion(movimiento_stock_id)
        .map_err(|e| e.to_string())
}
