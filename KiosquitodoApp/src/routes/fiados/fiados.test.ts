import { beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import Page from './+page.svelte';
import { mockListarFiados, reiniciarTiendaMock, tiendaMock } from '$lib/api/mock';

beforeEach(() => {
	reiniciarTiendaMock();
});

describe('Fiados', () => {
	it('registra un fiado y descuenta el stock del producto', async () => {
		render(Page);

		await screen.findByRole('option', { name: /Coca-Cola 500ml/ });
		await fireEvent.input(screen.getByPlaceholderText('Ej.: Ana'), {
			target: { value: 'Ana Pérez' }
		});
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
});
