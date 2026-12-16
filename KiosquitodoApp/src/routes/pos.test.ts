import { beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Page from './+page.svelte';
import { carrito } from '$lib/stores/carrito.svelte';
import {
	mockCrearPersona,
	mockListarFiados,
	mockListarPersonas,
	reiniciarTiendaMock,
	tiendaMock
} from '$lib/api/mock';

function escanear(codigo: string): void {
	for (const caracter of codigo) {
		document.dispatchEvent(
			new KeyboardEvent('keydown', { key: caracter, bubbles: true, cancelable: true })
		);
	}
	document.dispatchEvent(
		new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true })
	);
}

beforeEach(() => {
	reiniciarTiendaMock();
	carrito.vaciar();
});

describe('POS', () => {
	it('muestra el catálogo con stock al abrir', async () => {
		render(Page);

		expect(await screen.findByText('Agua sin gas 500ml')).toBeInTheDocument();
		expect(screen.getByText(/Catálogo · \d+ con stock/)).toBeInTheDocument();
	});

	it('busca por nombre parcial con espacios', async () => {
		render(Page);

		const buscador = screen.getByPlaceholderText(/Escaneá un código/);
		await fireEvent.input(buscador, { target: { value: 'coca cola' } });

		expect(await screen.findByText('Coca-Cola 500ml')).toBeInTheDocument();
	});

	it('agrega al carrito el producto escaneado', async () => {
		render(Page);

		escanear('7790000000016');

		await waitFor(() => expect(carrito.cantidadItems).toBe(1));
		expect(carrito.items[0].producto.nombre).toBe('Coca-Cola 500ml');
	});

	it('no agrega nada si el código escaneado no existe', async () => {
		render(Page);

		escanear('9999999999999');
		await new Promise((resolve) => setTimeout(resolve, 80));

		expect(carrito.cantidadItems).toBe(0);
	});

	it('registra un fiado desde el carrito con una persona nueva', async () => {
		render(Page);

		escanear('7790000000016');
		await waitFor(() => expect(carrito.cantidadItems).toBe(1));
		const total = carrito.total;
		const stockPrevio = tiendaMock.productos.find((p) => p.id === 1)!.stock;

		await fireEvent.click(screen.getByRole('button', { name: 'Fiado' }));
		const nombre = screen.getByPlaceholderText('Buscar o crear una persona…');
		await fireEvent.input(nombre, { target: { value: 'Ana Pérez' } });
		await fireEvent.click(screen.getByRole('button', { name: /Crear persona «Ana Pérez»/ }));
		await waitFor(() => expect(mockListarPersonas()).toHaveLength(1));
		await fireEvent.click(screen.getByRole('button', { name: /Registrar fiado/ }));

		await waitFor(() => expect(mockListarFiados()).toHaveLength(1));
		const grupo = mockListarFiados()[0];
		expect(grupo.persona).toBe('Ana Pérez');
		expect(grupo.saldo).toBe(total);
		expect(grupo.fiados[0].fiado).toMatchObject({
			producto_nombre: 'Coca-Cola 500ml',
			cantidad: 1,
			importe: total
		});
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockPrevio - 1);
		await waitFor(() => expect(carrito.cantidadItems).toBe(0));
	});

	it('reutiliza una persona existente al registrar un fiado en el POS', async () => {
		const ana = mockCrearPersona('Ana Pérez');
		render(Page);

		escanear('7790000000016');
		await waitFor(() => expect(carrito.cantidadItems).toBe(1));
		await fireEvent.click(screen.getByRole('button', { name: 'Fiado' }));
		const nombre = screen.getByPlaceholderText('Buscar o crear una persona…');
		await fireEvent.input(nombre, { target: { value: 'ana perez' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Ana Pérez' }));
		await fireEvent.click(screen.getByRole('button', { name: /Registrar fiado/ }));

		await waitFor(() => expect(mockListarFiados()).toHaveLength(1));
		expect(mockListarPersonas()).toHaveLength(1);
		expect(mockListarFiados()[0]).toMatchObject({
			persona_id: ana.id,
			persona: 'Ana Pérez'
		});
	});

	it('avisa antes de crear una persona con nombre parecido desde el POS', async () => {
		mockCrearPersona('Pepe');
		render(Page);

		escanear('7790000000016');
		await waitFor(() => expect(carrito.cantidadItems).toBe(1));
		await fireEvent.click(screen.getByRole('button', { name: 'Fiado' }));
		const nombre = screen.getByPlaceholderText('Buscar o crear una persona…');
		await fireEvent.input(nombre, { target: { value: 'Pepito' } });
		await fireEvent.click(screen.getByRole('button', { name: /Crear persona «Pepito»/ }));

		expect(mockListarPersonas()).toHaveLength(1);
		await fireEvent.click(screen.getByRole('button', { name: 'Usar «Pepe»' }));
		expect(carrito.cantidadItems).toBe(1);
		await fireEvent.click(screen.getByRole('button', { name: /Registrar fiado/ }));

		await waitFor(() => expect(mockListarFiados()).toHaveLength(1));
		expect(mockListarFiados()[0].persona).toBe('Pepe');
	});

	it('exige una persona antes de registrar el fiado', async () => {
		render(Page);

		escanear('7790000000016');
		await waitFor(() => expect(carrito.cantidadItems).toBe(1));

		await fireEvent.click(screen.getByRole('button', { name: 'Fiado' }));
		await fireEvent.click(screen.getByRole('button', { name: /Registrar fiado/ }));
		await new Promise((resolve) => setTimeout(resolve, 50));

		expect(mockListarFiados()).toEqual([]);
		expect(carrito.cantidadItems).toBe(1);
	});
});
