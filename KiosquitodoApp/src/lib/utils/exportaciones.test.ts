import { describe, expect, it } from 'vitest';
import type { Categoria, MpPago, Producto, Venta } from '$lib/types';
import {
	describirRango,
	sufijoRango,
	tablaPagosMp,
	tablaProductos,
	tablaVentas
} from './exportaciones';

const categorias: Categoria[] = [{ id: 1, nombre: 'Bebidas', color: '#3b82f6' }];

const productos: Producto[] = [
	{
		id: 1,
		nombre: 'Coca-Cola 500ml',
		barcode: '7790000000016',
		barcodes: ['7790000000016', '7790000000054'],
		precio_venta: 180000,
		precio_costo: 140000,
		stock: 6,
		stock_minimo: 4,
		activo: true,
		categoria_id: 1
	},
	{
		id: 2,
		nombre: 'Sin código',
		barcode: null,
		barcodes: [],
		precio_venta: 5000,
		precio_costo: null,
		stock: 0,
		stock_minimo: 1,
		activo: false,
		categoria_id: null
	}
];

describe('exportaciones', () => {
	it('tablaProductos incluye todas las columnas y todos los códigos de barras', () => {
		const tabla = tablaProductos(productos, categorias);
		expect(tabla.columnas).toEqual([
			'ID',
			'Nombre',
			'Códigos de barras',
			'Categoría',
			'Precio venta',
			'Precio costo',
			'Stock',
			'Stock mínimo',
			'Activo'
		]);
		expect(tabla.filas).toHaveLength(2);
		expect(tabla.filas[0][2]).toBe('7790000000016\n7790000000054');
		expect(tabla.filas[0][3]).toBe('Bebidas');
		expect(tabla.filas[0][4]).toContain('1.800,00');
		expect(tabla.filas[0][5]).toContain('1.400,00');
		expect(tabla.filas[0][8]).toBe('Sí');

		expect(tabla.filas[1][2]).toBe('—');
		expect(tabla.filas[1][3]).toBe('Sin categoría');
		expect(tabla.filas[1][5]).toBe('—');
		expect(tabla.filas[1][8]).toBe('No');
	});

	it('tablaVentas resuelve nombres de ítems y usa Producto #id si no existe', () => {
		const ventas: Venta[] = [
			{
				id: 7,
				items: [
					{ producto_id: 1, cantidad: 2, precio_unitario: 180000 },
					{ producto_id: 99, cantidad: 1, precio_unitario: 5000 }
				],
				total: 365000,
				medio_pago: 'mixto',
				monto_efectivo: 200000,
				monto_mp: 165000,
				descripcion_mp: 'Transferencia cliente',
				hora: '2026-09-10T13:45:00Z'
			}
		];
		const tabla = tablaVentas(ventas, productos);
		expect(tabla.columnas).toEqual([
			'ID',
			'Fecha/hora',
			'Medio',
			'Efectivo',
			'Mercado Pago',
			'Total',
			'Descripción MP',
			'Ítems'
		]);
		expect(tabla.filas[0][0]).toBe('7');
		expect(tabla.filas[0][2]).toBe('Mixto');
		expect(tabla.filas[0][3]).toContain('2.000,00');
		expect(tabla.filas[0][5]).toContain('3.650,00');
		expect(tabla.filas[0][6]).toBe('Transferencia cliente');
		expect(tabla.filas[0][7]).toContain('Coca-Cola 500ml × 2 @');
		expect(tabla.filas[0][7]).toContain('Producto #99 × 1 @');
		// La fecha se expresa en hora local (siempre dd/mm/aaaa hh:mm).
		expect(tabla.filas[0][1]).toMatch(/^\d{2}\/\d{2}\/\d{4} \d{2}:\d{2}$/);
	});

	it('tablaPagosMp traduce estado, montos y conciliación', () => {
		const pagos: MpPago[] = [
			{
				id: 3,
				mp_id: '123456',
				estado: 'approved',
				fecha_aprobacion: '2026-09-07T12:00:00Z',
				monto: 150000,
				monto_neto: 142500,
				descripcion: 'Coca-Cola',
				venta_id: 8,
				conciliado: true
			},
			{
				id: 4,
				mp_id: '789012',
				fecha_aprobacion: null,
				monto: 5000,
				monto_neto: null,
				descripcion: null,
				venta_id: null,
				conciliado: false
			}
		];
		const tabla = tablaPagosMp(pagos);
		expect(tabla.columnas).toEqual([
			'ID',
			'MP ID',
			'Fecha aprobación',
			'Estado',
			'Monto bruto',
			'Monto neto',
			'Descripción',
			'Venta ID',
			'Conciliado'
		]);
		expect(tabla.filas[0][2]).toMatch(/^\d{2}\/\d{2}\/\d{4} \d{2}:\d{2}$/);
		expect(tabla.filas[0][3]).toBe('Aprobado');
		expect(tabla.filas[0][4]).toContain('1.500,00');
		expect(tabla.filas[0][5]).toContain('1.425,00');
		expect(tabla.filas[0][7]).toBe('8');
		expect(tabla.filas[0][8]).toBe('Sí');

		expect(tabla.filas[1][2]).toBe('—');
		expect(tabla.filas[1][3]).toBe('—');
		expect(tabla.filas[1][5]).toBe('—');
		expect(tabla.filas[1][6]).toBe('—');
		expect(tabla.filas[1][7]).toBe('—');
		expect(tabla.filas[1][8]).toBe('No');
	});

	it('describe rangos abiertos y arma el sufijo del archivo', () => {
		expect(describirRango('', '', 'Todas las ventas')).toBe('Todas las ventas');
		expect(describirRango('2026-09-01', '')).toBe('Desde 2026-09-01');
		expect(describirRango('', '2026-09-30')).toBe('Hasta 2026-09-30');
		expect(describirRango('2026-09-01', '2026-09-30')).toBe('Desde 2026-09-01 hasta 2026-09-30');
		expect(sufijoRango('', '')).toBe('inicio_hoy');
		expect(sufijoRango('2026-09-01', '2026-09-30')).toBe('2026-09-01_2026-09-30');
	});
});
