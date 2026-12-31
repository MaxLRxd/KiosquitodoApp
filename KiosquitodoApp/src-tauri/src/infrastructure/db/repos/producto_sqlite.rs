//! Implementación SQLite del repositorio de productos.

use crate::domain::producto::{normalizar_barcodes, Categoria, NuevoProducto, Producto};
use crate::errors::{AppError, AppResult};
use crate::infrastructure::db::DbConn;
use crate::ports::producto_repo::{CategoriaRepo, ProductoRepo};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use std::collections::HashMap;

/// Convierte una fila SQLite a `Producto` (sin códigos; se adjuntan después).
fn fila_a_producto(row: &Row) -> rusqlite::Result<Producto> {
    Ok(Producto {
        id: row.get(0)?,
        nombre: row.get(1)?,
        barcode: row.get(2)?,
        barcodes: Vec::new(),
        precio_venta: row.get(3)?,
        precio_costo: row.get(4)?,
        stock: row.get(5)?,
        stock_minimo: row.get(6)?,
        activo: row.get::<_, i64>(7)? != 0,
        categoria_id: row.get(8)?,
    })
}

const COLUMNAS_PRODUCTO: &str = "p.id, p.nombre, p.barcode, p.precio_venta, p.precio_costo, \
     p.stock, p.stock_minimo, p.activo, p.categoria_id";

fn codigo_duplicado() -> AppError {
    AppError::from("Ya existe un producto con ese código de barras".to_string())
}

/// Traduce una violación de `UNIQUE` de `producto_barcodes.barcode` a un error
/// de negocio legible; otros errores se propagan tal cual.
fn mapear_error_barcode(e: rusqlite::Error) -> AppError {
    match &e {
        rusqlite::Error::SqliteFailure(err, _)
            if err.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            codigo_duplicado()
        }
        _ => AppError::from(e),
    }
}

/// Carga los códigos de un producto (o el legacy si la tabla aún no tuviera
/// filas para él).
fn cargar_barcodes(
    conn: &Connection,
    producto_id: i64,
    legacy: Option<String>,
) -> AppResult<Vec<String>> {
    let mut stmt = conn
        .prepare("SELECT barcode FROM producto_barcodes WHERE producto_id = ?1 ORDER BY id ASC")?;
    let codigos = stmt
        .query_map(params![producto_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    if codigos.is_empty() {
        if let Some(c) = legacy {
            let limpio = c.trim().to_string();
            if !limpio.is_empty() {
                return Ok(vec![limpio]);
            }
        }
    }
    Ok(codigos)
}

/// Completa `barcodes` y `barcode` derivado de una lista de productos usando
/// una sola consulta a `producto_barcodes`.
fn adjuntar_barcodes(conn: &Connection, productos: &mut [Producto]) -> AppResult<()> {
    if productos.is_empty() {
        return Ok(());
    }
    let mut por_id: HashMap<i64, Vec<String>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT producto_id, barcode FROM producto_barcodes ORDER BY producto_id ASC, id ASC",
    )?;
    let filas = stmt.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    for fila in filas {
        let (producto_id, barcode) = fila?;
        por_id.entry(producto_id).or_default().push(barcode);
    }
    for p in productos.iter_mut() {
        let mut codigos = por_id.remove(&p.id).unwrap_or_default();
        if codigos.is_empty() {
            if let Some(legacy) = p.barcode.as_deref() {
                let limpio = legacy.trim().to_string();
                if !limpio.is_empty() {
                    codigos.push(limpio);
                }
            }
        }
        p.barcode = codigos.first().cloned();
        p.barcodes = codigos;
    }
    Ok(())
}

fn insertar_barcodes(tx: &Transaction<'_>, producto_id: i64, barcodes: &[String]) -> AppResult<()> {
    for codigo in barcodes {
        tx.execute(
            "INSERT INTO producto_barcodes (producto_id, barcode) VALUES (?1, ?2)",
            params![producto_id, codigo],
        )
        .map_err(mapear_error_barcode)?;
    }
    Ok(())
}

/// Normaliza el motivo (texto libre) que envía la UI a uno de los valores
/// permitidos por el `CHECK` de `movimientos_stock.tipo`. Si no coincide con
/// ninguna categoría conocida, se registra como `'otro'`.
fn normalizar_tipo_movimiento(motivo: &str) -> &'static str {
    match motivo.trim().to_lowercase().as_str() {
        "venta" => "venta",
        "devolucion" | "devolución" => "devolucion",
        "reposicion" | "reposición" => "reposicion",
        "recuento" | "recuento fisico" | "recuento físico" | "recuento_fisico" => {
            "recuento_fisico"
        }
        "rotura" => "rotura",
        "vencimiento" => "vencimiento",
        "error de carga" | "error carga" | "error_carga" => "error_carga",
        _ => "otro",
    }
}

/// Adaptador SQLite que implementa `ProductoRepo`.
pub struct ProductoSqlite {
    db: DbConn,
}

impl ProductoSqlite {
    pub fn new(db: DbConn) -> Self {
        Self { db }
    }
}

impl ProductoRepo for ProductoSqlite {
    fn buscar_por_barcode(&self, barcode: &str) -> AppResult<Option<Producto>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let resultado = conn
            .query_row(
                &format!(
                    "SELECT {COLUMNAS_PRODUCTO} FROM productos p \
                     JOIN producto_barcodes b ON b.producto_id = p.id \
                     WHERE b.barcode = ?1 AND p.activo = 1 \
                     LIMIT 1"
                ),
                params![barcode.trim()],
                fila_a_producto,
            )
            .optional()?;
        let Some(mut producto) = resultado else {
            return Ok(None);
        };
        producto.barcodes = cargar_barcodes(&conn, producto.id, producto.barcode.clone())?;
        producto.barcode = producto.barcodes.first().cloned();
        Ok(Some(producto))
    }

    fn buscar_por_id(&self, id: i64) -> AppResult<Option<Producto>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let resultado = conn
            .query_row(
                &format!("SELECT {COLUMNAS_PRODUCTO} FROM productos p WHERE p.id = ?1"),
                params![id],
                fila_a_producto,
            )
            .optional()?;
        let Some(mut producto) = resultado else {
            return Ok(None);
        };
        producto.barcodes = cargar_barcodes(&conn, producto.id, producto.barcode.clone())?;
        producto.barcode = producto.barcodes.first().cloned();
        Ok(Some(producto))
    }

    fn listar_productos(
        &self,
        filtro: &str,
        categoria_id: Option<i64>,
        limite: i64,
        offset: i64,
    ) -> AppResult<Vec<Producto>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");

        let filtro_like = format!("%{}%", filtro.trim());
        // ?2 IS NULL actúa como "todas las categorías" cuando llega None,
        // manteniendo el conteo de placeholders estable (4 siempre).
        let sql = format!(
            "SELECT {COLUMNAS_PRODUCTO} FROM productos p \
             WHERE p.activo = 1 \
               AND (p.nombre LIKE ?1 OR EXISTS ( \
                    SELECT 1 FROM producto_barcodes b \
                    WHERE b.producto_id = p.id AND b.barcode LIKE ?1)) \
               AND (?2 IS NULL OR p.categoria_id = ?2) \
             ORDER BY p.nombre LIMIT ?3 OFFSET ?4"
        );

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(
            params![filtro_like, categoria_id, limite, offset],
            fila_a_producto,
        )?;
        let mut productos = rows.collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        adjuntar_barcodes(&conn, &mut productos)?;
        Ok(productos)
    }

    fn crear_producto(&self, nuevo: &NuevoProducto) -> AppResult<Producto> {
        let codigos = normalizar_barcodes(&nuevo.barcodes);
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;

        tx.execute(
            "INSERT INTO productos \
             (nombre, barcode, precio_venta, precio_costo, stock, stock_minimo, categoria_id) \
             VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6)",
            params![
                nuevo.nombre.trim(),
                nuevo.precio_venta,
                nuevo.precio_costo,
                nuevo.stock_inicial,
                nuevo.stock_minimo,
                nuevo.categoria_id,
            ],
        )?;

        let id = tx.last_insert_rowid();
        insertar_barcodes(&tx, id, &codigos)?;
        tx.commit()?;

        Ok(Producto {
            id,
            nombre: nuevo.nombre.trim().to_string(),
            barcode: codigos.first().cloned(),
            barcodes: codigos,
            precio_venta: nuevo.precio_venta,
            precio_costo: nuevo.precio_costo,
            stock: nuevo.stock_inicial,
            stock_minimo: nuevo.stock_minimo,
            activo: true,
            categoria_id: nuevo.categoria_id,
        })
    }

    fn actualizar_producto(&self, producto: &Producto) -> AppResult<()> {
        let codigos = normalizar_barcodes(&producto.barcodes);
        let mut conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE productos SET \
                nombre = ?1, barcode = NULL, precio_venta = ?2, precio_costo = ?3, \
                stock_minimo = ?4, categoria_id = ?5, \
                actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ?6",
            params![
                producto.nombre.trim(),
                producto.precio_venta,
                producto.precio_costo,
                producto.stock_minimo,
                producto.categoria_id,
                producto.id,
            ],
        )?;
        tx.execute(
            "DELETE FROM producto_barcodes WHERE producto_id = ?1",
            params![producto.id],
        )?;
        insertar_barcodes(&tx, producto.id, &codigos)?;
        tx.commit()?;
        Ok(())
    }

    fn eliminar_producto(&self, id: i64) -> AppResult<()> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute(
            "UPDATE productos SET activo = 0, \
                actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    fn ajustar_stock(
        &self,
        id: i64,
        stock_nuevo: i64,
        motivo: &str,
        operador: Option<&str>,
    ) -> AppResult<()> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let tx = conn.unchecked_transaction()?;

        // Leer stock anterior antes de actualizar
        let stock_anterior: i64 = tx
            .query_row(
                "SELECT stock FROM productos WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::from(format!("Producto {id} no existe")))?;

        tx.execute(
            "UPDATE productos SET stock = ?1, \
                actualizado_en = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE id = ?2",
            params![stock_nuevo, id],
        )?;

        // El libro de movimientos exige delta <> 0; un ajuste que no cambia el
        // stock no genera movimiento.
        let delta = stock_nuevo - stock_anterior;
        if delta != 0 {
            let tipo = normalizar_tipo_movimiento(motivo);
            tx.execute(
                "INSERT INTO movimientos_stock \
                 (producto_id, tipo, delta, stock_anterior, stock_nuevo, operador) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, tipo, delta, stock_anterior, stock_nuevo, operador],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    fn costos_de_productos(&self, ids: &[i64]) -> AppResult<Vec<(i64, i64)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");

        // Construir placeholders (?1, ?2, ...)
        let placeholders: Vec<String> = (1..=ids.len()).map(|i| format!("?{i}")).collect();
        let sql = format!(
            "SELECT id, precio_costo FROM productos WHERE id IN ({})",
            placeholders.join(",")
        );

        // Pasar los ids como slice de params
        let params_ref: Vec<&dyn rusqlite::ToSql> =
            ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(params_ref.iter()), |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?;
        let costos = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(costos)
    }
}

impl CategoriaRepo for ProductoSqlite {
    fn listar_categorias(&self) -> AppResult<Vec<Categoria>> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        let mut stmt = conn.prepare("SELECT id, nombre, color FROM categorias ORDER BY nombre")?;
        let categorias = stmt
            .query_map([], |row| {
                Ok(Categoria {
                    id: row.get(0)?,
                    nombre: row.get(1)?,
                    color: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(categorias)
    }

    fn crear_categoria(&self, nombre: &str, color: Option<&str>) -> AppResult<Categoria> {
        let conn = self.db.conn.lock().expect("mutex de BD envenenado");
        conn.execute(
            "INSERT INTO categorias (nombre, color) VALUES (?1, ?2)",
            params![nombre.trim(), color],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(e, _)
                if e.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                AppError::from("Ya existe una categoría con ese nombre".to_string())
            }
            otros => AppError::from(otros),
        })?;
        let id = conn.last_insert_rowid();
        Ok(Categoria {
            id,
            nombre: nombre.trim().to_string(),
            color: color.map(str::to_string),
        })
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::producto_repo::ProductoRepo;

    fn repo() -> ProductoSqlite {
        ProductoSqlite::new(DbConn::abrir_en_memoria().unwrap())
    }

    fn nuevo(nombre: &str, barcode: &str, precio: i64) -> NuevoProducto {
        NuevoProducto {
            nombre: nombre.to_string(),
            barcodes: if barcode.is_empty() {
                Vec::new()
            } else {
                vec![barcode.to_string()]
            },
            precio_venta: precio,
            precio_costo: Some(precio / 2),
            stock_inicial: 10,
            stock_minimo: 2,
            categoria_id: None,
        }
    }

    fn nuevo_con_barcodes(nombre: &str, barcodes: &[&str], precio: i64) -> NuevoProducto {
        NuevoProducto {
            nombre: nombre.to_string(),
            barcodes: barcodes.iter().map(|b| b.to_string()).collect(),
            precio_venta: precio,
            precio_costo: Some(precio / 2),
            stock_inicial: 10,
            stock_minimo: 2,
            categoria_id: None,
        }
    }

    #[test]
    fn crear_y_buscar_por_barcode() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo("Coca 500ml", "7790001234567", 1800))
            .unwrap();
        assert!(creado.id > 0);

        let encontrado = r.buscar_por_barcode("7790001234567").unwrap().unwrap();
        assert_eq!(encontrado.id, creado.id);
        assert_eq!(encontrado.nombre, "Coca 500ml");
        assert_eq!(encontrado.precio_venta, 1800);
        assert_eq!(encontrado.stock, 10);
    }

    #[test]
    fn buscar_barcode_inexistente_devuelve_none() {
        let r = repo();
        assert!(r.buscar_por_barcode("9999999999999").unwrap().is_none());
    }

    #[test]
    fn buscar_por_id() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo("Agua", "7790001234567", 1200))
            .unwrap();
        let encontrado = r.buscar_por_id(creado.id).unwrap().unwrap();
        assert_eq!(encontrado.nombre, "Agua");
    }

    #[test]
    fn actualizar_no_cambia_el_stock() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo("Agua", "7790001234567", 1200))
            .unwrap();
        let mut editado = creado.clone();
        editado.stock = 999;
        editado.precio_venta = 1500;

        r.actualizar_producto(&editado).unwrap();

        let guardado = r.buscar_por_id(creado.id).unwrap().unwrap();
        assert_eq!(guardado.stock, 10);
        assert_eq!(guardado.precio_venta, 1500);
    }

    #[test]
    fn barcode_unico_rechaza_duplicado() {
        let r = repo();
        r.crear_producto(&nuevo("A", "7790001234567", 100)).unwrap();
        let res = r.crear_producto(&nuevo("B", "7790001234567", 200));
        assert!(matches!(res, Err(AppError::Negocio(_))));
    }

    #[test]
    fn crear_sin_barcode_es_valido() {
        let r = repo();
        let creado = r.crear_producto(&nuevo("Sin código", "", 500)).unwrap();
        assert!(creado.barcode.is_none());
        assert!(creado.barcodes.is_empty());
        assert!(r.buscar_por_barcode("").unwrap().is_none());
    }

    #[test]
    fn crear_varios_barcodes_y_buscar_cualquiera() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo_con_barcodes(
                "Masitas",
                &["7790001234567", "7790001234574"],
                800,
            ))
            .unwrap();
        assert_eq!(creado.barcodes.len(), 2);
        assert_eq!(creado.barcode.as_deref(), Some("7790001234567"));

        let por_primero = r.buscar_por_barcode("7790001234567").unwrap().unwrap();
        let por_segundo = r.buscar_por_barcode("7790001234574").unwrap().unwrap();
        assert_eq!(por_primero.id, creado.id);
        assert_eq!(por_segundo.id, creado.id);
        assert_eq!(por_segundo.barcodes.len(), 2);

        // Filtro por código secundario en el listado
        let filtrados = r.listar_productos("7790001234574", None, 10, 0).unwrap();
        assert_eq!(filtrados.len(), 1);
        assert_eq!(filtrados[0].id, creado.id);
    }

    #[test]
    fn actualizar_reemplaza_barcodes_y_rechaza_codigo_ajeno() {
        let r = repo();
        let a = r
            .crear_producto(&nuevo_con_barcodes("A", &["7790001234567"], 100))
            .unwrap();
        let b = r
            .crear_producto(&nuevo_con_barcodes("B", &["7790001234574"], 200))
            .unwrap();

        // Quitar el único código y agregar otro al producto A
        let mut editado = a.clone();
        editado.barcodes = vec!["7790001234581".to_string()];
        r.actualizar_producto(&editado).unwrap();
        assert!(r.buscar_por_barcode("7790001234567").unwrap().is_none());
        let encontrado = r.buscar_por_barcode("7790001234581").unwrap().unwrap();
        assert_eq!(encontrado.id, a.id);

        // Intentar asignar a B un código que ya tiene A debe fallar y no dejar
        // barcodes a medio actualizar.
        let mut b_editado = b.clone();
        b_editado.barcodes = vec!["7790001234581".to_string()];
        let err = r.actualizar_producto(&b_editado).unwrap_err();
        assert!(matches!(err, AppError::Negocio(_)));
        let b_guardado = r.buscar_por_id(b.id).unwrap().unwrap();
        assert_eq!(b_guardado.barcodes, vec!["7790001234574".to_string()]);
    }

    #[test]
    fn actualizar_a_sin_barcodes_es_valido() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo_con_barcodes("A", &["7790001234567"], 100))
            .unwrap();
        let mut editado = creado.clone();
        editado.barcodes.clear();
        editado.barcode = None;
        r.actualizar_producto(&editado).unwrap();
        let guardado = r.buscar_por_id(creado.id).unwrap().unwrap();
        assert!(guardado.barcodes.is_empty());
        assert!(guardado.barcode.is_none());
    }

    #[test]
    fn listar_paginado_con_filtro() {
        let r = repo();
        for i in 0..5 {
            let nombre = format!("Producto {i:02}");
            // barcode único por producto
            let code = format!("7790000000{i}0{}", i);
            let _ = r.crear_producto(&nuevo(&nombre, &code, 100 + i)).unwrap();
        }

        // Filtro por nombre
        let result = r.listar_productos("Producto", None, 10, 0).unwrap();
        assert_eq!(result.len(), 5);

        // Paginación: 2 por página
        let p1 = r.listar_productos("Producto", None, 2, 0).unwrap();
        let p2 = r.listar_productos("Producto", None, 2, 2).unwrap();
        assert_eq!(p1.len(), 2);
        assert_eq!(p2.len(), 2);
        assert_ne!(p1[0].id, p2[0].id);
    }

    #[test]
    fn eliminar_baja_logica() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo("Snack", "7790001234567", 300))
            .unwrap();

        r.eliminar_producto(creado.id).unwrap();

        // Ya no aparece por barcode (activo = 0)
        assert!(r.buscar_por_barcode("7790001234567").unwrap().is_none());
        // Aún se puede leer por id (activo = 0 lo lee igual)
        let p = r.buscar_por_id(creado.id).unwrap().unwrap();
        assert!(!p.activo);
    }

    #[test]
    fn ajustar_stock_registra_movimiento() {
        let r = repo();
        let creado = r
            .crear_producto(&nuevo("Rotura", "7790001234567", 100))
            .unwrap();

        r.ajustar_stock(creado.id, 6, "rotura", Some("operador"))
            .unwrap();

        let p = r.buscar_por_id(creado.id).unwrap().unwrap();
        assert_eq!(p.stock, 6);

        // Verificar el movimiento registrado
        let conn = r.db.conn.lock().unwrap();
        let (anterior, nuevo_s) = conn
            .query_row(
                "SELECT stock_anterior, stock_nuevo FROM movimientos_stock \
                 WHERE producto_id = ?1",
                params![creado.id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            )
            .unwrap();
        assert_eq!(anterior, 10);
        assert_eq!(nuevo_s, 6);
    }

    #[test]
    fn ajustar_stock_normaliza_motivo_al_tipo_permitido() {
        // El texto libre de la UI ("error de carga") debe guardarse como el
        // valor de enum válido ("error_carga"); un texto desconocido cae en "otro".
        let r = repo();
        let a = r.crear_producto(&nuevo("A", "7790001234567", 100)).unwrap();
        r.ajustar_stock(a.id, 8, "error de carga", None).unwrap();

        let b = r.crear_producto(&nuevo("B", "7790001234568", 100)).unwrap();
        r.ajustar_stock(b.id, 8, "algo raro", None).unwrap();

        let conn = r.db.conn.lock().unwrap();
        let tipo_a: String = conn
            .query_row(
                "SELECT tipo FROM movimientos_stock WHERE producto_id = ?1",
                params![a.id],
                |row| row.get(0),
            )
            .unwrap();
        let tipo_b: String = conn
            .query_row(
                "SELECT tipo FROM movimientos_stock WHERE producto_id = ?1",
                params![b.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tipo_a, "error_carga");
        assert_eq!(tipo_b, "otro");
    }

    #[test]
    fn costos_de_productos_devuelve_pares() {
        let r = repo();
        let p1 = r
            .crear_producto(&nuevo("A", "7790001234511", 1000))
            .unwrap();
        let p2 = r
            .crear_producto(&nuevo("B", "7790001234522", 2000))
            .unwrap();

        let costos = r.costos_de_productos(&[p1.id, p2.id]).unwrap();
        assert_eq!(costos.len(), 2);
        assert!(costos.contains(&(p1.id, 500)));
        assert!(costos.contains(&(p2.id, 1000)));
    }
}
