//! Casos de uso de fiados: alta, agrupación por persona, pagos y bajas.

use crate::application::cierre_service::CierreService;
use crate::domain::fiados::{
    agrupar_por_persona, limpiar_nombre_persona, normalizar_nombre_persona, parsear_fecha,
    validar_fiado, validar_pago, Fiado, FiadoConPagos, NuevoFiado, NuevoPagoFiado, Persona,
    PersonaFiados,
};
use crate::errors::{AppError, AppResult};
use crate::ports::cierre_repo::CierreRepo;
use crate::ports::fiados_repo::FiadosRepo;

/// Casos de uso de fiados.
pub struct FiadosService<F: FiadosRepo, C: CierreRepo> {
    repo: F,
    cierre: CierreService<C>,
}

/// Valida y normaliza los datos de un fiado antes de persistirlo.
fn normalizar_fiado(mut nuevo: NuevoFiado) -> AppResult<NuevoFiado> {
    validar_fiado(&nuevo)?;
    let fecha = parsear_fecha(&nuevo.fecha).map_err(AppError::negocio)?;
    nuevo.fecha = fecha.format("%Y-%m-%d").to_string();
    Ok(nuevo)
}

impl<F: FiadosRepo, C: CierreRepo> FiadosService<F, C> {
    pub fn new(repo: F, cierre: CierreService<C>) -> Self {
        Self { repo, cierre }
    }

    /// Catálogo de personas ordenado alfabéticamente.
    pub fn listar_personas(&self) -> AppResult<Vec<Persona>> {
        self.repo.listar_personas()
    }

    /// Crea una persona o devuelve la existente si el nombre normalizado coincide.
    pub fn crear_persona(&self, nombre: &str) -> AppResult<Persona> {
        let limpio = limpiar_nombre_persona(nombre).map_err(AppError::negocio)?;
        let normalizado = normalizar_nombre_persona(&limpio);
        if let Some(existente) = self.repo.buscar_persona_por_normalizado(&normalizado)? {
            return Ok(existente);
        }
        self.repo.crear_persona(&limpio, &normalizado)
    }

    /// Cambia el nombre visible de una persona sin permitir colisiones normalizadas.
    pub fn renombrar_persona(&self, id: i64, nombre: &str) -> AppResult<Persona> {
        if id <= 0 {
            return Err(AppError::negocio("La persona no existe"));
        }
        let limpio = limpiar_nombre_persona(nombre).map_err(AppError::negocio)?;
        let normalizado = normalizar_nombre_persona(&limpio);
        let actual = self
            .repo
            .buscar_persona(id)?
            .ok_or_else(|| AppError::negocio("La persona no existe"))?;
        if let Some(otra) = self.repo.buscar_persona_por_normalizado(&normalizado)? {
            if otra.id != id {
                return Err(AppError::negocio("Ya existe una persona con ese nombre"));
            }
        }
        if actual.nombre == limpio {
            return Ok(actual);
        }
        self.repo.renombrar_persona(id, &limpio, &normalizado)
    }

    /// Une dos personas existentes: todos sus fiados pasan a la principal.
    pub fn unificar_personas(&self, principal_id: i64, duplicada_id: i64) -> AppResult<Persona> {
        if principal_id <= 0 || duplicada_id <= 0 {
            return Err(AppError::negocio("Persona inválida"));
        }
        if principal_id == duplicada_id {
            return Err(AppError::negocio(
                "No se puede unificar una persona consigo misma",
            ));
        }
        self.repo.unificar_personas(principal_id, duplicada_id)
    }

    /// Listado agrupado por persona: la vista previa muestra solo totales.
    pub fn listar(&self) -> AppResult<Vec<PersonaFiados>> {
        Ok(agrupar_por_persona(self.repo.listar_fiados()?))
    }

    /// Registra un fiado nuevo. El nombre de la persona y la fecha se normalizan.
    pub fn crear(&self, nuevo: NuevoFiado) -> AppResult<Fiado> {
        let nuevo = normalizar_fiado(nuevo)?;
        self.cierre.validar_caja_abierta_para_fiado(&nuevo.fecha)?;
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
        for nuevo in &normalizados {
            self.cierre.validar_caja_abierta_para_fiado(&nuevo.fecha)?;
        }
        self.repo.crear_fiados(&normalizados)
    }

    /// Elimina un fiado junto con sus pagos.
    pub fn eliminar(&self, id: i64) -> AppResult<()> {
        if id <= 0 {
            return Err(AppError::negocio("Identificador de fiado inválido"));
        }
        let actual = self
            .repo
            .buscar_fiado(id)?
            .ok_or_else(|| AppError::negocio("El fiado no existe"))?;
        self.cierre
            .validar_caja_abierta_para_fiado(&actual.fiado.fecha)?;
        self.repo.eliminar_fiado(id)
    }

    /// Registra un pago total o parcial, sin permitir superar el saldo pendiente.
    pub fn registrar_pago(&self, mut pago: NuevoPagoFiado) -> AppResult<FiadoConPagos> {
        validar_pago(&pago)?;
        let fecha = parsear_fecha(&pago.fecha).map_err(AppError::negocio)?;
        pago.fecha = fecha.format("%Y-%m-%d").to_string();
        self.cierre.validar_caja_abierta_para_fiado(&pago.fecha)?;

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
    use crate::application::cierre_service::MENSAJE_CAJA_CERRADA_FIADO;
    use crate::domain::fiados::MedioPagoFiado;
    use crate::infrastructure::db::repos::{CierreSqlite, FiadosSqlite};
    use crate::infrastructure::db::DbConn;

    fn servicio() -> (FiadosService<FiadosSqlite, CierreSqlite>, DbConn) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (
            FiadosService::new(
                FiadosSqlite::new(db.clone()),
                CierreService::new(CierreSqlite::new(db.clone())),
            ),
            db,
        )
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

    fn nuevo(producto_id: i64, persona_id: i64, importe: i64, fecha: &str) -> NuevoFiado {
        NuevoFiado {
            persona_id,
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
        let ana = svc.crear_persona("  Ana  ").unwrap();
        let beto = svc.crear_persona("Beto").unwrap();

        let primero = svc
            .crear(nuevo(producto_id, ana.id, 2_800, "2026-11-20"))
            .unwrap();
        assert_eq!(primero.persona_id, ana.id);
        assert_eq!(primero.persona, "Ana");
        assert_eq!(primero.producto_nombre, "Alfajor");
        assert_eq!(primero.pagado, 0);
        assert_eq!(primero.saldo, 2_800);

        svc.crear(nuevo(producto_id, beto.id, 1_400, "2026-11-21"))
            .unwrap();
        svc.crear(nuevo(producto_id, ana.id, 1_400, "2026-11-22"))
            .unwrap();

        let grupos = svc.listar().unwrap();
        assert_eq!(grupos.len(), 2);
        assert_eq!(grupos[0].persona_id, ana.id);
        assert_eq!(grupos[0].persona, "Ana");
        assert_eq!(grupos[0].cantidad, 2);
        assert_eq!(grupos[0].total, 4_200);
        assert_eq!(grupos[0].saldo, 4_200);
        assert_eq!(grupos[0].fiados.len(), 2);
        assert_eq!(grupos[1].persona_id, beto.id);
        assert_eq!(grupos[1].persona, "Beto");
    }

    #[test]
    fn registra_pagos_parciales_hasta_saldar() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Coca", 1_800);
        let ana = svc.crear_persona("Ana").unwrap();
        let fiado = svc
            .crear(nuevo(producto_id, ana.id, 3_600, "2026-11-27"))
            .unwrap();

        let tras_primero = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 1_000,
                fecha: "2026-11-28".into(),
                medio: MedioPagoFiado::Efectivo,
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
                medio: MedioPagoFiado::MercadoPago,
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
                medio: MedioPagoFiado::Efectivo,
            })
            .unwrap_err();
        assert!(error.to_string().contains("ya está pago"));
    }

    #[test]
    fn rechaza_pago_mayor_al_saldo() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Agua", 1_200);
        let ana = svc.crear_persona("Ana").unwrap();
        let fiado = svc
            .crear(nuevo(producto_id, ana.id, 2_400, "2026-11-27"))
            .unwrap();

        let error = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 2_500,
                fecha: "2026-11-28".into(),
                medio: MedioPagoFiado::Efectivo,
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
        let persona = svc.crear_persona("Ana Pérez").unwrap();

        let creados = svc
            .crear_varios(vec![
                nuevo(alfajor, persona.id, 2_800, "2026-11-27"),
                nuevo(coca, persona.id, 3_600, "2026-11-27"),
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
        let ana = svc.crear_persona("Ana").unwrap();

        let error = svc
            .crear_varios(vec![
                nuevo(producto_id, ana.id, 1_200, "2026-11-27"),
                nuevo(999, ana.id, 1_000, "2026-11-27"),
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
        let ana = svc.crear_persona("Ana").unwrap();
        let error = svc
            .crear_varios(vec![
                nuevo(producto_id, ana.id, 1_200, "2026-11-27"),
                nuevo(producto_id, ana.id, 2_000, "2026-11-27"),
                nuevo(producto_id, ana.id, 2_000, "2026-11-27"),
                nuevo(producto_id, ana.id, 2_000, "2026-11-27"),
                nuevo(producto_id, ana.id, 2_000, "2026-11-27"),
                nuevo(producto_id, ana.id, 2_000, "2026-11-27"),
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
        let ana = svc.crear_persona("Ana").unwrap();
        let error = svc
            .crear(nuevo(999, ana.id, 1_000, "2026-11-27"))
            .unwrap_err();
        assert!(error.to_string().contains("no existe"));
    }

    #[test]
    fn elimina_fiado_y_sus_pagos() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Café", 2_600);
        let ana = svc.crear_persona("Ana").unwrap();
        let fiado = svc
            .crear(nuevo(producto_id, ana.id, 5_200, "2026-11-27"))
            .unwrap();
        svc.registrar_pago(NuevoPagoFiado {
            fiado_id: fiado.id,
            monto: 2_000,
            fecha: "2026-11-28".into(),
            medio: MedioPagoFiado::Efectivo,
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

    #[test]
    fn crear_persona_reutiliza_variantes_equivalentes() {
        let (svc, _db) = servicio();
        let pepe = svc.crear_persona("  Pepe  ").unwrap();
        assert_eq!(pepe.nombre, "Pepe");

        let misma = svc.crear_persona("PEPE").unwrap();
        assert_eq!(misma.id, pepe.id);
        assert_eq!(misma.nombre, "Pepe");

        let jose = svc.crear_persona("José").unwrap();
        let mismo_jose = svc.crear_persona("jose").unwrap();
        assert_eq!(mismo_jose.id, jose.id);
        assert_eq!(mismo_jose.nombre, "José");

        let pepito = svc.crear_persona("Pepito").unwrap();
        assert_ne!(pepito.id, pepe.id);
        assert_eq!(svc.listar_personas().unwrap().len(), 3);
    }

    #[test]
    fn renombrar_persona_rechaza_nombre_equivalente_a_otra() {
        let (svc, _db) = servicio();
        let pepe = svc.crear_persona("Pepe").unwrap();
        let jose = svc.crear_persona("José").unwrap();

        let renombrada = svc.renombrar_persona(pepe.id, "  Pepe   Gómez ").unwrap();
        assert_eq!(renombrada.nombre, "Pepe Gómez");

        let error = svc.renombrar_persona(jose.id, "pepe gomez").unwrap_err();
        assert!(error.to_string().contains("Ya existe una persona"));

        let error = svc.renombrar_persona(pepe.id, "JOSE").unwrap_err();
        assert!(error.to_string().contains("Ya existe una persona"));

        let mismo = svc.renombrar_persona(jose.id, "  José ").unwrap();
        assert_eq!(mismo.nombre, "José");
    }

    #[test]
    fn unificar_personas_agrupa_fiados_y_conserva_pagos() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Alfajor", 1_400);
        let pepe = svc.crear_persona("Pepe").unwrap();
        let pepito = svc.crear_persona("Pepito").unwrap();
        let f1 = svc
            .crear(nuevo(producto_id, pepe.id, 2_800, "2026-11-20"))
            .unwrap();
        let f2 = svc
            .crear(nuevo(producto_id, pepito.id, 4_200, "2026-11-21"))
            .unwrap();
        svc.registrar_pago(NuevoPagoFiado {
            fiado_id: f2.id,
            monto: 1_200,
            fecha: "2026-11-22".into(),
            medio: MedioPagoFiado::Efectivo,
        })
        .unwrap();

        let principal = svc.unificar_personas(pepe.id, pepito.id).unwrap();
        assert_eq!(principal.id, pepe.id);

        let grupos = svc.listar().unwrap();
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].persona_id, pepe.id);
        assert_eq!(grupos[0].persona, "Pepe");
        assert_eq!(grupos[0].cantidad, 2);
        assert_eq!(grupos[0].total, 7_000);
        assert_eq!(grupos[0].pagado, 1_200);
        assert_eq!(grupos[0].saldo, 5_800);
        assert_eq!(grupos[0].fiados.len(), 2);
        assert_eq!(f1.persona_id, pepe.id);
        assert!(svc
            .listar_personas()
            .unwrap()
            .iter()
            .all(|p| p.id == pepe.id));

        assert!(svc.unificar_personas(pepe.id, pepe.id).is_err());
        assert!(svc.unificar_personas(pepe.id, 999).is_err());
    }

    fn cerrar_caja(db: &DbConn, fecha: &str) {
        db.conn
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO cierres_caja (fecha) VALUES (?1)",
                rusqlite::params![fecha],
            )
            .unwrap();
    }

    #[test]
    fn caja_cerrada_bloquea_altas_pagos_y_eliminacion() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Café", 2_600);
        let ana = svc.crear_persona("Ana").unwrap();
        let fiado = svc
            .crear(nuevo(producto_id, ana.id, 2_600, "2026-11-27"))
            .unwrap();

        cerrar_caja(&db, "2026-11-27");
        let mensaje = format!("Regla de negocio: {MENSAJE_CAJA_CERRADA_FIADO}");

        let error_alta = svc
            .crear(nuevo(producto_id, ana.id, 2_600, "2026-11-27"))
            .unwrap_err();
        assert_eq!(error_alta.to_string(), mensaje);

        let error_lote = svc
            .crear_varios(vec![nuevo(producto_id, ana.id, 2_600, "2026-11-27")])
            .unwrap_err();
        assert_eq!(error_lote.to_string(), mensaje);

        let error_pago = svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 1_000,
                fecha: "2026-11-27".into(),
                medio: MedioPagoFiado::Efectivo,
            })
            .unwrap_err();
        assert_eq!(error_pago.to_string(), mensaje);

        let error_baja = svc.eliminar(fiado.id).unwrap_err();
        assert_eq!(error_baja.to_string(), mensaje);

        // El fiado y su stock siguen intactos.
        assert_eq!(svc.listar().unwrap()[0].saldo, 2_600);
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
        assert_eq!(stock, 8);
    }

    #[test]
    fn caja_abierta_otro_dia_no_bloquea_operaciones_del_fiado() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db, "Café", 2_600);
        let ana = svc.crear_persona("Ana").unwrap();
        let fiado = svc
            .crear(nuevo(producto_id, ana.id, 2_600, "2026-11-27"))
            .unwrap();

        // Cerrar el 28 no impide operar el fiado del 27 (o con fecha 29).
        cerrar_caja(&db, "2026-11-28");
        assert!(svc
            .registrar_pago(NuevoPagoFiado {
                fiado_id: fiado.id,
                monto: 1_000,
                fecha: "2026-11-29".into(),
                medio: MedioPagoFiado::MercadoPago,
            })
            .is_ok());
        assert!(svc.eliminar(fiado.id).is_ok());
    }

    #[test]
    fn eliminar_fiado_inexistente_falla() {
        let (svc, _db) = servicio();
        let error = svc.eliminar(999).unwrap_err();
        assert!(error.to_string().contains("no existe"));
    }
}
