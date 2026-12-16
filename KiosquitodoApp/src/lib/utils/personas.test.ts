import { describe, expect, it } from 'vitest';
import {
	limpiarNombrePersona,
	normalizarNombrePersona,
	personasSimilares,
	sonNombresSimilares
} from './personas';

describe('personas', () => {
	it('limpia y normaliza ignorando mayúsculas, acentos y espacios', () => {
		expect(limpiarNombrePersona('  Ana   María  ')).toBe('Ana María');
		expect(normalizarNombrePersona('  JOSÉ   Pérez ')).toBe('jose perez');
		expect(normalizarNombrePersona('Jose Perez')).toBe('jose perez');
		expect(normalizarNombrePersona('Pepe')).not.toBe(normalizarNombrePersona('Pepito'));
	});

	it('detecta nombres parecidos para avisar antes de crear duplicados', () => {
		expect(sonNombresSimilares('Pepe', 'Pepito')).toBe(true);
		expect(sonNombresSimilares('Pepe', 'PEPA')).toBe(true);
		expect(sonNombresSimilares('Ana', 'Ana Pérez')).toBe(true);
		expect(sonNombresSimilares('José', 'Jose')).toBe(false);
		expect(sonNombresSimilares('Pepe', 'José')).toBe(false);
	});

	it('devuelve las personas similares del catálogo ordenadas', () => {
		const catalogo = [
			{ id: 1, nombre: 'Pepe' },
			{ id: 2, nombre: 'Pepito' },
			{ id: 3, nombre: 'José' }
		];
		expect(personasSimilares('Pepa', catalogo).map((p) => p.nombre)).toEqual([
			'Pepe',
			'Pepito'
		]);
		expect(personasSimilares('  ', catalogo)).toEqual([]);
		expect(personasSimilares('José', catalogo)).toEqual([]);
	});
});
