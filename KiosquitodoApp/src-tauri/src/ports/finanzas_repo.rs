//! Contrato de persistencia de finanzas: egresos, saldos por período y
//! reposición de stock con egreso automático.

use crate::domain::finanzas::{
    Egreso, NuevoEgreso, Reposicion, ReposicionStock, ResultadoReposicion,
    ResultadoReversionReposicion, ResumenDatos, SaldoPeriodo, TipoPeriodo, TotalesMedio,
};
use crate::errors::AppResult;

/// Totales de ventas, devoluciones o egresos en un rango inclusivo de fechas
/// operativas (`YYYY-MM-DD`).
pub trait FinanzasRepo: Send + Sync {
    fn ventas_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio>;
    fn devoluciones_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio>;
    fn egresos_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio>;
    /// Pagos de fiados del rango, agrupados por medio (efectivo / MP).
    fn pagos_fiados_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio>;
    /// Devuelve `(monto acreditado MP, comisiones MP)` del rango.
    fn mp_periodo(&self, desde: &str, hasta: &str) -> AppResult<(i64, i64)>;

    fn resumen_datos(&self, tipo: TipoPeriodo, inicio: &str, fin: &str) -> AppResult<ResumenDatos>;

    fn listar_egresos(&self, desde: &str, hasta: &str) -> AppResult<Vec<Egreso>>;
    fn crear_egreso(
        &self,
        nuevo: &NuevoEgreso,
        movimiento_stock_id: Option<i64>,
    ) -> AppResult<Egreso>;
    fn eliminar_egreso(&self, id: i64) -> AppResult<()>;
    fn buscar_egreso(&self, id: i64) -> AppResult<Option<Egreso>>;

    /// Busca un egreso parecido por monto/fecha cercana o por detalle/fecha
    /// cercana. Devuelve el más próximo para avisar antes de duplicarlo.
    fn buscar_egreso_similar(
        &self,
        monto: i64,
        fecha: &str,
        detalle: &str,
    ) -> AppResult<Option<Egreso>>;
    fn existe_egreso_identico(&self, nuevo: &NuevoEgreso) -> AppResult<bool>;

    fn obtener_saldo(&self, tipo: TipoPeriodo, inicio: &str) -> AppResult<Option<SaldoPeriodo>>;
    /// Último saldo guardado cuyo período empieza en `inicio` o antes.
    fn saldo_anterior(&self, inicio: &str) -> AppResult<Option<SaldoPeriodo>>;
    /// Inserta o actualiza el saldo de un período; devuelve el persistido.
    fn guardar_saldo(&self, saldo: &SaldoPeriodo) -> AppResult<SaldoPeriodo>;

    /// Repone stock, registra el movimiento y crea el egreso vinculado en una
    /// sola transacción. Si `costo_unitario` es 0, no crea egreso.
    fn reponer_stock(&self, datos: &ReposicionStock) -> AppResult<ResultadoReposicion>;
    fn listar_reposiciones(&self, limite: i64) -> AppResult<Vec<Reposicion>>;
    fn revertir_reposicion(
        &self,
        movimiento_stock_id: i64,
    ) -> AppResult<ResultadoReversionReposicion>;
}
