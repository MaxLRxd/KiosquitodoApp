//! Contrato de persistencia de fiados, personas y sus pagos parciales.

use crate::domain::fiados::{Fiado, FiadoConPagos, NuevoFiado, NuevoPagoFiado, Persona};
use crate::errors::AppResult;

pub trait FiadosRepo: Send + Sync {
    /// Todas las personas ordenadas por nombre normalizado.
    fn listar_personas(&self) -> AppResult<Vec<Persona>>;
    fn buscar_persona(&self, id: i64) -> AppResult<Option<Persona>>;
    fn buscar_persona_por_normalizado(&self, normalizado: &str) -> AppResult<Option<Persona>>;
    fn crear_persona(&self, nombre: &str, normalizado: &str) -> AppResult<Persona>;
    fn renombrar_persona(&self, id: i64, nombre: &str, normalizado: &str) -> AppResult<Persona>;
    /// Mueve todos los fiados de `duplicada_id` a `principal_id` y elimina la duplicada.
    fn unificar_personas(&self, principal_id: i64, duplicada_id: i64) -> AppResult<Persona>;
    /// Todos los fiados con sus pagos, ordenados por persona y fecha.
    fn listar_fiados(&self) -> AppResult<Vec<FiadoConPagos>>;
    fn buscar_fiado(&self, id: i64) -> AppResult<Option<FiadoConPagos>>;
    /// Crea el fiado vinculado a una persona y a un producto activo (toma su nombre actual).
    fn crear_fiado(&self, nuevo: &NuevoFiado) -> AppResult<Fiado>;
    /// Crea varios fiados en una sola transacción (todo o nada).
    fn crear_fiados(&self, nuevos: &[NuevoFiado]) -> AppResult<Vec<Fiado>>;
    /// Elimina el fiado y, en cascada, sus pagos.
    fn eliminar_fiado(&self, id: i64) -> AppResult<()>;
    /// Inserta el pago y devuelve el fiado actualizado con sus pagos.
    fn registrar_pago(&self, pago: &NuevoPagoFiado) -> AppResult<FiadoConPagos>;
}
