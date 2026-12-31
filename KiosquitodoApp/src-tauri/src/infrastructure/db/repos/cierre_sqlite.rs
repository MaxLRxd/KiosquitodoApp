//! Implementación SQLite del repositorio de cierres de caja.

use crate::domain::cierre::ResumenCierre;
use crate::errors::AppResult;
use crate::infrastructure::db::DbConn;
use crate::ports::cierre_repo::{CierrePersistido, CierreRepo};
use rusqlite::{params, Row};

fn fila_a_cierre(row: &Row) -> rusqlite::Result<CierrePersistido> {
    Ok(CierrePersistido {
        id: row.get(0)?,
        fecha: row.get(1)?,
        resumen: ResumenCierre::nuevo(
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
            row.get(7)?,
        ),
    })
}

/// Adaptador SQLite que implementa `CierreRepo`.
pub struct CierreSqlite {
    db: DbConn,
}

impl CierreSqlite {
    pub fn new(db: DbConn) -> Self {
        Self { db }
    }
}

impl CierreRepo for CierreSqlite {
    /// Resumen del día por SQL: sumas de ventas + delta MP.
    ///
    /// Los fiados dados de alta en la fecha cuentan como operaciones y suman al
    /// `total_ventas`, pero no a `total_efectivo` ni a `total_mp` (no tienen
    /// medio de cobro al momento del alta). Los pagos de fiados no vuelven a
    /// sumar a los totales del día; solo los pagos por Mercado Pago se
    /// consideran del lado registrado de `delta_mp` para que la conciliación MP
    /// no los vea como acreditado de más.
    fn resumen_dia(&self, fecha: &str) -> AppResult<ResumenCierre> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");

        let (ventas_efectivo, ventas_mp, ventas_cantidad): (i64, i64, i64) = conn.query_row(
            "SELECT \
               COALESCE(SUM(monto_efectivo), 0), \
               COALESCE(SUM(monto_mp), 0), \
               COUNT(*) \
             FROM ventas \
             WHERE date(hora, 'localtime') = ?1",
            params![fecha],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;

        let (devoluciones_efectivo, devoluciones_mp): (i64, i64) = conn.query_row(
            "SELECT \
               COALESCE(SUM(CASE WHEN d.medio_reintegro = 'efectivo' \
                 THEN di.monto_devuelto ELSE 0 END), 0), \
               COALESCE(SUM(CASE WHEN d.medio_reintegro = 'mercado_pago' \
                 THEN di.monto_devuelto ELSE 0 END), 0) \
             FROM devoluciones d \
             JOIN devolucion_items di ON di.devolucion_id = d.id \
             WHERE date(d.creado_en, 'localtime') = ?1",
            params![fecha],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        let (fiados_total, fiados_cantidad): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(importe), 0), COUNT(*) FROM fiados WHERE fecha = ?1",
            params![fecha],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;

        let total_efectivo = ventas_efectivo - devoluciones_efectivo;
        let total_mp = ventas_mp - devoluciones_mp;
        let total_ventas = total_efectivo + total_mp + fiados_total;
        let cantidad_ventas = ventas_cantidad + fiados_cantidad;

        let margen_ventas: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM( \
                    (vi.precio_unitario - COALESCE(p.precio_costo, 0)) * vi.cantidad \
                 ), 0) \
                 FROM venta_items vi \
                 JOIN ventas v ON vi.venta_id = v.id \
                 JOIN productos p ON vi.producto_id = p.id \
                 WHERE date(v.hora, 'localtime') = ?1",
                params![fecha],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let margen_devuelto: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM( \
                    (vi.precio_unitario - COALESCE(p.precio_costo, 0)) * di.cantidad \
                 ), 0) \
                 FROM devolucion_items di \
                 JOIN devoluciones d ON d.id = di.devolucion_id \
                 JOIN venta_items vi ON vi.id = di.venta_item_id \
                 LEFT JOIN productos p ON p.id = vi.producto_id \
                 WHERE date(d.creado_en, 'localtime') = ?1",
                params![fecha],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let margen_bruto = margen_ventas - margen_devuelto;

        let delta_mp: i64 = conn
            .query_row(
                "SELECT ( \
                    SELECT COALESCE(SUM(monto_bruto), 0) FROM mp_pagos \
                    WHERE date(fecha_aprobacion, 'localtime') = ?1 \
                 ) - ( \
                    (SELECT COALESCE(SUM(monto_mp), 0) FROM ventas \
                     WHERE date(hora, 'localtime') = ?2 \
                       AND medio_pago IN ('mercado_pago', 'mixto')) \
                    - (SELECT COALESCE(SUM(di.monto_devuelto), 0) \
                       FROM devoluciones d \
                       JOIN devolucion_items di ON di.devolucion_id = d.id \
                       WHERE date(d.creado_en, 'localtime') = ?3 \
                         AND d.medio_reintegro = 'mercado_pago') \
                    + (SELECT COALESCE(SUM(fp.monto), 0) FROM fiado_pagos fp \
                       WHERE fp.fecha = ?4 AND fp.medio = 'mercado_pago') \
                 )",
                params![fecha, fecha, fecha, fecha],
                |row| row.get(0),
            )
            .unwrap_or(0);

        Ok(ResumenCierre::nuevo(
            total_efectivo,
            total_mp,
            total_ventas,
            cantidad_ventas,
            margen_bruto,
            delta_mp,
        ))
    }

    fn guardar_cierre(&self, fecha: &str, resumen: &ResumenCierre) -> AppResult<i64> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute(
            "INSERT INTO cierres_caja \
             (fecha, total_efectivo, total_mp, monto_ventas, cantidad_ventas, margen_bruto, delta_mp) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                fecha,
                resumen.total_efectivo,
                resumen.total_mp,
                resumen.total_ventas,
                resumen.cantidad_ventas,
                resumen.margen_bruto,
                resumen.delta_mp,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    fn obtener_cierres(&self) -> AppResult<Vec<CierrePersistido>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let mut stmt = conn.prepare(
            "SELECT id, fecha, total_efectivo, total_mp, monto_ventas, \
                    cantidad_ventas, margen_bruto, delta_mp \
             FROM cierres_caja ORDER BY fecha DESC",
        )?;
        let cierres = stmt
            .query_map([], fila_a_cierre)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(cierres)
    }

    fn esta_cerrado(&self, fecha: &str) -> AppResult<bool> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let cerrado: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM cierres_caja WHERE fecha = ?1)",
            params![fecha],
            |row| row.get(0),
        )?;
        Ok(cerrado)
    }

    fn reabrir(&self, fecha: &str) -> AppResult<()> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute("DELETE FROM cierres_caja WHERE fecha = ?1", params![fecha])?;
        Ok(())
    }

    /// `VACUUM` reconstruye el archivo de la BD y recupera espacio.
    /// No corre dentro de una transacción (SQLite lo rechaza).
    fn vacuar(&self) -> AppResult<()> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute_batch("VACUUM")?;
        Ok(())
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::producto::NuevoProducto;
    use crate::domain::venta::{MedioPago, NuevaVenta, VentaItem};
    use crate::infrastructure::db::repos::pago_sqlite::PagoSqlite;
    use crate::infrastructure::db::repos::producto_sqlite::ProductoSqlite;
    use crate::infrastructure::db::repos::venta_sqlite::VentaSqlite;
    use crate::ports::cierre_repo::CierreRepo;
    use crate::ports::pago_repo::PagoRepo;
    use crate::ports::producto_repo::ProductoRepo;
    use crate::ports::venta_repo::VentaRepo;

    fn setup() -> (CierreSqlite, VentaSqlite, ProductoSqlite, PagoSqlite) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (
            CierreSqlite::new(db.clone()),
            VentaSqlite::new(db.clone()),
            ProductoSqlite::new(db.clone()),
            PagoSqlite::new(db),
        )
    }

    fn crear_producto(
        p: &ProductoSqlite,
        nombre: &str,
        precio: i64,
    ) -> crate::domain::producto::Producto {
        p.crear_producto(&NuevoProducto {
            nombre: nombre.to_string(),
            barcodes: Vec::new(),
            precio_venta: precio,
            precio_costo: Some(precio / 2),
            stock_inicial: 100,
            stock_minimo: 0,
            categoria_id: None,
        })
        .unwrap()
    }

    #[test]
    fn resumen_dia_con_ventas_y_pagos_mp() {
        let (cierres, ventas, productos, _pagos) = setup();

        let p1 = crear_producto(&productos, "Coca", 1500);
        let p2 = crear_producto(&productos, "Pepsi", 2000);

        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();

        // Venta en efectivo
        ventas
            .crear_venta_transaccional(&NuevaVenta {
                items: vec![VentaItem {
                    producto_id: p1.id,
                    cantidad: 2,
                    precio_unitario: 1500,
                }],
                medio_pago: MedioPago::Efectivo,
                monto_efectivo: 3000,
                monto_mp: 0,
                descripcion_mp: None,
            })
            .unwrap();

        // Venta en MP
        ventas
            .crear_venta_transaccional(&NuevaVenta {
                items: vec![VentaItem {
                    producto_id: p2.id,
                    cantidad: 1,
                    precio_unitario: 2000,
                }],
                medio_pago: MedioPago::MercadoPago,
                monto_efectivo: 0,
                monto_mp: 2000,
                descripcion_mp: None,
            })
            .unwrap();

        let resumen = cierres.resumen_dia(&hoy).unwrap();

        assert_eq!(resumen.total_efectivo, 3000);
        assert_eq!(resumen.total_mp, 2000);
        assert_eq!(resumen.total_ventas, 5000);
        assert_eq!(resumen.cantidad_ventas, 2);

        // Margen: (1500-750)*2 + (2000-1000)*1 = 1500 + 1000 = 2500
        assert_eq!(resumen.margen_bruto, 2500);
    }

    #[test]
    fn resumen_dia_descuenta_devoluciones_por_medio_de_reintegro() {
        let (cierres, ventas, productos, _pagos) = setup();
        let p = crear_producto(&productos, "Coca", 1000);
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();

        let venta_efectivo = ventas
            .crear_venta_transaccional(&NuevaVenta {
                items: vec![VentaItem {
                    producto_id: p.id,
                    cantidad: 2,
                    precio_unitario: 1000,
                }],
                medio_pago: MedioPago::Efectivo,
                monto_efectivo: 2000,
                monto_mp: 0,
                descripcion_mp: None,
            })
            .unwrap();

        let venta_mp = ventas
            .crear_venta_transaccional(&NuevaVenta {
                items: vec![VentaItem {
                    producto_id: p.id,
                    cantidad: 1,
                    precio_unitario: 1000,
                }],
                medio_pago: MedioPago::MercadoPago,
                monto_efectivo: 0,
                monto_mp: 1000,
                descripcion_mp: None,
            })
            .unwrap();

        let item_devuelto = VentaItem {
            producto_id: p.id,
            cantidad: 1,
            precio_unitario: 1000,
        };
        ventas
            .crear_devolucion(
                venta_efectivo.id,
                std::slice::from_ref(&item_devuelto),
                None,
            )
            .unwrap();
        ventas
            .crear_devolucion(venta_mp.id, &[item_devuelto], None)
            .unwrap();

        let resumen = cierres.resumen_dia(&hoy).unwrap();
        assert_eq!(resumen.total_efectivo, 1000);
        assert_eq!(resumen.total_mp, 0);
        assert_eq!(resumen.total_ventas, 1000);
        assert_eq!(resumen.cantidad_ventas, 2);
        assert_eq!(resumen.margen_bruto, 500);
        assert_eq!(resumen.delta_mp, 0);
    }

    #[test]
    fn resumen_dia_sin_ventas() {
        let (cierres, _, _, _) = setup();
        let resumen = cierres.resumen_dia("2020-01-01").unwrap();
        assert_eq!(resumen.total_ventas, 0);
        assert_eq!(resumen.cantidad_ventas, 0);
        assert_eq!(resumen.delta_mp, 0);
    }

    #[test]
    fn guardar_y_leer_cierres() {
        let (cierres, _, _, _) = setup();
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();
        let r = ResumenCierre::nuevo(1000, 2000, 3000, 5, 800, 0);

        let id = cierres.guardar_cierre(&hoy, &r).unwrap();
        assert!(id > 0);

        let lista = cierres.obtener_cierres().unwrap();
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].fecha, hoy);
        assert_eq!(lista[0].resumen.total_efectivo, 1000);
    }

    #[test]
    fn reabrir_elimina_el_cierre_y_permite_consultar_estado() {
        let (cierres, _, _, _) = setup();
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();
        let r = ResumenCierre::nuevo(1000, 0, 1000, 1, 400, 0);

        assert!(!cierres.esta_cerrado(&hoy).unwrap());
        cierres.guardar_cierre(&hoy, &r).unwrap();
        assert!(cierres.esta_cerrado(&hoy).unwrap());

        cierres.reabrir(&hoy).unwrap();
        assert!(!cierres.esta_cerrado(&hoy).unwrap());
        assert!(cierres.obtener_cierres().unwrap().is_empty());

        cierres.reabrir(&hoy).unwrap();
    }

    #[test]
    fn delta_mp_positivo_en_resumen() {
        let (cierres, ventas, productos, pagos) = setup();
        let p = crear_producto(&productos, "Snack", 1000);
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();

        // Venta registrada en MP por 1000
        ventas
            .crear_venta_transaccional(&NuevaVenta {
                items: vec![VentaItem {
                    producto_id: p.id,
                    cantidad: 1,
                    precio_unitario: 1000,
                }],
                medio_pago: MedioPago::MercadoPago,
                monto_efectivo: 0,
                monto_mp: 1000,
                descripcion_mp: None,
            })
            .unwrap();

        // Insertar un pago en MP por 1500 (la API ve 500 más de lo registrado)
        pagos
            .upsert_pago(&crate::domain::pago::PagoMp {
                id: 0,
                mp_id: "delta_test".to_string(),
                estado: "approved".to_string(),
                fecha_aprobacion: Some(chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()),
                monto: 1500,
                monto_neto: Some(1500),
                descripcion: None,
                venta_id: None,
                conciliado: false,
            })
            .unwrap();

        // delta = Σ pagos API (1500) − Σ ventas MP registradas (1000) = +500
        let resumen = cierres.resumen_dia(&hoy).unwrap();
        assert_eq!(resumen.delta_mp, 500);
    }

    #[test]
    fn vacuar_no_falla_y_mantiene_datos() {
        let (cierres, _, _, _) = setup();
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();
        let r = ResumenCierre::nuevo(1000, 0, 1000, 1, 400, 0);
        let id = cierres.guardar_cierre(&hoy, &r).unwrap();

        cierres.vacuar().unwrap();

        let lista = cierres.obtener_cierres().unwrap();
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].id, id);
        assert_eq!(lista[0].resumen.total_efectivo, 1000);
    }

    fn insertar_fiado_con_pago(
        db: &DbConn,
        fecha: &str,
        cantidad: i64,
        importe: i64,
        pagos: &[(i64, &str, &str)],
    ) -> i64 {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock) VALUES ('Fiado', 1000, 100)",
            [],
        )
        .unwrap();
        let producto_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO personas (nombre, nombre_normalizado) VALUES ('Ana', 'ana')",
            [],
        )
        .unwrap();
        let persona_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO fiados \
             (persona_id, persona, producto_id, producto_nombre, cantidad, importe, fecha) \
             VALUES (?1, 'Ana', ?2, 'Fiado', ?3, ?4, ?5)",
            params![persona_id, producto_id, cantidad, importe, fecha],
        )
        .unwrap();
        let fiado_id = conn.last_insert_rowid();
        for (monto, medio, fecha_pago) in pagos {
            conn.execute(
                "INSERT INTO fiado_pagos (fiado_id, monto, fecha, medio) \
                 VALUES (?1, ?2, ?3, ?4)",
                params![fiado_id, monto, fecha_pago, medio],
            )
            .unwrap();
        }
        fiado_id
    }

    fn db_de_cierres() -> (CierreSqlite, DbConn) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (CierreSqlite::new(db.clone()), db)
    }

    #[test]
    fn resumen_dia_suma_fiados_al_total_y_cantidad_sin_medio() {
        let (cierres, db) = db_de_cierres();
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();

        // Día 1: fiado de $10.000 → Total $10.000, cantidad 1, sin efectivo/MP.
        insertar_fiado_con_pago(&db, &hoy, 2, 10_000, &[]);

        let resumen = cierres.resumen_dia(&hoy).unwrap();
        assert_eq!(resumen.total_efectivo, 0);
        assert_eq!(resumen.total_mp, 0);
        assert_eq!(resumen.total_ventas, 10_000);
        assert_eq!(resumen.cantidad_ventas, 1);
        assert_eq!(resumen.margen_bruto, 0);
        assert_eq!(resumen.delta_mp, 0);
    }

    #[test]
    fn resumen_dia_pago_fiado_mp_no_genera_delta_positivo() {
        let (cierres, db) = db_de_cierres();
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();

        // Día 1: fiado de $10.000. Día 2 (hoy): pago total por Mercado Pago
        // acreditado en la API.
        insertar_fiado_con_pago(
            &db,
            "2026-11-27",
            2,
            10_000,
            &[(10_000, "mercado_pago", &hoy)],
        );
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO mp_pagos \
                 (mp_id, estado, fecha_aprobacion, monto_bruto, monto_neto) \
                 VALUES ('mp-fiado', 'approved', ?1, 10000, 10000)",
                params![chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()],
            )
            .unwrap();
        }

        let resumen = cierres.resumen_dia(&hoy).unwrap();
        // El pago no vuelve a sumar al total ni a efectivo/MP del día.
        assert_eq!(resumen.total_efectivo, 0);
        assert_eq!(resumen.total_mp, 0);
        assert_eq!(resumen.total_ventas, 0);
        assert_eq!(resumen.cantidad_ventas, 0);
        // El pago MP queda del lado registrado de la conciliación: delta 0.
        assert_eq!(resumen.delta_mp, 0);
    }

    #[test]
    fn resumen_dia_pago_fiado_efectivo_no_afecta_totales_ni_delta() {
        let (cierres, db) = db_de_cierres();
        let hoy = chrono::Local::now().format("%Y-%m-%d").to_string();

        insertar_fiado_con_pago(&db, "2026-11-27", 2, 10_000, &[(10_000, "efectivo", &hoy)]);
        let resumen = cierres.resumen_dia(&hoy).unwrap();
        assert_eq!(resumen.total_efectivo, 0);
        assert_eq!(resumen.total_mp, 0);
        assert_eq!(resumen.total_ventas, 0);
        assert_eq!(resumen.cantidad_ventas, 0);
        assert_eq!(resumen.delta_mp, 0);
    }
}
