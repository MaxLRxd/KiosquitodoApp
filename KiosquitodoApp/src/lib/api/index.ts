import { invoke, isTauri } from '@tauri-apps/api/core';
import type {
	Categoria,
	ConfiguracionApp,
	CategoriaNueva,
	CierrePersistido,
	DevolucionRegistrada,
	Egreso,
	EstadoActualizacion,
	Fiado,
	FiadoConPagos,
	InfoActualizacion,
	ItemVenta,
	MpPago,
	NuevoEgreso,
	NuevoFiado,
	NuevoPagoFiado,
	NuevoProducto,
	NuevaVenta,
	Persona,
	PersonaFiados,
	Producto,
	Reposicion,
	ReposicionStock,
	ResultadoReposicion,
	ResultadoReversionReposicion,
	ResumenCierre,
	ResumenFinanzas,
	RutasApp,
	SaldoPeriodo,
	TipoPeriodo,
	Venta
} from '$lib/types';
import { ejecutarMock } from './mock';

/**
 * Capa de acceso al backend.
 *
 * Dentro del runtime Tauri delega en `invoke` (commands Rust reales); en el
 * navegador (`npm run dev`, tests) usa el backend simulado en memoria de
 * `./mock.ts` para que el prototipo sea navegable sin que el árbol compile.
 */

async function ejecutar<T>(comando: string, args: Record<string, unknown> = {}): Promise<T> {
	if (isTauri()) {
		return invoke<T>(comando, args);
	}
	return ejecutarMock<T>(comando, args);
}

// ── Productos ─────────────────────────────────────────────────────────────

export function buscarProductoPorBarcode(barcode: string): Promise<Producto | null> {
	return ejecutar<Producto | null>('buscar_producto_por_barcode', { barcode });
}

export function listarProductos(
	filtro: string,
	categoriaId: number | null = null,
	limite = 50,
	offset = 0
): Promise<Producto[]> {
	return ejecutar<Producto[]>('listar_productos', {
		filtro,
		categoria_id: categoriaId,
		limite,
		offset
	});
}

export function crearProducto(nuevo: NuevoProducto): Promise<Producto> {
	return ejecutar<Producto>('crear_producto', { nuevo });
}

export function actualizarProducto(producto: Producto): Promise<void> {
	return ejecutar<void>('actualizar_producto', { producto });
}

export function eliminarProducto(id: number): Promise<void> {
	return ejecutar<void>('eliminar_producto', { id });
}

export function ajustarStock(
	id: number,
	stockNuevo: number,
	motivo: string,
	operador: string | null = null
): Promise<void> {
	return ejecutar<void>('ajustar_stock', { id, stock_nuevo: stockNuevo, motivo, operador });
}

// ── Categorías ────────────────────────────────────────────────────────────

export function listarCategorias(): Promise<Categoria[]> {
	return ejecutar<Categoria[]>('listar_categorias', {});
}

export function crearCategoria(nueva: CategoriaNueva): Promise<Categoria> {
	return ejecutar<Categoria>('crear_categoria', { nueva });
}

// ── Ventas y devoluciones ───────────────────────────────────────────────────

export function registrarVenta(nueva: NuevaVenta): Promise<Venta> {
	return ejecutar<Venta>('registrar_venta', { nueva });
}

/** Obtiene una venta completa (con ítems) por id. */
export function obtenerVenta(id: number): Promise<Venta | null> {
	return ejecutar<Venta | null>('obtener_venta', { id });
}

/** Lista las ventas del día (`YYYY-MM-DD`), más recientes primero. */
export function listarVentasDia(fecha: string): Promise<Venta[]> {
	return ejecutar<Venta[]>('listar_ventas_dia', { fecha });
}

/** Lista ventas en un rango de días locales, inclusive (extremos vacíos = sin límite). */
export function listarVentasRango(desde: string, hasta: string): Promise<Venta[]> {
	return ejecutar<Venta[]>('listar_ventas_rango', { desde, hasta });
}

/** Lista transferencias/pagos de Mercado Pago en un rango de días locales, inclusive. */
export function listarPagosMp(desde: string, hasta: string): Promise<MpPago[]> {
	return ejecutar<MpPago[]>('listar_pagos_mp', { desde, hasta });
}

/** Registra una devolución y repone el stock de los ítems devueltos. */
export function registrarDevolucion(
	ventaId: number,
	items: ItemVenta[],
	motivo: string | null = null
): Promise<void> {
	return ejecutar<void>('registrar_devolucion', { venta_id: ventaId, items, motivo });
}

/** Devuelve las devoluciones recientes, más nuevas primero. */
export function listarDevoluciones(): Promise<DevolucionRegistrada[]> {
	return ejecutar<DevolucionRegistrada[]>('listar_devoluciones', {});
}

// ── Cierre de caja ─────────────────────────────────────────────────────────

/** Resumen del día sin persistir (previsualización del cierre). */
export function resumenDiario(fecha: string): Promise<ResumenCierre> {
	return ejecutar<ResumenCierre>('resumen_diario', { fecha });
}

/** Consolida y persiste el cierre de caja de `fecha` (YYYY-MM-DD). */
export function cerrarCaja(fecha: string): Promise<CierrePersistido> {
	return ejecutar<CierrePersistido>('cerrar_caja', { fecha });
}

/** ¿La fecha ya está cerrada? Permite mostrar la opción de reapertura. */
export function cajaEstaCerrada(fecha: string): Promise<boolean> {
	return ejecutar<boolean>('caja_esta_cerrada', { fecha });
}

/** Reabre el día borrando su cierre; idempotente. */
export function reabrirCaja(fecha: string): Promise<void> {
	return ejecutar<void>('reabrir_caja', { fecha });
}

/** Historial de cierres, más reciente primero. */
export function listarCierres(): Promise<CierrePersistido[]> {
	return ejecutar<CierrePersistido[]>('listar_cierres', {});
}

/** Exporta los cierres del rango `[desde, hasta]` a CSV (montos en centavos). */
export function exportarCierresCsv(desde: string, hasta: string): Promise<string> {
	return ejecutar<string>('exportar_cierres_csv', { desde, hasta });
}

// ── Configuración del sistema ─────────────────────────────────────────────

/** Rutas resueltas por el backend (datos, backups, logs y BD). */
export function obtenerRutas(): Promise<RutasApp> {
	return ejecutar<RutasApp>('obtener_rutas', {});
}

/** Crea un backup manual (VACUUM INTO) y devuelve la ruta generada. */
export function crearBackupManual(): Promise<string> {
	return ejecutar<string>('crear_backup_manual', {});
}

/** backup diario de hoy, o `null` si ya se creó al arrancar. */
export function verificarBackupDiario(): Promise<string | null> {
	return ejecutar<string | null>('verificar_backup_diario', {});
}

/** Lee las preferencias guardadas (defaults para claves ausentes). */
export function obtenerConfiguracion(): Promise<ConfiguracionApp> {
	return ejecutar<ConfiguracionApp>('obtener_configuracion', {});
}

/** Persiste las preferencias y devuelve el estado normalizado. */
export function guardarConfiguracion(
	configuracion: ConfiguracionApp
): Promise<ConfiguracionApp> {
	return ejecutar<ConfiguracionApp>('guardar_configuracion', { configuracion });
}

/** ¿Hay un PIN configurado? El backend nunca devuelve el hash. */
export function pinConfigurado(): Promise<boolean> {
	return ejecutar<boolean>('pin_configurado', {});
}

/** Guarda el PIN (4-6 dígitos) como hash + salt; devuelve true si quedó activo. */
export function establecerPin(pin: string): Promise<boolean> {
	return ejecutar<boolean>('establecer_pin', { pin });
}

/** Verifica el PIN para desbloquear. Nunca expone el hash. */
export function verificarPin(pin: string): Promise<boolean> {
	return ejecutar<boolean>('verificar_pin', { pin });
}

/** Quita el PIN y desactiva el bloqueo por inactividad. */
export function eliminarPin(): Promise<void> {
	return ejecutar<void>('eliminar_pin', {});
}

/** ¿Hay un Access Token de MP guardado? El backend nunca lo devuelve. */
export function tokenMpConfigurado(): Promise<boolean> {
	return ejecutar<boolean>('token_mp_configurado', {});
}

/** Guarda el token en el keyring cifrado y devuelve solo el estado. */
export function guardarTokenMp(token: string): Promise<boolean> {
	return ejecutar<boolean>('guardar_token_mp', { token });
}

/** Elimina el token del keyring. */
export function eliminarTokenMp(): Promise<void> {
	return ejecutar<void>('eliminar_token_mp', {});
}

/** Abre el diálogo nativo; devuelve la carpeta o `null` si se cancela. */
export function seleccionarCarpetaBackups(): Promise<string | null> {
	return ejecutar<string | null>('seleccionar_carpeta_backups', {});
}

/** Abre en el explorador del sistema la carpeta de copias de seguridad. */
export function abrirCarpetaBackups(): Promise<void> {
	return ejecutar<void>('abrir_carpeta_backups', {});
}

// ── Auto-update ───────────────────────────────────────────────────────────

/** Versión instalada y configuración actual del actualizador. */
export function estadoActualizacion(): Promise<EstadoActualizacion> {
	return ejecutar<EstadoActualizacion>('estado_actualizacion', {});
}

/** Consulta el manifiesto; `null` = ya está en la última versión. */
export function buscarActualizacion(): Promise<InfoActualizacion | null> {
	return ejecutar<InfoActualizacion | null>('buscar_actualizacion', {});
}

/** Descarga, verifica la firma e instala. En Windows la app se reinicia. */
export function instalarActualizacion(): Promise<string> {
	return ejecutar<string>('instalar_actualizacion', {});
}

// ── Finanzas de caja ──────────────────────────────────────────────────────

/** Resumen calculado vs real del período que contiene `referencia`. */
export function resumenFinanzas(
	tipo: TipoPeriodo,
	referencia: string
): Promise<ResumenFinanzas> {
	return ejecutar<ResumenFinanzas>('resumen_finanzas', { tipo, referencia });
}

/** Guarda el saldo inicial y/o real del período (upsert). */
export function guardarSaldoPeriodo(saldo: SaldoPeriodo): Promise<SaldoPeriodo> {
	return ejecutar<SaldoPeriodo>('guardar_saldo_periodo', { saldo });
}

/** Lista los egresos del período que contiene `referencia`. */
export function listarEgresosPeriodo(
	tipo: TipoPeriodo,
	referencia: string
): Promise<Egreso[]> {
	return ejecutar<Egreso[]>('listar_egresos_periodo', { tipo, referencia });
}

/**
 * Crea un egreso manual. Si `permitirDuplicado` es falso y hay un egreso
 * parecido (monto/fecha o detalle/fecha cercanos), el backend devuelve un
 * error para que la UI pida confirmación.
 */
export function crearEgreso(
	nuevo: NuevoEgreso,
	permitirDuplicado = false
): Promise<Egreso> {
	return ejecutar<Egreso>('crear_egreso', {
		nuevo,
		permitir_duplicado: permitirDuplicado
	});
}

/** Elimina un egreso manual; los automáticos se gestionan desde Inventario. */
export function eliminarEgreso(id: number): Promise<void> {
	return ejecutar<void>('eliminar_egreso', { id });
}

/** Busca un egreso parecido por monto o detalle en fechas cercanas. */
export function buscarEgresoSimilar(
	monto: number,
	fecha: string,
	detalle = ''
): Promise<Egreso | null> {
	return ejecutar<Egreso | null>('buscar_egreso_similar', { monto, fecha, detalle });
}

/** Repone stock y genera el egreso automático vinculado (si hay costo). */
export function reponerStock(datos: ReposicionStock): Promise<ResultadoReposicion> {
	return ejecutar<ResultadoReposicion>('reponer_stock', { datos });
}

export function listarReposiciones(limite = 50): Promise<Reposicion[]> {
	return ejecutar<Reposicion[]>('listar_reposiciones', { limite });
}

export function revertirReposicion(movimiento_stock_id: number): Promise<ResultadoReversionReposicion> {
	return ejecutar<ResultadoReversionReposicion>('revertir_reposicion', {
		movimiento_stock_id: movimiento_stock_id
	});
}

// ── Fiados ────────────────────────────────────────────────────────────────

/** Catálogo de personas disponibles para asignar fiados. */
export function listarPersonas(): Promise<Persona[]> {
	return ejecutar<Persona[]>('listar_personas', {});
}

/** Crea una persona o devuelve la existente si el nombre normalizado coincide. */
export function crearPersona(nombre: string): Promise<Persona> {
	return ejecutar<Persona>('crear_persona', { nombre });
}

/** Cambia el nombre visible de una persona existente. */
export function renombrarPersona(id: number, nombre: string): Promise<Persona> {
	return ejecutar<Persona>('renombrar_persona', { id, nombre });
}

/** Une dos personas: los fiados de la duplicada pasan a la principal. */
export function unificarPersonas(principalId: number, duplicadaId: number): Promise<Persona> {
	return ejecutar<Persona>('unificar_personas', {
		principal_id: principalId,
		duplicada_id: duplicadaId
	});
}

/** Listado agrupado por persona: total adeudado y detalle de cada fiado. */
export function listarFiados(): Promise<PersonaFiados[]> {
	return ejecutar<PersonaFiados[]>('listar_fiados', {});
}

/** Registra un fiado vinculado a un producto del inventario. */
export function crearFiado(nuevo: NuevoFiado): Promise<Fiado> {
	return ejecutar<Fiado>('crear_fiado', { nuevo });
}

/** Registra en bloque los fiados de un carrito (todo o nada). */
export function crearFiados(nuevos: NuevoFiado[]): Promise<Fiado[]> {
	return ejecutar<Fiado[]>('crear_fiados', { nuevos });
}

/** Registra un pago total o parcial sobre un fiado. */
export function registrarPagoFiado(pago: NuevoPagoFiado): Promise<FiadoConPagos> {
	return ejecutar<FiadoConPagos>('registrar_pago_fiado', { pago });
}

/** Elimina un fiado y sus pagos. */
export function eliminarFiado(id: number): Promise<void> {
	return ejecutar<void>('eliminar_fiado', { id });
}
