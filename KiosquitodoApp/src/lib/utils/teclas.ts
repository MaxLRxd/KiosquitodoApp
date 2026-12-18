export interface Modulo {
	tecla: string;
	ruta: string;
	nombre: string;
}

export const MODULOS: Modulo[] = [
	{ tecla: 'F1', ruta: '/', nombre: 'POS' },
	{ tecla: 'F2', ruta: '/devoluciones', nombre: 'Ventas' },
	{ tecla: 'F3', ruta: '/fiados', nombre: 'Fiados' },
	{ tecla: 'F4', ruta: '/conciliacion', nombre: 'Mercado Pago' },
	{ tecla: 'F5', ruta: '/cierre', nombre: 'Caja' },
	{ tecla: 'F6', ruta: '/finanzas', nombre: 'Finanzas' },
	{ tecla: 'F7', ruta: '/inventario', nombre: 'Inventario' },
	{ tecla: 'F8', ruta: '/configuracion', nombre: 'Configuración' }
];