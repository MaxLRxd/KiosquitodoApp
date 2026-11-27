//! Smoke test de integración: el mismo camino que ejecuta la app en
//! producción (SQLite en archivo con PRAGMAs + migraciones, repos reales,
//! services reales): categoría → producto → venta → devolución → resumen →
//! cierre → CSV → listar devoluciones.

use kiosco_app_lib::application::cierre_service::CierreService;
use kiosco_app_lib::application::producto_service::ProductoService;
use kiosco_app_lib::application::venta_service::VentaService;
use kiosco_app_lib::domain::producto::NuevoProducto;
use kiosco_app_lib::domain::venta::{MedioPago, NuevaVenta, VentaItem};
use kiosco_app_lib::infrastructure::db::repos::{
    CierreSqlite, ProductoSqlite, VentaSqlite,
};
use kiosco_app_lib::infrastructure::db::DbConn;
use kiosco_app_lib::ports::producto_repo::CategoriaRepo;
use kiosco_app_lib::ports::venta_repo::VentaRepo;

fn bd_temporal() -> (DbConn, std::path::PathBuf) {
    // La BD se crea en la raíz del proyecto para poder inspeccionarla y
    // corroborar la persistencia después de correr los tests.
    let dir = kiosco_app_lib::config::carpeta_datos_proyecto();
    std::fs::create_dir_all(&dir).expect("crear carpeta de datos del proyecto");
    let path = dir.join("flujo_integracion.db");
    // Empezar de cero en cada corrida para que las aserciones sean estables.
    let _ = std::fs::remove_file(&path);
    let db = DbConn::abrir(&path).expect("abrir BD en archivo");
    (db, path)
}

fn producto(nombre: &str, barcode: &str, precio: i64, costo: i64, stock: i64) -> NuevoProducto {
    NuevoProducto {
        nombre: nombre.to_string(),
        barcode: Some(barcode.to_string()),
        precio_venta: precio,
        precio_costo: Some(costo),
        stock_inicial: stock,
        stock_minimo: 2,
        categoria_id: Some(1),
    }
}

#[test]
fn flujo_completo_en_bd_real() {
    let (db, _path) = bd_temporal();

    // ── Categoría ─────────────────────────────────────────────────────
    let producto_repo = ProductoSqlite::new(db.clone());
    let categoria = producto_repo
        .crear_categoria("Bebidas", Some("#3b82f6"))
        .expect("crear categoría");
    assert!(categoria.id > 0);
    assert_eq!(
        producto_repo
            .listar_categorias()
            .unwrap()
            .iter()
            .map(|c| c.nombre.as_str())
            .collect::<Vec<_>>(),
        vec!["Bebidas"]
    );

    // ── Productos ─────────────────────────────────────────────────────
    let p_svc = ProductoService::new(ProductoSqlite::new(db.clone()));
    let coca = p_svc
        .crear_producto(&producto("Coca-Cola 1.5L", "7790000000016", 3500, 2450, 10))
        .expect("crear producto");
    let agua = p_svc
        .crear_producto(&producto("Agua 500ml", "7790000000023", 1500, 600, 20))
        .expect("crear producto");
    assert_eq!(p_svc.buscar_por_barcode("7790000000016").unwrap().unwrap().nombre, "Coca-Cola 1.5L");

    // ── Venta en efectivo ─────────────────────────────────────────────
    let v_svc = VentaService::new(VentaSqlite::new(db.clone()), ProductoSqlite::new(db.clone()));
    let items = vec![
        VentaItem {
            producto_id: coca.id,
            cantidad: 2,
            precio_unitario: 3500,
        },
        VentaItem {
            producto_id: agua.id,
            cantidad: 1,
            precio_unitario: 1500,
        },
    ];
    let total = v_svc.total_venta(&items);
    assert_eq!(total, 8500);
    let venta = v_svc
        .registrar_venta(&NuevaVenta {
            items: items.clone(),
            medio_pago: MedioPago::Efectivo,
            monto_efectivo: total,
            monto_mp: 0,
            descripcion_mp: None,
        })
        .expect("registrar venta");
    assert!(venta.id > 0);

    // El descuento de stock se aplicó (R9).
    assert_eq!(p_svc.buscar_por_id(coca.id).unwrap().unwrap().stock, 8);
    assert_eq!(p_svc.buscar_por_id(agua.id).unwrap().unwrap().stock, 19);

    // ── Devoluciones parciales con tope acumulado ─────────────────────
    let devolver_coca = |cantidad| {
        VentaItem {
            producto_id: coca.id,
            cantidad,
            precio_unitario: 3500,
        }
    };
    v_svc
        .registrar_devolucion(
            venta.id,
            &[devolver_coca(1)],
            Some("cliente se arrepintió"),
        )
        .expect("registrar devolución");
    assert_eq!(p_svc.buscar_por_id(coca.id).unwrap().unwrap().stock, 9);

    v_svc
        .registrar_devolucion(venta.id, &[devolver_coca(1)], None)
        .expect("registrar la segunda devolución parcial");
    assert_eq!(p_svc.buscar_por_id(coca.id).unwrap().unwrap().stock, 10);

    let error = v_svc
        .registrar_devolucion(venta.id, &[devolver_coca(1)], None)
        .unwrap_err()
        .to_string();
    assert!(error.contains("ya devueltas 2"));
    assert_eq!(p_svc.buscar_por_id(coca.id).unwrap().unwrap().stock, 10);

    let devoluciones = VentaSqlite::new(db.clone())
        .listar_devoluciones()
        .expect("listar devoluciones");
    assert_eq!(devoluciones.len(), 2);
    assert_eq!(devoluciones[0].items.len(), 1);
    assert_eq!(devoluciones[1].motivo.as_deref(), Some("cliente se arrepintió"));

    // ── Cierre de caja ────────────────────────────────────────────────
    // `venta.hora` se guarda en UTC; el día operativo es el local.
    let fecha = chrono::DateTime::parse_from_rfc3339(&venta.hora)
        .expect("hora UTC")
        .with_timezone(&chrono::Local)
        .format("%Y-%m-%d")
        .to_string();
    let c_svc = CierreService::new(CierreSqlite::new(db.clone()));
    let resumen = c_svc
        .resumen_diario(&fecha)
        .expect("resumen diario");
    assert_eq!(resumen.cantidad_ventas, 1);
    assert_eq!(resumen.total_ventas, 1500);
    assert_eq!(resumen.total_efectivo, 1500);

    let cierre = c_svc
        .cerrar_caja(&fecha)
        .expect("cerrar caja");
    assert!(cierre.id > 0);
    assert_eq!(cierre.resumen.total_ventas, 1500);
    assert_eq!(c_svc.listar_cierres().unwrap().len(), 1);

    // ── CSV ───────────────────────────────────────────────────────────
    let csv = c_svc
        .exportar_csv(&fecha, &fecha)
        .expect("exportar csv");
    assert!(csv.contains("cantidad_ventas"));
    assert!(csv.contains("1500"));

    let error_caja = c_svc.validar_caja_abierta(&fecha).unwrap_err().to_string();
    assert!(error_caja.contains("Reabrí la caja"));
    let error_devolucion = c_svc
        .validar_caja_abierta_para_devolucion(&fecha)
        .unwrap_err()
        .to_string();
    assert!(error_devolucion.contains("hacer devoluciones"));

    c_svc.reabrir_caja(&fecha).expect("reabrir caja");
    assert!(c_svc.validar_caja_abierta(&fecha).is_ok());
    assert!(c_svc
        .validar_caja_abierta_para_devolucion(&fecha)
        .is_ok());
    assert!(c_svc.listar_cierres().unwrap().is_empty());

    // Se deja el archivo en `datos-pruebas/flujo_integracion.db` para poder
    // abrirlo y verificar la persistencia.
    drop(db);
}