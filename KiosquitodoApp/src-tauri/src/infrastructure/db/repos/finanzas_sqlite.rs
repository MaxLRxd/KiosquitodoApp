//! Implementación SQLite del repositorio de finanzas.

use crate::domain::finanzas::{
    CategoriaEgreso, Egreso, MedioEgreso, NuevoEgreso, Reposicion, ReposicionStock,
    ResultadoReposicion, ResultadoReversionReposicion, ResumenDatos, SaldoPeriodo, TipoPeriodo,
    TotalesMedio,
};
use crate::errors::{AppError, AppResult};
use crate::infrastructure::db::DbConn;
use crate::ports::finanzas_repo::FinanzasRepo;
use rusqlite::{params, Connection, OptionalExtension, Row};

fn fila_a_egreso(row: &Row) -> rusqlite::Result<Egreso> {
    let categoria: String = row.get(4)?;
    let medio: String = row.get(5)?;
    Ok(Egreso {
        id: row.get(0)?,
        fecha: row.get(1)?,
        monto: row.get(2)?,
        detalle: row.get(3)?,
        categoria: CategoriaEgreso::desde_str(&categoria).unwrap_or(CategoriaEgreso::Otros),
        medio: MedioEgreso::desde_str(&medio).unwrap_or(MedioEgreso::Efectivo),
        movimiento_stock_id: row.get(6)?,
        creado_en: row.get(7)?,
    })
}

fn fila_a_reposicion(row: &Row) -> rusqlite::Result<Reposicion> {
    let medio: String = row.get(7)?;
    Ok(Reposicion {
        movimiento_stock_id: row.get(0)?,
        producto_id: row.get(1)?,
        producto_nombre: row.get(2)?,
        cantidad: row.get(3)?,
        costo_unitario: row.get(4)?,
        detalle: row.get(5)?,
        fecha: row.get(6)?,
        medio: MedioEgreso::desde_str(&medio).unwrap_or(MedioEgreso::Efectivo),
        operador: row.get(8)?,
        egreso_id: row.get(9)?,
        creado_en: row.get(11)?,
    })
}

const COLUMNAS_EGRESO: &str =
    "id, fecha, monto, detalle, categoria, medio, movimiento_stock_id, creado_en";

const SQL_VENTAS_PERIODO: &str = "SELECT COALESCE(SUM(monto_efectivo), 0), \
        COALESCE(SUM(monto_mp), 0), \
        COUNT(*) \
     FROM ventas \
     WHERE date(hora, 'localtime') BETWEEN ?1 AND ?2";

const SQL_DEVOLUCIONES_PERIODO: &str = "SELECT \
       COALESCE(SUM(CASE WHEN d.medio_reintegro = 'efectivo' \
         THEN di.monto_devuelto ELSE 0 END), 0), \
       COALESCE(SUM(CASE WHEN d.medio_reintegro = 'mercado_pago' \
         THEN di.monto_devuelto ELSE 0 END), 0), \
       COUNT(DISTINCT d.id) \
     FROM devoluciones d \
     JOIN devolucion_items di ON di.devolucion_id = d.id \
     WHERE date(d.creado_en, 'localtime') BETWEEN ?1 AND ?2";

const SQL_EGRESOS_PERIODO: &str = "SELECT \
       COALESCE(SUM(CASE WHEN medio = 'efectivo' THEN monto ELSE 0 END), 0), \
       COALESCE(SUM(CASE WHEN medio = 'mercado_pago' THEN monto ELSE 0 END), 0), \
       COUNT(*) \
     FROM egresos \
     WHERE fecha BETWEEN ?1 AND ?2";

const SQL_PAGOS_FIADOS_PERIODO: &str = "SELECT \
       COALESCE(SUM(CASE WHEN medio = 'efectivo' THEN monto ELSE 0 END), 0), \
       COALESCE(SUM(CASE WHEN medio = 'mercado_pago' THEN monto ELSE 0 END), 0), \
       COUNT(*) \
     FROM fiado_pagos \
     WHERE fecha BETWEEN ?1 AND ?2";

const SQL_MP_PERIODO: &str = "SELECT \
        COALESCE(SUM(CASE WHEN v.medio_pago IN ('mercado_pago', 'mixto') \
          THEN COALESCE((SELECT mp.monto_neto FROM mp_pagos mp \
              WHERE mp.venta_id = v.id AND mp.conciliado = 1 AND mp.estado = 'approved' \
              ORDER BY mp.id LIMIT 1), v.monto_mp) ELSE 0 END), 0), \
        COALESCE(SUM(CASE WHEN v.medio_pago IN ('mercado_pago', 'mixto') \
          THEN COALESCE((SELECT mp.monto_bruto - mp.monto_neto FROM mp_pagos mp \
              WHERE mp.venta_id = v.id AND mp.conciliado = 1 AND mp.estado = 'approved' \
                AND mp.monto_neto IS NOT NULL \
              ORDER BY mp.id LIMIT 1), 0) ELSE 0 END), 0) \
      FROM ventas v \
      WHERE date(v.hora, 'localtime') BETWEEN ?1 AND ?2";

const SQL_REPOSICIONES: &str = "SELECT ms.id, ms.producto_id, p.nombre, ms.delta, \
        COALESCE(e.monto / NULLIF(ms.delta, 0), 0), \
        COALESCE(ms.detalle, e.detalle, ''), \
        COALESCE(ms.fecha, e.fecha, date(ms.creado_en, 'localtime')), \
        COALESCE(ms.medio, e.medio, 'efectivo'), \
        ms.operador, e.id, ms.revertido, ms.creado_en \
      FROM movimientos_stock ms \
      JOIN productos p ON p.id = ms.producto_id \
      LEFT JOIN egresos e ON e.movimiento_stock_id = ms.id \
      WHERE ms.tipo = 'reposicion' AND ms.revertido = 0 \
      ORDER BY ms.id DESC LIMIT ?1";

const COLUMNAS_SALDO: &str =
    "tipo, inicio, efectivo_inicial, mp_inicial, efectivo_real, mp_real, notas";

/// A igual `inicio`, preferimos el período más específico (día antes que mes).
const PRIORIDAD_TIPO_SALDO: &str = "CASE tipo \
     WHEN 'dia' THEN 1 \
     WHEN 'semana' THEN 2 \
     WHEN 'mes' THEN 3 \
     WHEN 'trimestre' THEN 4 \
     ELSE 5 END";

fn fila_a_saldo(row: &Row) -> rusqlite::Result<SaldoPeriodo> {
    let tipo_db: String = row.get(0)?;
    Ok(SaldoPeriodo {
        tipo: TipoPeriodo::desde_str(&tipo_db).unwrap_or(TipoPeriodo::Dia),
        inicio: row.get(1)?,
        efectivo_inicial: row.get(2)?,
        mp_inicial: row.get(3)?,
        efectivo_real: row.get(4)?,
        mp_real: row.get(5)?,
        notas: row.get(6)?,
    })
}

fn totales_conn(conn: &Connection, desde: &str, hasta: &str, sql: &str) -> AppResult<TotalesMedio> {
    let totales = conn.query_row(sql, params![desde, hasta], |row| {
        Ok(TotalesMedio {
            efectivo: row.get(0)?,
            mp: row.get(1)?,
            cantidad: row.get(2)?,
        })
    })?;
    Ok(totales)
}

fn mp_conn(conn: &Connection, desde: &str, hasta: &str) -> AppResult<(i64, i64)> {
    Ok(
        conn.query_row(SQL_MP_PERIODO, params![desde, hasta], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?,
    )
}

/// Adaptador SQLite que implementa `FinanzasRepo`.
pub struct FinanzasSqlite {
    db: DbConn,
}

impl FinanzasSqlite {
    pub fn new(db: DbConn) -> Self {
        Self { db }
    }

    fn totales_por_medio(&self, desde: &str, hasta: &str, sql: &str) -> AppResult<TotalesMedio> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        totales_conn(&conn, desde, hasta, sql)
    }
}

impl FinanzasRepo for FinanzasSqlite {
    fn ventas_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio> {
        self.totales_por_medio(desde, hasta, SQL_VENTAS_PERIODO)
    }

    fn devoluciones_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio> {
        self.totales_por_medio(desde, hasta, SQL_DEVOLUCIONES_PERIODO)
    }

    fn egresos_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio> {
        self.totales_por_medio(desde, hasta, SQL_EGRESOS_PERIODO)
    }

    fn pagos_fiados_periodo(&self, desde: &str, hasta: &str) -> AppResult<TotalesMedio> {
        self.totales_por_medio(desde, hasta, SQL_PAGOS_FIADOS_PERIODO)
    }

    fn mp_periodo(&self, desde: &str, hasta: &str) -> AppResult<(i64, i64)> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        mp_conn(&conn, desde, hasta)
    }

    fn resumen_datos(&self, tipo: TipoPeriodo, inicio: &str, fin: &str) -> AppResult<ResumenDatos> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql =
            format!("SELECT {COLUMNAS_SALDO} FROM saldos_periodo WHERE tipo = ?1 AND inicio = ?2");
        let saldo_guardado = conn
            .query_row(&sql, params![tipo.como_str(), inicio], fila_a_saldo)
            .optional()?;
        let saldo_existente = saldo_guardado.is_some();
        let saldo = saldo_guardado.unwrap_or_else(|| SaldoPeriodo::nuevo(tipo, inicio));
        let (mp_acreditado, comisiones_mp) = mp_conn(&conn, inicio, fin)?;

        Ok(ResumenDatos {
            saldo,
            saldo_existente,
            ventas: totales_conn(&conn, inicio, fin, SQL_VENTAS_PERIODO)?,
            devoluciones: totales_conn(&conn, inicio, fin, SQL_DEVOLUCIONES_PERIODO)?,
            egresos: totales_conn(&conn, inicio, fin, SQL_EGRESOS_PERIODO)?,
            pagos_fiados: totales_conn(&conn, inicio, fin, SQL_PAGOS_FIADOS_PERIODO)?,
            mp_acreditado,
            comisiones_mp,
        })
    }

    fn listar_egresos(&self, desde: &str, hasta: &str) -> AppResult<Vec<Egreso>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql = format!(
            "SELECT {COLUMNAS_EGRESO} FROM egresos \
             WHERE fecha BETWEEN ?1 AND ?2 \
             ORDER BY fecha DESC, id DESC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let egresos = stmt
            .query_map(params![desde, hasta], fila_a_egreso)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(egresos)
    }

    fn crear_egreso(
        &self,
        nuevo: &NuevoEgreso,
        movimiento_stock_id: Option<i64>,
    ) -> AppResult<Egreso> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute(
            "INSERT INTO egresos \
             (fecha, monto, detalle, categoria, medio, movimiento_stock_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                nuevo.fecha.trim(),
                nuevo.monto,
                nuevo.detalle.trim(),
                nuevo.categoria.como_str(),
                nuevo.medio.como_str(),
                movimiento_stock_id,
            ],
        )?;
        let id = conn.last_insert_rowid();
        let sql = format!("SELECT {COLUMNAS_EGRESO} FROM egresos WHERE id = ?1");
        conn.query_row(&sql, params![id], fila_a_egreso)
            .map_err(AppError::from)
    }

    fn eliminar_egreso(&self, id: i64) -> AppResult<()> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let movimiento: Option<Option<i64>> = conn
            .query_row(
                "SELECT movimiento_stock_id FROM egresos WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(movimiento) = movimiento else {
            return Err(AppError::negocio("El egreso no existe"));
        };
        if movimiento.is_some() {
            return Err(AppError::negocio(
                "Este egreso se generó al reponer stock. Revertí la reposición desde Inventario → Reposiciones recientes para eliminarlo.",
            ));
        }
        conn.execute("DELETE FROM egresos WHERE id = ?1", params![id])?;
        Ok(())
    }

    fn buscar_egreso(&self, id: i64) -> AppResult<Option<Egreso>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql = format!("SELECT {COLUMNAS_EGRESO} FROM egresos WHERE id = ?1");
        Ok(conn
            .query_row(&sql, params![id], fila_a_egreso)
            .optional()?)
    }

    fn buscar_egreso_similar(
        &self,
        monto: i64,
        fecha: &str,
        detalle: &str,
    ) -> AppResult<Option<Egreso>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql = format!(
            "SELECT {COLUMNAS_EGRESO} FROM egresos \
             WHERE (ABS(monto - ?1) <= MAX(100, ?1 / 10) \
                     AND fecha BETWEEN date(?2, '-3 day') AND date(?2, '+3 day')) \
                 OR (TRIM(?3) <> '' AND TRIM(detalle) <> '' \
                     AND (LOWER(TRIM(detalle)) LIKE '%' || LOWER(TRIM(?3)) || '%' \
                       OR LOWER(TRIM(?3)) LIKE '%' || LOWER(TRIM(detalle)) || '%') \
                     AND fecha BETWEEN date(?2, '-7 day') AND date(?2, '+7 day')) \
              ORDER BY ABS(julianday(fecha) - julianday(?2)) ASC, id DESC \
              LIMIT 1"
        );
        Ok(conn
            .query_row(
                &sql,
                params![monto, fecha.trim(), detalle.trim()],
                fila_a_egreso,
            )
            .optional()?)
    }

    fn existe_egreso_identico(&self, nuevo: &NuevoEgreso) -> AppResult<bool> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let existe: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM egresos \
             WHERE monto = ?1 AND fecha = ?2 AND TRIM(detalle) = ?3 AND medio = ?4)",
            params![
                nuevo.monto,
                nuevo.fecha.trim(),
                nuevo.detalle.trim(),
                nuevo.medio.como_str(),
            ],
            |row| row.get(0),
        )?;
        Ok(existe)
    }

    fn obtener_saldo(&self, tipo: TipoPeriodo, inicio: &str) -> AppResult<Option<SaldoPeriodo>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql =
            format!("SELECT {COLUMNAS_SALDO} FROM saldos_periodo WHERE tipo = ?1 AND inicio = ?2");
        Ok(conn
            .query_row(&sql, params![tipo.como_str(), inicio], fila_a_saldo)
            .optional()?)
    }

    fn saldo_anterior(&self, inicio: &str) -> AppResult<Option<SaldoPeriodo>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let sql = format!(
            "SELECT {COLUMNAS_SALDO} FROM saldos_periodo \
             WHERE inicio <= ?1 \
             ORDER BY inicio DESC, {PRIORIDAD_TIPO_SALDO} ASC, id DESC \
             LIMIT 1"
        );
        Ok(conn
            .query_row(&sql, params![inicio], fila_a_saldo)
            .optional()?)
    }

    fn guardar_saldo(&self, saldo: &SaldoPeriodo) -> AppResult<SaldoPeriodo> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let notas = saldo
            .notas
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty());
        conn.execute(
            "INSERT INTO saldos_periodo \
             (tipo, inicio, efectivo_inicial, mp_inicial, efectivo_real, mp_real, notas) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(tipo, inicio) DO UPDATE SET \
               efectivo_inicial = excluded.efectivo_inicial, \
               mp_inicial = excluded.mp_inicial, \
               efectivo_real = excluded.efectivo_real, \
               mp_real = excluded.mp_real, \
               notas = excluded.notas, \
               actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
            params![
                saldo.tipo.como_str(),
                saldo.inicio,
                saldo.efectivo_inicial,
                saldo.mp_inicial,
                saldo.efectivo_real,
                saldo.mp_real,
                notas,
            ],
        )?;
        let sql =
            format!("SELECT {COLUMNAS_SALDO} FROM saldos_periodo WHERE tipo = ?1 AND inicio = ?2");
        conn.query_row(
            &sql,
            params![saldo.tipo.como_str(), saldo.inicio],
            fila_a_saldo,
        )
        .optional()?
        .ok_or_else(|| AppError::negocio("No se pudo guardar el saldo del período"))
    }

    fn reponer_stock(&self, datos: &ReposicionStock) -> AppResult<ResultadoReposicion> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.unchecked_transaction()?;

        let (stock_anterior, _nombre): (i64, String) = tx
            .query_row(
                "SELECT stock, nombre FROM productos WHERE id = ?1 AND activo = 1",
                params![datos.producto_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| {
                AppError::negocio(format!(
                    "Producto {} no existe o está inactivo",
                    datos.producto_id
                ))
            })?;

        let stock_nuevo = stock_anterior + datos.cantidad;
        if datos.costo_unitario > 0 {
            tx.execute(
                "UPDATE productos SET stock = ?1, precio_costo = ?2, \
                    actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
                 WHERE id = ?3",
                params![stock_nuevo, datos.costo_unitario, datos.producto_id],
            )?;
        } else {
            tx.execute(
                "UPDATE productos SET stock = ?1, \
                    actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
                 WHERE id = ?2",
                params![stock_nuevo, datos.producto_id],
            )?;
        }

        tx.execute(
            "INSERT INTO movimientos_stock \
             (producto_id, tipo, delta, stock_anterior, stock_nuevo, operador, detalle, medio, fecha) \
             VALUES (?1, 'reposicion', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                datos.producto_id,
                datos.cantidad,
                stock_anterior,
                stock_nuevo,
                datos.operador.as_deref().map(str::trim).filter(|o| !o.is_empty()),
                datos.detalle.trim(),
                datos.medio.como_str(),
                datos.fecha.trim(),
            ],
        )?;
        let movimiento_stock_id = tx.last_insert_rowid();

        let egreso = match datos.monto_egreso() {
            Some(monto) if monto > 0 => {
                tx.execute(
                    "INSERT INTO egresos \
                     (fecha, monto, detalle, categoria, medio, movimiento_stock_id) \
                     VALUES (?1, ?2, ?3, 'proveedor', ?4, ?5)",
                    params![
                        datos.fecha.trim(),
                        monto,
                        datos.detalle.trim(),
                        datos.medio.como_str(),
                        movimiento_stock_id,
                    ],
                )?;
                let egreso_id = tx.last_insert_rowid();
                let sql = format!("SELECT {COLUMNAS_EGRESO} FROM egresos WHERE id = ?1");
                Some(tx.query_row(&sql, params![egreso_id], fila_a_egreso)?)
            }
            _ => None,
        };

        tx.commit()?;

        Ok(ResultadoReposicion {
            movimiento_stock_id,
            stock_nuevo,
            egreso,
        })
    }

    fn listar_reposiciones(&self, limite: i64) -> AppResult<Vec<Reposicion>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let mut stmt = conn.prepare(SQL_REPOSICIONES)?;
        let reposiciones = stmt
            .query_map(params![limite], fila_a_reposicion)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(reposiciones)
    }

    fn revertir_reposicion(
        &self,
        movimiento_stock_id: i64,
    ) -> AppResult<ResultadoReversionReposicion> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.unchecked_transaction()?;
        let (producto_id, cantidad, revertido): (i64, i64, i64) = tx
            .query_row(
                "SELECT producto_id, delta, revertido FROM movimientos_stock \
                 WHERE id = ?1 AND tipo = 'reposicion'",
                params![movimiento_stock_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::negocio("La reposición no existe"))?;
        if revertido != 0 {
            return Err(AppError::negocio("La reposición ya fue revertida"));
        }

        let stock_actual: i64 = tx.query_row(
            "SELECT stock FROM productos WHERE id = ?1",
            params![producto_id],
            |row| row.get(0),
        )?;
        if stock_actual < cantidad {
            return Err(AppError::negocio(format!(
                "No se puede revertir: el stock actual ({stock_actual}) es menor a las {cantidad} unidades repuestas"
            )));
        }
        let stock_nuevo = stock_actual - cantidad;
        tx.execute(
            "UPDATE productos SET stock = ?1, \
                actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ?2",
            params![stock_nuevo, producto_id],
        )?;
        tx.execute(
            "INSERT INTO movimientos_stock \
             (producto_id, tipo, delta, stock_anterior, stock_nuevo, operador, detalle) \
             VALUES (?1, 'error_carga', ?2, ?3, ?4, NULL, ?5)",
            params![
                producto_id,
                -cantidad,
                stock_actual,
                stock_nuevo,
                format!("Reversión de reposición #{movimiento_stock_id}"),
            ],
        )?;

        let egreso_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM egresos WHERE movimiento_stock_id = ?1",
                params![movimiento_stock_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(egreso_id) = egreso_id {
            tx.execute("DELETE FROM egresos WHERE id = ?1", params![egreso_id])?;
        }
        tx.execute(
            "UPDATE movimientos_stock \
             SET revertido = 1, revertido_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ?1",
            params![movimiento_stock_id],
        )?;
        tx.commit()?;

        Ok(ResultadoReversionReposicion {
            movimiento_stock_id,
            stock_nuevo,
            egreso_eliminado: egreso_id.is_some(),
        })
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finanzas::{CategoriaEgreso, NuevoEgreso, ReposicionStock};

    fn repo() -> (FinanzasSqlite, DbConn) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (FinanzasSqlite::new(db.clone()), db)
    }

    fn insertar_producto(db: &DbConn, stock: i64) -> i64 {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock) VALUES ('Test', 100, ?1)",
            params![stock],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn totales_de_ventas_y_devoluciones_por_rango() {
        let (repo, db) = repo();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute_batch(
                "INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                   VALUES (1000, 'efectivo', 1000, 0, '2026-11-27T15:00:00Z'); \
                 INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                   VALUES (500, 'mercado_pago', 0, 500, '2026-11-27T16:00:00Z'); \
                 INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                   VALUES (700, 'mixto', 300, 400, '2026-11-27T17:00:00Z'); \
                 INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                   VALUES (900, 'efectivo', 900, 0, '2026-11-28T15:00:00Z'); \
                  INSERT INTO venta_items (venta_id, producto_id, descripcion, cantidad, precio_unitario) \
                    VALUES (1, NULL, 'Cobro libre', 1, 1000); \
                 INSERT INTO devoluciones (venta_id, medio_reintegro, creado_en) \
                   VALUES (1, 'efectivo', '2026-11-27T18:00:00Z'); \
                 INSERT INTO devolucion_items (devolucion_id, venta_item_id, cantidad, monto_devuelto) \
                   VALUES (1, 1, 1, 100);",
            )
            .unwrap();
        }

        let ventas = repo.ventas_periodo("2026-11-27", "2026-11-27").unwrap();
        assert_eq!(ventas.efectivo, 1300);
        assert_eq!(ventas.mp, 900);
        assert_eq!(ventas.cantidad, 3);

        let devoluciones = repo
            .devoluciones_periodo("2026-11-27", "2026-11-27")
            .unwrap();
        assert_eq!(devoluciones.efectivo, 100);
        assert_eq!(devoluciones.mp, 0);
        assert_eq!(devoluciones.cantidad, 1);
    }

    #[test]
    fn egresos_crud_y_saldo_upsert() {
        let (repo, _db) = repo();
        let nuevo = NuevoEgreso {
            fecha: "2026-11-27".into(),
            monto: 2_000,
            detalle: "Proveedor".into(),
            categoria: CategoriaEgreso::Proveedor,
            medio: MedioEgreso::MercadoPago,
        };
        let creado = repo.crear_egreso(&nuevo, None).unwrap();
        assert_eq!(creado.monto, 2_000);
        assert_eq!(creado.movimiento_stock_id, None);

        let totales = repo.egresos_periodo("2026-11-27", "2026-11-27").unwrap();
        assert_eq!(totales.mp, 2_000);
        assert_eq!(totales.efectivo, 0);
        assert_eq!(totales.cantidad, 1);

        repo.eliminar_egreso(creado.id).unwrap();
        assert!(repo
            .listar_egresos("2026-11-27", "2026-11-27")
            .unwrap()
            .is_empty());

        let saldo = SaldoPeriodo {
            tipo: TipoPeriodo::Mes,
            inicio: "2026-11-01".into(),
            efectivo_inicial: 1_000,
            mp_inicial: 2_000,
            efectivo_real: Some(3_000),
            mp_real: None,
            notas: Some("Prueba".into()),
        };
        let guardado = repo.guardar_saldo(&saldo).unwrap();
        assert_eq!(guardado.efectivo_inicial, 1_000);
        assert_eq!(guardado.efectivo_real, Some(3_000));
        assert_eq!(guardado.mp_real, None);

        let actualizado = repo
            .guardar_saldo(&SaldoPeriodo {
                efectivo_real: Some(2_500),
                ..saldo
            })
            .unwrap();
        assert_eq!(actualizado.efectivo_real, Some(2_500));
        assert_eq!(actualizado.notas.as_deref(), Some("Prueba"));
    }

    #[test]
    fn reponer_stock_crea_movimiento_y_egreso_vinculado() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, 3);
        let resultado = repo
            .reponer_stock(&ReposicionStock {
                producto_id,
                cantidad: 5,
                costo_unitario: 1_200,
                detalle: "Proveedor habitual".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: Some("Ana".into()),
                confirmar_sin_costo: false,
            })
            .unwrap();

        assert_eq!(resultado.stock_nuevo, 8);
        let egreso = resultado.egreso.unwrap();
        assert_eq!(egreso.monto, 6_000);
        assert_eq!(egreso.categoria, CategoriaEgreso::Proveedor);
        assert_eq!(
            egreso.movimiento_stock_id,
            Some(resultado.movimiento_stock_id)
        );

        let conn = db.conn.lock().unwrap();
        let (stock, costo): (i64, i64) = conn
            .query_row(
                "SELECT stock, precio_costo FROM productos WHERE id = ?1",
                params![producto_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(stock, 8);
        assert_eq!(costo, 1_200);

        let (tipo, delta, operador): (String, i64, String) = conn
            .query_row(
                "SELECT tipo, delta, operador FROM movimientos_stock WHERE id = ?1",
                params![resultado.movimiento_stock_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(tipo, "reposicion");
        assert_eq!(delta, 5);
        assert_eq!(operador, "Ana");
    }

    #[test]
    fn saldo_anterior_elige_el_ultimo_inicio_y_prioriza_el_tipo_especifico() {
        let (repo, _db) = repo();
        for (tipo, inicio, efectivo) in [
            (TipoPeriodo::Mes, "2026-11-01", 10_000),
            (TipoPeriodo::Dia, "2026-11-01", 12_000),
            (TipoPeriodo::Dia, "2026-11-20", 15_000),
        ] {
            repo.guardar_saldo(&SaldoPeriodo {
                tipo,
                inicio: inicio.into(),
                efectivo_inicial: efectivo,
                mp_inicial: 0,
                efectivo_real: None,
                mp_real: None,
                notas: None,
            })
            .unwrap();
        }

        let anterior = repo.saldo_anterior("2026-11-21").unwrap().unwrap();
        assert_eq!(anterior.tipo, TipoPeriodo::Dia);
        assert_eq!(anterior.inicio, "2026-11-20");
        assert_eq!(anterior.efectivo_inicial, 15_000);

        let mismo_inicio = repo.saldo_anterior("2026-11-01").unwrap().unwrap();
        assert_eq!(mismo_inicio.tipo, TipoPeriodo::Dia);
        assert_eq!(mismo_inicio.efectivo_inicial, 12_000);
    }

    #[test]
    fn egreso_automatico_no_se_puede_duplicar_por_movimiento() {
        let (repo, db) = repo();
        let producto_id = insertar_producto(&db, 0);
        let resultado = repo
            .reponer_stock(&ReposicionStock {
                producto_id,
                cantidad: 1,
                costo_unitario: 500,
                detalle: "Proveedor".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: None,
                confirmar_sin_costo: false,
            })
            .unwrap();
        let movimiento_id = resultado.movimiento_stock_id;

        let conn = db.conn.lock().unwrap();
        let res = conn.execute(
            "INSERT INTO egresos (fecha, monto, detalle, categoria, medio, movimiento_stock_id) \
             VALUES ('2026-11-27', 500, 'Duplicado', 'proveedor', 'efectivo', ?1)",
            params![movimiento_id],
        );
        assert!(
            res.is_err(),
            "UNIQUE(movimiento_stock_id) debe bloquear duplicados"
        );
    }
}
