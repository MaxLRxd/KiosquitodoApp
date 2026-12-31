//! Capa de entrada IPC: commands Tauri (aprox. a controllers de Spring Boot).
//!
//! Cada command es un envoltorio fino: construye el repo SQLite concreto
//! desde el `DbConn` del estado, instancia el service y devuelve el DTO.
//!
//! **Nota de alcance**: el token de MP se guarda en el keyring, pero el sync de
//! pagos y la conciliación online siguen DIFERIDOS por decisión del equipo;
//! aquí solo hay operaciones locales de producto, venta y cierre.

pub mod caja_cmd;
pub mod config_cmd;
pub mod fiados_cmd;
pub mod finanzas_cmd;
pub mod pago_cmd;
pub mod producto_cmd;
pub mod updater_cmd;
pub mod venta_cmd;
