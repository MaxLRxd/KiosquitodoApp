import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { InfoActualizacion } from '$lib/types';

const api = vi.hoisted(() => ({
	buscarActualizacion: vi.fn(),
	estadoActualizacion: vi.fn(),
	instalarActualizacion: vi.fn()
}));

vi.mock('$lib/api', () => api);
vi.mock('@tauri-apps/api/core', () => ({ isTauri: () => false }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

import {
	actualizaciones,
	descartarActualizacion,
	instalarActualizacionDisponible,
	verificarActualizaciones
} from './actualizaciones.svelte';

const disponible: InfoActualizacion = {
	version_actual: '0.1.0',
	version_nueva: '0.2.0',
	notas: 'Correcciones varias',
	fecha: '2026-11-27T10:00:00Z'
};

describe('store de actualizaciones', () => {
	beforeEach(() => {
		actualizaciones.estado = null;
		actualizaciones.disponible = null;
		actualizaciones.buscando = false;
		actualizaciones.instalando = false;
		actualizaciones.descargado = 0;
		actualizaciones.total = null;
		actualizaciones.error = null;
		actualizaciones.resultado = null;
		actualizaciones.modalVisible = false;
		vi.clearAllMocks();
	});

	it('una verificación manual informa la versión nueva sin abrir el modal', async () => {
		api.buscarActualizacion.mockResolvedValue(disponible);

		await verificarActualizaciones(true);

		expect(actualizaciones.disponible).toEqual(disponible);
		expect(actualizaciones.resultado).toContain('0.2.0');
		expect(actualizaciones.modalVisible).toBe(false);
		expect(actualizaciones.buscando).toBe(false);
	});

	it('una verificación automática abre el modal', async () => {
		api.buscarActualizacion.mockResolvedValue(disponible);

		await verificarActualizaciones(false);

		expect(actualizaciones.modalVisible).toBe(true);
		expect(actualizaciones.resultado).toBeNull();
	});

	it('sin versión nueva deja la app al día', async () => {
		api.buscarActualizacion.mockResolvedValue(null);

		await verificarActualizaciones(true);

		expect(actualizaciones.disponible).toBeNull();
		expect(actualizaciones.resultado).toBe('Ya tenés la última versión');
	});

	it('un fallo de red queda como error visible', async () => {
		api.buscarActualizacion.mockRejectedValue(new Error('sin conexión'));

		await verificarActualizaciones(true);

		expect(actualizaciones.error).toBe('sin conexión');
		expect(actualizaciones.resultado).toBeNull();
		expect(actualizaciones.buscando).toBe(false);
	});

	it('instalar limpia la versión disponible y deja el resultado', async () => {
		actualizaciones.disponible = disponible;
		api.instalarActualizacion.mockResolvedValue('0.2.0');

		await instalarActualizacionDisponible();

		expect(actualizaciones.disponible).toBeNull();
		expect(actualizaciones.modalVisible).toBe(false);
		expect(actualizaciones.resultado).toContain('0.2.0');
		expect(actualizaciones.instalando).toBe(false);
	});

	it('no instala si no hay versión disponible', async () => {
		await instalarActualizacionDisponible();

		expect(api.instalarActualizacion).not.toHaveBeenCalled();
	});

	it('descartar solo oculta el modal y conserva la versión', () => {
		actualizaciones.disponible = disponible;
		actualizaciones.modalVisible = true;

		descartarActualizacion();

		expect(actualizaciones.modalVisible).toBe(false);
		expect(actualizaciones.disponible).toEqual(disponible);
	});
});
