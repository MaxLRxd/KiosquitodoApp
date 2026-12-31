//! Implementación SQLite del repositorio de pagos Mercado Pago.

use crate::config::defaults;
use crate::domain::pago::PagoMp;
use crate::errors::{AppError, AppResult};
use crate::infrastructure::db::DbConn;
use crate::ports::pago_repo::PagoRepo;
use rusqlite::{params, OptionalExtension, Row};

const COLUMNAS_PAGO: &str =
    "id, mp_id, estado, fecha_aprobacion, monto_bruto, monto_neto, descripcion, venta_id, conciliado";

fn fila_a_pago(row: &Row) -> rusqlite::Result<PagoMp> {
    Ok(PagoMp {
        id: row.get(0)?,
        mp_id: row.get(1)?,
        estado: row.get(2)?,
        fecha_aprobacion: row.get(3)?,
        monto: row.get(4)?,
        monto_neto: row.get(5)?,
        descripcion: row.get(6)?,
        venta_id: row.get(7)?,
        conciliado: row.get::<_, i64>(8)? != 0,
    })
}

/// Adaptador SQLite que implementa `PagoRepo`.
pub struct PagoSqlite {
    db: DbConn,
}

impl PagoSqlite {
    pub fn new(db: DbConn) -> Self {
        Self { db }
    }
}

impl PagoRepo for PagoSqlite {
    /// R5: `INSERT OR IGNORE` sobre `mp_id` único — idempotente.
    ///
    /// Solo se persisten pagos elegibles (`approved` + `accredited`, ver
    /// [`crate::domain::pago::es_elegible`]), por lo que el `estado` se guarda
    /// como `approved`. Las transiciones a `refunded`/`charged_back` las hará
    /// el sync cuando se implemente.
    fn upsert_pago(&self, pago: &PagoMp) -> AppResult<bool> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let existe: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM mp_pagos WHERE mp_id = ?1)",
            params![pago.mp_id],
            |row| row.get(0),
        )?;
        conn.execute(
            "INSERT INTO mp_pagos \
             (mp_id, estado, fecha_aprobacion, monto_bruto, monto_neto, descripcion) \
             VALUES (?1, 'approved', ?2, ?3, ?4, ?5) \
             ON CONFLICT(mp_id) DO UPDATE SET \
               monto_neto = COALESCE(excluded.monto_neto, mp_pagos.monto_neto), \
               fecha_aprobacion = COALESCE(mp_pagos.fecha_aprobacion, excluded.fecha_aprobacion), \
               descripcion = COALESCE(mp_pagos.descripcion, excluded.descripcion)",
            params![
                pago.mp_id,
                pago.fecha_aprobacion,
                pago.monto,
                pago.monto_neto,
                pago.descripcion
            ],
        )?;
        Ok(!existe)
    }

    fn pagos_en_rango(&self, desde: &str, hasta: &str) -> AppResult<Vec<PagoMp>> {
        let conn = self.db.conn.lock().expect("lock");
        // `fecha_aprobacion` se guarda en UTC; el rango llega como día/hora
        // local (naive). Se compara en local para respetar el día operativo.
        let sql = format!(
            "SELECT {COLUMNAS_PAGO} \
             FROM mp_pagos \
             WHERE datetime(fecha_aprobacion, 'localtime') >= datetime(?1) \
               AND datetime(fecha_aprobacion, 'localtime') <= datetime(?2) \
             ORDER BY fecha_aprobacion DESC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let pagos = stmt
            .query_map(params![desde, hasta], fila_a_pago)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(pagos)
    }

    fn obtener_pago_por_mp_id(&self, mp_id: &str) -> AppResult<Option<PagoMp>> {
        let conn = self.db.conn.lock().expect("lock");
        let sql = format!("SELECT {COLUMNAS_PAGO} FROM mp_pagos WHERE mp_id = ?1");
        let pago = conn
            .query_row(&sql, params![mp_id], fila_a_pago)
            .optional()?;
        Ok(pago)
    }

    fn vincular_pago_a_venta(&self, mp_id: &str, venta_id: i64) -> AppResult<()> {
        let conn = self.db.conn.lock().expect("lock");
        let updated = conn.execute(
            "UPDATE mp_pagos SET venta_id = ?1, conciliado = 1 WHERE mp_id = ?2",
            params![venta_id, mp_id],
        )?;
        if updated == 0 {
            return Err(AppError::from(format!(
                "No se encontró el pago con mp_id: {mp_id}"
            )));
        }
        Ok(())
    }

    /// R7: matching automático — vincula pagos huérfanos con ventas MP de
    /// monto ±100 centavos dentro de ±600 segundos (10 minutos).
    ///
    /// Se hace en Rust fila por fila para garantizar dos cosas que un único
    /// `UPDATE` con subconsulta no asegura: (1) que una misma venta no quede
    /// vinculada a dos pagos, y (2) un ganador determinista cuando varios
    /// pagos compiten por la misma venta (el más cercano en tiempo; empate por
    /// menor `id`).
    fn aplicar_matching_automatico(&self) -> AppResult<usize> {
        let conn = self.db.conn.lock().expect("lock");
        let huerfanos = {
            let mut stmt = conn.prepare(
                "SELECT id, monto_bruto, fecha_aprobacion FROM mp_pagos \
                 WHERE venta_id IS NULL ORDER BY fecha_aprobacion ASC, id ASC",
            )?;
            let filas = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            filas
        };

        let mut vinculados = 0;
        for (pago_id, monto, fecha) in huerfanos {
            let venta_id: Option<i64> = conn
                .query_row(
                    "SELECT v.id FROM ventas v \
                     WHERE v.medio_pago IN ('mercado_pago', 'mixto') \
                       AND ABS(v.monto_mp - ?1) <= ?2 \
                       AND ABS(strftime('%s', v.hora) - strftime('%s', ?3)) <= ?4 \
                       AND v.id NOT IN (SELECT venta_id FROM mp_pagos WHERE venta_id IS NOT NULL) \
                     ORDER BY ABS(strftime('%s', v.hora) - strftime('%s', ?3)) ASC, v.id ASC \
                     LIMIT 1",
                    params![
                        monto,
                        defaults::MATCHING_MONTO_TOLERANCIA,
                        fecha,
                        defaults::MATCHING_VENTANA_SEGUNDOS
                    ],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(venta_id) = venta_id {
                vinculados += conn.execute(
                    "UPDATE mp_pagos SET venta_id = ?1, conciliado = 1 \
                     WHERE id = ?2 AND venta_id IS NULL",
                    params![venta_id, pago_id],
                )?;
            }
        }
        Ok(vinculados)
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::producto::NuevoProducto;
    use crate::domain::venta::{MedioPago, NuevaVenta, Venta, VentaItem};
    use crate::infrastructure::db::repos::producto_sqlite::ProductoSqlite;
    use crate::infrastructure::db::repos::venta_sqlite::VentaSqlite;
    use crate::ports::pago_repo::PagoRepo;
    use crate::ports::producto_repo::ProductoRepo;
    use crate::ports::venta_repo::VentaRepo;

    fn setup_pagos() -> PagoSqlite {
        let db = DbConn::abrir_en_memoria().unwrap();
        PagoSqlite::new(db)
    }

    fn setup_completo() -> (PagoSqlite, VentaSqlite, ProductoSqlite) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (
            PagoSqlite::new(db.clone()),
            VentaSqlite::new(db.clone()),
            ProductoSqlite::new(db),
        )
    }

    fn pago(mp_id: &str, monto: i64) -> PagoMp {
        PagoMp {
            id: 0,
            mp_id: mp_id.to_string(),
            estado: "approved".to_string(),
            fecha_aprobacion: Some("2026-09-07T10:30:00".to_string()),
            monto,
            descripcion: Some("Test".to_string()),
            venta_id: None,
            monto_neto: None,
            conciliado: false,
        }
    }

    #[test]
    fn upsert_idempotente() {
        let pagos = setup_pagos();
        let p = pago("42", 1500);
        assert!(pagos.upsert_pago(&p).unwrap()); // inserta
        assert!(!pagos.upsert_pago(&p).unwrap()); // ignora duplicado
    }

    #[test]
    fn upsert_actualiza_monto_neto_existente() {
        let pagos = setup_pagos();
        let mut sin_neto = pago("42", 1500);
        sin_neto.monto_neto = None;
        assert!(pagos.upsert_pago(&sin_neto).unwrap());

        let mut con_neto = pago("42", 1500);
        con_neto.monto_neto = Some(1425);
        assert!(!pagos.upsert_pago(&con_neto).unwrap());

        assert_eq!(
            pagos
                .obtener_pago_por_mp_id("42")
                .unwrap()
                .unwrap()
                .monto_neto,
            Some(1425)
        );
    }

    #[test]
    fn obtener_por_mp_id() {
        let pagos = setup_pagos();
        pagos.upsert_pago(&pago("99", 2000)).unwrap();
        let encontrado = pagos.obtener_pago_por_mp_id("99").unwrap().unwrap();
        assert_eq!(encontrado.monto, 2000);
    }

    #[test]
    fn pagos_en_rango_filtro() {
        let pagos = setup_pagos();
        pagos
            .upsert_pago(&PagoMp {
                id: 0,
                mp_id: "100".to_string(),
                estado: "approved".to_string(),
                fecha_aprobacion: Some("2026-09-07T10:00:00".to_string()),
                monto: 500,
                descripcion: None,
                venta_id: None,
                monto_neto: None,
                conciliado: false,
            })
            .unwrap();
        pagos
            .upsert_pago(&PagoMp {
                id: 0,
                mp_id: "101".to_string(),
                estado: "approved".to_string(),
                fecha_aprobacion: Some("2026-09-08T10:00:00".to_string()),
                monto: 800,
                descripcion: None,
                venta_id: None,
                monto_neto: None,
                conciliado: false,
            })
            .unwrap();

        let del_07 = pagos
            .pagos_en_rango("2026-09-07T00:00:00", "2026-09-07T23:59:59")
            .unwrap();
        assert_eq!(del_07.len(), 1);
        assert_eq!(del_07[0].mp_id, "100");
    }

    #[test]
    fn vincular_pago_a_venta() {
        let (pagos, ventas, productos) = setup_completo();
        let pid = crear_producto_para_venta(&productos, "3333333333333");
        let venta = crear_venta_mp(&ventas, pid, 1500);

        pagos.upsert_pago(&pago("abc", 1500)).unwrap();
        pagos.vincular_pago_a_venta("abc", venta.id).unwrap();

        let p = pagos.obtener_pago_por_mp_id("abc").unwrap().unwrap();
        assert_eq!(p.venta_id, Some(venta.id));
        assert!(p.conciliado);
    }

    fn crear_producto_para_venta(productos: &ProductoSqlite, barcode: &str) -> i64 {
        productos
            .crear_producto(&NuevoProducto {
                nombre: "Test".to_string(),
                barcodes: vec![barcode.to_string()],
                precio_venta: 1500,
                precio_costo: None,
                stock_inicial: 100,
                stock_minimo: 0,
                categoria_id: None,
            })
            .unwrap()
            .id
    }

    fn crear_venta_mp(ventas: &VentaSqlite, producto_id: i64, monto: i64) -> Venta {
        ventas
            .crear_venta_transaccional(&NuevaVenta {
                items: vec![VentaItem {
                    producto_id,
                    cantidad: 1,
                    precio_unitario: monto,
                }],
                medio_pago: MedioPago::MercadoPago,
                monto_efectivo: 0,
                monto_mp: monto,
                descripcion_mp: None,
            })
            .unwrap()
    }

    #[test]
    fn matching_automatico_une_por_monto_y_tiempo() {
        let (pagos, ventas, productos) = setup_completo();
        let pid = crear_producto_para_venta(&productos, "1111111111111");
        let venta = crear_venta_mp(&ventas, pid, 1500);

        pagos
            .upsert_pago(&PagoMp {
                id: 0,
                mp_id: "match_01".to_string(),
                estado: "approved".to_string(),
                fecha_aprobacion: Some(venta.hora.clone()),
                monto: 1500,
                descripcion: None,
                venta_id: None,
                monto_neto: None,
                conciliado: false,
            })
            .unwrap();

        let vinculados = pagos.aplicar_matching_automatico().unwrap();
        assert_eq!(vinculados, 1);

        let p = pagos.obtener_pago_por_mp_id("match_01").unwrap().unwrap();
        assert_eq!(p.venta_id, Some(venta.id));
        assert!(p.conciliado);
    }

    #[test]
    fn matching_no_vincula_monto_muy_distinto() {
        let (pagos, ventas, productos) = setup_completo();
        let pid = crear_producto_para_venta(&productos, "2222222222222");
        let venta = crear_venta_mp(&ventas, pid, 1500);

        // Pago con monto muy diferente (500 centavos vs 1500)
        pagos
            .upsert_pago(&PagoMp {
                id: 0,
                mp_id: "distant_01".to_string(),
                estado: "approved".to_string(),
                fecha_aprobacion: Some(venta.hora.clone()),
                monto: 500,
                descripcion: None,
                venta_id: None,
                monto_neto: None,
                conciliado: false,
            })
            .unwrap();

        let vinculados = pagos.aplicar_matching_automatico().unwrap();
        assert_eq!(vinculados, 0);

        let p = pagos.obtener_pago_por_mp_id("distant_01").unwrap().unwrap();
        assert_eq!(p.venta_id, None);
    }

    #[test]
    fn matching_no_vincula_dos_pagos_a_la_misma_venta() {
        let (pagos, ventas, productos) = setup_completo();
        let pid = crear_producto_para_venta(&productos, "4444444444444");
        let venta = crear_venta_mp(&ventas, pid, 1500);

        for mp_id in ["dup_a", "dup_b"] {
            pagos
                .upsert_pago(&PagoMp {
                    id: 0,
                    mp_id: mp_id.to_string(),
                    estado: "approved".to_string(),
                    fecha_aprobacion: Some(venta.hora.clone()),
                    monto: 1500,
                    descripcion: None,
                    venta_id: None,
                    monto_neto: None,
                    conciliado: false,
                })
                .unwrap();
        }

        let vinculados = pagos.aplicar_matching_automatico().unwrap();
        assert_eq!(vinculados, 1);

        let a = pagos.obtener_pago_por_mp_id("dup_a").unwrap().unwrap();
        let b = pagos.obtener_pago_por_mp_id("dup_b").unwrap().unwrap();
        let total = u8::from(a.venta_id.is_some()) + u8::from(b.venta_id.is_some());
        assert_eq!(total, 1);
    }

    #[test]
    fn matching_normaliza_offset_de_la_api() {
        use crate::domain::pago::{desde_api, MpPagoApi};
        use chrono::DateTime;

        let (pagos, ventas, productos) = setup_completo();
        let pid = crear_producto_para_venta(&productos, "5555555555555");
        let venta = crear_venta_mp(&ventas, pid, 1500);

        // `venta.hora` se guarda en UTC (`...Z`). Construimos un pago aprobado
        // en el MISMO instante pero expresado por la API en RFC3339 con el
        // offset local del equipo (ej. −03:00). `desde_api` lo normaliza a UTC,
        // así `strftime('%s', ...)` compara instantes iguales.
        let instante = DateTime::parse_from_rfc3339(&venta.hora).unwrap();
        let rfc3339 = instante.with_timezone(&chrono::Local).to_rfc3339();
        let pago = desde_api(MpPagoApi {
            id: 777,
            date_approved: Some(rfc3339),
            transaction_amount: 15.00,
            transaction_details: None,
            fee_details: Vec::new(),
            description: None,
            status: "approved".to_string(),
            status_detail: "accredited".to_string(),
        })
        .unwrap();
        pagos.upsert_pago(&pago).unwrap();

        let vinculados = pagos.aplicar_matching_automatico().unwrap();
        assert_eq!(vinculados, 1);
        assert_eq!(
            pagos
                .obtener_pago_por_mp_id("777")
                .unwrap()
                .unwrap()
                .venta_id,
            Some(venta.id)
        );
    }
}
