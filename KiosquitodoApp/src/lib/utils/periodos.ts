import type { TipoPeriodo } from '$lib/types';

export interface RangoPeriodo {
	inicio: string; // YYYY-MM-DD
	fin: string; // YYYY-MM-DD
}

const MESES = [
	'enero',
	'febrero',
	'marzo',
	'abril',
	'mayo',
	'junio',
	'julio',
	'agosto',
	'septiembre',
	'octubre',
	'noviembre',
	'diciembre'
];

/** Fecha local en `YYYY-MM-DD` (sin pasar por UTC). */
export function fechaLocalIso(fecha: Date): string {
	const pad = (n: number) => String(n).padStart(2, '0');
	return `${fecha.getFullYear()}-${pad(fecha.getMonth() + 1)}-${pad(fecha.getDate())}`;
}

export const MENSAJE_FECHA_INVALIDA = 'La fecha debe tener formato YYYY-MM-DD';

/** Parsea `YYYY-MM-DD` como fecha local (evita el desfase de `new Date(str)`). */
export function parsearFechaLocal(fecha: string): Date {
	const coincidencia = /^(\d{4})-(\d{2})-(\d{2})$/.exec(fecha.trim());
	if (!coincidencia) throw new Error(MENSAJE_FECHA_INVALIDA);
	const anio = Number(coincidencia[1]);
	const mes = Number(coincidencia[2]);
	const dia = Number(coincidencia[3]);
	const resultado = new Date(anio, mes - 1, dia);
	if (
		resultado.getFullYear() !== anio ||
		resultado.getMonth() !== mes - 1 ||
		resultado.getDate() !== dia
	) {
		throw new Error(MENSAJE_FECHA_INVALIDA);
	}
	return resultado;
}

export function validarFechaIso(fecha: string): string | null {
	try {
		parsearFechaLocal(fecha);
		return null;
	} catch {
		return MENSAJE_FECHA_INVALIDA;
	}
}

function sumarDias(fecha: Date, dias: number): Date {
	return new Date(fecha.getFullYear(), fecha.getMonth(), fecha.getDate() + dias);
}

/** Primer y último día del período que contiene `referencia`. */
export function rangoPeriodo(tipo: TipoPeriodo, referencia: Date): RangoPeriodo {
	const anio = referencia.getFullYear();
	const mes = referencia.getMonth();

	let inicio: Date;
	let fin: Date;

	switch (tipo) {
		case 'dia':
			inicio = new Date(anio, mes, referencia.getDate());
			fin = inicio;
			break;
		case 'semana': {
			const diasDesdeLunes = (referencia.getDay() + 6) % 7;
			inicio = sumarDias(referencia, -diasDesdeLunes);
			fin = sumarDias(inicio, 6);
			break;
		}
		case 'mes':
			inicio = new Date(anio, mes, 1);
			fin = new Date(anio, mes + 1, 0);
			break;
		case 'trimestre': {
			const trimestre = Math.floor(mes / 3);
			inicio = new Date(anio, trimestre * 3, 1);
			fin = new Date(anio, trimestre * 3 + 3, 0);
			break;
		}
		case 'cuatrimestre': {
			const cuatrimestre = Math.floor(mes / 4);
			inicio = new Date(anio, cuatrimestre * 4, 1);
			fin = new Date(anio, cuatrimestre * 4 + 4, 0);
			break;
		}
	}

	return { inicio: fechaLocalIso(inicio), fin: fechaLocalIso(fin) };
}

/** Mueve la referencia un período hacia atrás (`delta < 0`) o adelante. */
export function sumarPeriodo(tipo: TipoPeriodo, referencia: string, delta: number): string {
	const fecha = parsearFechaLocal(referencia);
	const anio = fecha.getFullYear();
	const mes = fecha.getMonth();

	switch (tipo) {
		case 'dia':
			return fechaLocalIso(sumarDias(fecha, delta));
		case 'semana':
			return fechaLocalIso(sumarDias(fecha, delta * 7));
		case 'mes':
			return fechaLocalIso(new Date(anio, mes + delta, 1));
		case 'trimestre':
			return fechaLocalIso(new Date(anio, mes + delta * 3, 1));
		case 'cuatrimestre':
			return fechaLocalIso(new Date(anio, mes + delta * 4, 1));
	}
}

function ddmm(fecha: string): string {
	const [anio, mes, dia] = fecha.split('-');
	return `${dia}/${mes}/${anio}`;
}

/** Etiqueta legible del rango para el encabezado. */
export function etiquetaPeriodo(tipo: TipoPeriodo, rango: RangoPeriodo): string {
	const inicio = parsearFechaLocal(rango.inicio);
	const fin = parsearFechaLocal(rango.fin);
	const anio = inicio.getFullYear();

	switch (tipo) {
		case 'dia':
			return ddmm(rango.inicio);
		case 'semana':
			return `${String(inicio.getDate()).padStart(2, '0')}/${String(
				inicio.getMonth() + 1
			).padStart(2, '0')} – ${ddmm(rango.fin)}`;
		case 'mes':
			return `${MESES[inicio.getMonth()]} ${anio}`;
		case 'trimestre': {
			const trimestre = Math.floor(inicio.getMonth() / 3) + 1;
			return `T${trimestre} ${anio} · ${MESES[inicio.getMonth()].slice(0, 3)}–${MESES[
				fin.getMonth()
			].slice(0, 3)}`;
		}
		case 'cuatrimestre': {
			const cuatrimestre = Math.floor(inicio.getMonth() / 4) + 1;
			return `C${cuatrimestre} ${anio} · ${MESES[inicio.getMonth()].slice(0, 3)}–${MESES[
				fin.getMonth()
			].slice(0, 3)}`;
		}
	}
}
