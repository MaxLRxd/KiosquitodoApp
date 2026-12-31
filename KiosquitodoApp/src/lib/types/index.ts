/**
 * Tipos compartidos con el backend Rust.
 * IMPORTANTE: los montos viajan SIEMPRE en centavos (i64) y los campos
 * usan snake_case (serde de Rust). La conversión a decimales ocurre solo
 * en la capa de presentación (lib/utils/moneda.ts).
 */

export const MENSAJE_TOKEN_MP_INVALIDO =
	'Token de Mercado Pago inválido o revocado. Reemplazalo para reanudar la sincronización.';

export interface Producto {
	id: number;
	nombre: string;
	/** Primer código de barras (dato derivado de `barcodes`, compatibilidad). */
	barcode: string | null;
	/** Todos los códigos de barras del producto; puede estar vacío. */
	barcodes: string[];
	precio_venta: number; // centavos
	precio_costo: number | null; // centavos
	stock: number;
	stock_minimo: number;
	activo: boolean;
	categoria_id: number | null;
}

export interface Categoria {
	id: number;
	nombre: string;
	color: string | null;
}

export interface CategoriaNueva {
	nombre: string;
	color?: string | null;
}

/** Comando de alta de producto (espejo de `NuevoProducto` en Rust). */
export interface NuevoProducto {
	nombre: string;
	barcodes: string[];
	precio_venta: number; // centavos
	precio_costo: number | null; // centavos
	stock_inicial: number;
	stock_minimo: number;
	categoria_id: number | null;
}

export interface ItemVenta {
	producto_id: number;
	cantidad: number;
	precio_unitario: number; // centavos
}

export type MedioPago = 'efectivo' | 'mercado_pago' | 'mixto';

export interface Venta {
	id: number;
	items: ItemVenta[];
	total: number; // centavos
	medio_pago: MedioPago;
	monto_efectivo: number; // centavos
	monto_mp: number; // centavos
	descripcion_mp: string | null;
	hora: string;
}

/** Resumen diario del cierre de caja (espejo de `ResumenCierre` en Rust). */
export interface ResumenCierre {
	/** Efectivo de ventas menos devoluciones (sin fiados). */
	total_efectivo: number; // centavos
	/** MP de ventas menos devoluciones (sin fiados). */
	total_mp: number; // centavos
	/** Efectivo + MP + fiados dados de alta en el día. */
	total_ventas: number; // centavos
	/** Ventas + fiados dados de alta en el día. */
	cantidad_ventas: number;
	margen_bruto: number; // centavos
	/** Σ pagos MP acreditados − ventas MP + reintegros MP − pagos de fiados MP. */
	delta_mp: number;
}

/** Cierre persista (espejo de `CierrePersistido` en Rust). */
export interface CierrePersistido {
	id: number;
	fecha: string; // YYYY-MM-DD
	resumen: ResumenCierre;
}

/** Registro de devolución (espejo de la tabla `devoluciones` + `devolucion_items`). */
export interface DevolucionRegistrada {
	id: number;
	venta_id: number;
	fecha: string; // fecha/hora local
	medio_reintegro: string; // 'efectivo' | 'mercado_pago' | 'nota_credito'
	motivo: string | null;
	items: ItemVenta[];
}

/** Rutas resueltas por el backend (espejo de `RutasApp` en Rust). */
export interface RutasApp {
	data_dir: string;
	backup_dir: string;
	log_dir: string;
	db_path: string;
}

/** Preferencias persistidas (espejo de `ConfiguracionApp` en Rust). */
export interface ConfiguracionApp {
	sync_intervalo_minutos: number;
	inactividad_minutos: number; // 0 = desactivado
	sonidos_activos: boolean;
	backup_dir: string;
	/** Manifiesto `latest.json`; vacío = auto-update deshabilitado. */
	actualizaciones_url: string;
	/** Verificar actualizaciones al iniciar la app. */
	actualizaciones_auto: boolean;
}

/** Estado del auto-update que muestra Configuración. */
export interface EstadoActualizacion {
	version_actual: string;
	endpoint: string;
	endpoint_configurado: boolean;
	auto_verificar: boolean;
}

/** Versión disponible en el servidor de actualizaciones. */
export interface InfoActualizacion {
	version_actual: string;
	version_nueva: string;
	notas: string | null;
	fecha: string | null;
}

/** Progreso de descarga emitido por el backend. */
export interface ProgresoActualizacion {
	descargado: number;
	total: number | null;
	porcentaje: number | null;
}

export interface MpPago {
	id: number;
	mp_id: string;
	/** Estado en Mercado Pago (`approved`, `refunded`, `charged_back`, ...). */
	estado?: string;
	fecha_aprobacion: string | null;
	monto: number; // centavos (bruto)
	/** Lo que acredita MP después de comisiones; null si aún no se concilió. */
	monto_neto?: number | null;
	descripcion: string | null;
	venta_id: number | null;
	conciliado?: boolean;
}

/** Comando de entrada para registrar una venta (espejo de `NuevaVenta` en Rust). */
export interface NuevaVenta {
	items: ItemVenta[];
	medio_pago: MedioPago;
	monto_efectivo: number; // centavos
	monto_mp: number; // centavos
	descripcion_mp?: string | null;
}

// ── Finanzas de caja ──────────────────────────────────────────────────────

export type TipoPeriodo = 'dia' | 'semana' | 'mes' | 'trimestre' | 'cuatrimestre';
export type CategoriaEgreso = 'proveedor' | 'servicios' | 'retiro' | 'otros';
export type MedioEgreso = 'efectivo' | 'mercado_pago';

/** Egreso persistido (espejo de `Egreso` en Rust). */
export interface Egreso {
	id: number;
	fecha: string; // YYYY-MM-DD
	monto: number; // centavos
	detalle: string;
	categoria: CategoriaEgreso;
	medio: MedioEgreso;
	/** Con valor = egreso automático generado al reponer stock. */
	movimiento_stock_id: number | null;
	creado_en: string;
}

export interface NuevoEgreso {
	fecha: string;
	monto: number;
	detalle: string;
	categoria: CategoriaEgreso;
	medio: MedioEgreso;
}

/** Saldo inicial y real de un período (espejo de `SaldoPeriodo` en Rust). */
export interface SaldoPeriodo {
	tipo: TipoPeriodo;
	inicio: string; // primer día del período
	efectivo_inicial: number;
	mp_inicial: number;
	efectivo_real: number | null;
	mp_real: number | null;
	notas: string | null;
}

/** Resumen calculado vs real (espejo de `ResumenFinanzas` en Rust). */
export interface ResumenFinanzas {
	tipo: TipoPeriodo;
	inicio: string;
	fin: string;
	efectivo_inicial: number;
	mp_inicial: number;
	ventas_efectivo: number;
	ventas_mp: number;
	devoluciones_efectivo: number;
	devoluciones_mp: number;
	egresos_efectivo: number;
	egresos_mp: number;
	/** Pagos de fiados cobrados en efectivo dentro del período. */
	pagos_fiados_efectivo: number;
	/** Pagos de fiados cobrados por Mercado Pago dentro del período. */
	pagos_fiados_mp: number;
	mp_acreditado: number;
	comisiones_mp: number;
	efectivo_calculado: number;
	mp_calculado: number;
	total_calculado: number;
	efectivo_real: number | null;
	mp_real: number | null;
	total_real: number | null;
	diferencia_efectivo: number | null;
	diferencia_mp: number | null;
	diferencia_total: number | null;
	cantidad_ventas: number;
	cantidad_egresos: number;
	notas: string | null;
	/** El inicial se calculó desde el último saldo registrado. */
	inicial_automatico: boolean;
}

/** Reposición de stock con egreso automático (espejo de `ReposicionStock`). */
export interface ReposicionStock {
	producto_id: number;
	cantidad: number;
	costo_unitario: number; // centavos; 0 = sin egreso
	detalle: string;
	fecha: string;
	medio: MedioEgreso;
	operador: string | null;
	/** Confirma que una reposición con costo 0 no genera egreso. */
	confirmar_sin_costo?: boolean;
}

export interface ResultadoReposicion {
	movimiento_stock_id: number;
	stock_nuevo: number;
	egreso: Egreso | null;
}

export interface Reposicion {
	movimiento_stock_id: number;
	producto_id: number;
	producto_nombre: string;
	cantidad: number;
	costo_unitario: number;
	detalle: string;
	fecha: string;
	medio: MedioEgreso;
	operador: string | null;
	egreso_id: number | null;
	creado_en: string;
}

export interface ResultadoReversionReposicion {
	movimiento_stock_id: number;
	stock_nuevo: number;
	egreso_eliminado: boolean;
}

// ── Fiados ────────────────────────────────────────────────────────────────

/** Persona del catálogo de fiados (espejo de `Persona` en Rust). */
export interface Persona {
	id: number;
	nombre: string;
}

/** Fiado persistido con sus totales (espejo de `Fiado` en Rust). */
export interface Fiado {
	id: number;
	persona_id: number;
	persona: string;
	producto_id: number;
	producto_nombre: string;
	cantidad: number;
	importe: number; // centavos (total, editable)
	fecha: string; // YYYY-MM-DD
	pagado: number; // centavos
	saldo: number; // centavos
	creado_en: string;
}

export interface NuevoFiado {
	persona_id: number;
	producto_id: number;
	cantidad: number;
	importe: number; // centavos
	fecha: string;
}

export type MedioPagoFiado = 'efectivo' | 'mercado_pago';

/** Pago total o parcial aplicado a un fiado. */
export interface PagoFiado {
	id: number;
	fiado_id: number;
	monto: number; // centavos
	fecha: string;
	medio: MedioPagoFiado;
	creado_en: string;
}

export interface NuevoPagoFiado {
	fiado_id: number;
	monto: number;
	fecha: string;
	medio: MedioPagoFiado;
}

export interface FiadoConPagos {
	fiado: Fiado;
	pagos: PagoFiado[];
}

/** Grupo de fiados de una misma persona (vista previa del listado). */
export interface PersonaFiados {
	persona_id: number;
	persona: string;
	total: number;
	pagado: number;
	saldo: number;
	cantidad: number;
	fiados: FiadoConPagos[];
}
