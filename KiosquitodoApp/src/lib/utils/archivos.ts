import { isTauri } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { writeTextFile } from '@tauri-apps/plugin-fs';

/**
 * Guarda un CSV UTF-8 con BOM: en Tauri abre el diálogo nativo; en navegador
 * lo descarga con un Blob. Devuelve `false` si se canceló el diálogo.
 */
export async function guardarCsv(contenido: string, nombreArchivo: string): Promise<boolean> {
	const conBom = '\uFEFF' + contenido;
	if (isTauri()) {
		const ruta = await save({
			defaultPath: nombreArchivo,
			filters: [{ name: 'CSV', extensions: ['csv'] }]
		});
		if (!ruta) return false;
		await writeTextFile(ruta, conBom);
		return true;
	}
	const blob = new Blob([conBom], { type: 'text/csv;charset=utf-8' });
	const url = URL.createObjectURL(blob);
	const enlace = document.createElement('a');
	enlace.href = url;
	enlace.download = nombreArchivo;
	enlace.click();
	URL.revokeObjectURL(url);
	return true;
}
