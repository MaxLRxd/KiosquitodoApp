#!/usr/bin/env node
/**
 * Genera el manifiesto `latest.json` que consume tauri-plugin-updater.
 *
 * Requiere haber corrido antes un build de release con firma:
 *   npm run release
 *
 * Uso:
 *   node scripts/generar-latest.mjs [--notes "texto"] [--base-url URL] [--out ruta]
 *
 * Variables de entorno equivalentes: RELEASE_NOTES, RELEASE_BASE_URL, RELEASE_OUT.
 * El manifiesto se escribe por defecto en `src-tauri/target/release/bundle/latest.json`.
 */
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const raiz = resolve(import.meta.dirname, '..');
const bundleDir = join(raiz, 'src-tauri', 'target', 'release', 'bundle');

function leerArgumento(nombre, defecto) {
	const indice = process.argv.indexOf(`--${nombre}`);
	if (indice !== -1 && process.argv[indice + 1]) return process.argv[indice + 1];
	return defecto;
}

const notas = leerArgumento('notes', process.env.RELEASE_NOTES ?? '');
const baseUrl = leerArgumento(
	'base-url',
	process.env.RELEASE_BASE_URL ??
		'https://github.com/MaxLRxd/KiosquitodoApp/releases/latest/download'
).replace(/\/+$/, '');
const salida = resolve(raiz, leerArgumento('out', join(bundleDir, 'latest.json')));

const conf = JSON.parse(readFileSync(join(raiz, 'src-tauri', 'tauri.conf.json'), 'utf8'));
const version = conf.version;
if (!version) {
	console.error('tauri.conf.json no define "version".');
	process.exit(1);
}

/** Busca el instalador NSIS (preferido) y su firma. */
function buscarInstalador() {
	const nsisDir = join(bundleDir, 'nsis');
	if (existsSync(nsisDir)) {
		const exe = readdirSync(nsisDir)
			.filter((nombre) => nombre.endsWith('-setup.exe'))
			.map((nombre) => join(nsisDir, nombre))
			.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
		if (exe && existsSync(`${exe}.sig`)) return { archivo: exe, firma: `${exe}.sig` };
	}

	const msiDir = join(bundleDir, 'msi');
	if (existsSync(msiDir)) {
		const msi = readdirSync(msiDir)
			.filter((nombre) => nombre.endsWith('.msi'))
			.map((nombre) => join(msiDir, nombre))
			.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
		if (msi && existsSync(`${msi}.sig`)) return { archivo: msi, firma: `${msi}.sig` };
	}

	return null;
}

const instalador = buscarInstalador();
if (!instalador) {
	console.error(
		'No se encontró un instalador firmado en src-tauri/target/release/bundle.\n' +
			'Corré primero: npm run release'
	);
	process.exit(1);
}

const nombreArchivo = instalador.archivo.split(/[\\/]/).pop();
const firma = readFileSync(instalador.firma, 'utf8').trim();
if (!firma) {
	console.error(`La firma ${instalador.firma} está vacía.`);
	process.exit(1);
}

const manifiesto = {
	version,
	notes: notas,
	pub_date: new Date().toISOString(),
	platforms: {
		'windows-x86_64': {
			signature: firma,
			url: `${baseUrl}/${encodeURIComponent(nombreArchivo)}`
		}
	}
};

writeFileSync(salida, `${JSON.stringify(manifiesto, null, 2)}\n`, 'utf8');

console.log(`Manifiesto generado: ${salida}`);
console.log(`Versión: ${version}`);
console.log(`Instalador: ${nombreArchivo}`);
console.log(`URL: ${manifiesto.platforms['windows-x86_64'].url}`);
console.log('');
console.log('Para publicar:');
console.log(`  1. Subí ${nombreArchivo} y su .sig a GitHub Releases (tag v${version}).`);
console.log(`  2. Subí ${salida.split(/[\\/]/).pop()} a la URL configurada en la app.`);
