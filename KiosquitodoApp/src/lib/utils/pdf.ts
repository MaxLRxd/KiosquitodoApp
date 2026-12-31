import fontkit from '@pdf-lib/fontkit';
import { PDFDocument, rgb, type PDFFont, type PDFPage } from 'pdf-lib';
import { isTauri } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { writeFile } from '@tauri-apps/plugin-fs';

/** Tamaño A4 horizontal y márgenes de la tabla. */
const ANCHO_PAGINA = 842;
const ALTO_PAGINA = 595;
const MARGEN = 32;
const ALTURA_PIE = 22;

const FUENTE_URL = '/fonts/DejaVuSans.ttf';

export type AlineacionColumna = 'left' | 'center' | 'right';

export interface OpcionesPdfTabla {
	titulo: string;
	subtitulo?: string;
	columnas: string[];
	filas: string[][];
	/** Pesos relativos del ancho de cada columna. */
	anchoPorColumna?: number[];
	alineacionPorColumna?: AlineacionColumna[];
	/** Solo para tests: evita descargar la fuente desde `/fonts`. */
	fuenteBytes?: Uint8Array;
	fechaEmision?: Date;
}

let fuenteCache: Promise<Uint8Array> | null = null;

/** Descarga (una sola vez) la fuente DejaVuSans usada para tildes y eñes. */
export function cargarFuentePdf(): Promise<Uint8Array> {
	if (!fuenteCache) {
		fuenteCache = fetch(FUENTE_URL)
			.then((respuesta) => {
				if (!respuesta.ok) {
					throw new Error(`No se pudo cargar la fuente del PDF (HTTP ${respuesta.status})`);
				}
				return respuesta.arrayBuffer();
			})
			.then((buffer) => new Uint8Array(buffer))
			.catch((error) => {
				fuenteCache = null;
				throw error;
			});
	}
	return fuenteCache;
}

function limpiarTexto(texto: string): string {
	return texto
		.replace(/\r/g, '')
		.replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F]/g, '');
}

/** Parte `texto` en líneas que entran en `anchoMaximo`, respetando `\n`. */
function envolverTexto(
	texto: string,
	fuente: PDFFont,
	tamano: number,
	anchoMaximo: number
): string[] {
	const lineas: string[] = [];
	for (const parrafo of limpiarTexto(texto).split('\n')) {
		const palabras = parrafo.split(/\s+/).filter(Boolean);
		if (palabras.length === 0) {
			lineas.push('');
			continue;
		}
		let actual = '';
		for (const palabra of palabras) {
			const candidata = actual ? `${actual} ${palabra}` : palabra;
			if (fuente.widthOfTextAtSize(candidata, tamano) <= anchoMaximo) {
				actual = candidata;
				continue;
			}
			if (actual) {
				lineas.push(actual);
				actual = '';
			}
			if (fuente.widthOfTextAtSize(palabra, tamano) <= anchoMaximo) {
				actual = palabra;
				continue;
			}
			// Palabra más ancha que la columna (p. ej. un código muy largo): cortar.
			let resto = palabra;
			while (resto.length > 0) {
				let corte = resto.length;
				while (corte > 1 && fuente.widthOfTextAtSize(resto.slice(0, corte), tamano) > anchoMaximo) {
					corte -= 1;
				}
				lineas.push(resto.slice(0, corte));
				resto = resto.slice(corte);
			}
		}
		if (actual) lineas.push(actual);
	}
	return lineas.length > 0 ? lineas : [''];
}

function normalizarAnchos(
	cantidad: number,
	pesos: number[] | undefined,
	anchoDisponible: number
): number[] {
	const validos =
		pesos && pesos.length === cantidad && pesos.every((p) => Number.isFinite(p) && p > 0);
	const base = validos ? (pesos as number[]) : Array.from({ length: cantidad }, () => 1);
	const total = base.reduce((acc, p) => acc + p, 0);
	return base.map((p) => (p / total) * anchoDisponible);
}

function fechaEmisionLegible(fecha: Date): string {
	return fecha.toLocaleString('es-AR', {
		day: '2-digit',
		month: '2-digit',
		year: 'numeric',
		hour: '2-digit',
		minute: '2-digit'
	});
}

/**
 * Genera un PDF A4 horizontal con encabezado, tabla con filas alternas,
 * paginación automática con encabezado repetido y pie "Página X de Y".
 */
export async function crearPdfTabla(opciones: OpcionesPdfTabla): Promise<Uint8Array> {
	const {
		titulo,
		subtitulo = '',
		columnas,
		filas,
		anchoPorColumna,
		alineacionPorColumna = [],
		fechaEmision = new Date()
	} = opciones;

	const fuenteBytes = opciones.fuenteBytes ?? (await cargarFuentePdf());
	const pdf = await PDFDocument.create();
	pdf.registerFontkit(fontkit);
	pdf.setTitle(titulo);
	pdf.setCreator('KiosquitodoApp');
	pdf.setCreationDate(fechaEmision);

	const fuente = await pdf.embedFont(fuenteBytes, { subset: true });
	const cantidadColumnas = Math.max(
		columnas.length,
		anchoPorColumna?.length ?? 0,
		...filas.map((f) => f.length)
	);
	const encabezados = Array.from(
		{ length: cantidadColumnas },
		(_, i) => columnas[i] ?? ''
	);
	const anchoTabla = ANCHO_PAGINA - MARGEN * 2;
	const anchos = normalizarAnchos(cantidadColumnas, anchoPorColumna, anchoTabla);
	const xColumnas = anchos.reduce<number[]>((xs, ancho, i) => {
		xs.push(i === 0 ? MARGEN : xs[i - 1] + anchos[i - 1]);
		return xs;
	}, []);

	const tamanoTexto = 7.2;
	const tamanoEncabezadoTabla = 7.2;
	const altoLinea = tamanoTexto * 1.32;
	const rellenoCelda = 5;
	const altoEncabezadoTabla = 20;
	const colorTexto = rgb(0.12, 0.16, 0.22);
	const colorTenue = rgb(0.35, 0.41, 0.49);
	const colorBorde = rgb(0.84, 0.87, 0.91);
	const colorFilaAlterna = rgb(0.965, 0.973, 0.985);
	const colorCabecera = rgb(0.18, 0.22, 0.3);

	let pagina: PDFPage = pdf.addPage([ANCHO_PAGINA, ALTO_PAGINA]);

	const dibujarCabeceraDocumento = (): number => {
		pagina.drawText(limpiarTexto(titulo), {
			x: MARGEN,
			y: ALTO_PAGINA - MARGEN - 14,
			size: 15,
			font: fuente,
			color: colorTexto
		});
		let y = ALTO_PAGINA - MARGEN - 28;
		if (subtitulo) {
			pagina.drawText(limpiarTexto(subtitulo).slice(0, 160), {
				x: MARGEN,
				y: y - 2,
				size: 8.5,
				font: fuente,
				color: colorTenue
			});
			y -= 14;
		}
		const emision = `Emitido: ${fechaEmisionLegible(fechaEmision)}`;
		const anchoEmision = fuente.widthOfTextAtSize(emision, 7.5);
		pagina.drawText(emision, {
			x: ANCHO_PAGINA - MARGEN - anchoEmision,
			y: ALTO_PAGINA - MARGEN - 8,
			size: 7.5,
			font: fuente,
			color: colorTenue
		});
		return y - 10;
	};

	const dibujarEncabezadoTabla = (ySuperior: number): number => {
		pagina.drawRectangle({
			x: MARGEN,
			y: ySuperior - altoEncabezadoTabla,
			width: anchoTabla,
			height: altoEncabezadoTabla,
			color: colorCabecera
		});
		encabezados.forEach((texto, i) => {
			const alineacion = alineacionPorColumna[i] ?? 'left';
			const contenido = envolverTexto(texto, fuente, tamanoEncabezadoTabla, anchos[i] - 6)[0];
			const anchoTexto = fuente.widthOfTextAtSize(contenido, tamanoEncabezadoTabla);
			const x =
				alineacion === 'right'
					? xColumnas[i] + anchos[i] - 3 - anchoTexto
					: alineacion === 'center'
						? xColumnas[i] + (anchos[i] - anchoTexto) / 2
						: xColumnas[i] + 3;
			pagina.drawText(contenido, {
				x,
				y: ySuperior - altoEncabezadoTabla + 6.5,
				size: tamanoEncabezadoTabla,
				font: fuente,
				color: rgb(1, 1, 1)
			});
		});
		return ySuperior - altoEncabezadoTabla;
	};

	let ySuperior = dibujarCabeceraDocumento();
	ySuperior = dibujarEncabezadoTabla(ySuperior);

	const nuevaPagina = (): void => {
		pagina = pdf.addPage([ANCHO_PAGINA, ALTO_PAGINA]);
		const tituloContinuacion = `${limpiarTexto(titulo)} (continuación)`;
		pagina.drawText(tituloContinuacion, {
			x: MARGEN,
			y: ALTO_PAGINA - MARGEN - 10,
			size: 10,
			font: fuente,
			color: colorTexto
		});
		ySuperior = dibujarEncabezadoTabla(ALTO_PAGINA - MARGEN - 20);
	};

	if (filas.length === 0) {
		pagina.drawText('Sin datos para el rango seleccionado.', {
			x: MARGEN + 4,
			y: ySuperior - 18,
			size: 9,
			font: fuente,
			color: colorTenue
		});
	} else {
		filas.forEach((fila, indiceFila) => {
			const celdas = encabezados.map((_, i) => String(fila[i] ?? ''));
			const lineasPorCelda = celdas.map((celda, i) =>
				envolverTexto(celda, fuente, tamanoTexto, anchos[i] - 6)
			);
			const maxLineas = Math.max(1, ...lineasPorCelda.map((l) => l.length));
			const altoFila = maxLineas * altoLinea + rellenoCelda * 2;

			// Si la fila no entra, se abre una página nueva antes de dibujarla.
			if (ySuperior - altoFila < MARGEN + ALTURA_PIE) {
				nuevaPagina();
			}

			const yInferiorFila = ySuperior - altoFila;
			if (indiceFila % 2 === 1) {
				pagina.drawRectangle({
					x: MARGEN,
					y: yInferiorFila,
					width: anchoTabla,
					height: altoFila,
					color: colorFilaAlterna
				});
			}
			pagina.drawLine({
				start: { x: MARGEN, y: yInferiorFila },
				end: { x: MARGEN + anchoTabla, y: yInferiorFila },
				thickness: 0.4,
				color: colorBorde
			});

			lineasPorCelda.forEach((lineas, i) => {
				const alineacion = alineacionPorColumna[i] ?? 'left';
				lineas.forEach((linea, j) => {
					if (!linea) return;
					const anchoTexto = fuente.widthOfTextAtSize(linea, tamanoTexto);
					const x =
						alineacion === 'right'
							? xColumnas[i] + anchos[i] - 3 - anchoTexto
							: alineacion === 'center'
								? xColumnas[i] + (anchos[i] - anchoTexto) / 2
								: xColumnas[i] + 3;
					const lineaBase = ySuperior - rellenoCelda - (j + 1) * altoLinea + 1.8;
					pagina.drawText(linea, {
						x,
						y: lineaBase,
						size: tamanoTexto,
						font: fuente,
						color: colorTexto
					});
				});
			});

			ySuperior = yInferiorFila;
		});
	}

	const paginas = pdf.getPages();
	paginas.forEach((p, i) => {
		p.drawLine({
			start: { x: MARGEN, y: MARGEN + 8 },
			end: { x: ANCHO_PAGINA - MARGEN, y: MARGEN + 8 },
			thickness: 0.4,
			color: colorBorde
		});
		const pieIzquierdo = 'KiosquitodoApp';
		p.drawText(pieIzquierdo, {
			x: MARGEN,
			y: MARGEN - 2,
			size: 7,
			font: fuente,
			color: colorTenue
		});
		const pieDerecho = `Página ${i + 1} de ${paginas.length}`;
		const anchoPie = fuente.widthOfTextAtSize(pieDerecho, 7);
		p.drawText(pieDerecho, {
			x: ANCHO_PAGINA - MARGEN - anchoPie,
			y: MARGEN - 2,
			size: 7,
			font: fuente,
			color: colorTenue
		});
	});

	return pdf.save();
}

/**
 * Guarda un PDF: en Tauri abre el diálogo nativo y escribe el archivo; en
 * navegador lo descarga con un Blob. Devuelve `false` si se canceló el diálogo.
 */
export async function guardarPdf(bytes: Uint8Array, nombreArchivo: string): Promise<boolean> {
	if (isTauri()) {
		const ruta = await save({
			defaultPath: nombreArchivo,
			filters: [{ name: 'PDF', extensions: ['pdf'] }]
		});
		if (!ruta) return false;
		await writeFile(ruta, bytes);
		return true;
	}
	const copia = new Uint8Array(bytes);
	const blob = new Blob([copia.buffer], { type: 'application/pdf' });
	const url = URL.createObjectURL(blob);
	const enlace = document.createElement('a');
	enlace.href = url;
	enlace.download = nombreArchivo;
	enlace.click();
	URL.revokeObjectURL(url);
	return true;
}
