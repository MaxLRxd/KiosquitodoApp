/** Formatea centavos (i64 del backend) como pesos argentinos para la UI. */
export function formatearPesos(centavos: number): string {
	return (centavos / 100).toLocaleString('es-AR', { style: 'currency', currency: 'ARS' });
}

/** Convierte una cadena ingresada por el operador (decimal con coma o punto) a centavos. */
export function parsearCentavos(cadena: string): number | null {
	let normalizada = cadena.trim().replace(/\s/g, '');
	if (normalizada === '') return null;
	if (!/^\d+(?:[.,]\d+)*$/.test(normalizada)) return null;

	const partes = normalizada.split(/[.,]/);
	if (partes.length > 1) {
		const miles = !normalizada.includes(',') && partes.slice(1).every((p) => p.length === 3);
		if (miles) {
			normalizada = partes.join('');
		} else if (normalizada.includes(',')) {
			if ((normalizada.match(/,/g) ?? []).length !== 1) return null;
			normalizada = normalizada.replace(/\./g, '').replace(',', '.');
		}
	}

	const valor = Number(normalizada);
	if (!Number.isFinite(valor) || valor < 0) return null;
	return Math.round(valor * 100);
}

export function centavosDesdePesos(cadena: string): number {
	return parsearCentavos(cadena) ?? 0;
}