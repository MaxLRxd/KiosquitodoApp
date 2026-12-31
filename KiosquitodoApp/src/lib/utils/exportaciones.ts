import type { AlineacionColumna } from '$lib/utils/pdf';
import { formatearPesos } from '$lib/utils/moneda';
import type { Categoria, MpPago, Producto, Venta } from '$lib/types';

/** Tabla lista para `crearPdfTabla`: columnas, filas y metadatos de formato. */
export interface TablaExportable {
	columnas: string[];
	filas: string[][];
	anchos: number[];
	alineacion: AlineacionColumna[];
}

function fechaHoraLocal(iso: string | null): string {
	if (!iso) return '—';
	const fecha = new Date(iso);
	if (Number.isNaN(fecha.getTime())) return iso;
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${pad(fecha.getDate())}/${pad(fecha.getMonth() + 1)}/${fecha.getFullYear()} ${pad(
		fecha.getHours()
	)}:${pad(fecha.getMinutes())}`;
}

function etiquetaMedio(medio: Venta['medio_pago']): string {
	switch (medio) {
		case 'efectivo':
			return 'Efectivo';
		case 'mercado_pago':
			return 'Mercado Pago';
		case 'mixto':
			return 'Mixto';
		default:
			return medio;
	}
}

function etiquetaEstadoMp(estado: string | undefined): string {
	switch (estado) {
		case 'approved':
			return 'Aprobado';
		case 'refunded':
			return 'Reembolsado';
		case 'charged_back':
			return 'Contracargo';
		case 'cancelled':
			return 'Cancelado';
		case undefined:
		case '':
			return '—';
		default:
			return estado;
	}
}

/** Texto legible del rango de fechas (`YYYY-MM-DD`), con extremos opcionales. */
export function describirRango(desde: string, hasta: string, sinLimite = 'Todos'): string {
	const d = desde.trim();
	const h = hasta.trim();
	if (d && h) return `Desde ${d} hasta ${h}`;
	if (d) return `Desde ${d}`;
	if (h) return `Hasta ${h}`;
	return sinLimite;
}

/** Sufijo estable de nombre de archivo para un rango opcional. */
export function sufijoRango(desde: string, hasta: string): string {
	return `${desde.trim() || 'inicio'}_${hasta.trim() || 'hoy'}`;
}

/** Productos: todas las columnas visibles del DTO, más todos sus códigos. */
export function tablaProductos(productos: Producto[], categorias: Categoria[]): TablaExportable {
	const categoriaPorId = new Map(categorias.map((c) => [c.id, c.nombre]));
	return {
		columnas: [
			'ID',
			'Nombre',
			'Códigos de barras',
			'Categoría',
			'Precio venta',
			'Precio costo',
			'Stock',
			'Stock mínimo',
			'Activo'
		],
		anchos: [4, 18, 15, 11, 9, 9, 6, 7, 5],
		alineacion: ['right', 'left', 'left', 'left', 'right', 'right', 'right', 'right', 'center'],
		filas: productos.map((p) => {
			const categoria =
				p.categoria_id === null
					? 'Sin categoría'
					: (categoriaPorId.get(p.categoria_id) ?? `Categoría #${p.categoria_id}`);
			const codigos =
				p.barcodes && p.barcodes.length > 0 ? p.barcodes.join('\n') : '—';
			return [
				String(p.id),
				p.nombre,
				codigos,
				categoria,
				formatearPesos(p.precio_venta),
				p.precio_costo !== null ? formatearPesos(p.precio_costo) : '—',
				String(p.stock),
				String(p.stock_minimo),
				p.activo ? 'Sí' : 'No'
			];
		})
	};
}

/** Ventas del rango: importes, descripción MP y detalle de ítems resuelto. */
export function tablaVentas(ventas: Venta[], productos: Producto[]): TablaExportable {
	const productoPorId = new Map(productos.map((p) => [p.id, p]));
	return {
		columnas: [
			'ID',
			'Fecha/hora',
			'Medio',
			'Efectivo',
			'Mercado Pago',
			'Total',
			'Descripción MP',
			'Ítems'
		],
		anchos: [5, 13, 9, 9, 9, 9, 16, 30],
		alineacion: ['right', 'left', 'left', 'right', 'right', 'right', 'left', 'left'],
		filas: ventas.map((v) => {
			const items =
				v.items.length > 0
					? v.items
							.map((item) => {
								const producto = productoPorId.get(item.producto_id);
								const nombre = producto?.nombre ?? `Producto #${item.producto_id}`;
								return `${nombre} × ${item.cantidad} @ ${formatearPesos(item.precio_unitario)}`;
							})
							.join('\n')
					: '—';
			return [
				String(v.id),
				fechaHoraLocal(v.hora),
				etiquetaMedio(v.medio_pago),
				formatearPesos(v.monto_efectivo),
				formatearPesos(v.monto_mp),
				formatearPesos(v.total),
				v.descripcion_mp?.trim() || '—',
				items
			];
		})
	};
}

/** Transferencias/pagos de Mercado Pago importados a `mp_pagos`. */
export function tablaPagosMp(pagos: MpPago[]): TablaExportable {
	return {
		columnas: [
			'ID',
			'MP ID',
			'Fecha aprobación',
			'Estado',
			'Monto bruto',
			'Monto neto',
			'Descripción',
			'Venta ID',
			'Conciliado'
		],
		anchos: [6, 13, 13, 10, 10, 10, 22, 8, 8],
		alineacion: ['right', 'left', 'left', 'left', 'right', 'right', 'left', 'right', 'center'],
		filas: pagos.map((p) => [
			String(p.id),
			p.mp_id,
			fechaHoraLocal(p.fecha_aprobacion),
			etiquetaEstadoMp(p.estado),
			formatearPesos(p.monto),
			p.monto_neto !== null && p.monto_neto !== undefined ? formatearPesos(p.monto_neto) : '—',
			p.descripcion?.trim() || '—',
			p.venta_id !== null ? String(p.venta_id) : '—',
			p.conciliado ? 'Sí' : 'No'
		])
	};
}
