//! Casos de uso de fiados: alta, agrupación por persona, pagos y bajas.

use crate::domain::fiados::{
    agrupar_por_persona, parsear_fecha, validar_fiado, validar_pago, Fiado, FiadoConPagos,
    NuevoFiado, NuevoPagoFiado, PersonaFiados,
};
use crate::errors::{AppError, AppResult};
use crate::ports::fiados_repo::FiadosRepo;

/// Casos de uso de fiados.
pub struct FiadosService<F: FiadosRepo> {
    repo: F,
}

/// Valida y normaliza los datos de un fiado antes de persistirlo.
fn normalizar_fiado(mut nuevo: NuevoFiado) -> AppResult<NuevoFiado> {
    validar_fiado(&nuevo)?;
    let fecha = parsear_fecha(&nuevo.fecha).map_err(AppError::negocio)?;
    nuevo.persona = nuevo.persona.trim().to_string();
    nuevo.fecha = fecha.format("%Y-%m-%d").to_string();
    Ok(nuevo)
}

impl<F: FiadosRepo> FiadosService<F> {
    pub fn new(repo: F) -> Self {
        Self { repo }
    }

    /// Listado agrupado por persona: la vista previa muestra solo totales.
    pub fn listar(&self) -> AppResult<Vec<PersonaFiados>> {
        Ok(agrupar_por_persona(self.repo.listar_fiados()?))
    }

    /// Registra un fiado nuevo. El nombre de la persona y la fecha se normalizan.
    pub fn crear(&self, nuevo: NuevoFiado) -> AppResult<Fiado> {
        let nuevo = normalizar_fiado(nuevo)?;
        self.repo.crear_fiado(&nuevo)
    }

    /// Registra en bloque los fiados de un carrito (todo o nada).
    pub fn crear_varios(&self, nuevos: Vec<NuevoFiado>) -> AppResult<Vec<Fiado>> {
        if nuevos.is_empty() {
            return Err(AppError::negocio("Agregá al menos un producto al carrito"));
        }
        let mut normalizados = Vec::with_capacity(nuevos.len());
        for nuevo in nuevos {
            normalizados.push(normalizar_fiado(nuevo)?);
        }
        self.repo.crear_fiados(&normalizados)
    }

    /// Elimina un fiado junto con sus pagos.
    pub fn eliminar(&self, id: i64) -> AppResult<()> {
        if id <= 0 {
            return Err(AppError::negocio("Identificador de fiado inválido"));
        }
        self.repo.eliminar_fiado(id)
    }

    /// Registra un pago total o parcial, sin permitir superar el saldo pendiente.
    pub fn registrar_pago(&self, mut pago: NuevoPagoFiado) -> AppResult<FiadoConPagos> {
        validar_pago(&pago)?;
        let fecha = parsear_fecha(&pago.fecha).map_err(AppError::negocio)?;
        pago.fecha = fecha.format("%Y-%m-%d").to_string();

        let actual = self
            .repo
            .buscar_fiado(pago.fiado_id)?
            .ok_or_else(|| AppError::negocio("El fiado no existe"))?;
        if actual.fiado.saldo <= 0 {
            return Err(AppError::negocio("El fiado ya está pago"));
        }
        if pago.monto > actual.fiado.saldo {
            return Err(AppError::negocio(format!(
                "El pago (${}.{:02}) supera el saldo pendiente (${}.{:02})",
                pago.monto / 100,
                pago.monto % 100,
                actual.fiado.saldo / 100,
                actual.fiado.saldo % 100,
            )));
        }
        self.repo.registrar_pago(&pago)
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::db::repos::FiadosSqlite;
    use crate::infrastructure::db::DbConn;

    fn servicio() -> (FiadosService<FiadosSqlite>, DbConn) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (FiadosService::new(FiadosSqlite::new(db.clone())), db)
    }

    fn crear_producto(db: &DbConn, nombre: &str, precio: i64) -> i64 {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock) VALUES (?1, ?2, 10)",
            rusqlite::params![nombre, precio],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn nuevo(producto_id: i64, persona: &str, importe: i64, fecha: &str) -> NuevoFiado {
        NuevoFiado {
            persona: persona.into(),
            producto_id,
            cantidad: 2,
            importe,
            fecha: fecha.into(),
        }
    }

    #[test]
    fn lista_vacia_sin_fiados() {
        let (svc, _db) = servicio();
        assert!(svc.listar().unwrap().is_empty());
    }

    #[test]
    fn crea_fiado_y_agrupa_por_persona() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Alfajor", 1_400);

        let primero = svc
            .crear(nuevo(producto_id, "  Ana  ", 2_800, "2026-11-20"))
            .unwrap();
        assert_eq!(primero.persona, "Ana");
        assert_eq!(primero.producto_nombre, "Alfajor");
        assert_eq!(primero.pagado, 0);
        assert_eq!(primero.saldo, 2_800);

        svc.crear(nuevo(producto_id, "Beto", 1_400, "2026-11-21"))
            .unwrap();
        svc.crear(nuevo(producto_id, "Ana", 1_400, "2026-11-22"))
            .unwrap();

        let grupos = svc.listar().unwrap();
        assert_eq!(grupos.len(), 2);
        assert_eq!(grupos[0].persona, "Ana");
        assert_eq!(grupos[0].cantidad, 2);
        assert_eq!(grupos[0].total, 4_200);
        assert_eq!(grupos[0].saldo, 4_200);
        assert_eq!(grupos[0].fiados.len(), 2);
        assert_eq!(grupos[1].persona, "Beto");
    }

    #[test]
    fn registra_pagos_parciales_hasta_saldar() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Coca", 1_800);
        let fiado = svc
            .crear(nuevo(producto_id, "Ana", 3_600, "2026-11-27"))
            .unwrap();

        let tras_primero = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 1_000,
                fecha: "2026-11-28".into(),
            })
            .unwrap();
        assert_eq!(tras_primero.fiado.pagado, 1_000);
        assert_eq!(tras_primero.fiado.saldo, 2_600);
        assert_eq!(tras_primero.pagos.len(), 1);

        let tras_segundo = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 2_600,
                fecha: "2026-11-29".into(),
            })
            .unwrap();
        assert_eq!(tras_segundo.fiado.pagado, 3_600);
        assert_eq!(tras_segundo.fiado.saldo, 0);
        assert_eq!(tras_segundo.pagos.len(), 2);

        let error = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 100,
                fecha: "2026-11-30".into(),
            })
            .unwrap_err();
        assert!(error.to_string().contains("ya está pago"));
    }

    #[test]
    fn rechaza_pago_mayor_al_saldo() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Agua", 1_200);
        let fiado = svc
            .crear(nuevo(producto_id, "Ana", 2_400, "2026-11-27"))
            .unwrap();

        let error = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 2_500,
                fecha: "2026-11-28".into(),
            })
            .unwrap_err();
        assert!(error.to_string().contains("supera el saldo pendiente"));
        assert_eq!(svc.listar().unwrap()[0].saldo, 2_400);
    }

    #[test]
    fn crea_varios_fiados_de_un_carrito() {
        let (svc, db) = servicio();
        let alfajor = crear_producto(&db, "Alfajor", 1_400);
        let coca = crear_producto(&db, "Coca", 1_800);

        let creados = svc
            .crear_varios(vec![
                nuevo(alfajor, "Ana Pérez", 2_800, "2026-11-27"),
                nuevo(coca, "Ana Pérez", 3_600, "2026-11-27"),
            ])
            .unwrap();
        assert_eq!(creados.len(), 2);
        assert_eq!(creados[0].persona, "Ana Pérez");

        let conn = db.conn.lock().unwrap();
        let stock_alfajor: i64 = conn
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                rusqlite::params![alfajor],
                |row| row.get(0),
            )
            .unwrap();
        let stock_coca: i64 = conn
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                rusqlite::params![coca],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock_alfajor, 8);
        assert_eq!(stock_coca, 8);
        drop(conn);

        let grupos = svc.listar().unwrap();
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].cantidad, 2);
        assert_eq!(grupos[0].saldo, 6_400);
    }

    #[test]
    fn crear_varios_es_atomico_si_un_producto_no_existe() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Agua", 1_200);

        let error = svc
            .crear_varios(vec![
                nuevo(producto_id, "Ana", 1_200, "2026-11-27"),
                nuevo(999, "Ana", 1_000, "2026-11-27"),
            ])
            .unwrap_err();
        assert!(error.to_string().contains("no existe"));
        assert!(svc.listar().unwrap().is_empty());

        let stock: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                rusqlite::params![producto_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock, 10);
    }

    #[test]
    fn rechaza_fiado_con_stock_insuficiente() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Agua", 1_200);
        let error = svc
            .crear_varios(vec![
                nuevo(producto_id, "Ana", 1_200, "2026-11-27"),
                nuevo(producto_id, "Ana", 2_000, "2026-11-27"),
                nuevo(producto_id, "Ana", 2_000, "2026-11-27"),
                nuevo(producto_id, "Ana", 2_000, "2026-11-27"),
                nuevo(producto_id, "Ana", 2_000, "2026-11-27"),
                nuevo(producto_id, "Ana", 2_000, "2026-11-27"),
            ])
            .unwrap_err();
        assert!(error.to_string().contains("Stock insuficiente"));
        assert!(svc.listar().unwrap().is_empty());
        let stock: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                rusqlite::params![producto_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock, 10);
    }

    #[test]
    fn rechaza_lote_vacio() {
        let (svc, _db) = servicio();
        let error = svc.crear_varios(Vec::new()).unwrap_err();
        assert!(error.to_string().contains("al menos un producto"));
    }

    #[test]
    fn rechaza_fiado_de_producto_inexistente() {
        let (svc, _db) = servicio();
        let error = svc
            .crear(nuevo(999, "Ana", 1_000, "2026-11-27"))
            .unwrap_err();
        assert!(error.to_string().contains("no existe"));
    }

    #[test]
    fn elimina_fiado_y_sus_pagos() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Café", 2_600);
        let fiado = svc
            .crear(nuevo(producto_id, "Ana", 5_200, "2026-11-27"))
            .unwrap();
        svc.registrar_pago(NuevoPagoFiado {
            fiado_id: fiado.id,
            monto: 2_000,
            fecha: "2026-11-28".into(),
        })
        .unwrap();

        svc.eliminar(fiado.id).unwrap();
        assert!(svc.listar().unwrap().is_empty());

        let conn = db.conn.lock().unwrap();
        let pagos: i64 = conn
            .query_row("SELECT COUNT(*) FROM fiado_pagos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pagos, 0);
        let stock: i64 = conn
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                rusqlite::params![producto_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stock, 10);
    }
}
