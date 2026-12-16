import type { Persona } from '$lib/types';

/** Deja el nombre visible con espacios colapsados, igual que el backend. */
export function limpiarNombrePersona(nombre: string): string {
	return nombre.trim().replace(/\s+/g, ' ');
}

/** Clave única sin mayúsculas, acentos ni espacios repetidos. */
export function normalizarNombrePersona(nombre: string): string {
	return limpiarNombrePersona(nombre)
		.normalize('NFD')
		.replace(/[\u0300-\u036f]/g, '')
		.toLocaleLowerCase('es');
}

/** Distancia mínima de ediciones entre dos textos. */
function distanciaEdicion(a: string, b: string): number {
	const fila = Array.from({ length: b.length + 1 }, (_, i) => i);
	for (let i = 1; i <= a.length; i++) {
		let anterior = fila[0];
		fila[0] = i;
		for (let j = 1; j <= b.length; j++) {
			const actual = fila[j];
			const costo = a[i - 1] === b[j - 1] ? 0 : 1;
			fila[j] = Math.min(fila[j] + 1, fila[j - 1] + 1, anterior + costo);
			anterior = actual;
		}
	}
	return fila[b.length];
}

function prefijoComun(a: string, b: string): number {
	let i = 0;
	while (i < a.length && i < b.length && a[i] === b[i]) i++;
	return i;
}

/** Dos claves normalizadas se consideran parecidas (no equivalentes). */
export function sonNombresSimilares(a: string, b: string): boolean {
	const claveA = normalizarNombrePersona(a);
	const claveB = normalizarNombrePersona(b);
	if (!claveA || !claveB || claveA === claveB) return false;

	// «Ana» y «Ana Pérez» probablemente sean la misma persona.
	if (claveA.startsWith(`${claveB} `) || claveB.startsWith(`${claveA} `)) return true;

	const primeraA = claveA.split(' ')[0];
	const primeraB = claveB.split(' ')[0];
	if (primeraA === primeraB && primeraA.length >= 3) return true;

	const minima = Math.min(claveA.length, claveB.length);
	const umbral = minima <= 3 ? 1 : 2;
	if (distanciaEdicion(claveA, claveB) <= umbral) return true;

	// Errores de tipeo o diminutivos con la misma raíz: «Pepe» / «Pepito».
	const prefijo = prefijoComun(claveA, claveB);
	return prefijo >= 3 && prefijo >= Math.ceil(minima * 0.6);
}

/** Personas del catálogo con un nombre parecido al indicado. */
export function personasSimilares(nombre: string, personas: Persona[]): Persona[] {
	const clave = normalizarNombrePersona(nombre);
	if (!clave) return [];
	return ordenarPersonas(
		personas.filter(
			(persona) =>
				normalizarNombrePersona(persona.nombre) !== clave &&
				sonNombresSimilares(persona.nombre, nombre)
		)
	);
}

/** Orden alfabético estable para selectores y catálogos. */
export function ordenarPersonas(personas: Persona[]): Persona[] {
	return [...personas].sort(
		(a, b) =>
			normalizarNombrePersona(a.nombre).localeCompare(normalizarNombrePersona(b.nombre), 'es') ||
			a.id - b.id
	);
}
