import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import Page from './inventario/+page.svelte';
import { reiniciarTiendaMock } from '$lib/api/mock';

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

async function abrirBotonFila(nombre: string, boton: string): Promise<void> {
	const fila = (await screen.findByText(nombre)).closest('tr');
	if (!fila) throw new Error(`No se encontró la fila de ${nombre}`);
	await fireEvent.click(within(fila as HTMLElement).getByRole('button', { name: boton }));
}

beforeEach(() => {
	reiniciarTiendaMock();
});

afterEach(() => {
	cleanup();
});

describe('Inventario · escáner de stock', () => {
	it('abre Ajustar stock con el producto escaneado si no hay modal abierto', async () => {
		render(Page);
		await screen.findByText('Coca-Cola 500ml');

		escanear('7790000000023');

		expect(await screen.findByRole('heading', { name: 'Ajustar stock' })).toBeInTheDocument();
		expect(screen.getByRole('dialog', { name: 'Ajustar stock' })).toBeInTheDocument();
		expect(screen.getByText(/Agua sin gas 500ml · actual:/)).toBeInTheDocument();
		expect(screen.getByDisplayValue('10')).toBeInTheDocument();
	});

	it('cambia el producto dentro del modal Ajustar stock', async () => {
		render(Page);
		await abrirBotonFila('Coca-Cola 500ml', 'Stock');
		expect(screen.getByText(/Coca-Cola 500ml · actual:/)).toBeInTheDocument();

		escanear('7790000000030');

		await waitFor(() =>
			expect(screen.getByText(/Alfajor Jorgito · actual:/)).toBeInTheDocument()
		);
	});

	it('cambia el producto dentro del modal Reponer stock', async () => {
		render(Page);
		await abrirBotonFila('Coca-Cola 500ml', 'Reponer');
		expect(screen.getByText(/Coca-Cola 500ml · actual:/)).toBeInTheDocument();

		escanear('7790000000023');

		await waitFor(() =>
			expect(screen.getByText(/Agua sin gas 500ml · actual:/)).toBeInTheDocument()
		);
	});

	it('no cambia el producto seleccionado si el código no existe', async () => {
		render(Page);
		await abrirBotonFila('Coca-Cola 500ml', 'Stock');

		escanear('9999999999999');
		await new Promise((resolve) => setTimeout(resolve, 80));

		expect(screen.getByText(/Coca-Cola 500ml · actual:/)).toBeInTheDocument();
	});

	it('acepta un código tipeado con Enter y deja el foco en el escáner', async () => {
		render(Page);
		await abrirBotonFila('Coca-Cola 500ml', 'Stock');

		const campo = screen.getByPlaceholderText(/Escaneá o escribí el código/);
		await fireEvent.input(campo, { target: { value: '7790000000023' } });
		await fireEvent.keyDown(campo, { key: 'Enter', cancelable: true });

		await waitFor(() =>
			expect(screen.getByText(/Agua sin gas 500ml · actual:/)).toBeInTheDocument()
		);
		expect(document.activeElement).toBe(screen.getByPlaceholderText(/Escaneá o escribí el código/));
	});

	it('cierra el modal con Escape', async () => {
		render(Page);
		await abrirBotonFila('Coca-Cola 500ml', 'Stock');
		expect(screen.getByRole('heading', { name: 'Ajustar stock' })).toBeInTheDocument();

		await fireEvent.keyDown(window, { key: 'Escape', bubbles: true, cancelable: true });

		await waitFor(() =>
			expect(screen.queryByRole('heading', { name: 'Ajustar stock' })).not.toBeInTheDocument()
		);
	});

	it('al escanear en el campo de códigos de barras agrega el código a la lista', async () => {
		render(Page);
		await screen.findByText('Coca-Cola 500ml');
		await fireEvent.click(screen.getByRole('button', { name: '+ Nuevo producto' }));

		const dialogo = screen.getByRole('dialog', { name: 'Nuevo producto' });
		const campo = within(dialogo).getByLabelText(/Código de barras/) as HTMLInputElement;
		campo.focus();
		for (const caracter of '7790000000016') {
			campo.dispatchEvent(
				new KeyboardEvent('keydown', { key: caracter, bubbles: true, cancelable: true })
			);
			campo.value += caracter;
			await fireEvent.input(campo);
		}
		await fireEvent.keyDown(campo, { key: 'Enter', cancelable: true });

		expect(campo).toHaveValue('');
		expect(within(dialogo).getByText('7790000000016')).toBeInTheDocument();
		expect(dialogo).toBeInTheDocument();
		expect(screen.queryByRole('heading', { name: 'Ajustar stock' })).not.toBeInTheDocument();
	});

	it('permite agregar varios códigos y quitar uno antes de guardar', async () => {
		render(Page);
		await screen.findByText('Coca-Cola 500ml');
		await fireEvent.click(screen.getByRole('button', { name: '+ Nuevo producto' }));

		const dialogo = screen.getByRole('dialog', { name: 'Nuevo producto' });
		const campo = within(dialogo).getByLabelText(/Código de barras/) as HTMLInputElement;
		for (const codigo of ['11111111', '22222222']) {
			await fireEvent.input(campo, { target: { value: codigo } });
			await fireEvent.click(within(dialogo).getByRole('button', { name: '+ Agregar' }));
			expect(within(dialogo).getByText(codigo)).toBeInTheDocument();
		}
		await fireEvent.click(within(dialogo).getAllByRole('button', { name: 'Quitar' })[0]);
		expect(within(dialogo).queryByText('11111111')).not.toBeInTheDocument();
		expect(within(dialogo).getByText('22222222')).toBeInTheDocument();
	});

	it('rechaza un costo unitario inválido en la reposición', async () => {
		render(Page);
		await abrirBotonFila('Coca-Cola 500ml', 'Reponer');
		const dialog = screen.getByRole('dialog', { name: 'Reponer stock' });

		await fireEvent.input(within(dialog).getByPlaceholderText('0 = sin egreso'), {
			target: { value: 'abc' }
		});
		await fireEvent.input(within(dialog).getByPlaceholderText('Ej.: Distribuidora Norte'), {
			target: { value: 'Proveedor prueba' }
		});
		await fireEvent.click(within(dialog).getByRole('button', { name: 'Reponer' }));

		await new Promise((resolve) => setTimeout(resolve, 80));
		expect(screen.getByRole('dialog', { name: 'Reponer stock' })).toBeInTheDocument();
	});
});
