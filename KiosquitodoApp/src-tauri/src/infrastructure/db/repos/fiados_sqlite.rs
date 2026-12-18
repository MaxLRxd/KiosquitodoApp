//! Implementación SQLite del repositorio de fiados.

use crate::domain::fiados::{
    Fiado, FiadoConPagos, MedioPagoFiado, NuevoFiado, NuevoPagoFiado, PagoFiado, Persona,
};
use crate::errors::{AppError, AppResult};
use crate::infrastructure::db::DbConn;
use crate::ports::fiados_repo::FiadosRepo;
use rusqlite::{params, Connection, OptionalExtension, Row};

const COLUMNAS_FIADO: &str = "f.id, f.persona_id, p.nombre, f.producto_id, f.producto_nombre, \
    f.cantidad, f.importe, f.fecha, \
    COALESCE((SELECT SUM(pg.monto) FROM fiado_pagos pg WHERE pg.fiado_id = f.id), 0), \
    f.importe - COALESCE((SELECT SUM(pg.monto) FROM fiado_pagos pg WHERE pg.fiado_id = f.id), 0), \
    f.creado_en";

const COLUMNAS_PAGO: &str = "id, fiado_id, monto, fecha, medio, creado_en";

const JOIN_PERSONA: &str = "FROM fiados f JOIN personas p ON p.id = f.persona_id";

fn fila_a_fiado(row: &Row) -> rusqlite::Result<Fiado> {
    Ok(Fiado {
        id: row.get(0)?,
        persona_id: row.get(1)?,
        persona: row.get(2)?,
        producto_id: row.get(3)?,
        producto_nombre: row.get(4)?,
        cantidad: row.get(5)?,
        importe: row.get(6)?,
        fecha: row.get(7)?,
        pagado: row.get(8)?,
        saldo: row.get(9)?,
        creado_en: row.get(10)?,
    })
}

fn fila_a_persona(row: &Row) -> rusqlite::Result<Persona> {
    Ok(Persona {
        id: row.get(0)?,
        nombre: row.get(1)?,
    })
}

fn fila_a_pago(row: &Row) -> rusqlite::Result<PagoFiado> {
    let medio: String = row.get(4)?;
    Ok(PagoFiado {
        id: row.get(0)?,
        fiado_id: row.get(1)?,
        monto: row.get(2)?,
        fecha: row.get(3)?,
        medio: MedioPagoFiado::desde_str(&medio).unwrap_or(MedioPagoFiado::Efectivo),
        creado_en: row.get(5)?,
    })
}

fn pagos_de(conn: &Connection, fiado_id: i64) -> AppResult<Vec<PagoFiado>> {
    let sql = format!(
        "SELECT {COLUMNAS_PAGO} FROM fiado_pagos WHERE fiado_id = ?1 ORDER BY fecha ASC, id ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let pagos = stmt
        .query_map(params![fiado_id], fila_a_pago)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(pagos)
}

fn fiado_conn(conn: &Connection, id: i64) -> AppResult<Option<Fiado>> {
    let sql = format!("SELECT {COLUMNAS_FIADO} {JOIN_PERSONA} WHERE f.id = ?1");
    Ok(conn.query_row(&sql, params![id], fila_a_fiado).optional()?)
}

/// Inserta un fiado descontando stock y registrando el movimiento, usando una
/// conexión o transacción existente.
fn insertar_fiado(conn: &Connection, nuevo: &NuevoFiado) -> AppResult<Fiado> {
    let persona: String = conn
        .query_row(
            "SELECT nombre FROM personas WHERE id = ?1",
            params![nuevo.persona_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| AppError::negocio("La persona no existe"))?;

    let (nombre, stock_anterior): (String, i64) = conn
        .query_row(
            "SELECT nombre, stock FROM productos WHERE id = ?1 AND activo = 1",
            params![nuevo.producto_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| {
            AppError::negocio(format!(
                "Producto {} no existe o está inactivo",
                nuevo.producto_id
            ))
        })?;

    if stock_anterior < nuevo.cantidad {
        return Err(AppError::negocio(format!(
            "Stock insuficiente para {nombre} (disponible: {stock_anterior}, pedido: {})",
            nuevo.cantidad
        )));
    }

    let stock_nuevo = stock_anterior - nuevo.cantidad;
    conn.execute(
        "UPDATE productos SET stock = ?1, \
            actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
         WHERE id = ?2",
        params![stock_nuevo, nuevo.producto_id],
    )?;

    conn.execute(
        "INSERT INTO fiados \
         (persona_id, persona, producto_id, producto_nombre, cantidad, importe, fecha) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            nuevo.persona_id,
            persona,
            nuevo.producto_id,
            nombre,
            nuevo.cantidad,
            nuevo.importe,
            nuevo.fecha.trim(),
        ],
    )?;
    let id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO movimientos_stock \
         (producto_id, tipo, delta, stock_anterior, stock_nuevo, detalle, fiado_id) \
         VALUES (?1, 'venta', ?2, ?3, ?4, ?5, ?6)",
        params![
            nuevo.producto_id,
            -nuevo.cantidad,
            stock_anterior,
            stock_nuevo,
            format!("Fiado para {persona}"),
            id,
        ],
    )?;

    fiado_conn(conn, id)?.ok_or_else(|| AppError::negocio("No se pudo leer el fiado recién creado"))
}

/// Adaptador SQLite que implementa `FiadosRepo`.
pub struct FiadosSqlite {
    db: DbConn,
}

impl FiadosSqlite {
    pub fn new(db: DbConn) -> Self {
        Self { db }
    }
}

impl FiadosRepo for FiadosSqlite {
    fn listar_personas(&self) -> AppResult<Vec<Persona>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let mut stmt = conn
            .prepare("SELECT id, nombre FROM personas ORDER BY nombre_normalizado ASC, id ASC")?;
        let personas = stmt
            .query_map([], fila_a_persona)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(personas)
    }

    fn buscar_persona(&self, id: i64) -> AppResult<Option<Persona>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        Ok(conn
            .query_row(
                "SELECT id, nombre FROM personas WHERE id = ?1",
                params![id],
                fila_a_persona,
            )
            .optional()?)
    }

    fn buscar_persona_por_normalizado(&self, normalizado: &str) -> AppResult<Option<Persona>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        Ok(conn
            .query_row(
                "SELECT id, nombre FROM personas WHERE nombre_normalizado = ?1",
                params![normalizado],
                fila_a_persona,
            )
            .optional()?)
    }

    fn crear_persona(&self, nombre: &str, normalizado: &str) -> AppResult<Persona> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute(
            "INSERT INTO personas (nombre, nombre_normalizado) VALUES (?1, ?2)",
            params![nombre, normalizado],
        )?;
        Ok(Persona {
            id: conn.last_insert_rowid(),
            nombre: nombre.to_string(),
        })
    }

    fn renombrar_persona(&self, id: i64, nombre: &str, normalizado: &str) -> AppResult<Persona> {
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;
        let actualizadas = tx.execute(
            "UPDATE personas SET nombre = ?1, nombre_normalizado = ?2 WHERE id = ?3",
            params![nombre, normalizado, id],
        )?;
        if actualizadas == 0 {
            return Err(AppError::negocio("La persona no existe"));
        }
        tx.execute(
            "UPDATE fiados SET persona = ?1 WHERE persona_id = ?2",
            params![nombre, id],
        )?;
        tx.commit()?;
        Ok(Persona {
            id,
            nombre: nombre.to_string(),
        })
    }

    fn unificar_personas(&self, principal_id: i64, duplicada_id: i64) -> AppResult<Persona> {
        if principal_id == duplicada_id {
            return Err(AppError::negocio(
                "No se puede unificar una persona consigo misma",
            ));
        }
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;
        let principal: String = tx
            .query_row(
                "SELECT nombre FROM personas WHERE id = ?1",
                params![principal_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::negocio("La persona principal no existe"))?;
        let duplicada_existe: i64 = tx
            .query_row(
                "SELECT id FROM personas WHERE id = ?1",
                params![duplicada_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::negocio("La persona a unificar no existe"))?;
        tx.execute(
            "UPDATE fiados SET persona_id = ?1, persona = ?2 WHERE persona_id = ?3",
            params![principal_id, principal, duplicada_existe],
        )?;
        tx.execute("DELETE FROM personas WHERE id = ?1", params![duplicada_id])?;
        tx.commit()?;
        Ok(Persona {
            id: principal_id,
            nombre: principal,
        })
    }

    fn listar_fiados(&self) -> AppResult<Vec<FiadoConPagos>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql = format!(
            "SELECT {COLUMNAS_FIADO} {JOIN_PERSONA} \
             ORDER BY p.nombre_normalizado ASC, p.id ASC, f.fecha DESC, f.id DESC"
        );
        let fiados = {
            let mut stmt = conn.prepare(&sql)?;
            let filas = stmt
                .query_map([], fila_a_fiado)?
                .collect::<Result<Vec<_>, _>>()?;
            filas
        };
        let mut resultado = Vec::with_capacity(fiados.len());
        for fiado in fiados {
            let pagos = pagos_de(&conn, fiado.id)?;
            resultado.push(FiadoConPagos { fiado, pagos });
        }
        Ok(resultado)
    }

    fn buscar_fiado(&self, id: i64) -> AppResult<Option<FiadoConPagos>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let Some(fiado) = fiado_conn(&conn, id)? else {
            return Ok(None);
        };
        let pagos = pagos_de(&conn, id)?;
        Ok(Some(FiadoConPagos { fiado, pagos }))
    }

    fn crear_fiado(&self, nuevo: &NuevoFiado) -> AppResult<Fiado> {
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;
        let fiado = insertar_fiado(&tx, nuevo)?;
        tx.commit()?;
        Ok(fiado)
    }

    fn crear_fiados(&self, nuevos: &[NuevoFiado]) -> AppResult<Vec<Fiado>> {
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;
        let mut creados = Vec::with_capacity(nuevos.len());
        for nuevo in nuevos {
            creados.push(insertar_fiado(&tx, nuevo)?);
        }
        tx.commit()?;
        Ok(creados)
    }

    fn eliminar_fiado(&self, id: i64) -> AppResult<()> {
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;
        let (persona, producto_id, cantidad): (String, i64, i64) = tx
            .query_row(
                "SELECT p.nombre, f.producto_id, f.cantidad \
                 FROM fiados f JOIN personas p ON p.id = f.persona_id WHERE f.id = ?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::negocio("El fiado no existe"))?;

        // Solo repone stock si el fiado tuvo un descuento registrado (los
        // fiados anteriores a esta lógica no descontaban stock).
        let movimiento_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM movimientos_stock \
                 WHERE fiado_id = ?1 AND tipo = 'venta' AND delta < 0 AND revertido = 0 \
                 ORDER BY id DESC LIMIT 1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(movimiento_id) = movimiento_id {
            let stock_anterior: i64 = tx.query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                params![producto_id],
                |row| row.get(0),
            )?;
            let stock_nuevo = stock_anterior + cantidad;
            tx.execute(
                "UPDATE productos SET stock = ?1, \
                    actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
                 WHERE id = ?2",
                params![stock_nuevo, producto_id],
            )?;
            tx.execute(
                "UPDATE movimientos_stock SET revertido = 1, \
                    revertido_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
                 WHERE id = ?1",
                params![movimiento_id],
            )?;
            tx.execute(
                "INSERT INTO movimientos_stock \
                 (producto_id, tipo, delta, stock_anterior, stock_nuevo, detalle, fiado_id) \
                 VALUES (?1, 'error_carga', ?2, ?3, ?4, ?5, ?6)",
                params![
                    producto_id,
                    cantidad,
                    stock_anterior,
                    stock_nuevo,
                    format!("Reversión de fiado #{id} para {persona}"),
                    id,
                ],
            )?;
        }

        tx.execute("DELETE FROM fiados WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    fn registrar_pago(&self, pago: &NuevoPagoFiado) -> AppResult<FiadoConPagos> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute(
            "INSERT INTO fiado_pagos (fiado_id, monto, fecha, medio) VALUES (?1, ?2, ?3, ?4)",
            params![
                pago.fiado_id,
                pago.monto,
                pago.fecha.trim(),
                pago.medio.como_str()
            ],
        )?;
        let fiado = fiado_conn(&conn, pago.fiado_id)?
            .ok_or_else(|| AppError::negocio("El fiado no existe"))?;
        let pagos = pagos_de(&conn, pago.fiado_id)?;
        Ok(FiadoConPagos { fiado, pagos })
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::fiados::normalizar_nombre_persona;

    fn repo() -> (FiadosSqlite, DbConn) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (FiadosSqlite::new(db.clone()), db)
    }

    fn crear_persona(repo: &FiadosSqlite, nombre: &str) -> Persona {
        repo.crear_persona(nombre, &normalizar_nombre_persona(nombre))
            .unwrap()
    }

    fn insertar_producto(db: &DbConn, nombre: &str, activo: bool) -> i64 {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock, activo) \
             VALUES (?1, 1000, 10, ?2)",
            params![nombre, activo],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn nuevo(producto_id: i64, persona_id: i64, importe: i64) -> NuevoFiado {
        NuevoFiado {
            persona_id,
            producto_id,
            cantidad: 2,
            importe,
            fecha: "2026-11-27".into(),
        }
    }

    #[test]
    fn crea_fiado_con_nombre_de_producto_saldo_y_descuento_de_stock() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Alfajor", true);
        let persona = crear_persona(&repo, "Ana");
        let fiado = repo
            .crear_fiado(&nuevo(producto_id, persona.id, 2_800))
            .unwrap();

        assert_eq!(fiado.persona_id, persona.id);
        assert_eq!(fiado.persona, "Ana");
        assert_eq!(fiado.producto_nombre, "Alfajor");
        assert_eq!(fiado.pagado, 0);
        assert_eq!(fiado.saldo, 2_800);

        let stock: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                params![producto_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock, 8); // 10 - 2

        let conn = db.conn.lock().unwrap();
        let (tipo, delta, anterior, nuevo_stock, detalle, fiado_id): (
            String,
            i64,
            i64,
            i64,
            String,
            i64,
        ) = conn
            .query_row(
                "SELECT tipo, delta, stock_anterior, stock_nuevo, detalle, fiado_id \
                 FROM movimientos_stock WHERE producto_id = ?1",
                params![producto_id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(tipo, "venta");
        assert_eq!(delta, -2);
        assert_eq!(anterior, 10);
        assert_eq!(nuevo_stock, 8);
        assert_eq!(detalle, "Fiado para Ana");
        assert_eq!(fiado_id, fiado.id);
    }

    #[test]
    fn rechaza_stock_insuficiente_sin_cambios() {
        let (repo, db) = repo();
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock) VALUES ('Única', 1000, 1)",
            [],
        )
        .unwrap();
        let producto_id = conn.last_insert_rowid();
        drop(conn);

        let persona = crear_persona(&repo, "Ana");
        let error = repo
            .crear_fiado(&nuevo(producto_id, persona.id, 2_000))
            .unwrap_err();
        assert!(error.to_string().contains("Stock insuficiente"));

        let conn = db.conn.lock().unwrap();
        let stock: i64 = conn
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                params![producto_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock, 1);
        let fiados: i64 = conn
            .query_row("SELECT COUNT(*) FROM fiados", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fiados, 0);
        let movimientos: i64 = conn
            .query_row("SELECT COUNT(*) FROM movimientos_stock", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(movimientos, 0);
    }

    #[test]
    fn eliminar_fiado_repone_stock_y_marca_movimiento_revertido() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Café", true);
        let persona = crear_persona(&repo, "Ana");
        let fiado = repo
            .crear_fiado(&nuevo(producto_id, persona.id, 5_200))
            .unwrap();

        repo.eliminar_fiado(fiado.id).unwrap();

        let conn = db.conn.lock().unwrap();
        let stock: i64 = conn
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                params![producto_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock, 10);

        let (revertido, reversion): (i64, i64) = conn
            .query_row(
                "SELECT \
                    (SELECT revertido FROM movimientos_stock WHERE fiado_id = ?1 AND tipo = 'venta'), \
                    (SELECT COUNT(*) FROM movimientos_stock WHERE fiado_id = ?1 AND tipo = 'error_carga' AND delta = 2)",
                params![fiado.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(revertido, 1);
        assert_eq!(reversion, 1);
    }

    #[test]
    fn eliminar_fiado_legacy_sin_movimiento_no_modifica_stock() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Viejo", true);
        let persona = crear_persona(&repo, "Ana");
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO fiados \
             (persona_id, persona, producto_id, producto_nombre, cantidad, importe, fecha) \
             VALUES (?1, 'Ana', ?2, 'Viejo', 2, 2000, '2026-11-27')",
            params![persona.id, producto_id],
        )
        .unwrap();
        let fiado_id = conn.last_insert_rowid();
        drop(conn);

        repo.eliminar_fiado(fiado_id).unwrap();

        let stock: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                params![producto_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stock, 10);
    }

    #[test]
    fn rechaza_producto_inactivo_o_inexistente() {
        let (repo, db) = repo();
        let inactivo = insertar_producto(&db, "Viejo", false);
        let persona = crear_persona(&repo, "Ana");
        assert!(repo
            .crear_fiado(&nuevo(inactivo, persona.id, 1_000))
            .unwrap_err()
            .to_string()
            .contains("no existe"));
        assert!(repo.crear_fiado(&nuevo(999, persona.id, 1_000)).is_err());
        assert!(repo
            .crear_fiado(&nuevo(inactivo, 9999, 1_000))
            .unwrap_err()
            .to_string()
            .contains("persona no existe"));
    }

    #[test]
    fn lista_con_pagos_y_saldo_actualizado() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Coca", true);
        let persona = crear_persona(&repo, "Ana");
        let fiado = repo
            .crear_fiado(&nuevo(producto_id, persona.id, 3_600))
            .unwrap();

        repo.registrar_pago(&NuevoPagoFiado {
            fiado_id: fiado.id,
            monto: 1_000,
            fecha: "2026-11-28".into(),
            medio: MedioPagoFiado::Efectivo,
        })
        .unwrap();
        repo.registrar_pago(&NuevoPagoFiado {
            fiado_id: fiado.id,
            monto: 600,
            fecha: "2026-11-29".into(),
            medio: MedioPagoFiado::MercadoPago,
        })
        .unwrap();

        let listado = repo.listar_fiados().unwrap();
        assert_eq!(listado.len(), 1);
        assert_eq!(listado[0].fiado.pagado, 1_600);
        assert_eq!(listado[0].fiado.saldo, 2_000);
        assert_eq!(listado[0].pagos.len(), 2);
        assert_eq!(listado[0].pagos[0].monto, 1_000);
        assert_eq!(listado[0].pagos[0].medio, MedioPagoFiado::Efectivo);
        assert_eq!(listado[0].pagos[1].medio, MedioPagoFiado::MercadoPago);
    }

    #[test]
    fn ordena_por_persona_y_fecha_descendente() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Agua", true);
        let beto = crear_persona(&repo, "Beto");
        let ana = crear_persona(&repo, "Ana");
        repo.crear_fiado(&NuevoFiado {
            fecha: "2026-11-20".into(),
            ..nuevo(producto_id, beto.id, 1_000)
        })
        .unwrap();
        repo.crear_fiado(&NuevoFiado {
            fecha: "2026-11-21".into(),
            ..nuevo(producto_id, ana.id, 1_000)
        })
        .unwrap();
        repo.crear_fiado(&NuevoFiado {
            fecha: "2026-11-22".into(),
            ..nuevo(producto_id, ana.id, 1_000)
        })
        .unwrap();

        let listado = repo.listar_fiados().unwrap();
        assert_eq!(
            listado
                .iter()
                .map(|f| (f.fiado.persona.as_str(), f.fiado.fecha.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("Ana", "2026-11-22"),
                ("Ana", "2026-11-21"),
                ("Beto", "2026-11-20")
            ]
        );
    }

    #[test]
    fn elimina_pagos_en_cascada() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Café", true);
        let persona = crear_persona(&repo, "Ana");
        let fiado = repo
            .crear_fiado(&nuevo(producto_id, persona.id, 5_000))
            .unwrap();
        repo.registrar_pago(&NuevoPagoFiado {
            fiado_id: fiado.id,
            monto: 2_000,
            fecha: "2026-11-28".into(),
            medio: MedioPagoFiado::Efectivo,
        })
        .unwrap();

        repo.eliminar_fiado(fiado.id).unwrap();
        assert!(repo.listar_fiados().unwrap().is_empty());
        let pagos: i64 = db
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM fiado_pagos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pagos, 0);
    }

    #[test]
    fn renombra_persona_y_actualiza_su_nombre_en_fiados() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Agua", true);
        let persona = crear_persona(&repo, "Pepe");
        repo.crear_fiado(&nuevo(producto_id, persona.id, 1_000))
            .unwrap();

        let renombrada = repo.renombrar_persona(persona.id, "José", "jose").unwrap();
        assert_eq!(renombrada.nombre, "José");
        let listado = repo.listar_fiados().unwrap();
        assert_eq!(listado[0].fiado.persona, "José");
        assert_eq!(listado[0].fiado.persona_id, persona.id);
        let encontrada = repo.buscar_persona_por_normalizado("jose").unwrap();
        assert_eq!(encontrada.map(|p| p.nombre), Some("José".to_string()));
    }

    #[test]
    fn unifica_personas_moviendo_fiados_y_pagos() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, "Alfajor", true);
        let pepe = crear_persona(&repo, "Pepe");
        let pepito = crear_persona(&repo, "Pepito");
        let f1 = repo
            .crear_fiado(&nuevo(producto_id, pepe.id, 2_000))
            .unwrap();
        let f2 = repo
            .crear_fiado(&nuevo(producto_id, pepito.id, 4_000))
            .unwrap();
        repo.registrar_pago(&NuevoPagoFiado {
            fiado_id: f2.id,
            monto: 1_000,
            fecha: "2026-11-28".into(),
            medio: MedioPagoFiado::Efectivo,
        })
        .unwrap();

        let principal = repo.unificar_personas(pepe.id, pepito.id).unwrap();
        assert_eq!(principal.id, pepe.id);
        assert_eq!(principal.nombre, "Pepe");

        let personas = repo.listar_personas().unwrap();
        assert_eq!(personas.len(), 1);
        assert_eq!(personas[0].id, pepe.id);

        let listado = repo.listar_fiados().unwrap();
        assert_eq!(listado.len(), 2);
        assert!(listado
            .iter()
            .all(|item| item.fiado.persona_id == pepe.id && item.fiado.persona == "Pepe"));
        let con_pago = listado.iter().find(|item| item.fiado.id == f2.id).unwrap();
        assert_eq!(con_pago.fiado.pagado, 1_000);
        assert_eq!(con_pago.fiado.saldo, 3_000);
        assert_eq!(con_pago.pagos.len(), 1);
        assert_eq!(f1.persona_id, pepe.id);

        assert!(repo.unificar_personas(pepe.id, pepe.id).is_err());
        assert!(repo.unificar_personas(pepe.id, 999).is_err());
    }
}
