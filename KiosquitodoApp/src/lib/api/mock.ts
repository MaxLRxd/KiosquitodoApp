import type {
	Categoria,
	CategoriaNueva,
	ConfiguracionApp,
	CierrePersistido,
	DevolucionRegistrada,
	Egreso,
	EstadoActualizacion,
	Fiado,
	FiadoConPagos,
	InfoActualizacion,
	ItemVenta,
	MedioPago,
	MpPago,
	NuevoEgreso,
	NuevoFiado,
	NuevoPagoFiado,
	NuevoProducto,
	NuevaVenta,
	PagoFiado,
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
import { formatearPesos } from '$lib/utils/moneda';
import {
	fechaLocalIso,
	parsearFechaLocal,
	rangoPeriodo,
	sumarPeriodo,
	validarFechaIso
} from '$lib/utils/periodos';
import {
	limpiarNombrePersona,
	normalizarNombrePersona,
	ordenarPersonas
} from '$lib/utils/personas';

/** Mismo mensaje que `CierreService::MENSAJE_CAJA_CERRADA` en Rust. */
export const MENSAJE_CAJA_CERRADA =
	'La caja de hoy ya está cerrada. Reabrí la caja desde Cierre de caja para poder registrar ventas.';

/** Mismo mensaje que `CierreService::MENSAJE_CAJA_CERRADA_DEVOLUCION` en Rust. */
export const MENSAJE_CAJA_CERRADA_DEVOLUCION =
	'La caja de hoy ya está cerrada. Reabrí la caja desde Cierre de caja para poder hacer devoluciones.';

/** Mismo mensaje que `CierreService::MENSAJE_CAJA_CERRADA_FIADO` en Rust. */
export const MENSAJE_CAJA_CERRADA_FIADO =
	'La caja de hoy ya está cerrada. Reabrí la caja desde Cierre de caja para poder registrar fiados, pagos o eliminaciones.';

/**
 * Backend simulado en memoria para desarrollo del frontend sin el runtime Tauri.
 * Espeja el contrato de los commands Rust (`buscar_producto_por_barcode`,
 * `listar_productos`, `registrar_venta`) incluyendo las reglas de negocio del
 * dominio (`validar_venta`: coherencia de medios de pago y stock).
 */

export function crearCategoria(id: number, nombre: string, color?: string): Categoria {
	return { id, nombre, color: color ?? null };
}

export function crearProducto(partial: Partial<Producto> & { id: number; nombre: string }): Producto {
	const barcodes = partial.barcodes ?? (partial.barcode ? [partial.barcode] : []);
	const base = {
		precio_venta: 0,
		precio_costo: null,
		stock: 0,
		stock_minimo: 0,
		activo: true,
		categoria_id: null,
		...partial
	};
	return {
		...base,
		barcodes,
		barcode: barcodes[0] ?? null
	};
}

export function crearVentaMock(
	partial: Partial<Venta> & { id: number; items: ItemVenta[]; total: number; hora: string }
): Venta {
	return {
		medio_pago: 'efectivo' as MedioPago,
		monto_efectivo: 0,
		monto_mp: 0,
		descripcion_mp: null,
		...partial
	};
}

export function crearCierre(id: number, fecha: string, resumen: ResumenCierre): CierrePersistido {
	return { id, fecha, resumen };
}

export interface TiendaMock {
	productos: Producto[];
	categorias: Categoria[];
	ventas: Venta[];
	/** Pagos MP importados desde la API (integración diferida: queda vacío en el prototipo). */
	pagosMp: MpPago[];
	cierres: CierrePersistido[];
	devoluciones: DevolucionRegistrada[];
	egresos: Egreso[];
	reposiciones: Reposicion[];
	saldos: SaldoPeriodo[];
	personas: Persona[];
	fiados: Fiado[];
	pagosFiados: PagoFiado[];
	proximoIdProducto: number;
	proximoIdCategoria: number;
	proximoIdVenta: number;
	proximoIdCierre: number;
	proximoIdDevolucion: number;
	proximoIdEgreso: number;
	proximoIdMovimiento: number;
	proximoIdPersona: number;
	proximoIdFiado: number;
	proximoIdPagoFiado: number;
}

export function crearTienda(): TiendaMock {
	return {
		productos: [
			crearProducto({
				id: 1,
				nombre: 'Coca-Cola 500ml',
				barcode: '7790000000016',
				barcodes: ['7790000000016', '7790000000054'],
				precio_venta: 180000,
				precio_costo: 140000,
				stock: 6,
				stock_minimo: 4,
				categoria_id: 1
			}),
			crearProducto({
				id: 2,
				nombre: 'Agua sin gas 500ml',
				barcode: '7790000000023',
				precio_venta: 120000,
				precio_costo: 90000,
				stock: 10,
				stock_minimo: 6,
				categoria_id: 1
			}),
			crearProducto({
				id: 3,
				nombre: 'Alfajor Jorgito',
				barcode: '7790000000030',
				precio_venta: 140000,
				precio_costo: 100000,
				stock: 12,
				stock_minimo: 5,
				categoria_id: 2
			}),
			crearProducto({
				id: 4,
				nombre: 'Café instantáneo 50g',
				barcode: '7790000000047',
				precio_venta: 260000,
				precio_costo: 210000,
				stock: 3,
				stock_minimo: 4,
				categoria_id: 3
			})
		],
		categorias: [
			crearCategoria(1, 'Bebidas', '#3b82f6'),
			crearCategoria(2, 'Alfajores', '#f59e0b'),
			crearCategoria(3, 'Snacks', '#10b981')
		],
		ventas: [],
		pagosMp: [],
		cierres: [],
		devoluciones: [],
		egresos: [],
		reposiciones: [],
		saldos: [],
		personas: [],
		fiados: [],
		pagosFiados: [],
		proximoIdProducto: 5,
		proximoIdCategoria: 4,
		proximoIdVenta: 1,
		proximoIdCierre: 1,
		proximoIdDevolucion: 1,
		proximoIdEgreso: 1,
		proximoIdMovimiento: 1,
		proximoIdPersona: 1,
		proximoIdFiado: 1,
		proximoIdPagoFiado: 1
	};
}

const configuracionPorDefecto = (): ConfiguracionApp => ({
	sync_intervalo_minutos: 15,
	inactividad_minutos: 5,
	sonidos_activos: true,
	backup_dir: 'mock://CopiasKiosco',
	actualizaciones_url:
		'https://github.com/MaxLRxd/KiosquitodoApp/releases/latest/download/latest.json',
	actualizaciones_auto: true
});

let configuracionMock: ConfiguracionApp = configuracionPorDefecto();

/** `obtener_configuracion()`: copia para que el caller no mute el estado mock. */
export function mockObtenerConfiguracion(): ConfiguracionApp {
	return { ...configuracionMock };
}

/** `guardar_configuracion()`: valida y reemplaza las preferencias del mock. */
export function mockGuardarConfiguracion(configuracion: ConfiguracionApp): ConfiguracionApp {
	if (configuracion.sync_intervalo_minutos < 1) {
		throw new Error('El intervalo de sync debe ser al menos 1 minuto');
	}
	if (!configuracion.backup_dir.trim()) {
		throw new Error('La carpeta de backups no puede estar vacía');
	}
	const actualizacionesUrl = configuracion.actualizaciones_url.trim();
	if (
		actualizacionesUrl &&
		!actualizacionesUrl.startsWith('https://') &&
		!actualizacionesUrl.startsWith('http://')
	) {
		throw new Error('La URL de actualizaciones debe empezar con https:// o http://');
	}
	configuracionMock = {
		sync_intervalo_minutos: configuracion.sync_intervalo_minutos,
		inactividad_minutos: configuracion.inactividad_minutos,
		sonidos_activos: configuracion.sonidos_activos,
		backup_dir: configuracion.backup_dir.trim(),
		actualizaciones_url: actualizacionesUrl,
		actualizaciones_auto: configuracion.actualizaciones_auto
	};
	return { ...configuracionMock };
}

// El mock guarda el PIN en claro a propósito: solo reproduce el contrato IPC.
// El backend real guarda `hash(salt || pin)` y nunca devuelve el valor.
let pinMock: string | null = null;

function validarPinMock(pin: string): void {
	if (!/^\d{4,6}$/.test(pin)) {
		throw new Error('El PIN debe tener entre 4 y 6 dígitos');
	}
}

/** `pin_configurado()`: solo booleano, como el command real. */
export function mockPinConfigurado(): boolean {
	return pinMock !== null;
}

/** `establecer_pin()`: valida y devuelve el estado ya configurado. */
export function mockEstablecerPin(pin: string): boolean {
	validarPinMock(pin);
	pinMock = pin;
	return true;
}

/** `verificar_pin()`: compara con el PIN del mock; sin PIN devuelve false. */
export function mockVerificarPin(pin: string): boolean {
	return pinMock !== null && pinMock === pin;
}

/** `eliminar_pin()`: desactiva el bloqueo. */
export function mockEliminarPin(): void {
	pinMock = null;
}

// Igual que el PIN: el mock guarda el token en memoria a propósito. El backend
// real usa el keyring cifrado y nunca lo devuelve al frontend.
let tokenMpMock: string | null = null;

/** `token_mp_configurado()`: solo booleano. */
export function mockTokenMpConfigurado(): boolean {
	return tokenMpMock !== null;
}

/** `guardar_token_mp()`: valida no vacío y devuelve el estado. */
export function mockGuardarTokenMp(token: string): boolean {
	const limpio = token.trim();
	if (!limpio) {
		throw new Error('El token de Mercado Pago no puede estar vacío');
	}
	tokenMpMock = limpio;
	return true;
}

/** `eliminar_token_mp()`: idempotente. */
export function mockEliminarTokenMp(): void {
	tokenMpMock = null;
}

/** `seleccionar_carpeta_backups()`: carpeta simulada distinta de la default. */
export function mockSeleccionarCarpetaBackups(): string {
	return 'mock://CopiasElegidas';
}

/** `abrir_carpeta_backups()`: en navegador no hay explorador nativo. */
export function mockAbrirCarpetaBackups(): void {
	throw new Error('Abrir la carpeta solo está disponible en la app de escritorio');
}

/** `estado_actualizacion()`: versión y endpoint del mock. */
export function mockEstadoActualizacion(): EstadoActualizacion {
	const endpoint = configuracionMock.actualizaciones_url.trim();
	return {
		version_actual: '0.1.0',
		endpoint,
		endpoint_configurado: endpoint !== '',
		auto_verificar: configuracionMock.actualizaciones_auto
	};
}

/** `buscar_actualizacion()`: el navegador siempre está "al día". */
export function mockBuscarActualizacion(): InfoActualizacion | null {
	return null;
}

/** `instalar_actualizacion()`: solo tiene sentido con el runtime Tauri. */
export function mockInstalarActualizacion(): string {
	throw new Error('Las actualizaciones solo están disponibles en la app de escritorio');
}

// El flag simula el chequeo del arranque: primero crea el backup del día y
// las siguientes llamadas devuelven null hasta que se reinicia el mock.
let backupDiarioMockCreado = false;

/** `verificar_backup_diario()`: ruta creada la primera vez, luego `null`. */
export function mockVerificarBackupDiario(): string | null {
	if (backupDiarioMockCreado) return null;
	backupDiarioMockCreado = true;
	const dia = horaLocalIso().replace(/[-:T]/g, '').slice(0, 8);
	return `${configuracionMock.backup_dir}/kiosco_${dia}_000000.db`;
}

export const tiendaMock: TiendaMock = crearTienda();

export function reiniciarTiendaMock(): void {
	const fresca = crearTienda();
	tiendaMock.productos = fresca.productos;
	tiendaMock.categorias = fresca.categorias;
	tiendaMock.ventas = fresca.ventas;
	tiendaMock.pagosMp = fresca.pagosMp;
	tiendaMock.cierres = fresca.cierres;
	tiendaMock.devoluciones = fresca.devoluciones;
	tiendaMock.egresos = fresca.egresos;
	tiendaMock.reposiciones = fresca.reposiciones;
	tiendaMock.saldos = fresca.saldos;
	tiendaMock.personas = fresca.personas;
	tiendaMock.fiados = fresca.fiados;
	tiendaMock.pagosFiados = fresca.pagosFiados;
	tiendaMock.proximoIdProducto = fresca.proximoIdProducto;
	tiendaMock.proximoIdCategoria = fresca.proximoIdCategoria;
	tiendaMock.proximoIdVenta = fresca.proximoIdVenta;
	tiendaMock.proximoIdCierre = fresca.proximoIdCierre;
	tiendaMock.proximoIdDevolucion = fresca.proximoIdDevolucion;
	tiendaMock.proximoIdEgreso = fresca.proximoIdEgreso;
	tiendaMock.proximoIdMovimiento = fresca.proximoIdMovimiento;
	tiendaMock.proximoIdPersona = fresca.proximoIdPersona;
	tiendaMock.proximoIdFiado = fresca.proximoIdFiado;
	tiendaMock.proximoIdPagoFiado = fresca.proximoIdPagoFiado;
	configuracionMock = configuracionPorDefecto();
	pinMock = null;
	tokenMpMock = null;
	backupDiarioMockCreado = false;
}

/** Códigos efectivos de un producto (compatibilidad con datos viejos). */
export function barcodesDeProducto(p: Pick<Producto, 'barcode' | 'barcodes'>): string[] {
	if (Array.isArray(p.barcodes)) return p.barcodes;
	return p.barcode ? [p.barcode] : [];
}

/** `SELECT * FROM productos JOIN producto_barcodes WHERE barcode = ?1 AND activo = 1`. */
export function mockBuscarProductoPorBarcode(barcode: string): Producto | null {
	const codigo = barcode?.trim() ?? '';
	if (codigo === '') return null;
	return (
		tiendaMock.productos.find((p) => p.activo && barcodesDeProducto(p).includes(codigo)) ?? null
	);
}

/**
 * `listar_productos(filtro, categoria_id, limite, offset)`:
 * filtro por nombre parcial (case-insensitive) o barcode; activos solamente.
 */
export function mockListarProductos(
	filtro: string,
	categoriaId: number | null = null,
	limite = 50,
	offset = 0
): Producto[] {
	const termino = filtro?.trim().toLowerCase() ?? '';
	const filtrados = tiendaMock.productos.filter((p) => {
		if (!p.activo) return false;
		if (categoriaId !== null && p.categoria_id !== categoriaId) return false;
		if (termino === '') return true;
		return (
			p.nombre.toLowerCase().includes(termino) ||
			barcodesDeProducto(p).some((b) => b.toLowerCase().includes(termino))
		);
	});
	// El repo SQLite ordena por nombre ascendente (producto_service).
	filtrados.sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'));
	return filtrados.slice(offset, offset + Math.max(0, limite));
}

// ── Validaciones de dominio (espejo de domain/producto.rs) ────────────────

export function validarBarcode(codigo: string | null | undefined): boolean {
	const limpio = (codigo ?? '').trim();
	return (
		(limpio.length === 8 || limpio.length === 12 || limpio.length === 13) &&
		[...limpio].every((c) => c >= '0' && c <= '9')
	);
}

/** Recorta espacios y descarta entradas vacías; conserva el orden. */
export function normalizarBarcodes(barcodes: string[]): string[] {
	return (barcodes ?? []).map((b) => String(b).trim()).filter((b) => b !== '');
}

/** Valida formato y duplicados internos de una lista de códigos. */
export function validarBarcodes(barcodes: string[]): string | null {
	const vistos = new Set<string>();
	for (const codigo of barcodes ?? []) {
		const limpio = codigo.trim();
		if (limpio === '') continue;
		if (!validarBarcode(limpio)) return 'El código de barras debe tener 8, 12 o 13 dígitos';
		if (vistos.has(limpio)) {
			return 'No se puede repetir el mismo código de barras en el producto';
		}
		vistos.add(limpio);
	}
	return null;
}

/** Valida un `NuevoProducto`; devuelve el mensaje de la primera regla violada. */
export function validarNuevoProducto(nuevo: NuevoProducto): string | null {
	if (nuevo.nombre.trim() === '') return 'El nombre del producto no puede estar vacío';
	const errorBarcodes = validarBarcodes(nuevo.barcodes ?? []);
	if (errorBarcodes) return errorBarcodes;
	if (nuevo.precio_venta <= 0) return 'El precio de venta debe ser mayor a cero (centavos)';
	if (nuevo.precio_costo !== null && nuevo.precio_costo < 0)
		return 'El precio de costo no puede ser negativo (centavos)';
	if (nuevo.stock_inicial < 0) return 'El stock inicial no puede ser negativo';
	if (nuevo.stock_minimo < 0) return 'El stock mínimo no puede ser negativo';
	return null;
}

/** Valida un `Producto` existente (mismas reglas que el de alta). */
export function validarProductoActualizado(producto: Producto): string | null {
	if (producto.nombre.trim() === '') return 'El nombre del producto no puede estar vacío';
	const errorBarcodes = validarBarcodes(barcodesDeProducto(producto));
	if (errorBarcodes) return errorBarcodes;
	if (producto.precio_venta <= 0) return 'El precio de venta debe ser mayor a cero (centavos)';
	if (producto.precio_costo !== null && producto.precio_costo < 0)
		return 'El precio de costo no puede ser negativo (centavos)';

if (producto.stock < 0) return 'El stock no puede ser negativo';
	if (producto.stock_minimo < 0) return 'El stock mínimo no puede ser negativo';
	return null;
}

// ── Operaciones de inventario (espejo de application/producto_service.rs) ──

/** `crear_producto(nuevo)`: valida reglas, rechaza barcode duplicado, persiste. */
export function mockCrearProducto(nuevo: NuevoProducto): Producto {
	const error = validarNuevoProducto(nuevo);
	if (error) throw new Error(error);

	const barcodes = normalizarBarcodes(nuevo.barcodes ?? []);
	const duplicado = barcodes.some((codigo) =>
		tiendaMock.productos.some((p) => barcodesDeProducto(p).includes(codigo))
	);
	if (duplicado) throw new Error('Ya existe un producto con ese código de barras');

	const producto: Producto = {
		id: tiendaMock.proximoIdProducto++,
		nombre: nuevo.nombre.trim(),
		barcode: barcodes[0] ?? null,
		barcodes,
		precio_venta: nuevo.precio_venta,
		precio_costo: nuevo.precio_costo,
		stock: nuevo.stock_inicial,
		stock_minimo: nuevo.stock_minimo,
		activo: true,
		categoria_id: nuevo.categoria_id
	};
	tiendaMock.productos = [...tiendaMock.productos, producto];
	return producto;
}

/**
 * `actualizar_producto(producto)`: reemplaza los campos editables del producto.
 * El stock NO se edita aquí (solo por «Ajustar stock», flujo auditado en
 * `movimientos_stock`); se conserva el valor actual, igual que el repo Rust
 * cuyo UPDATE no toca la columna `stock`.
 */
export function mockActualizarProducto(producto: Producto): void {
	const error = validarProductoActualizado(producto);
	if (error) throw new Error(error);
	const indice = tiendaMock.productos.findIndex((p) => p.id === producto.id);
	if (indice === -1) throw new Error('El producto no existe');
	const barcodes = normalizarBarcodes(barcodesDeProducto(producto));
	const duplicado = barcodes.some((codigo) =>
		tiendaMock.productos.some(
			(p) => p.id !== producto.id && barcodesDeProducto(p).includes(codigo)
		)
	);
	if (duplicado) throw new Error('Ya existe un producto con ese código de barras');
	const actual = tiendaMock.productos[indice];
	tiendaMock.productos[indice] = {
		...actual,
		...producto,
		barcode: barcodes[0] ?? null,
		barcodes,
		stock: actual.stock
	};
}

/** `eliminar_producto(id)`: baja lógica (activo = false), conserva historial. */
export function mockEliminarProducto(id: number): void {
	const producto = tiendaMock.productos.find((p) => p.id === id);
	if (!producto) throw new Error('El producto no existe');
	producto.activo = false;
}

/**
 * `ajustar_stock(id, stock_nuevo, motivo, operador)`: valida stock no negativo,
 * motivo obligatorio y producto existente; fija el stock nuevo.
 */
export function mockAjustarStock(
	id: number,
	stockNuevo: number,
	motivo: string,
	operador: string | null = null
): void {
	if (stockNuevo < 0) throw new Error('El nuevo stock no puede ser negativo');
	if (motivo.trim() === '') throw new Error('Debe indicar un motivo para el ajuste de stock');
	const motivoNormalizado = motivo.trim().toLowerCase();
	if (motivoNormalizado === 'reposicion' || motivoNormalizado === 'reposición') {
		throw new Error(
			'Para reponer stock usá el botón «Reponer»: registra el movimiento y el egreso automático.'
		);
	}
	const producto = tiendaMock.productos.find((p) => p.id === id);
	if (!producto) throw new Error('El producto no existe');
	producto.stock = stockNuevo;
}

// ── Categorías ────────────────────────────────────────────────────────────

/** Lista todas las categorías (command real expuesto por `producto_cmd`). */
export function mockListarCategorias(): Categoria[] {
	return [...tiendaMock.categorias].sort((a, b) => a.nombre.localeCompare(b.nombre, 'es'));
}

/** Crea una categoría validando nombre no vacío y sin duplicados. */
export function mockCrearCategoria(nueva: CategoriaNueva): Categoria {
	const nombre = nueva.nombre.trim();
	if (nombre === '') throw new Error('El nombre de la categoría no puede estar vacío');
	if (tiendaMock.categorias.some((c) => c.nombre.toLowerCase() === nombre.toLowerCase())) {
		throw new Error('Ya existe una categoría con ese nombre');
	}
	const categoria: Categoria = {
		id: tiendaMock.proximoIdCategoria++,
		nombre,
		color: nueva.color ?? null
	};
	tiendaMock.categorias = [...tiendaMock.categorias, categoria];
	return categoria;
}

function validarVenta(pedido: NuevaVenta): string | null {
	if (pedido.items.length === 0) return 'La venta debe tener al menos un ítem';
	const total = pedido.items.reduce((acc, it) => acc + it.cantidad * it.precio_unitario, 0);
	switch (pedido.medio_pago) {
		case 'efectivo':
			if (pedido.monto_mp !== 0) return 'Una venta en efectivo no puede tener monto de Mercado Pago';
			if (pedido.monto_efectivo !== total)
				return 'El monto en efectivo debe coincidir con el total de la venta';
			break;
		case 'mercado_pago':
			if (pedido.monto_efectivo !== 0)
				return 'Una venta con Mercado Pago no puede tener monto en efectivo';
			if (pedido.monto_mp !== total)
				return 'El monto de Mercado Pago debe coincidir con el total de la venta';
			break;
		case 'mixto':
			if (pedido.monto_efectivo <= 0 || pedido.monto_mp <= 0)
				return 'Efectivo y Mercado Pago deben ser mayores a cero';
			if (pedido.monto_efectivo + pedido.monto_mp !== total)
				return 'Efectivo + Mercado Pago debe coincidir con el total de la venta';
			break;
	}
	return null;
}

function horaLocalIso(): string {
	const ahora = new Date();
	const desfase = -ahora.getTimezoneOffset();
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${ahora.getFullYear()}-${pad(ahora.getMonth() + 1)}-${pad(ahora.getDate())}T${pad(
		ahora.getHours()
	)}:${pad(ahora.getMinutes())}:${pad(ahora.getSeconds())}`;
}

/**
 * `registrar_venta(nueva)`: valida el pedido, verifica stock por ítem y
 * persiste la venta descontando el stock (mismo comportamiento de
 * `VentaService::registrar_venta`).
 */
export function mockRegistrarVenta(nueva: NuevaVenta): Venta {
	const hoy = horaLocalIso().slice(0, 10);
	if (mockCajaEstaCerrada(hoy)) throw new Error(MENSAJE_CAJA_CERRADA);

	const error = validarVenta(nueva);
	if (error) throw new Error(error);

	for (const item of nueva.items) {
		const producto = tiendaMock.productos.find((p) => p.id === item.producto_id);
		if (!producto || !producto.activo) throw new Error(`Producto inexistente (id ${item.producto_id})`);
		if (producto.stock < item.cantidad) {
			throw new Error(
				`Stock insuficiente para ${producto.nombre} (disponible: ${producto.stock}, pedido: ${item.cantidad})`
			);
		}
	}

	for (const item of nueva.items) {
		const producto = tiendaMock.productos.find((p) => p.id === item.producto_id);
		if (producto) producto.stock -= item.cantidad;
	}

	const venta: Venta = {
		id: tiendaMock.proximoIdVenta++,
		items: nueva.items.map((it) => ({ ...it })),
		total: nueva.items.reduce((acc, it) => acc + it.cantidad * it.precio_unitario, 0),
		medio_pago: nueva.medio_pago as MedioPago,
		monto_efectivo: nueva.monto_efectivo,
		monto_mp: nueva.monto_mp,
		descripcion_mp: nueva.descripcion_mp ?? null,
		hora: horaLocalIso()
	};
	tiendaMock.ventas = [...tiendaMock.ventas, venta];
	return venta;
}

// ── Cierre de caja (espejo de application/cierre_service.rs) ───────────────

/** Valida fecha `YYYY-MM-DD`; devuelve el mensaje de error o `null`. */
export function validarFecha(fecha: string): string | null {
	return validarFechaIso(fecha);
}

/**
 * `resumen_diario(fecha)`: totales del día idénticos a la query de
 * `CierreSqlite::resumen_dia` (Σ ventas menos devoluciones por medio de
 * reintegro, margen por ítem con costo ACTUAL del producto, fiados del día
 * sumados solo al total/cantidad sin medio, delta MP =
 * Σ pagos API − (Σ ventas MP − Σ reintegros MP + pagos de fiados MP)).
 */
export function mockResumenDiario(fecha: string): ResumenCierre {
	const error = validarFecha(fecha);
	if (error) throw new Error(error);
	const dia = fecha.trim();

	const ventasDelDia = tiendaMock.ventas.filter((v) => v.hora.startsWith(dia));
	const devolucionesDelDia = tiendaMock.devoluciones.filter((d) => d.fecha.startsWith(dia));

	const sumaDevuelto = (medio: string) =>
		devolucionesDelDia
			.filter((d) => d.medio_reintegro === medio)
			.flatMap((d) => d.items)
			.reduce((acc, it) => acc + it.cantidad * it.precio_unitario, 0);

	const total_efectivo =
		ventasDelDia.reduce((acc, v) => acc + v.monto_efectivo, 0) - sumaDevuelto('efectivo');
	const total_mp = ventasDelDia.reduce((acc, v) => acc + v.monto_mp, 0) - sumaDevuelto('mercado_pago');
	// Los fiados dados de alta en el día suman al Total y a la cantidad, pero
	// no a Efectivo ni a MP (no tienen medio de cobro al momento del alta).
	const fiadosDelDia = tiendaMock.fiados.filter((f) => f.fecha === dia);
	const fiadosTotal = fiadosDelDia.reduce((acc, f) => acc + f.importe, 0);
	const total_ventas = total_efectivo + total_mp + fiadosTotal;
	const cantidad_ventas = ventasDelDia.length + fiadosDelDia.length;

	// Margen bruto: (precio_unitario − COALESCE(precio_costo, 0)) × cantidad,
	// con el costo ACTUAL del producto (mismo JOIN del SQL). Las devoluciones
	// revierten el margen de los ítems devueltos.
	let margen_bruto = 0;
	for (const v of ventasDelDia) {
		for (const item of v.items) {
			const costo = tiendaMock.productos.find((p) => p.id === item.producto_id)?.precio_costo ?? null;
			margen_bruto += (item.precio_unitario - (costo ?? 0)) * item.cantidad;
		}
	}
	for (const d of devolucionesDelDia) {
		for (const item of d.items) {
			const costo = tiendaMock.productos.find((p) => p.id === item.producto_id)?.precio_costo ?? null;
			margen_bruto -= (item.precio_unitario - (costo ?? 0)) * item.cantidad;
		}
	}

	// Delta MP: Σ pagos acreditados según API − Σ ventas MP registradas,
	// descontando los reintegros MP (misma query del backend).
	const montoAcreditado = tiendaMock.pagosMp
		.filter((p) => p.fecha_aprobacion?.startsWith(dia))
		.reduce((acc, p) => acc + p.monto, 0);
	// Los pagos de fiados por MP figuran del lado registrado de la
	// conciliación: neutralizan el acreditado de la API (no suman al Total).
	const pagosFiadosMpDia = tiendaMock.pagosFiados
		.filter((p) => p.fecha === dia && p.medio === 'mercado_pago')
		.reduce((acc, p) => acc + p.monto, 0);
	const montoRegistrado =
		ventasDelDia
			.filter((v) => v.medio_pago === 'mercado_pago' || v.medio_pago === 'mixto')
			.reduce((acc, v) => acc + v.monto_mp, 0) -
		sumaDevuelto('mercado_pago') +
		pagosFiadosMpDia;
	const delta_mp = montoAcreditado - montoRegistrado;

	return {
		total_efectivo,
		total_mp,
		total_ventas,
		cantidad_ventas,
		margen_bruto,
		delta_mp
	};
}

/**
 * `cerrar_caja(fecha)`: consolida el resumen, lo persiste y devuelve el cierre.
 * El cierre bloquea nuevas ventas hasta `mockReabrirCaja` (igual que el backend).
 */
export function mockCerrarCaja(fecha: string): CierrePersistido {
	const dia = fecha.trim();
	const resumen = mockResumenDiario(dia);
	const cierre = crearCierre(tiendaMock.proximoIdCierre++, dia, resumen);
	tiendaMock.cierres = [...tiendaMock.cierres, cierre];
	return cierre;
}

/** `caja_esta_cerrada(fecha)`: ¿el día tiene un cierre persistido? */
export function mockCajaEstaCerrada(fecha: string): boolean {
	const error = validarFecha(fecha);
	if (error) throw new Error(error);
	const dia = fecha.trim();
	return tiendaMock.cierres.some((c) => c.fecha === dia);
}

/** `reabrir_caja(fecha)`: borra el cierre del día (idempotente). */
export function mockReabrirCaja(fecha: string): void {
	const error = validarFecha(fecha);
	if (error) throw new Error(error);
	const dia = fecha.trim();
	tiendaMock.cierres = tiendaMock.cierres.filter((c) => c.fecha !== dia);
}

/** `listar_cierres()`: histórico ordenado por fecha descendente (`ORDER BY fecha DESC`). */
export function mockListarCierres(): CierrePersistido[] {
	return [...tiendaMock.cierres].sort((a, b) => b.fecha.localeCompare(a.fecha));
}

/**
 * `exportar_cierres_csv(desde, hasta)`: CSV con encabezado y montos en
 * centavos; bordes vacíos = sin filtro por ese lado (mismo rango del backend).
 */
export function mockExportarCierresCsv(desde: string, hasta: string): string {
	const lineas = ['fecha,total_efectivo,total_mp,total_ventas,cantidad_ventas,margen_bruto,delta_mp'];
	for (const c of mockListarCierres()) {
		if (desde.trim() !== '' && c.fecha < desde.trim()) continue;
		if (hasta.trim() !== '' && c.fecha > hasta.trim()) continue;
		const r = c.resumen;
		lineas.push(
			`${c.fecha},${r.total_efectivo},${r.total_mp},${r.total_ventas},${r.cantidad_ventas},${r.margen_bruto},${r.delta_mp}`
		);
	}
	return lineas.join('\n');
}

// ── Lectura de ventas y devoluciones (espejo de application/venta_service.rs) ─

/** `obtener_venta(id)`: devuelve la venta con sus ítems, o `null`. */
export function mockObtenerVenta(id: number): Venta | null {
	return tiendaMock.ventas.find((v) => v.id === id) ?? null;
}

/** `listar_ventas_dia(fecha)`: ventas del día (`date(hora) = ?1`), más recientes primero. */
export function mockListarVentasDia(fecha: string): Venta[] {
	return tiendaMock.ventas
		.filter((v) => v.hora.startsWith(fecha))
		.sort((a, b) => b.hora.localeCompare(a.hora));
}

/** Valida un rango `YYYY-MM-DD` opcional con el mismo contrato que Rust. */
function validarRangoFechas(desde: string, hasta: string): { desde: string; hasta: string } {
	const d = desde.trim();
	const h = hasta.trim();
	for (const [valor, nombre] of [
		[d, 'desde'],
		[h, 'hasta']
	] as const) {
		if (valor !== '') {
			const error = validarFechaIso(valor);
			if (error) throw new Error(`La fecha ${nombre} debe tener formato YYYY-MM-DD`);
		}
	}
	if (d !== '' && h !== '' && d > h) {
		throw new Error('La fecha desde no puede ser posterior a la fecha hasta');
	}
	return { desde: d, hasta: h };
}

/** `listar_ventas_rango(desde, hasta)`: rango local inclusivo, sin límites si está vacío. */
export function mockListarVentasRango(desde: string, hasta: string): Venta[] {
	const r = validarRangoFechas(desde, hasta);
	return tiendaMock.ventas
		.filter((v) => {
			const dia = v.hora.slice(0, 10);
			return (r.desde === '' || dia >= r.desde) && (r.hasta === '' || dia <= r.hasta);
		})
		.sort((a, b) => b.hora.localeCompare(a.hora));
}

/** Fecha local `YYYY-MM-DD` de un timestamp de pago MP (o `null`). */
function diaLocalPagoMp(fecha: string | null): string | null {
	if (!fecha) return null;
	const instante = new Date(fecha);
	if (Number.isNaN(instante.getTime())) return fecha.slice(0, 10);
	return fechaLocalIso(instante);
}

/** `listar_pagos_mp(desde, hasta)`: pagos importados en el rango local inclusivo. */
export function mockListarPagosMp(desde: string, hasta: string): MpPago[] {
	const r = validarRangoFechas(desde, hasta);
	return tiendaMock.pagosMp
		.filter((p) => {
			const dia = diaLocalPagoMp(p.fecha_aprobacion);
			if (dia === null) return r.desde === '' && r.hasta === '';
			return (r.desde === '' || dia >= r.desde) && (r.hasta === '' || dia <= r.hasta);
		})
		.sort((a, b) => (b.fecha_aprobacion ?? '').localeCompare(a.fecha_aprobacion ?? ''));
}

/**
 * `registrar_devolucion(venta_id, items, motivo)` con las validaciones del
 * servicio y del repo: cupo acumulado por producto (vendido - ya devuelto) y
 * precio original de la venta. Repone stock y registra la devolución.
 */
export function mockRegistrarDevolucion(
	ventaId: number,
	items: ItemVenta[],
	motivo: string | null = null
): DevolucionRegistrada {
	if (mockCajaEstaCerrada(horaLocalIso().slice(0, 10)))
		throw new Error(MENSAJE_CAJA_CERRADA_DEVOLUCION);
	const ventaOriginal = tiendaMock.ventas.find((v) => v.id === ventaId);
	if (!ventaOriginal) throw new Error('La venta no existe');
	if (items.length === 0) throw new Error('La devolución debe tener al menos un ítem');

	const solicitadas = new Map<number, number>();
	for (const item of items) {
		if (item.cantidad <= 0)
			throw new Error('La cantidad devuelta de cada ítem debe ser mayor a cero');
		solicitadas.set(item.producto_id, (solicitadas.get(item.producto_id) ?? 0) + item.cantidad);
	}

	const yaDevuelta = new Map<number, number>();
	for (const d of tiendaMock.devoluciones.filter((d) => d.venta_id === ventaId)) {
		for (const it of d.items) {
			yaDevuelta.set(it.producto_id, (yaDevuelta.get(it.producto_id) ?? 0) + it.cantidad);
		}
	}

	const asignadas: ItemVenta[] = [];
	for (const [productoId, cantidadSolicitada] of solicitadas) {
		const lineas = ventaOriginal.items.filter((it) => it.producto_id === productoId);
		const vendido = lineas.reduce((total, it) => total + it.cantidad, 0);
		const devuelto = yaDevuelta.get(productoId) ?? 0;
		if (vendido === 0)
			throw new Error(`El producto ${productoId} no pertenece a la venta ${ventaId}`);
		if (cantidadSolicitada > vendido - devuelto)
			throw new Error(
				`No se puede devolver ${cantidadSolicitada} unidades del producto ${productoId}: vendidas ${vendido}, ya devueltas ${devuelto}`
			);

		let restante = cantidadSolicitada;
		for (const linea of lineas) {
			if (restante <= 0) break;
			const cantidad = Math.min(restante, linea.cantidad);
			asignadas.push({
				producto_id: productoId,
				cantidad,
				precio_unitario: linea.precio_unitario
			});
			restante -= cantidad;
		}
	}

	for (const item of asignadas) {
		const producto = tiendaMock.productos.find((p) => p.id === item.producto_id);
		if (producto) producto.stock += item.cantidad;
	}

	const devolucion: DevolucionRegistrada = {
		id: tiendaMock.proximoIdDevolucion++,
		venta_id: ventaId,
		fecha: horaLocalIso(),
		medio_reintegro: ventaOriginal.medio_pago === 'mercado_pago' ? 'mercado_pago' : 'efectivo',
		motivo: motivo?.trim() || null,
		items: asignadas
	};
	tiendaMock.devoluciones = [...tiendaMock.devoluciones, devolucion];
	return devolucion;
}

/**
 * `listar_devoluciones()`: devoluciones recientes, más nuevas primero.
 * El backend expone el command real en `venta_cmd.rs`; aquí solo se emula
 * el estado en memoria para el modo navegador.
 */
export function mockListarDevoluciones(): DevolucionRegistrada[] {
	return [...tiendaMock.devoluciones].sort((a, b) => b.fecha.localeCompare(a.fecha));
}

// ── Finanzas de caja (espejo de application/finanzas_service.rs) ──────────

function rangoDePeriodo(tipo: TipoPeriodo, referencia: string): { inicio: string; fin: string } {
	const error = validarFecha(referencia);
	if (error) throw new Error(error);
	return rangoPeriodo(tipo, parsearFechaLocal(referencia.trim()));
}

function prioridadTipo(tipo: TipoPeriodo): number {
	switch (tipo) {
		case 'dia':
			return 1;
		case 'semana':
			return 2;
		case 'mes':
			return 3;
		case 'trimestre':
			return 4;
		case 'cuatrimestre':
			return 5;
	}
	return 99;
}

interface TotalesRango {
	cantidadVentas: number;
	ventasEfectivo: number;
	ventasMp: number;
	devolucionesEfectivo: number;
	devolucionesMp: number;
	egresosEfectivo: number;
	egresosMp: number;
	cantidadEgresos: number;
	pagosFiadosEfectivo: number;
	pagosFiadosMp: number;
	mpAcreditado: number;
	comisionesMp: number;
}

function totalesDelRango(desde: string, hasta: string): TotalesRango {
	const ventas = tiendaMock.ventas.filter((v) => {
		const dia = v.hora.slice(0, 10);
		return dia >= desde && dia <= hasta;
	});
	const devoluciones = tiendaMock.devoluciones.filter((d) => {
		const dia = d.fecha.slice(0, 10);
		return dia >= desde && dia <= hasta;
	});
	const egresos = tiendaMock.egresos.filter((e) => e.fecha >= desde && e.fecha <= hasta);
	const pagosFiados = tiendaMock.pagosFiados.filter(
		(p) => p.fecha >= desde && p.fecha <= hasta
	);

	const sumaDevuelto = (medio: string) =>
		devoluciones
			.filter((d) => d.medio_reintegro === medio)
			.flatMap((d) => d.items)
			.reduce((acc, it) => acc + it.cantidad * it.precio_unitario, 0);

	let mpAcreditado = 0;
	let comisionesMp = 0;
	for (const v of ventas) {
		if (v.medio_pago !== 'mercado_pago' && v.medio_pago !== 'mixto') continue;
		const pago = tiendaMock.pagosMp.find(
			(p) => p.venta_id === v.id && p.conciliado === true
		);
		if (pago) {
			const neto = pago.monto_neto ?? pago.monto;
			mpAcreditado += neto;
			comisionesMp += Math.max(0, pago.monto - neto);
		} else {
			mpAcreditado += v.monto_mp;
		}
	}

	return {
		cantidadVentas: ventas.length,
		ventasEfectivo: ventas.reduce((acc, v) => acc + v.monto_efectivo, 0),
		ventasMp: ventas.reduce((acc, v) => acc + v.monto_mp, 0),
		devolucionesEfectivo: sumaDevuelto('efectivo'),
		devolucionesMp: sumaDevuelto('mercado_pago'),
		egresosEfectivo: egresos
			.filter((e) => e.medio === 'efectivo')
			.reduce((acc, e) => acc + e.monto, 0),
		egresosMp: egresos
			.filter((e) => e.medio === 'mercado_pago')
			.reduce((acc, e) => acc + e.monto, 0),
		cantidadEgresos: egresos.length,
		pagosFiadosEfectivo: pagosFiados
			.filter((p) => p.medio === 'efectivo')
			.reduce((acc, p) => acc + p.monto, 0),
		pagosFiadosMp: pagosFiados
			.filter((p) => p.medio === 'mercado_pago')
			.reduce((acc, p) => acc + p.monto, 0),
		mpAcreditado,
		comisionesMp
	};
}

/**
 * Saldo del período: usa el guardado explícitamente o, si no existe, lo hereda
 * del último saldo registrado (mismo criterio que `FinanzasService` en Rust).
 */
function saldoParaPeriodo(
	tipo: TipoPeriodo,
	inicio: string
): { saldo: SaldoPeriodo; automatico: boolean } {
	const exacto = tiendaMock.saldos.find((s) => s.tipo === tipo && s.inicio === inicio);
	if (exacto) return { saldo: { ...exacto }, automatico: false };

	const candidatos = tiendaMock.saldos.filter((s) => s.inicio <= inicio);
	if (candidatos.length === 0) {
		return {
			saldo: {
				tipo,
				inicio,
				efectivo_inicial: 0,
				mp_inicial: 0,
				efectivo_real: null,
				mp_real: null,
				notas: null
			},
			automatico: false
		};
	}

	candidatos.sort(
		(a, b) =>
			b.inicio.localeCompare(a.inicio) || prioridadTipo(a.tipo) - prioridadTipo(b.tipo)
	);
	const anterior = candidatos[0];
	const rangoAnterior = rangoDePeriodo(anterior.tipo, anterior.inicio);
	const finAnterior = parsearFechaLocal(rangoAnterior.fin);
	const inicioObjetivo = parsearFechaLocal(inicio);

	let baseEfectivo = anterior.efectivo_inicial;
	let baseMp = anterior.mp_inicial;
	let desde = rangoAnterior.inicio;

	if (
		finAnterior < inicioObjetivo &&
		anterior.efectivo_real !== null &&
		anterior.mp_real !== null
	) {
		baseEfectivo = anterior.efectivo_real;
		baseMp = anterior.mp_real;
		desde = sumarPeriodo('dia', rangoAnterior.fin, 1);
	}

	const hasta = sumarPeriodo('dia', inicio, -1);
	const movimientos =
		desde <= hasta
			? totalesDelRango(desde, hasta)
			: {
					cantidadVentas: 0,
					ventasEfectivo: 0,
					ventasMp: 0,
					devolucionesEfectivo: 0,
					devolucionesMp: 0,
					egresosEfectivo: 0,
					egresosMp: 0,
					cantidadEgresos: 0,
					pagosFiadosEfectivo: 0,
					pagosFiadosMp: 0,
					mpAcreditado: 0,
					comisionesMp: 0
				};

	return {
		saldo: {
			tipo,
			inicio,
			efectivo_inicial:
				baseEfectivo +
				movimientos.ventasEfectivo -
				movimientos.devolucionesEfectivo -
				movimientos.egresosEfectivo +
				movimientos.pagosFiadosEfectivo,
			mp_inicial:
				baseMp +
				movimientos.mpAcreditado -
				movimientos.devolucionesMp -
				movimientos.egresosMp +
				movimientos.pagosFiadosMp,
			efectivo_real: null,
			mp_real: null,
			notas: null
		},
		automatico: true
	};
}

/** `resumen_finanzas(tipo, referencia)`: calculado vs real del período. */
export function mockResumenFinanzas(tipo: TipoPeriodo, referencia: string): ResumenFinanzas {
	const { inicio, fin } = rangoDePeriodo(tipo, referencia);
	const { saldo, automatico } = saldoParaPeriodo(tipo, inicio);
	const totales = totalesDelRango(inicio, fin);

	const efectivoCalculado =
		saldo.efectivo_inicial +
		totales.ventasEfectivo -
		totales.devolucionesEfectivo -
		totales.egresosEfectivo +
		totales.pagosFiadosEfectivo;
	const mpCalculado =
		saldo.mp_inicial +
		totales.mpAcreditado -
		totales.devolucionesMp -
		totales.egresosMp +
		totales.pagosFiadosMp;
	const totalCalculado = efectivoCalculado + mpCalculado;

	const totalReal =
		saldo.efectivo_real !== null && saldo.mp_real !== null
			? saldo.efectivo_real + saldo.mp_real
			: null;
	const diferenciaEfectivo =
		saldo.efectivo_real !== null ? saldo.efectivo_real - efectivoCalculado : null;
	const diferenciaMp = saldo.mp_real !== null ? saldo.mp_real - mpCalculado : null;
	const diferenciaTotal =
		diferenciaEfectivo !== null && diferenciaMp !== null
			? diferenciaEfectivo + diferenciaMp
			: null;

	return {
		tipo,
		inicio,
		fin,
		efectivo_inicial: saldo.efectivo_inicial,
		mp_inicial: saldo.mp_inicial,
		ventas_efectivo: totales.ventasEfectivo,
		ventas_mp: totales.ventasMp,
		devoluciones_efectivo: totales.devolucionesEfectivo,
		devoluciones_mp: totales.devolucionesMp,
		egresos_efectivo: totales.egresosEfectivo,
		egresos_mp: totales.egresosMp,
		pagos_fiados_efectivo: totales.pagosFiadosEfectivo,
		pagos_fiados_mp: totales.pagosFiadosMp,
		mp_acreditado: totales.mpAcreditado,
		comisiones_mp: totales.comisionesMp,
		efectivo_calculado: efectivoCalculado,
		mp_calculado: mpCalculado,
		total_calculado: totalCalculado,
		efectivo_real: saldo.efectivo_real,
		mp_real: saldo.mp_real,
		total_real: totalReal,
		diferencia_efectivo: diferenciaEfectivo,
		diferencia_mp: diferenciaMp,
		diferencia_total: diferenciaTotal,
		cantidad_ventas: totales.cantidadVentas,
		cantidad_egresos: totales.cantidadEgresos,
		notas: saldo.notas,
		inicial_automatico: automatico
	};
}

/** `guardar_saldo_periodo(saldo)`: valida, normaliza el inicio y hace upsert. */
export function mockGuardarSaldoPeriodo(saldo: SaldoPeriodo): SaldoPeriodo {
	if (saldo.efectivo_inicial < 0 || saldo.mp_inicial < 0) {
		throw new Error('El saldo inicial no puede ser negativo');
	}
	if ((saldo.efectivo_real ?? 0) < 0 || (saldo.mp_real ?? 0) < 0) {
		throw new Error('El saldo real no puede ser negativo');
	}
	const { inicio } = rangoDePeriodo(saldo.tipo, saldo.inicio);
	const normalizado: SaldoPeriodo = {
		...saldo,
		inicio,
		notas: saldo.notas?.trim() || null
	};
	const indice = tiendaMock.saldos.findIndex(
		(s) => s.tipo === normalizado.tipo && s.inicio === normalizado.inicio
	);
	if (indice === -1) tiendaMock.saldos = [...tiendaMock.saldos, normalizado];
	else tiendaMock.saldos[indice] = normalizado;
	return { ...normalizado };
}

/** `listar_egresos_periodo(tipo, referencia)`: más recientes primero. */
export function mockListarEgresosPeriodo(tipo: TipoPeriodo, referencia: string): Egreso[] {
	const { inicio, fin } = rangoDePeriodo(tipo, referencia);
	return tiendaMock.egresos
		.filter((e) => e.fecha >= inicio && e.fecha <= fin)
		.sort((a, b) => b.fecha.localeCompare(a.fecha) || b.id - a.id);
}

/**
 * `buscar_egreso_similar(monto, fecha, detalle)`: egreso parecido por monto
 * (±3 días) o por detalle (±7 días). Devuelve el más cercano.
 */
export function mockBuscarEgresoSimilar(
	monto: number,
	fecha: string,
	detalle = ''
): Egreso | null {
	const error = validarFecha(fecha);
	if (error) throw new Error(error);
	const objetivo = parsearFechaLocal(fecha.trim());
	const detalleNormalizado = detalle.trim().toLocaleLowerCase();
	const candidatos = tiendaMock.egresos
		.map((egreso) => {
			const dia = parsearFechaLocal(egreso.fecha);
			const distancia = Math.abs(dia.getTime() - objetivo.getTime()) / 86_400_000;
			const detalleExistente = egreso.detalle.trim().toLocaleLowerCase();
			const mismoMonto =
				Math.abs(egreso.monto - monto) <= Math.max(100, Math.round(monto * 0.1)) &&
				distancia <= 3;
			const mismoDetalle =
				detalleNormalizado !== '' &&
				detalleExistente !== '' &&
				(detalleExistente.includes(detalleNormalizado) ||
					detalleNormalizado.includes(detalleExistente)) &&
				distancia <= 7;
			return { egreso, distancia, coincide: mismoMonto || mismoDetalle };
		})
		.filter((c) => c.coincide)
		.sort((a, b) => a.distancia - b.distancia || b.egreso.id - a.egreso.id);
	return candidatos[0]?.egreso ?? null;
}

/** `crear_egreso(nuevo, permitir_duplicado)`: valida y avisa duplicados. */
export function mockCrearEgreso(nuevo: NuevoEgreso, permitirDuplicado = false): Egreso {
	if (nuevo.monto <= 0) throw new Error('El monto del egreso debe ser mayor a cero');
	if (!nuevo.detalle.trim()) throw new Error('El detalle del egreso no puede estar vacío');
	const error = validarFecha(nuevo.fecha);
	if (error) throw new Error(error);
	const fecha = nuevo.fecha.trim();

	const identico = tiendaMock.egresos.some(
		(e) =>
			e.monto === nuevo.monto &&
			e.fecha === fecha &&
			e.detalle.trim() === nuevo.detalle.trim() &&
			e.medio === nuevo.medio
	);
	if (identico) {
		throw new Error(
			`Ya existe un egreso idéntico registrado (${nuevo.detalle.trim()} del ${fecha} por ${formatearPesos(
				nuevo.monto
			)}). No se agregó para evitar duplicados.`
		);
	}

	if (!permitirDuplicado) {
		const similar = mockBuscarEgresoSimilar(nuevo.monto, fecha, nuevo.detalle);
		if (similar) {
			throw new Error(
				`Posible duplicado: ya existe un egreso similar (${similar.detalle} del ${similar.fecha} por ${formatearPesos(
					similar.monto
				)}). Si es un gasto distinto, confirmá el duplicado.`
			);
		}
	}

	const egreso: Egreso = {
		id: tiendaMock.proximoIdEgreso++,
		fecha,
		monto: nuevo.monto,
		detalle: nuevo.detalle.trim(),
		categoria: nuevo.categoria,
		medio: nuevo.medio,
		movimiento_stock_id: null,
		creado_en: horaLocalIso()
	};
	tiendaMock.egresos = [...tiendaMock.egresos, egreso];
	return egreso;
}

/** `eliminar_egreso(id)`: bloquea los automáticos y borra los manuales. */
export function mockEliminarEgreso(id: number): void {
	const egreso = tiendaMock.egresos.find((e) => e.id === id);
	if (!egreso) throw new Error('El egreso no existe');
	if (egreso.movimiento_stock_id !== null) {
		throw new Error(
			'Este egreso se generó al reponer stock y no se puede eliminar desde Finanzas. Revertí la reposición desde Inventario → Reposiciones recientes.'
		);
	}
	tiendaMock.egresos = tiendaMock.egresos.filter((e) => e.id !== id);
}

/** `reponer_stock(datos)`: suma stock, actualiza costo y crea el egreso vinculado. */
export function mockReponerStock(datos: ReposicionStock): ResultadoReposicion {
	if (datos.cantidad <= 0) throw new Error('La cantidad a reponer debe ser mayor a cero');
	if (datos.costo_unitario < 0) throw new Error('El costo unitario no puede ser negativo');
	if (!datos.detalle.trim())
		throw new Error('Indicá un detalle o proveedor para la reposición');
	if (datos.costo_unitario === 0 && !datos.confirmar_sin_costo) {
		throw new Error('Reposición sin costo: no se generará egreso. Confirmá para continuar.');
	}
	const error = validarFecha(datos.fecha);
	if (error) throw new Error(error);

	const producto = tiendaMock.productos.find((p) => p.id === datos.producto_id && p.activo);
	if (!producto) throw new Error(`Producto ${datos.producto_id} no existe o está inactivo`);

	producto.stock += datos.cantidad;
	if (datos.costo_unitario > 0) producto.precio_costo = datos.costo_unitario;

	const movimiento_stock_id = tiendaMock.proximoIdMovimiento++;
	const monto = datos.cantidad * datos.costo_unitario;
	let egreso: Egreso | null = null;

	if (monto > 0) {
		egreso = {
			id: tiendaMock.proximoIdEgreso++,
			fecha: datos.fecha.trim(),
			monto,
			detalle: datos.detalle.trim(),
			categoria: 'proveedor',
			medio: datos.medio,
			movimiento_stock_id,
			creado_en: horaLocalIso()
		};
		tiendaMock.egresos = [...tiendaMock.egresos, egreso];
	}

	const reposicion: Reposicion = {
		movimiento_stock_id,
		producto_id: datos.producto_id,
		producto_nombre: producto.nombre,
		cantidad: datos.cantidad,
		costo_unitario: datos.costo_unitario,
		detalle: datos.detalle.trim(),
		fecha: datos.fecha.trim(),
		medio: datos.medio,
		operador: datos.operador?.trim() || null,
		egreso_id: egreso?.id ?? null,
		creado_en: horaLocalIso()
	};
	tiendaMock.reposiciones = [...tiendaMock.reposiciones, reposicion];

	return { movimiento_stock_id, stock_nuevo: producto.stock, egreso };
}

export function mockListarReposiciones(limite = 50): Reposicion[] {
	const tope = Number.isInteger(limite) && limite > 0 ? Math.min(limite, 500) : 50;
	return tiendaMock.reposiciones.slice(-tope).reverse();
}

export function mockRevertirReposicion(
	movimiento_stock_id: number
): ResultadoReversionReposicion {
	const indice = tiendaMock.reposiciones.findIndex(
		(r) => r.movimiento_stock_id === movimiento_stock_id
	);
	if (indice < 0) throw new Error('La reposición no existe');
	const reposicion = tiendaMock.reposiciones[indice];
	const producto = tiendaMock.productos.find((p) => p.id === reposicion.producto_id);
	if (!producto) throw new Error('La reposición no existe');
	if (producto.stock < reposicion.cantidad) {
		throw new Error(
			`No se puede revertir: el stock actual (${producto.stock}) es menor a las ${reposicion.cantidad} unidades repuestas`
		);
	}

	producto.stock -= reposicion.cantidad;
	tiendaMock.egresos = tiendaMock.egresos.filter((e) => e.id !== reposicion.egreso_id);
	tiendaMock.reposiciones = tiendaMock.reposiciones.filter((_, i) => i !== indice);
	return {
		movimiento_stock_id: movimiento_stock_id,
		stock_nuevo: producto.stock,
		egreso_eliminado: reposicion.egreso_id !== null
	};
}

// ── Personas y fiados (espejo de application/fiados_service.rs) ──────────

/** `listar_personas()`: catálogo ordenado alfabéticamente. */
export function mockListarPersonas(): Persona[] {
	return ordenarPersonas(tiendaMock.personas);
}

/** `crear_persona(nombre)`: reutiliza la persona si el nombre normalizado coincide. */
export function mockCrearPersona(nombre: string): Persona {
	const limpio = limpiarNombrePersona(nombre);
	if (!limpio) throw new Error('Indicá el nombre de la persona');
	const normalizado = normalizarNombrePersona(limpio);
	const existente = tiendaMock.personas.find(
		(p) => normalizarNombrePersona(p.nombre) === normalizado
	);
	if (existente) return { ...existente };
	const persona: Persona = { id: tiendaMock.proximoIdPersona++, nombre: limpio };
	tiendaMock.personas = [...tiendaMock.personas, persona];
	return { ...persona };
}

/** `renombrar_persona(id, nombre)`: rechaza nombres equivalentes a otra persona. */
export function mockRenombrarPersona(id: number, nombre: string): Persona {
	if (id <= 0) throw new Error('La persona no existe');
	const limpio = limpiarNombrePersona(nombre);
	if (!limpio) throw new Error('Indicá el nombre de la persona');
	const actual = tiendaMock.personas.find((p) => p.id === id);
	if (!actual) throw new Error('La persona no existe');
	const normalizado = normalizarNombrePersona(limpio);
	const otra = tiendaMock.personas.find(
		(p) => p.id !== id && normalizarNombrePersona(p.nombre) === normalizado
	);
	if (otra) throw new Error('Ya existe una persona con ese nombre');
	actual.nombre = limpio;
	for (const fiado of tiendaMock.fiados) {
		if (fiado.persona_id === id) fiado.persona = limpio;
	}
	return { ...actual };
}

/** `unificar_personas(principal_id, duplicada_id)`: mueve fiados y elimina la duplicada. */
export function mockUnificarPersonas(principalId: number, duplicadaId: number): Persona {
	if (principalId <= 0 || duplicadaId <= 0) throw new Error('Persona inválida');
	if (principalId === duplicadaId) {
		throw new Error('No se puede unificar una persona consigo misma');
	}
	const principal = tiendaMock.personas.find((p) => p.id === principalId);
	if (!principal) throw new Error('La persona principal no existe');
	const duplicada = tiendaMock.personas.find((p) => p.id === duplicadaId);
	if (!duplicada) throw new Error('La persona a unificar no existe');
	for (const fiado of tiendaMock.fiados) {
		if (fiado.persona_id === duplicadaId) {
			fiado.persona_id = principalId;
			fiado.persona = principal.nombre;
		}
	}
	tiendaMock.personas = tiendaMock.personas.filter((p) => p.id !== duplicadaId);
	return { ...principal };
}

function pagosDeFiado(fiadoId: number): PagoFiado[] {
	return tiendaMock.pagosFiados
		.filter((p) => p.fiado_id === fiadoId)
		.sort((a, b) => a.fecha.localeCompare(b.fecha) || a.id - b.id);
}

/** Recalcula pagado y saldo desde los pagos (fuente de verdad). */
function fiadoConPagos(fiado: Fiado): FiadoConPagos {
	const pagos = pagosDeFiado(fiado.id);
	const pagado = pagos.reduce((acc, p) => acc + p.monto, 0);
	return {
		fiado: { ...fiado, pagado, saldo: fiado.importe - pagado },
		pagos
	};
}

/**
 * `listar_fiados()`: agrupa por identidad de persona (`persona_id`), ordena
 * los grupos por nombre normalizado y cada detalle por fecha descendente.
 */
export function mockListarFiados(): PersonaFiados[] {
	const nombreDe = (fiado: Fiado): string =>
		tiendaMock.personas.find((p) => p.id === fiado.persona_id)?.nombre ?? fiado.persona;
	const ordenados = [...tiendaMock.fiados].sort((a, b) => {
		const porPersona = normalizarNombrePersona(nombreDe(a)).localeCompare(
			normalizarNombrePersona(nombreDe(b)),
			'es'
		);
		return porPersona || a.persona_id - b.persona_id || a.id - b.id;
	});

	const grupos: PersonaFiados[] = [];
	for (const fiado of ordenados) {
		const item = fiadoConPagos(fiado);
		const persona = nombreDe(fiado);
		let grupo = grupos[grupos.length - 1];
		if (!grupo || grupo.persona_id !== fiado.persona_id) {
			grupo = {
				persona_id: fiado.persona_id,
				persona,
				total: 0,
				pagado: 0,
				saldo: 0,
				cantidad: 0,
				fiados: []
			};
			grupos.push(grupo);
		}
		grupo.total += item.fiado.importe;
		grupo.pagado += item.fiado.pagado;
		grupo.saldo += item.fiado.saldo;
		grupo.cantidad += 1;
		grupo.fiados.push({ ...item, fiado: { ...item.fiado, persona } });
	}

	for (const grupo of grupos) {
		grupo.fiados.sort(
			(a, b) => b.fiado.fecha.localeCompare(a.fiado.fecha) || b.fiado.id - a.fiado.id
		);
	}
	return grupos;
}

interface FiadoPreparado {
	persona_id: number;
	persona: string;
	producto: Producto;
	cantidad: number;
	fecha: string;
}

/** Valida y resuelve la persona y el producto de un fiado nuevo (sin mutar la tienda). */
function prepararFiado(nuevo: NuevoFiado): FiadoPreparado {
	if (nuevo.persona_id <= 0) throw new Error('Elegí una persona');
	if (nuevo.producto_id <= 0) throw new Error('Elegí un producto del inventario');
	if (nuevo.cantidad <= 0) throw new Error('La cantidad del fiado debe ser mayor a cero');
	if (nuevo.importe <= 0) throw new Error('El importe del fiado debe ser mayor a cero');
	const error = validarFecha(nuevo.fecha);
	if (error) throw new Error(error);

	const persona = tiendaMock.personas.find((p) => p.id === nuevo.persona_id);
	if (!persona) throw new Error('La persona no existe');
	const producto = tiendaMock.productos.find(
		(p) => p.id === nuevo.producto_id && p.activo
	);
	if (!producto)
		throw new Error(`Producto ${nuevo.producto_id} no existe o está inactivo`);
	return {
		persona_id: persona.id,
		persona: persona.nombre,
		producto,
		cantidad: nuevo.cantidad,
		fecha: nuevo.fecha.trim()
	};
}

/** Verifica stock suficiente de todo el lote antes de mutar nada. */
function validarStockFiados(items: FiadoPreparado[]): void {
	const restante = new Map<number, number>();
	for (const item of items) {
		const disponible = restante.get(item.producto.id) ?? item.producto.stock;
		if (item.cantidad > disponible) {
			throw new Error(
				`Stock insuficiente para ${item.producto.nombre} (disponible: ${disponible}, pedido: ${item.cantidad})`
			);
		}
		restante.set(item.producto.id, disponible - item.cantidad);
	}
}

function guardarFiado(nuevo: NuevoFiado, preparado: FiadoPreparado): Fiado {
	preparado.producto.stock -= nuevo.cantidad;
	const fiado: Fiado = {
		id: tiendaMock.proximoIdFiado++,
		persona_id: preparado.persona_id,
		persona: preparado.persona,
		producto_id: preparado.producto.id,
		producto_nombre: preparado.producto.nombre,
		cantidad: nuevo.cantidad,
		importe: nuevo.importe,
		fecha: preparado.fecha,
		pagado: 0,
		saldo: nuevo.importe,
		creado_en: horaLocalIso()
	};
	tiendaMock.fiados = [...tiendaMock.fiados, fiado];
	return fiado;
}

/** `crear_fiado(nuevo)`: valida, descuenta stock y vincula el fiado a un producto activo. */
export function mockCrearFiado(nuevo: NuevoFiado): Fiado {
	const preparado = prepararFiado(nuevo);
	if (mockCajaEstaCerrada(preparado.fecha)) throw new Error(MENSAJE_CAJA_CERRADA_FIADO);
	validarStockFiados([preparado]);
	return guardarFiado(nuevo, preparado);
}

/** `crear_fiados(nuevos)`: alta en bloque atómica de los fiados del carrito. */
export function mockCrearFiados(nuevos: NuevoFiado[]): Fiado[] {
	if (nuevos.length === 0) throw new Error('Agregá al menos un producto al carrito');
	const preparados = nuevos.map((nuevo) => prepararFiado(nuevo));
	for (const preparado of preparados) {
		if (mockCajaEstaCerrada(preparado.fecha)) throw new Error(MENSAJE_CAJA_CERRADA_FIADO);
	}
	validarStockFiados(preparados);
	return preparados.map((preparado, indice) => guardarFiado(nuevos[indice], preparado));
}

/** `registrar_pago_fiado(pago)`: valida el saldo y guarda el pago parcial. */
export function mockRegistrarPagoFiado(pago: NuevoPagoFiado): FiadoConPagos {
	if (pago.fiado_id <= 0) throw new Error('El fiado indicado no es válido');
	if (pago.monto <= 0) throw new Error('El monto del pago debe ser mayor a cero');
	if (pago.medio !== 'efectivo' && pago.medio !== 'mercado_pago') {
		throw new Error('El medio de pago del fiado debe ser efectivo o mercado_pago');
	}
	const error = validarFecha(pago.fecha);
	if (error) throw new Error(error);
	if (mockCajaEstaCerrada(pago.fecha.trim())) throw new Error(MENSAJE_CAJA_CERRADA_FIADO);

	const fiado = tiendaMock.fiados.find((f) => f.id === pago.fiado_id);
	if (!fiado) throw new Error('El fiado no existe');
	const actual = fiadoConPagos(fiado).fiado;
	if (actual.saldo <= 0) throw new Error('El fiado ya está pago');
	if (pago.monto > actual.saldo) {
		throw new Error(
			`El pago (${formatearPesos(pago.monto)}) supera el saldo pendiente (${formatearPesos(
				actual.saldo
			)})`
		);
	}

	const nuevoPago: PagoFiado = {
		id: tiendaMock.proximoIdPagoFiado++,
		fiado_id: pago.fiado_id,
		monto: pago.monto,
		fecha: pago.fecha.trim(),
		medio: pago.medio,
		creado_en: horaLocalIso()
	};
	tiendaMock.pagosFiados = [...tiendaMock.pagosFiados, nuevoPago];

	const actualizado = fiadoConPagos(fiado);
	fiado.pagado = actualizado.fiado.pagado;
	fiado.saldo = actualizado.fiado.saldo;
	return actualizado;
}

/** `eliminar_fiado(id)`: borra el fiado y sus pagos, y repone el stock descontado. */
export function mockEliminarFiado(id: number): void {
	const fiado = tiendaMock.fiados.find((f) => f.id === id);
	if (!fiado) {
		throw new Error('El fiado no existe');
	}
	if (mockCajaEstaCerrada(fiado.fecha)) throw new Error(MENSAJE_CAJA_CERRADA_FIADO);
	const producto = tiendaMock.productos.find((p) => p.id === fiado.producto_id);
	if (producto) producto.stock += fiado.cantidad;
	tiendaMock.fiados = tiendaMock.fiados.filter((f) => f.id !== id);
	tiendaMock.pagosFiados = tiendaMock.pagosFiados.filter((p) => p.fiado_id !== id);
}

/** `obtener_rutas()`: rutas de demostración cuando no hay runtime Tauri. */
export function mockObtenerRutas(): RutasApp {
	return {
		data_dir: 'mock://datos-pruebas',
		backup_dir: configuracionMock.backup_dir,
		log_dir: 'mock://KiosquitodoApp/logs',
		db_path: 'mock://datos-pruebas/kiosco.db'
	};
}

/** `crear_backup_manual()`: ruta simulada con sello de fecha/hora local. */
export function mockCrearBackupManual(): string {
	const sello = horaLocalIso().replace(/[-:T]/g, '');
	return `${configuracionMock.backup_dir}/kiosco_${sello}.db`;
}

/** Despacha un command Tauri simulado por su nombre. */
export function ejecutarMock<T>(comando: string, args: Record<string, unknown> = {}): Promise<T> {
	switch (comando) {
		case 'buscar_producto_por_barcode':
			return Promise.resolve(mockBuscarProductoPorBarcode(args.barcode as string) as T);
		case 'listar_productos':
			return Promise.resolve(
				mockListarProductos(
					args.filtro as string,
					(args.categoria_id as number | null | undefined) ?? null,
					args.limite as number,
					args.offset as number
				) as T
			);
		case 'crear_producto':
			return Promise.resolve(mockCrearProducto(args.nuevo as NuevoProducto) as T);
		case 'actualizar_producto':
			mockActualizarProducto(args.producto as Producto);
			return Promise.resolve(undefined as T);
		case 'eliminar_producto':
			mockEliminarProducto(args.id as number);
			return Promise.resolve(undefined as T);
		case 'ajustar_stock':
			mockAjustarStock(
				args.id as number,
				args.stock_nuevo as number,
				args.motivo as string,
				(args.operador as string | null | undefined) ?? null
			);
			return Promise.resolve(undefined as T);
		case 'listar_categorias':
			return Promise.resolve(mockListarCategorias() as T);
		case 'crear_categoria':
			return Promise.resolve(mockCrearCategoria(args.nueva as CategoriaNueva) as T);
		case 'registrar_venta':
			return Promise.resolve(mockRegistrarVenta(args.nueva as NuevaVenta) as T);
		case 'resumen_diario':
			return Promise.resolve(mockResumenDiario(args.fecha as string) as T);
		case 'cerrar_caja':
			return Promise.resolve(mockCerrarCaja(args.fecha as string) as T);
		case 'caja_esta_cerrada':
			return Promise.resolve(mockCajaEstaCerrada(args.fecha as string) as T);
		case 'reabrir_caja':
			mockReabrirCaja(args.fecha as string);
			return Promise.resolve(undefined as T);
		case 'listar_cierres':
			return Promise.resolve(mockListarCierres() as T);
		case 'exportar_cierres_csv':
			return Promise.resolve(
				mockExportarCierresCsv(args.desde as string, args.hasta as string) as T
			);
		case 'obtener_venta':
			return Promise.resolve(mockObtenerVenta(args.id as number) as T);
		case 'listar_ventas_dia':
			return Promise.resolve(mockListarVentasDia(args.fecha as string) as T);
		case 'listar_ventas_rango':
			return Promise.resolve(
				mockListarVentasRango(args.desde as string, args.hasta as string) as T
			);
		case 'listar_pagos_mp':
			return Promise.resolve(mockListarPagosMp(args.desde as string, args.hasta as string) as T);
		case 'registrar_devolucion':
			mockRegistrarDevolucion(
				args.venta_id as number,
				args.items as ItemVenta[],
				(args.motivo as string | null | undefined) ?? null
			);
			return Promise.resolve(undefined as T);
		case 'listar_devoluciones':
			return Promise.resolve(mockListarDevoluciones() as T);
		case 'obtener_rutas':
			return Promise.resolve(mockObtenerRutas() as T);
		case 'crear_backup_manual':
			return Promise.resolve(mockCrearBackupManual() as T);
		case 'verificar_backup_diario':
			return Promise.resolve(mockVerificarBackupDiario() as T);
		case 'obtener_configuracion':
			return Promise.resolve(mockObtenerConfiguracion() as T);
		case 'guardar_configuracion':
			return Promise.resolve(
				mockGuardarConfiguracion(args.configuracion as ConfiguracionApp) as T
			);
		case 'pin_configurado':
			return Promise.resolve(mockPinConfigurado() as T);
		case 'establecer_pin':
			return Promise.resolve(mockEstablecerPin(args.pin as string) as T);
		case 'verificar_pin':
			return Promise.resolve(mockVerificarPin(args.pin as string) as T);
		case 'eliminar_pin':
			mockEliminarPin();
			return Promise.resolve(undefined as T);
		case 'token_mp_configurado':
			return Promise.resolve(mockTokenMpConfigurado() as T);
		case 'guardar_token_mp':
			return Promise.resolve(mockGuardarTokenMp(args.token as string) as T);
		case 'eliminar_token_mp':
			mockEliminarTokenMp();
			return Promise.resolve(undefined as T);
		case 'seleccionar_carpeta_backups':
			return Promise.resolve(mockSeleccionarCarpetaBackups() as T);
		case 'abrir_carpeta_backups':
			mockAbrirCarpetaBackups();
			return Promise.resolve(undefined as T);
		case 'estado_actualizacion':
			return Promise.resolve(mockEstadoActualizacion() as T);
		case 'buscar_actualizacion':
			return Promise.resolve(mockBuscarActualizacion() as T);
		case 'instalar_actualizacion':
			return Promise.resolve(mockInstalarActualizacion() as T);
		case 'resumen_finanzas':
			return Promise.resolve(
				mockResumenFinanzas(args.tipo as TipoPeriodo, args.referencia as string) as T
			);
		case 'guardar_saldo_periodo':
			return Promise.resolve(mockGuardarSaldoPeriodo(args.saldo as SaldoPeriodo) as T);
		case 'listar_egresos_periodo':
			return Promise.resolve(
				mockListarEgresosPeriodo(args.tipo as TipoPeriodo, args.referencia as string) as T
			);
		case 'crear_egreso':
			return Promise.resolve(
				mockCrearEgreso(
					args.nuevo as NuevoEgreso,
					(args.permitir_duplicado as boolean | undefined) ?? false
				) as T
			);
		case 'eliminar_egreso':
			mockEliminarEgreso(args.id as number);
			return Promise.resolve(undefined as T);
		case 'buscar_egreso_similar':
			return Promise.resolve(
				mockBuscarEgresoSimilar(
					args.monto as number,
					args.fecha as string,
					(args.detalle as string | undefined) ?? ''
				) as T
			);
		case 'reponer_stock':
			return Promise.resolve(mockReponerStock(args.datos as ReposicionStock) as T);
		case 'listar_reposiciones':
			return Promise.resolve(mockListarReposiciones(args.limite as number | undefined) as T);
		case 'revertir_reposicion':
			return Promise.resolve(
				mockRevertirReposicion(args.movimiento_stock_id as number) as T
			);
		case 'listar_personas':
			return Promise.resolve(mockListarPersonas() as T);
		case 'crear_persona':
			return Promise.resolve(mockCrearPersona(args.nombre as string) as T);
		case 'renombrar_persona':
			return Promise.resolve(
				mockRenombrarPersona(args.id as number, args.nombre as string) as T
			);
		case 'unificar_personas':
			return Promise.resolve(
				mockUnificarPersonas(
					args.principal_id as number,
					args.duplicada_id as number
				) as T
			);
		case 'listar_fiados':
			return Promise.resolve(mockListarFiados() as T);
		case 'crear_fiado':
			return Promise.resolve(mockCrearFiado(args.nuevo as NuevoFiado) as T);
		case 'crear_fiados':
			return Promise.resolve(mockCrearFiados(args.nuevos as NuevoFiado[]) as T);
		case 'registrar_pago_fiado':
			return Promise.resolve(
				mockRegistrarPagoFiado(args.pago as NuevoPagoFiado) as T
			);
		case 'eliminar_fiado':
			mockEliminarFiado(args.id as number);
			return Promise.resolve(undefined as T);
		default:
			return Promise.reject(new Error(`Comando sin implementación en el mock: ${comando}`));
	}
}