//! Traits (puertos) que desacoplan la capa de aplicación de la infraestructura.

pub mod cierre_repo;
pub mod config_repo;
pub mod credencial_repo;
pub mod fiados_repo;
pub mod finanzas_repo;
pub mod mp_cliente;
pub mod pago_repo;
pub mod producto_repo;
pub mod venta_repo;

pub use cierre_repo::{CierrePersistido, CierreRepo};
pub use config_repo::ConfigRepo;
pub use credencial_repo::CredencialRepo;
pub use fiados_repo::FiadosRepo;
pub use finanzas_repo::FinanzasRepo;
pub use mp_cliente::MpCliente;
pub use pago_repo::PagoRepo;
pub use producto_repo::ProductoRepo;
pub use venta_repo::VentaRepo;
