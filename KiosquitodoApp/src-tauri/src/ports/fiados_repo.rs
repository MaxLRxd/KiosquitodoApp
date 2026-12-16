//! Contrato de persistencia de fiados y sus pagos parciales.

use crate::domain::fiados::{Fiado, FiadoConPagos, NuevoFiado, NuevoPagoFiado};
use crate::errors::AppResult;

pub trait FiadosRepo: Send + Sync {
    /// Todos los fiados con sus pagos, ordenados por persona y fecha.
    fn listar_fiados(&self) -> AppResult<Vec<FiadoConPagos>>;
    fn buscar_fiado(&self, id: i64) -> AppResult<Option<FiadoConPagos>>;
    /// Crea el fiado vinculado a un producto activo (toma su nombre actual).
    fn crear_fiado(&self, nuevo: &NuevoFiado) -> AppResult<Fiado>;
    /// Crea varios fiados en una sola transacción (todo o nada).
    fn crear_fiados(&self, nuevos: &[NuevoFiado]) -> AppResult<Vec<Fiado>>;
    /// Elimina el fiado y, en cascada, sus pagos.
    fn eliminar_fiado(&self, id: i64) -> AppResult<()>;
    /// Inserta el pago y devuelve el fiado actualizado con sus pagos.
    fn registrar_pago(&self, pago: &NuevoPagoFiado) -> AppResult<FiadoConPagos>;
}
