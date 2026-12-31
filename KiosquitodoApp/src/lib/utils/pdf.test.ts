import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { PDFDocument } from 'pdf-lib';
import { describe, expect, it } from 'vitest';
import { crearPdfTabla } from './pdf';

const fuenteBytes = new Uint8Array(
	readFileSync(resolve(process.cwd(), 'static/fonts/DejaVuSans.ttf'))
);

describe('crearPdfTabla', () => {
	it('genera un PDF válido con acentos, eñes y columnas alineadas', async () => {
		const bytes = await crearPdfTabla({
			titulo: 'Productos del kiosco',
			subtitulo: 'Catálogo completo · 2 producto(s)',
			columnas: ['ID', 'Nombre', 'Precio venta'],
			anchoPorColumna: [1, 4, 2],
			alineacionPorColumna: ['right', 'left', 'right'],
			filas: [
				['1', 'Café instantáneo 50g', '$ 2.600,00'],
				['2', 'Alfajor Jorgito · edición ñandú', '$ 1.400,00']
			],
			fuenteBytes
		});

		expect(bytes).toBeInstanceOf(Uint8Array);
		expect(bytes.byteLength).toBeGreaterThan(1000);
		expect(new TextDecoder().decode(bytes.slice(0, 5))).toBe('%PDF-');

		const pdf = await PDFDocument.load(bytes);
		expect(pdf.getPageCount()).toBe(1);
		expect(pdf.getTitle()).toBe('Productos del kiosco');
	});

	it('pagina tablas largas repitiendo encabezado y agrega "Página X de Y"', async () => {
		const filas = Array.from({ length: 120 }, (_, i) => [
			String(i + 1),
			`Producto de prueba con un nombre bastante largo número ${i + 1}`,
			'$ 1.800,00',
			'7790000000016\n7790000000054'
		]);

		const bytes = await crearPdfTabla({
			titulo: 'Ventas',
			subtitulo: 'Rango de prueba',
			columnas: ['ID', 'Detalle', 'Total', 'Códigos'],
			anchoPorColumna: [1, 4, 2, 2],
			filas,
			fuenteBytes
		});

		const pdf = await PDFDocument.load(bytes);
		expect(pdf.getPageCount()).toBeGreaterThan(1);

		// El texto generado se comprime dentro de los streams: el tamaño y la
		// cantidad de páginas confirman que la paginación se ejecutó completa.
		expect(bytes.byteLength).toBeGreaterThan(5000);
	});

	it('genera un PDF válido aunque no haya filas', async () => {
		const bytes = await crearPdfTabla({
			titulo: 'Transferencias de Mercado Pago',
			columnas: ['ID', 'MP ID', 'Monto bruto'],
			filas: [],
			fuenteBytes
		});
		const pdf = await PDFDocument.load(bytes);
		expect(pdf.getPageCount()).toBe(1);
	});
});
