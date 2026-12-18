import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import Page from './+page.svelte';
import {
	mockCrearFiado,
	mockCrearPersona,
	mockListarFiados,
	mockListarPersonas,
	reiniciarTiendaMock,
	tiendaMock
} from '$lib/api/mock';

beforeEach(() => {
	reiniciarTiendaMock();
	vi.restoreAllMocks();
});

async function esperarCarga(): Promise<void> {
	await waitFor(() =>
		expect(screen.queryByText('Cargando fiados…')).not.toBeInTheDocument()
	);
}

describe('Fiados', () => {
	it('registra un fiado para una persona nueva y descuenta el stock del producto', async () => {
		render(Page);

		await screen.findByRole('option', { name: /Coca-Cola 500ml/ });
		await esperarCarga();
		const persona = screen.getByPlaceholderText('Buscar o crear una persona…');
		await fireEvent.input(persona, { target: { value: 'Ana Pérez' } });
		await fireEvent.click(screen.getByRole('button', { name: /Crear persona «Ana Pérez»/ }));
		await waitFor(() => expect(mockListarPersonas()).toHaveLength(1));

		const producto = screen.getByLabelText(/Producto/);
		await fireEvent.change(producto, { target: { value: '1' } });
		const stockPrevio = tiendaMock.productos.find((p) => p.id === 1)!.stock;

		await fireEvent.click(screen.getByRole('button', { name: 'Registrar fiado' }));

		await waitFor(() => expect(mockListarFiados()).toHaveLength(1));
		expect(mockListarFiados()[0]).toMatchObject({
			persona: 'Ana Pérez',
			saldo: 180000
		});
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockPrevio - 1);
		await waitFor(() => expect(producto).toHaveTextContent('Stock: 5'));
	});

	it('avisa si el nombre se parece a una persona existente antes de crearla', async () => {
		mockCrearPersona('Pepe');
		render(Page);
		await esperarCarga();

		const persona = screen.getByPlaceholderText('Buscar o crear una persona…');
		await fireEvent.input(persona, { target: { value: 'Pepito' } });
		expect(screen.getByText(/Se parece a/)).toHaveTextContent('Pepe');

		await fireEvent.click(screen.getByRole('button', { name: /Crear persona «Pepito»/ }));
		expect(mockListarPersonas()).toHaveLength(1);
		expect(screen.getByRole('button', { name: 'Usar «Pepe»' })).toBeInTheDocument();

		await fireEvent.click(screen.getByRole('button', { name: 'Crear «Pepito» igual' }));
		await waitFor(() => expect(mockListarPersonas()).toHaveLength(2));
		expect(mockListarPersonas().map((p) => p.nombre)).toEqual(['Pepe', 'Pepito']);
	});

	it('reutiliza una persona existente aunque cambien mayúsculas o acentos', async () => {
		const jose = mockCrearPersona('José');
		render(Page);
		await esperarCarga();

		const persona = screen.getByPlaceholderText('Buscar o crear una persona…');
		await fireEvent.input(persona, { target: { value: 'jose' } });
		await fireEvent.click(screen.getByRole('button', { name: 'José' }));
		await fireEvent.click(screen.getByRole('button', { name: 'Registrar fiado' }));

		await waitFor(() => expect(mockListarFiados()).toHaveLength(1));
		expect(mockListarPersonas()).toHaveLength(1);
		expect(mockListarFiados()[0]).toMatchObject({
			persona_id: jose.id,
			persona: 'José'
		});
	});

	it('unifica dos personas y agrupa todos sus fiados', async () => {
		const pepe = mockCrearPersona('Pepe');
		const pepito = mockCrearPersona('Pepito');
		mockCrearFiado({
			persona_id: pepe.id,
			producto_id: 1,
			cantidad: 1,
			importe: 180000,
			fecha: '2026-11-20'
		});
		mockCrearFiado({
			persona_id: pepito.id,
			producto_id: 2,
			cantidad: 2,
			importe: 240000,
			fecha: '2026-11-21'
		});
		render(Page);
		await esperarCarga();

		expect(await screen.findAllByText('Pepito')).not.toHaveLength(0);
		await fireEvent.click(screen.getByRole('button', { name: 'Unificar persona' }));

		const dialogo = screen.getByRole('dialog', { name: 'Unificar persona' });
		expect(within(dialogo).getByText(/pasarán a «Pepe»/)).toBeInTheDocument();
		await fireEvent.click(within(dialogo).getByRole('button', { name: 'Unificar' }));

		await waitFor(() => expect(mockListarPersonas()).toHaveLength(1));
		const grupos = mockListarFiados();
		expect(grupos).toHaveLength(1);
		expect(grupos[0]).toMatchObject({
			persona_id: pepe.id,
			persona: 'Pepe',
			cantidad: 2,
			saldo: 420000
		});
		await waitFor(() =>
			expect(screen.queryByRole('dialog', { name: 'Unificar persona' })).not.toBeInTheDocument()
		);
	});

	it('exige elegir Efectivo o Mercado Pago al registrar un pago', async () => {
		const ana = mockCrearPersona('Ana');
		mockCrearFiado({
			persona_id: ana.id,
			producto_id: 1,
			cantidad: 1,
			importe: 180000,
			fecha: '2026-11-20'
		});
		render(Page);
		await esperarCarga();

		await fireEvent.click(await screen.findByRole('button', { name: /Ana/ }));
		await fireEvent.click(await screen.findByRole('button', { name: 'Registrar pago' }));

		const dialogo = screen.getByRole('dialog', { name: 'Registrar pago' });
		const selector = within(dialogo).getByLabelText(/Medio de pago/);
		expect((selector as HTMLSelectElement).value).toBe('efectivo');
		expect(within(dialogo).getByRole('option', { name: 'Efectivo' })).toBeInTheDocument();
		expect(within(dialogo).getByRole('option', { name: 'Mercado Pago' })).toBeInTheDocument();

		await fireEvent.change(selector, { target: { value: 'mercado_pago' } });
		await fireEvent.click(within(dialogo).getByRole('button', { name: 'Registrar pago' }));

		await waitFor(() => expect(tiendaMock.pagosFiados).toHaveLength(1));
		expect(tiendaMock.pagosFiados[0]).toMatchObject({
			monto: 180000,
			medio: 'mercado_pago'
		});
		await waitFor(() =>
			expect(screen.queryByRole('dialog', { name: 'Registrar pago' })).not.toBeInTheDocument()
		);
	});
});
