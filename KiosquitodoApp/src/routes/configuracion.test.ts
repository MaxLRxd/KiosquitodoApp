import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Configuracion from './configuracion/+page.svelte';
import { crearVentaMock, reiniciarTiendaMock, tiendaMock } from '$lib/api/mock';
import { appState } from '$lib/stores/app.svelte';
import { fechaLocalIso } from '$lib/utils/periodos';
import { crearPdfTabla, guardarPdf } from '$lib/utils/pdf';
import { guardarCsv } from '$lib/utils/archivos';

vi.mock('$lib/utils/pdf', () => ({
	crearPdfTabla: vi.fn(async () => new Uint8Array([1, 2, 3])),
	guardarPdf: vi.fn(async () => true)
}));
vi.mock('$lib/utils/archivos', () => ({
	guardarCsv: vi.fn(async () => true)
}));

beforeEach(() => {
	reiniciarTiendaMock();
	appState.toasts = [];
	vi.mocked(crearPdfTabla).mockClear();
	vi.mocked(guardarPdf).mockClear();
	vi.mocked(guardarCsv).mockClear();
	vi.mocked(crearPdfTabla).mockResolvedValue(new Uint8Array([1, 2, 3]));
	vi.mocked(guardarPdf).mockResolvedValue(true);
	vi.mocked(guardarCsv).mockResolvedValue(true);
});

afterEach(() => {
	cleanup();
});

describe('Configuración · archivos y exportaciones', () => {
	it('muestra copia de seguridad con Abrir carpeta y los cuatro botones de exportación', async () => {
		render(Configuracion);
		await screen.findByText('Copia de seguridad');

		expect(screen.queryByText(/Respaldo de datos/)).not.toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Abrir carpeta' })).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Exportar productos (PDF)' })).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Exportar ventas (PDF)' })).toBeInTheDocument();
		expect(
			screen.getByRole('button', { name: 'Exportar transferencias de Mercado Pago (PDF)' })
		).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Exportar cierres (CSV)' })).toBeInTheDocument();
		expect(document.body.textContent ?? '').not.toMatch(/backup/i);
	});

	it('en navegador, Abrir carpeta avisa que requiere la app de escritorio', async () => {
		render(Configuracion);
		await screen.findByText('Copia de seguridad');

		await fireEvent.click(screen.getByRole('button', { name: 'Abrir carpeta' }));

		await waitFor(() =>
			expect(appState.toasts.some((t) => /app de escritorio/.test(t.mensaje))).toBe(true)
		);
	});

	it('exporta productos completo, sin aplicar el rango de fechas', async () => {
		render(Configuracion);
		await screen.findByText('Exportar datos');

		await fireEvent.input(screen.getByLabelText(/Desde/), {
			target: { value: '2026-09-01' }
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Exportar productos (PDF)' }));

		await waitFor(() => expect(crearPdfTabla).toHaveBeenCalledTimes(1));
		const opciones = vi.mocked(crearPdfTabla).mock.calls[0][0];
		expect(opciones.titulo).toBe('Productos');
		expect(opciones.filas).toHaveLength(4);
		expect(opciones.filas.find((f) => f[0] === '1')?.[2]).toBe(
			'7790000000016\n7790000000054'
		);
		expect(vi.mocked(guardarPdf)).toHaveBeenCalledWith(
			expect.any(Uint8Array),
			`productos_${fechaLocalIso(new Date())}.pdf`
		);
	});

	it('exporta ventas solo del rango elegido, con el nombre de archivo del rango', async () => {
		tiendaMock.ventas.push(
			crearVentaMock({ id: 1, items: [], total: 100000, hora: '2026-09-10T10:00:00' }),
			crearVentaMock({ id: 2, items: [], total: 200000, hora: '2026-09-11T10:00:00' }),
			crearVentaMock({ id: 3, items: [], total: 300000, hora: '2026-09-12T10:00:00' })
		);
		render(Configuracion);
		await screen.findByText('Exportar datos');

		await fireEvent.input(screen.getByLabelText(/Desde/), {
			target: { value: '2026-09-11' }
		});
		await fireEvent.input(screen.getByLabelText(/Hasta/), {
			target: { value: '2026-09-12' }
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Exportar ventas (PDF)' }));

		await waitFor(() => expect(crearPdfTabla).toHaveBeenCalledTimes(1));
		const opciones = vi.mocked(crearPdfTabla).mock.calls[0][0];
		expect(opciones.titulo).toBe('Ventas');
		expect(opciones.subtitulo).toContain('Desde 2026-09-11 hasta 2026-09-12');
		expect(opciones.filas.map((f) => f[0])).toEqual(['3', '2']);
		expect(vi.mocked(guardarPdf)).toHaveBeenCalledWith(
			expect.any(Uint8Array),
			'ventas_2026-09-11_2026-09-12.pdf'
		);
	});

	it('exporta transferencias MP filtradas y el CSV de cierres con el mismo rango', async () => {
		tiendaMock.pagosMp.push(
			{
				id: 1,
				mp_id: 'mp-fuera',
				estado: 'approved',
				fecha_aprobacion: '2026-09-01T12:00:00',
				monto: 1000,
				monto_neto: 900,
				descripcion: null,
				venta_id: null,
				conciliado: false
			},
			{
				id: 2,
				mp_id: 'mp-dentro',
				estado: 'approved',
				fecha_aprobacion: '2026-09-15T12:00:00',
				monto: 2500,
				monto_neto: 2350,
				descripcion: 'Venta kiosco',
				venta_id: 9,
				conciliado: true
			}
		);
		render(Configuracion);
		await screen.findByText('Exportar datos');

		await fireEvent.input(screen.getByLabelText(/Desde/), {
			target: { value: '2026-09-10' }
		});
		await fireEvent.input(screen.getByLabelText(/Hasta/), {
			target: { value: '2026-09-30' }
		});
		await fireEvent.click(
			screen.getByRole('button', { name: 'Exportar transferencias de Mercado Pago (PDF)' })
		);
		await waitFor(() => expect(crearPdfTabla).toHaveBeenCalledTimes(1));
		const opciones = vi.mocked(crearPdfTabla).mock.calls[0][0];
		expect(opciones.titulo).toBe('Transferencias de Mercado Pago');
		expect(opciones.filas).toHaveLength(1);
		expect(opciones.filas[0][1]).toBe('mp-dentro');
		expect(vi.mocked(guardarPdf)).toHaveBeenCalledWith(
			expect.any(Uint8Array),
			'transferencias_mp_2026-09-10_2026-09-30.pdf'
		);

		await waitFor(() =>
			expect(
				screen.getByRole('button', { name: 'Exportar cierres (CSV)' })
			).not.toBeDisabled()
		);
		await fireEvent.click(screen.getByRole('button', { name: 'Exportar cierres (CSV)' }));
		await waitFor(() => expect(guardarCsv).toHaveBeenCalledTimes(1));
		expect(vi.mocked(guardarCsv).mock.calls[0][1]).toBe('cierres_2026-09-10_2026-09-30.csv');
	});

	it('avisa si el rango está invertido y no genera el archivo', async () => {
		render(Configuracion);
		await screen.findByText('Exportar datos');

		await fireEvent.input(screen.getByLabelText(/Desde/), {
			target: { value: '2026-09-30' }
		});
		await fireEvent.input(screen.getByLabelText(/Hasta/), {
			target: { value: '2026-09-01' }
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Exportar ventas (PDF)' }));

		expect(crearPdfTabla).not.toHaveBeenCalled();
		expect(appState.toasts.some((t) => /posterior/.test(t.mensaje))).toBe(true);
	});
});
