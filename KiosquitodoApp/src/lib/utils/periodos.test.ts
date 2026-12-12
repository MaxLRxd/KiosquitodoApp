import { describe, expect, it } from 'vitest';
import {
	etiquetaPeriodo,
	fechaLocalIso,
	parsearFechaLocal,
	rangoPeriodo,
	sumarPeriodo,
	validarFechaIso
} from './periodos';

function fecha(anio: number, mes: number, dia: number): Date {
	return new Date(anio, mes - 1, dia);
}

describe('períodos de finanzas', () => {
	it('día: el rango es el mismo día', () => {
		expect(rangoPeriodo('dia', fecha(2026, 11, 27))).toEqual({
			inicio: '2026-11-27',
			fin: '2026-11-27'
		});
	});

	it('semana: lunes a domingo', () => {
		// 27/11/2026 es viernes.
		expect(rangoPeriodo('semana', fecha(2026, 11, 27))).toEqual({
			inicio: '2026-11-23',
			fin: '2026-11-29'
		});
	});

	it('mes: completo, incluso febrero bisiesto', () => {
		expect(rangoPeriodo('mes', fecha(2024, 2, 10))).toEqual({
			inicio: '2024-02-01',
			fin: '2024-02-29'
		});
	});

	it('trimestre calendario', () => {
		expect(rangoPeriodo('trimestre', fecha(2026, 11, 27))).toEqual({
			inicio: '2026-10-01',
			fin: '2026-12-31'
		});
	});

	it('cuatrimestre calendario', () => {
		expect(rangoPeriodo('cuatrimestre', fecha(2026, 11, 27))).toEqual({
			inicio: '2026-09-01',
			fin: '2026-12-31'
		});
		expect(rangoPeriodo('cuatrimestre', fecha(2026, 1, 5))).toEqual({
			inicio: '2026-01-01',
			fin: '2026-04-30'
		});
	});

	it('navega hacia atrás y adelante', () => {
		expect(sumarPeriodo('dia', '2026-11-27', 1)).toBe('2026-11-28');
		expect(sumarPeriodo('semana', '2026-11-27', -1)).toBe('2026-11-20');
		expect(sumarPeriodo('mes', '2026-01-15', -1)).toBe('2025-12-01');
		expect(sumarPeriodo('trimestre', '2026-11-27', 1)).toBe('2027-02-01');
		expect(sumarPeriodo('cuatrimestre', '2026-11-27', 1)).toBe('2027-03-01');
	});

	it('parsea fechas como locales, sin desfase UTC', () => {
		expect(fechaLocalIso(parsearFechaLocal('2026-11-27'))).toBe('2026-11-27');
	});

	it('genera etiquetas legibles', () => {
		expect(etiquetaPeriodo('dia', { inicio: '2026-11-27', fin: '2026-11-27' })).toBe(
			'27/11/2026'
		);
		expect(etiquetaPeriodo('mes', { inicio: '2026-11-01', fin: '2026-11-30' })).toBe(
			'noviembre 2026'
		);
		expect(etiquetaPeriodo('trimestre', { inicio: '2026-10-01', fin: '2026-12-31' })).toContain(
			'T4 2026'
		);
		expect(
			etiquetaPeriodo('cuatrimestre', { inicio: '2026-09-01', fin: '2026-12-31' })
		).toContain('C3 2026');
	});

	it('cruza el cambio de año en la semana', () => {
		expect(rangoPeriodo('semana', fecha(2027, 1, 1))).toEqual({
			inicio: '2026-12-28',
			fin: '2027-01-03'
		});
		expect(sumarPeriodo('semana', '2026-12-28', 1)).toBe('2027-01-04');
	});

	it('calcula los trimestres Q1, Q2 y Q3', () => {
		expect(rangoPeriodo('trimestre', fecha(2026, 1, 15))).toEqual({
			inicio: '2026-01-01',
			fin: '2026-03-31'
		});
		expect(rangoPeriodo('trimestre', fecha(2026, 4, 15))).toEqual({
			inicio: '2026-04-01',
			fin: '2026-06-30'
		});
		expect(rangoPeriodo('trimestre', fecha(2026, 7, 15))).toEqual({
			inicio: '2026-07-01',
			fin: '2026-09-30'
		});
	});

	it('calcula el segundo cuatrimestre', () => {
		expect(rangoPeriodo('cuatrimestre', fecha(2026, 5, 10))).toEqual({
			inicio: '2026-05-01',
			fin: '2026-08-31'
		});
	});

	it('rechaza fechas inexistentes y formatos inválidos', () => {
		expect(() => parsearFechaLocal('2026-02-30')).toThrow('La fecha debe tener formato');
		expect(() => parsearFechaLocal('2026-1-05')).toThrow('La fecha debe tener formato');
		expect(validarFechaIso('2024-02-29')).toBeNull();
		expect(validarFechaIso('2026-02-30')).toBe('La fecha debe tener formato YYYY-MM-DD');
	});

	it('acepta delta cero y negativos', () => {
		expect(sumarPeriodo('dia', '2026-11-27', 0)).toBe('2026-11-27');
		expect(sumarPeriodo('mes', '2026-03-15', 0)).toBe('2026-03-01');
		expect(sumarPeriodo('trimestre', '2026-01-15', -1)).toBe('2025-10-01');
		expect(sumarPeriodo('cuatrimestre', '2026-01-15', -1)).toBe('2025-09-01');
	});
});
