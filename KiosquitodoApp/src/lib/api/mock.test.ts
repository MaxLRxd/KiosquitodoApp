import { describe, expect, it, beforeEach } from 'vitest';
import {
	ejecutarMock,
	MENSAJE_CAJA_CERRADA,
	MENSAJE_CAJA_CERRADA_DEVOLUCION,
	MENSAJE_CAJA_CERRADA_FIADO,
	mockActualizarProducto,
	mockAjustarStock,
	mockBuscarProductoPorBarcode,
	mockCajaEstaCerrada,
	mockCerrarCaja,
	crearVentaMock,
	mockCrearCategoria,
	mockCrearFiado,
	mockCrearFiados,
	mockCrearPersona,
	mockCrearProducto,
	mockEliminarFiado,
	mockEliminarProducto,
	mockListarFiados,
	mockListarPersonas,
	mockRenombrarPersona,
	mockUnificarPersonas,
	mockExportarCierresCsv,
	mockListarCategorias,
	mockListarCierres,
	mockListarDevoluciones,
	mockListarProductos,
	mockReabrirCaja,
	mockRegistrarPagoFiado,
	mockRegistrarDevolucion,
	mockRegistrarVenta,
	mockResumenDiario,
	reiniciarTiendaMock,
	tiendaMock,
	validarBarcode
} from './mock';
import type {
	ConfiguracionApp,
	Egreso,
	EstadoActualizacion,
	Fiado,
	ItemVenta,
	NuevoEgreso,
	NuevoFiado,
	NuevoProducto,
	NuevaVenta,
	Persona,
	PersonaFiados,
	Reposicion,
	ReposicionStock,
	ResultadoReversionReposicion,
	ResumenFinanzas,
	ResultadoReposicion,
	SaldoPeriodo
} from '$lib/types';

beforeEach(() => {
	reiniciarTiendaMock();
});

describe('mock: buscar producto por barcode', () => {
	it('encuentra un producto activo por su código', () => {
		const p = mockBuscarProductoPorBarcode('7790000000016');
		expect(p?.nombre).toBe('Coca-Cola 500ml');
	});

	it('limita en blancos y devuelve null si no existe o está inactivo', () => {
		expect(mockBuscarProductoPorBarcode(' 7790000000016 ')).not.toBeNull();
		expect(mockBuscarProductoPorBarcode('9999999999999')).toBeNull();
		tiendaMock.productos[0].activo = false;
		expect(mockBuscarProductoPorBarcode('7790000000016')).toBeNull();
	});

	it('resuelve al mismo producto por cualquiera de sus códigos', () => {
		const porPrimero = mockBuscarProductoPorBarcode('7790000000016');
		const porSegundo = mockBuscarProductoPorBarcode('7790000000054');
		expect(porPrimero?.nombre).toBe('Coca-Cola 500ml');
		expect(porSegundo?.id).toBe(porPrimero?.id);
		expect(porSegundo?.barcodes).toHaveLength(2);
	});

	it('no encuentra nada si el código está vacío', () => {
		expect(mockBuscarProductoPorBarcode('')).toBeNull();
		expect(mockBuscarProductoPorBarcode('   ')).toBeNull();
	});
});

describe('mock: listar productos', () => {
	it('filtra por nombre parcial sin distinguir mayúsculas', () => {
		const resultados = mockListarProductos('agua', null, 50, 0);
		expect(resultados.map((p) => p.nombre)).toEqual(['Agua sin gas 500ml']);
	});

	it('filtra por categoría', () => {
		const resultados = mockListarProductos('', 2, 50, 0);
		expect(resultados.map((p) => p.nombre)).toEqual(['Alfajor Jorgito']);
	});

	it('respeta límite y offset (paginación)', () => {
		expect(mockListarProductos('', null, 2, 0)).toHaveLength(2);
		expect(mockListarProductos('', null, 2, 2)).toHaveLength(2);
	});

	it('ordena por nombre ascendente', () => {
		const nombres = mockListarProductos('', null, 50, 0).map((p) => p.nombre);
		expect(nombres).toEqual([...nombres].sort((a, b) => a.localeCompare(b, 'es')));
	});

	it('no lista productos inactivos', () => {
		tiendaMock.productos[1].activo = false;
		const resultados = mockListarProductos('', null, 50, 0);
		expect(resultados.some((p) => p.id === 2)).toBe(false);
	});

	it('filtra por un código secundario', () => {
		const resultados = mockListarProductos('7790000000054', null, 50, 0);
		expect(resultados.map((p) => p.nombre)).toEqual(['Coca-Cola 500ml']);
	});
});

describe('mock: registrar venta', () => {
	function pedido(overrides: Partial<NuevaVenta> = {}): NuevaVenta {
		return {
			items: [{ producto_id: 1, cantidad: 2, precio_unitario: 180000 }],
			medio_pago: 'efectivo',
			monto_efectivo: 360000,
			monto_mp: 0,
			descripcion_mp: null,
			...overrides
		};
	}

	it('registra una venta en efectivo, asigna id/hora y descuenta stock', () => {
		const stockPrevio = tiendaMock.productos[0].stock;
		const venta = mockRegistrarVenta(pedido());
		expect(venta.id).toBe(1);
		expect(venta.total).toBe(360000);
		expect(venta.medio_pago).toBe('efectivo');
		expect(venta.items).toEqual([{ producto_id: 1, cantidad: 2, precio_unitario: 180000 }]);
		expect(venta.hora).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$/);
		expect(tiendaMock.productos[0].stock).toBe(stockPrevio - 2);
		expect(tiendaMock.ventas).toHaveLength(1);
	});

	it('rechaza una venta sin ítems', () => {
		expect(() => mockRegistrarVenta(pedido({ items: [] }))).toThrow(/al menos un ítem/);
	});

	it('rechaza monto en efectivo distinto del total', () => {
		expect(() => mockRegistrarVenta(pedido({ monto_efectivo: 100000 }))).toThrow(
			/El monto en efectivo debe coincidir/
		);
	});

	it('rechaza una venta en efectivo con monto de Mercado Pago', () => {
		expect(() =>
			mockRegistrarVenta(pedido({ monto_efectivo: 360000, monto_mp: 100 }))
		).toThrow(/no puede tener monto de Mercado Pago/);
	});

	it('rechaza una venta en MP con monto en efectivo', () => {
		expect(() =>
			mockRegistrarVenta(pedido({ medio_pago: 'mercado_pago', monto_mp: 360000, monto_efectivo: 100 }))
		).toThrow(/no puede tener monto en efectivo/);
	});

	it('acepta una venta mixta cuyos montos suman el total', () => {
		const venta = mockRegistrarVenta(
			pedido({
				medio_pago: 'mixto',
				monto_efectivo: 200000,
				monto_mp: 160000
			})
		);
		expect(venta.medio_pago).toBe('mixto');
		expect(venta.monto_efectivo).toBe(200000);
		expect(venta.monto_mp).toBe(160000);
	});

	it('rechaza una venta mixta cuya suma no coincide con el total', () => {
		expect(() =>
			mockRegistrarVenta(
				pedido({ medio_pago: 'mixto', monto_efectivo: 200000, monto_mp: 100000 })
			)
		).toThrow(/debe coincidir con el total/);
	});

	it('rechaza stock insuficiente y no persiste nada', () => {
		const stockPrevio = tiendaMock.productos[0].stock;
		const cantidad = stockPrevio + 5;
		const precioUnitario = 180000;
		expect(() =>
			mockRegistrarVenta(
				pedido({
					items: [{ producto_id: 1, cantidad, precio_unitario: precioUnitario }],
					monto_efectivo: cantidad * precioUnitario
				})
			)
		).toThrow(/Stock insuficiente/);
		expect(tiendaMock.productos[0].stock).toBe(stockPrevio);
		expect(tiendaMock.ventas).toHaveLength(0);
	});

	it('despacha por nombre de command vía ejecutarMock', async () => {
		const producto = await ejecutarMock<{ nombre: string } | null>('buscar_producto_por_barcode', {
			barcode: '7790000000023'
		});
		expect(producto?.nombre).toBe('Agua sin gas 500ml');

		const venta = await ejecutarMock<{ id: number }>('registrar_venta', { nueva: pedido() });
		expect(venta.id).toBeGreaterThan(0);

		await expect(ejecutarMock('comando_inexistente', {})).rejects.toThrow(/sin implementación/);
	});
});

describe('mock: validar barcode', () => {
	it('acepta EAN-8 (8), UPC-A (12) y EAN-13 (13) dígitos', () => {
		expect(validarBarcode('12345678')).toBe(true);
		expect(validarBarcode('123456789012')).toBe(true);
		expect(validarBarcode('7790001234567')).toBe(true);
	});

	it('rechaza vacío, longitud incorrecta o no numérico', () => {
		expect(validarBarcode('')).toBe(false);
		expect(validarBarcode('123')).toBe(false);
		expect(validarBarcode('123456789012345')).toBe(false);
		expect(validarBarcode('abcdefghijk')).toBe(false);
		expect(validarBarcode(null)).toBe(false);
	});
});

describe('mock: CRUD de productos', () => {
	function nuevo(overrides: Partial<NuevoProducto> = {}): NuevoProducto {
		return {
			nombre: 'Chocolate 70g',
			barcodes: ['7791112223334'],
			precio_venta: 150000,
			precio_costo: 105000,
			stock_inicial: 8,
			stock_minimo: 3,
			categoria_id: 2,
			...overrides
		};
	}

	it('crea un producto y asigna id/secuencia', () => {
		const creado = mockCrearProducto(nuevo());
		expect(creado.id).toBe(5);
		expect(creado.stock).toBe(8);
		expect(creado.activo).toBe(true);
		expect(tiendaMock.productos).toHaveLength(5);
	});

	it('rechaza datos inválidos por cada regla', () => {
		expect(() => mockCrearProducto(nuevo({ nombre: '  ' }))).toThrow(/nombre/);
		expect(() => mockCrearProducto(nuevo({ barcodes: ['123'] }))).toThrow(/barras/);
		expect(() => mockCrearProducto(nuevo({ precio_venta: 0 }))).toThrow(/precio de venta/);
		expect(() => mockCrearProducto(nuevo({ precio_costo: -1 }))).toThrow(/precio de costo/);
		expect(() => mockCrearProducto(nuevo({ stock_inicial: -2 }))).toThrow(/stock inicial/);
		expect(() => mockCrearProducto(nuevo({ stock_minimo: -1 }))).toThrow(/stock mínimo/);
	});

	it('rechaza barcode duplicado', () => {
		mockCrearProducto(nuevo());
		expect(() => mockCrearProducto(nuevo({ nombre: 'Otro' }))).toThrow(/código de barras/);
	});

	it('crea sin códigos de barras', () => {
		const creado = mockCrearProducto(nuevo({ nombre: 'Sin código', barcodes: [] }));
		expect(creado.barcode).toBeNull();
		expect(creado.barcodes).toEqual([]);
		expect(mockBuscarProductoPorBarcode('')).toBeNull();
	});

	it('crea con varios códigos y los resuelve todos', () => {
		const creado = mockCrearProducto(
			nuevo({ nombre: 'Masitas', barcodes: ['7791112223334', '7791112223341'] })
		);
		expect(creado.barcodes).toHaveLength(2);
		expect(creado.barcode).toBe('7791112223334');
		expect(mockBuscarProductoPorBarcode('7791112223341')?.id).toBe(creado.id);
	});

	it('rechaza un código duplicado dentro del mismo producto o en otro', () => {
		expect(() =>
			mockCrearProducto(
				nuevo({ barcodes: ['7791112223334', '7791112223334'] })
			)
		).toThrow(/repetir/);
		const creado = mockCrearProducto(nuevo());
		expect(() =>
			mockActualizarProducto({ ...creado, barcodes: ['7790000000016'] })
		).toThrow(/código de barras/);
	});

	it('actualiza campos editables conservando el id', () => {
		const creado = mockCrearProducto(nuevo());
		mockActualizarProducto({ ...creado, precio_venta: 175000, stock_minimo: 5 });
		const p = tiendaMock.productos.find((x) => x.id === creado.id);
		expect(p?.precio_venta).toBe(175000);
		expect(p?.stock_minimo).toBe(5);
	});

	it('rechaza actualizar un producto inexistente o inválido', () => {
		expect(() =>
			mockActualizarProducto({ ...tiendaMock.productos[0], nombre: '' })
		).toThrow(/nombre/);
		expect(() => mockActualizarProducto({ ...tiendaMock.productos[0], id: 999 })).toThrow(
			/no existe/
		);
	});

	it('eliminar es baja lógica (no aparece al listar)', () => {
		const creado = mockCrearProducto(nuevo());
		mockEliminarProducto(creado.id);
		expect(tiendaMock.productos.find((p) => p.id === creado.id)?.activo).toBe(false);
		expect(mockListarProductos('', null, 50, 0).some((p) => p.id === creado.id)).toBe(false);
	});

	it('ajustar stock valida y aplica', () => {
		const creado = mockCrearProducto(nuevo());
		mockAjustarStock(creado.id, 45, 'recuento', 'ana');
		expect(tiendaMock.productos.find((p) => p.id === creado.id)?.stock).toBe(45);
		expect(() => mockAjustarStock(creado.id, -1, 'recuento', null)).toThrow(/negativo/);
		expect(() => mockAjustarStock(creado.id, 10, '   ', null)).toThrow(/motivo/);
		expect(() => mockAjustarStock(999, 10, 'recuento', null)).toThrow(/no existe/);
	});
});

describe('mock: categorías', () => {
	it('lista categorías ordenadas por nombre', () => {
		const nombres = mockListarCategorias().map((c) => c.nombre);
		expect(nombres).toEqual(['Alfajores', 'Bebidas', 'Snacks']);
	});

	it('crea una categoría con color por defecto', () => {
		const creada = mockCrearCategoria({ nombre: 'Lácteos', color: '#ef4444' });
		expect(creada.id).toBe(4);
		expect(creada.color).toBe('#ef4444');
		expect(mockListarCategorias()).toHaveLength(4);
	});

	it('rechaza nombre vacío o duplicado (sin importar mayúsculas)', () => {
		expect(() => mockCrearCategoria({ nombre: '  ' })).toThrow(/vacío/);
		expect(() => mockCrearCategoria({ nombre: 'bebidas' })).toThrow(/nombre/);
	});
});

describe('mock: cierre de caja', () => {
	function hoy(): string {
		const ahora = new Date();
		const pad = (n: number) => String(n).padStart(2, '0');
		return `${ahora.getFullYear()}-${pad(ahora.getMonth() + 1)}-${pad(ahora.getDate())}`;
	}

	function venta(overrides: Partial<NuevaVenta> = {}): NuevaVenta {
		return {
			items: [{ producto_id: 1, cantidad: 2, precio_unitario: 180000 }],
			medio_pago: 'efectivo',
			monto_efectivo: 360000,
			monto_mp: 0,
			descripcion_mp: null,
			...overrides
		};
	}

	it('resumen del día suma totales, margen y delta MP como el backend', () => {
		// Efectivo: Coca-Cola x2 @180000 (costo 140000) → margen 2·40000 = 80000
		mockRegistrarVenta(venta());
		// MP: Alfajor Jorgito x1 @140000 (costo 100000) → margen 40000
		mockRegistrarVenta(
			venta({
				items: [{ producto_id: 3, cantidad: 1, precio_unitario: 140000 }],
				medio_pago: 'mercado_pago',
				monto_efectivo: 0,
				monto_mp: 140000
			})
		);
		// Mixto: Café x2 @260000 (costo 210000) → margen 2·50000 = 100000
		mockRegistrarVenta(
			venta({
				items: [{ producto_id: 4, cantidad: 2, precio_unitario: 260000 }],
				medio_pago: 'mixto',
				monto_efectivo: 300000,
				monto_mp: 220000
			})
		);

		const r = mockResumenDiario(hoy());
		expect(r.total_efectivo).toBe(660000);
		expect(r.total_mp).toBe(360000);
		expect(r.total_ventas).toBe(1020000);
		expect(r.cantidad_ventas).toBe(3);
		expect(r.margen_bruto).toBe(220000);
		// Sin pagos importados desde la API: delta = 0 − (140000 + 220000)
		expect(r.delta_mp).toBe(-360000);
	});

	it('resumen sin ventas devuelve todo en cero', () => {
		expect(mockResumenDiario('2020-01-01')).toEqual({
			total_efectivo: 0,
			total_mp: 0,
			total_ventas: 0,
			cantidad_ventas: 0,
			margen_bruto: 0,
			delta_mp: 0
		});
	});

	it('resumen valida el formato de la fecha', () => {
		expect(() => mockResumenDiario('10-09-2026')).toThrow(/YYYY-MM-DD/);
		expect(() => mockResumenDiario('2026-9-1')).toThrow(/YYYY-MM-DD/);
		expect(() => mockResumenDiario('')).toThrow(/YYYY-MM-DD/);
	});

	it('cerrar caja persiste el resumen y lo lista', () => {
		mockRegistrarVenta(venta());
		const cierre = mockCerrarCaja(hoy());
		expect(cierre.id).toBe(1);
		expect(cierre.fecha).toBe(hoy());
		expect(cierre.resumen.cantidad_ventas).toBe(1);
		expect(cierre.resumen.total_ventas).toBe(360000);
		expect(mockListarCierres()).toHaveLength(1);
	});

	it('cerrar bloquea ventas y reabrir las habilita con mensaje claro', () => {
		mockCerrarCaja(hoy());
		expect(mockCajaEstaCerrada(hoy())).toBe(true);
		expect(() => mockRegistrarVenta(venta())).toThrow(MENSAJE_CAJA_CERRADA);

		mockReabrirCaja(hoy());
		expect(mockCajaEstaCerrada(hoy())).toBe(false);
		expect(mockListarCierres()).toHaveLength(0);
		expect(() => mockRegistrarVenta(venta())).not.toThrow();
		mockReabrirCaja(hoy());
	});

	it('listar cierres ordena por fecha descendente', () => {
		mockCerrarCaja('2026-09-10');
		mockCerrarCaja('2026-09-11');
		mockCerrarCaja('2026-09-09');
		expect(mockListarCierres().map((c) => c.fecha)).toEqual([
			'2026-09-11',
			'2026-09-10',
			'2026-09-09'
		]);
	});

	it('exporta CSV con encabezado, montos en centavos y filtro por rango', () => {
		mockCerrarCaja('2026-09-09');
		mockCerrarCaja('2026-09-10');
		const csv = mockExportarCierresCsv('2026-09-10', '2026-09-10');
		const lineas = csv.split('\n');
		expect(lineas[0]).toBe(
			'fecha,total_efectivo,total_mp,total_ventas,cantidad_ventas,margen_bruto,delta_mp'
		);
		expect(lineas).toHaveLength(2);
		expect(lineas[1]).toBe('2026-09-10,0,0,0,0,0,0');
		expect(mockExportarCierresCsv('', '').split('\n')).toHaveLength(3);
	});

	it('despacha los commands de cierre vía ejecutarMock', async () => {
		mockRegistrarVenta(venta());
		const resumen = await ejecutarMock<{ cantidad_ventas: number }>('resumen_diario', {
			fecha: hoy()
		});
		expect(resumen.cantidad_ventas).toBe(1);
		const cierre = await ejecutarMock<{ id: number }>('cerrar_caja', { fecha: hoy() });
		expect(cierre.id).toBe(1);
		expect(await ejecutarMock<boolean>('caja_esta_cerrada', { fecha: hoy() })).toBe(true);
		await ejecutarMock<void>('reabrir_caja', { fecha: hoy() });
		expect(await ejecutarMock<boolean>('caja_esta_cerrada', { fecha: hoy() })).toBe(false);
		const csv = await ejecutarMock<string>('exportar_cierres_csv', { desde: '', hasta: '' });
		expect(csv.startsWith('fecha,total_efectivo')).toBe(true);
	});

	it('los fiados suman al Total y a la cantidad sin asignarse a efectivo ni MP', () => {
		const ana = mockCrearPersona('Ana');
		mockCrearFiado({
			persona_id: ana.id,
			producto_id: 1,
			cantidad: 2,
			importe: 10_000,
			fecha: hoy()
		});

		const r = mockResumenDiario(hoy());
		expect(r.total_efectivo).toBe(0);
		expect(r.total_mp).toBe(0);
		expect(r.total_ventas).toBe(10_000);
		expect(r.cantidad_ventas).toBe(1);
		expect(r.delta_mp).toBe(0);
	});

	it('un pago de fiado por MP neutraliza el delta sin sumar al Total del día del pago', () => {
		const ana = mockCrearPersona('Ana');
		const fiado = mockCrearFiado({
			persona_id: ana.id,
			producto_id: 1,
			cantidad: 2,
			importe: 10_000,
			fecha: '2026-11-27'
		});
		mockRegistrarPagoFiado({
			fiado_id: fiado.id,
			monto: 10_000,
			fecha: hoy(),
			medio: 'mercado_pago'
		});
		tiendaMock.pagosMp.push({
			id: 1,
			mp_id: 'mp-fiado',
			fecha_aprobacion: `${hoy()}T12:00:00`,
			monto: 10_000,
			monto_neto: 10_000,
			descripcion: null,
			venta_id: null,
			conciliado: true
		});

		const r = mockResumenDiario(hoy());
		expect(r.total_efectivo).toBe(0);
		expect(r.total_mp).toBe(0);
		expect(r.total_ventas).toBe(0);
		expect(r.cantidad_ventas).toBe(0);
		// Acreditado 10.000 − (ventas MP 0 + pagos fiados MP 10.000) = 0.
		expect(r.delta_mp).toBe(0);
	});

	it('un pago de fiado en efectivo no afecta totales ni delta del día del pago', () => {
		const ana = mockCrearPersona('Ana');
		const fiado = mockCrearFiado({
			persona_id: ana.id,
			producto_id: 1,
			cantidad: 2,
			importe: 10_000,
			fecha: '2026-11-27'
		});
		mockRegistrarPagoFiado({
			fiado_id: fiado.id,
			monto: 10_000,
			fecha: hoy(),
			medio: 'efectivo'
		});

		const r = mockResumenDiario(hoy());
		expect(r.total_efectivo).toBe(0);
		expect(r.total_mp).toBe(0);
		expect(r.total_ventas).toBe(0);
		expect(r.cantidad_ventas).toBe(0);
		expect(r.delta_mp).toBe(0);
	});
});

describe('mock: sistema (rutas y backup)', () => {
	it('obtener_rutas devuelve las rutas de demostración', async () => {
		const rutas = await ejecutarMock<{ data_dir: string; log_dir: string }>('obtener_rutas');
		expect(rutas.data_dir).toContain('datos-pruebas');
		expect(rutas.log_dir).toContain('logs');
	});

	it('crear_backup_manual devuelve una ruta simulada con fecha', async () => {
		const ruta = await ejecutarMock<string>('crear_backup_manual');
		expect(ruta).toMatch(/^mock:\/\/CopiasKiosco\/kiosco_\d{14}\.db$/);
	});
});

describe('mock: preferencias', () => {
	it('obtener_configuracion devuelve los defaults', async () => {
		const configuracion = await ejecutarMock<ConfiguracionApp>('obtener_configuracion');
		expect(configuracion).toEqual({
			sync_intervalo_minutos: 15,
			inactividad_minutos: 5,
			sonidos_activos: true,
			backup_dir: 'mock://CopiasKiosco',
			actualizaciones_url:
				'https://github.com/MaxLRxd/KiosquitodoApp/releases/latest/download/latest.json',
			actualizaciones_auto: true
		});
	});

	it('guardar_configuracion persiste y se puede reler', async () => {
		const cambios: ConfiguracionApp = {
			sync_intervalo_minutos: 30,
			inactividad_minutos: 0,
			sonidos_activos: false,
			backup_dir: 'mock://OtraCarpeta',
			actualizaciones_url: 'https://updates.example.com/latest.json',
			actualizaciones_auto: false
		};
		const guardada = await ejecutarMock<ConfiguracionApp>('guardar_configuracion', {
			configuracion: cambios
		});
		expect(guardada).toEqual(cambios);
		expect(await ejecutarMock<ConfiguracionApp>('obtener_configuracion')).toEqual(cambios);
	});

	it('guardar_configuracion rechaza intervalo de sync cero', () => {
		expect(() =>
			ejecutarMock('guardar_configuracion', {
				configuracion: {
					sync_intervalo_minutos: 0,
					inactividad_minutos: 5,
					sonidos_activos: true,
					backup_dir: 'mock://CopiasKiosco',
					actualizaciones_url: '',
					actualizaciones_auto: true
				}
			})
		).toThrow(/al menos 1 minuto/);
	});
});

describe('mock: actualizaciones', () => {
	it('estado_actualizacion refleja el endpoint guardado', async () => {
		await ejecutarMock('guardar_configuracion', {
			configuracion: {
				sync_intervalo_minutos: 15,
				inactividad_minutos: 5,
				sonidos_activos: true,
				backup_dir: 'mock://CopiasKiosco',
				actualizaciones_url: 'https://updates.example.com/latest.json',
				actualizaciones_auto: false
			}
		});
		const estado = await ejecutarMock<EstadoActualizacion>('estado_actualizacion');
		expect(estado).toEqual({
			version_actual: '0.1.0',
			endpoint: 'https://updates.example.com/latest.json',
			endpoint_configurado: true,
			auto_verificar: false
		});
	});

	it('buscar_actualizacion no inventa versiones en el navegador', async () => {
		expect(await ejecutarMock('buscar_actualizacion')).toBeNull();
	});

	it('instalar_actualizacion avisa que requiere la app de escritorio', () => {
		expect(() => ejecutarMock('instalar_actualizacion')).toThrow(/app de escritorio/);
	});
});

describe('mock: PIN y bloqueo', () => {
	it('pin_configurado arranca en false', async () => {
		expect(await ejecutarMock<boolean>('pin_configurado')).toBe(false);
		expect(await ejecutarMock<boolean>('verificar_pin', { pin: '1234' })).toBe(false);
	});

	it('establecer_pin permite verificar y solo devuelve el estado', async () => {
		const estado = await ejecutarMock<boolean>('establecer_pin', { pin: '1234' });
		expect(estado).toBe(true);
		expect(await ejecutarMock<boolean>('pin_configurado')).toBe(true);
		expect(await ejecutarMock<boolean>('verificar_pin', { pin: '1234' })).toBe(true);
		expect(await ejecutarMock<boolean>('verificar_pin', { pin: '9999' })).toBe(false);
	});

	it('eliminar_pin vuelve a dejar el mock sin PIN', async () => {
		await ejecutarMock('establecer_pin', { pin: '1234' });
		await ejecutarMock('eliminar_pin');
		expect(await ejecutarMock<boolean>('pin_configurado')).toBe(false);
		expect(await ejecutarMock<boolean>('verificar_pin', { pin: '1234' })).toBe(false);
	});

	it('establecer_pin valida entre 4 y 6 dígitos', () => {
		expect(() => ejecutarMock('establecer_pin', { pin: '123' })).toThrow(
			/entre 4 y 6 dígitos/
		);
		expect(() => ejecutarMock('establecer_pin', { pin: '12ab' })).toThrow(
			/entre 4 y 6 dígitos/
		);
	});
});

describe('mock: token MP y carpeta de backups', () => {
	it('token_mp_configurado arranca en false', async () => {
		expect(await ejecutarMock<boolean>('token_mp_configurado')).toBe(false);
	});

	it('guardar_token_mp devuelve solo el estado y luego se puede quitar', async () => {
		expect(await ejecutarMock<boolean>('guardar_token_mp', { token: 'TEST-token-123' })).toBe(
			true
		);
		expect(await ejecutarMock<boolean>('token_mp_configurado')).toBe(true);
		await ejecutarMock('eliminar_token_mp');
		expect(await ejecutarMock<boolean>('token_mp_configurado')).toBe(false);
	});

	it('guardar_token_mp rechaza un token vacío', () => {
		expect(() => ejecutarMock('guardar_token_mp', { token: '   ' })).toThrow(/no puede estar vacío/);
	});

	it('seleccionar_carpeta_backups devuelve una ruta simulada', async () => {
		const carpeta = await ejecutarMock<string | null>('seleccionar_carpeta_backups');
		expect(carpeta).toBe('mock://CopiasElegidas');
	});

	it('el backup manual usa la carpeta configurada', async () => {
		await ejecutarMock('guardar_configuracion', {
			configuracion: {
				sync_intervalo_minutos: 15,
				inactividad_minutos: 5,
				sonidos_activos: true,
				backup_dir: 'mock://OtraCarpeta',
				actualizaciones_url: '',
				actualizaciones_auto: false
			}
		});
		const ruta = await ejecutarMock<string>('crear_backup_manual');
		expect(ruta).toMatch(/^mock:\/\/OtraCarpeta\/kiosco_\d{14}\.db$/);
	});

	it('verificar_backup_diario crea el de hoy y luego devuelve null', async () => {
		const primera = await ejecutarMock<string | null>('verificar_backup_diario');
		expect(primera).toMatch(/^mock:\/\/.*\/kiosco_\d{8}_000000\.db$/);
		expect(await ejecutarMock<string | null>('verificar_backup_diario')).toBeNull();
	});
});

describe('mock: devoluciones', () => {
	function hoy(): string {
		const ahora = new Date();
		const pad = (n: number) => String(n).padStart(2, '0');
		return `${ahora.getFullYear()}-${pad(ahora.getMonth() + 1)}-${pad(ahora.getDate())}`;
	}

	it('exige caja abierta y conserva el precio unitario original', () => {
		const pedido: NuevaVenta = {
			items: [{ producto_id: 1, cantidad: 2, precio_unitario: 9000 }],
			medio_pago: 'efectivo',
			monto_efectivo: 18000,
			monto_mp: 0,
			descripcion_mp: null
		};
		const venta = mockRegistrarVenta(pedido);
		const item: ItemVenta = { producto_id: 1, cantidad: 2, precio_unitario: 9000 };

		mockCerrarCaja(hoy());
		expect(() => mockRegistrarDevolucion(venta.id, [item])).toThrow(
			MENSAJE_CAJA_CERRADA_DEVOLUCION
		);

		mockReabrirCaja(hoy());
		mockRegistrarDevolucion(venta.id, [item], 'prueba');
		const guardada = mockListarDevoluciones()[0];
		expect(guardada.medio_reintegro).toBe('efectivo');
		expect(guardada.items[0].precio_unitario).toBe(9000);
		expect(guardada.items[0].cantidad * guardada.items[0].precio_unitario).toBe(18000);

		const resumen = mockResumenDiario(hoy());
		expect(resumen.cantidad_ventas).toBe(1);
		expect(resumen.total_efectivo).toBe(0);
		expect(resumen.total_ventas).toBe(0);
	});

	it('el reintegro con MP descuenta el total MP y el registro de la conciliación', () => {
		const pedido: NuevaVenta = {
			items: [{ producto_id: 1, cantidad: 1, precio_unitario: 5000 }],
			medio_pago: 'mercado_pago',
			monto_efectivo: 0,
			monto_mp: 5000,
			descripcion_mp: null
		};
		const venta = mockRegistrarVenta(pedido);
		mockRegistrarDevolucion(venta.id, [{ producto_id: 1, cantidad: 1, precio_unitario: 5000 }]);

		const resumen = mockResumenDiario(hoy());
		expect(resumen.total_mp).toBe(0);
		expect(resumen.total_ventas).toBe(0);
		expect(resumen.delta_mp).toBe(0);
	});

	it('no permite devolver dos veces la misma compra ni duplicar cantidades', () => {
		const pedido: NuevaVenta = {
			items: [{ producto_id: 1, cantidad: 2, precio_unitario: 9000 }],
			medio_pago: 'efectivo',
			monto_efectivo: 18000,
			monto_mp: 0,
			descripcion_mp: null
		};
		const venta = mockRegistrarVenta(pedido);
		const item: ItemVenta = { producto_id: 1, cantidad: 2, precio_unitario: 9000 };

		expect(() => mockRegistrarDevolucion(venta.id, [item, item])).toThrow(
			/No se puede devolver 4 unidades/
		);
		mockRegistrarDevolucion(venta.id, [item]);
		expect(() => mockRegistrarDevolucion(venta.id, [item])).toThrow(/ya devueltas 2/);

		expect(mockListarDevoluciones()).toHaveLength(1);
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(6);
		const resumen = mockResumenDiario(hoy());
		expect(resumen.total_efectivo).toBe(0);
		expect(resumen.total_ventas).toBe(0);
	});
});

describe('mock: comandos de finanzas', () => {
	const referencia = '2026-11-15';

	function saldo(overrides: Partial<SaldoPeriodo> = {}): SaldoPeriodo {
		return {
			tipo: 'mes',
			inicio: '2026-11-01',
			efectivo_inicial: 100000,
			mp_inicial: 50000,
			efectivo_real: null,
			mp_real: null,
			notas: null,
			...overrides
		};
	}

	function egreso(overrides: Partial<NuevoEgreso> = {}): NuevoEgreso {
		return {
			fecha: '2026-11-10',
			monto: 12300,
			detalle: 'Proveedor Norte',
			categoria: 'proveedor',
			medio: 'efectivo',
			...overrides
		};
	}

	it('resumen_finanzas descuenta egresos por medio y calcula el total', async () => {
		await ejecutarMock('guardar_saldo_periodo', { saldo: saldo() });
		await ejecutarMock('crear_egreso', { nuevo: egreso() });

		const resumen = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'mes',
			referencia
		});

		expect(resumen.inicio).toBe('2026-11-01');
		expect(resumen.fin).toBe('2026-11-30');
		expect(resumen.egresos_efectivo).toBe(12300);
		expect(resumen.efectivo_calculado).toBe(87700);
		expect(resumen.mp_calculado).toBe(50000);
		expect(resumen.total_calculado).toBe(137700);
		expect(resumen.diferencia_efectivo).toBeNull();
	});

	it('guardar_saldo_periodo hace upsert y normaliza el inicio del período', async () => {
		await ejecutarMock('guardar_saldo_periodo', { saldo: saldo() });
		await ejecutarMock('guardar_saldo_periodo', {
			saldo: saldo({ inicio: '2026-11-20', efectivo_inicial: 200000, notas: '  caja  ' })
		});

		expect(tiendaMock.saldos).toHaveLength(1);
		expect(tiendaMock.saldos[0]).toMatchObject({
			inicio: '2026-11-01',
			efectivo_inicial: 200000,
			notas: 'caja'
		});
	});

	it('expone diferencias por medio cuando se carga un solo saldo real', async () => {
		await ejecutarMock('guardar_saldo_periodo', {
			saldo: saldo({ efectivo_real: 80000, mp_real: null })
		});

		const resumen = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'mes',
			referencia
		});

		expect(resumen.diferencia_efectivo).toBe(-20000);
		expect(resumen.diferencia_mp).toBeNull();
		expect(resumen.total_real).toBeNull();
		expect(resumen.diferencia_total).toBeNull();
	});

	it('hereda el saldo inicial del período anterior cuando no hay saldo propio', async () => {
		await ejecutarMock('guardar_saldo_periodo', {
			saldo: {
				tipo: 'dia',
				inicio: '2026-11-10',
				efectivo_inicial: 100000,
				mp_inicial: 50000,
				efectivo_real: null,
				mp_real: null,
				notas: null
			}
		});
		await ejecutarMock('crear_egreso', {
			nuevo: egreso({ fecha: '2026-11-10', monto: 12300 })
		});

		const resumen = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'dia',
			referencia: '2026-11-11'
		});
		expect(resumen.efectivo_inicial).toBe(87700);
		expect(resumen.mp_inicial).toBe(50000);
		expect(resumen.inicial_automatico).toBe(true);
	});

	it('el saldo propio tiene prioridad sobre el heredado', async () => {
		await ejecutarMock('guardar_saldo_periodo', {
			saldo: {
				tipo: 'dia',
				inicio: '2026-11-10',
				efectivo_inicial: 100000,
				mp_inicial: 50000,
				efectivo_real: null,
				mp_real: null,
				notas: null
			}
		});
		await ejecutarMock('guardar_saldo_periodo', {
			saldo: {
				tipo: 'dia',
				inicio: '2026-11-11',
				efectivo_inicial: 1000,
				mp_inicial: 0,
				efectivo_real: null,
				mp_real: null,
				notas: null
			}
		});

		const resumen = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'dia',
			referencia: '2026-11-11'
		});
		expect(resumen.efectivo_inicial).toBe(1000);
		expect(resumen.inicial_automatico).toBe(false);
	});

	it('crear_egreso, listar_egresos_periodo y eliminar_egreso', async () => {
		const creado = await ejecutarMock<Egreso>('crear_egreso', { nuevo: egreso() });
		const listados = await ejecutarMock<Egreso[]>('listar_egresos_periodo', {
			tipo: 'mes',
			referencia
		});

		expect(creado.movimiento_stock_id).toBeNull();
		expect(listados.map((e) => e.id)).toEqual([creado.id]);

		await ejecutarMock('eliminar_egreso', { id: creado.id });
		const despues = await ejecutarMock<Egreso[]>('listar_egresos_periodo', {
			tipo: 'mes',
			referencia
		});
		expect(despues).toHaveLength(0);
	});

	it('rechaza un duplicado exacto aunque se confirme', async () => {
		const nuevo = egreso();
		await ejecutarMock('crear_egreso', { nuevo });

		expect(() => ejecutarMock('crear_egreso', { nuevo, permitir_duplicado: true })).toThrow(
			/No se agregó para evitar duplicados/
		);
	});

	it('buscar_egreso_similar encuentra el egreso automático del mismo día y monto', async () => {
		const datos: ReposicionStock = {
			producto_id: 1,
			cantidad: 2,
			costo_unitario: 1500,
			detalle: 'Distribuidora Norte',
			fecha: '2026-11-10',
			medio: 'efectivo',
			operador: null
		};
		const resultado = await ejecutarMock<ResultadoReposicion>('reponer_stock', { datos });
		expect(resultado.egreso?.monto).toBe(3000);

		const similar = await ejecutarMock<Egreso | null>('buscar_egreso_similar', {
			monto: 3000,
			fecha: '2026-11-10'
		});
		expect(similar?.id).toBe(resultado.egreso?.id);
	});

	it('buscar_egreso_similar encuentra por detalle aunque el monto difiera', async () => {
		const creado = await ejecutarMock<Egreso>('crear_egreso', {
			nuevo: egreso({ fecha: '2026-11-10', monto: 12300, detalle: 'Distribuidora Norte' })
		});

		const similar = await ejecutarMock<Egreso | null>('buscar_egreso_similar', {
			monto: 99999,
			fecha: '2026-11-15',
			detalle: 'distribuidora norte'
		});
		expect(similar?.id).toBe(creado.id);
	});

	it('avisa un egreso manual parecido antes de duplicarlo', async () => {
		await ejecutarMock('crear_egreso', {
			nuevo: egreso({ fecha: '2026-11-10', monto: 12300, detalle: 'Distribuidora Norte' })
		});

		expect(() =>
			ejecutarMock('crear_egreso', {
				nuevo: egreso({ fecha: '2026-11-13', monto: 15000, detalle: 'Distribuidora Norte' })
			})
		).toThrow(/Posible duplicado:/);

		const confirmado = await ejecutarMock<Egreso>('crear_egreso', {
			nuevo: egreso({ fecha: '2026-11-13', monto: 15000, detalle: 'Distribuidora Norte' }),
			permitir_duplicado: true
		});
		expect(confirmado.monto).toBe(15000);
	});

	it('reponer_stock sin costo suma stock sin generar egreso', async () => {
		const stockPrevio = tiendaMock.productos[0].stock;
		const datos: ReposicionStock = {
			producto_id: 1,
			cantidad: 3,
			costo_unitario: 0,
			detalle: 'Donación',
			fecha: '2026-11-10',
			medio: 'efectivo',
			operador: null,
			confirmar_sin_costo: true
		};

		const resultado = await ejecutarMock<ResultadoReposicion>('reponer_stock', { datos });

		expect(resultado.egreso).toBeNull();
		expect(resultado.stock_nuevo).toBe(stockPrevio + 3);
		expect(tiendaMock.egresos).toHaveLength(0);
	});

	it('exige confirmación para reponer sin costo', () => {
		const datos: ReposicionStock = {
			producto_id: 1,
			cantidad: 1,
			costo_unitario: 0,
			detalle: 'Donación',
			fecha: '2026-11-10',
			medio: 'efectivo',
			operador: null
		};
		expect(() => ejecutarMock('reponer_stock', { datos })).toThrow(/Confirmá para continuar/);
	});

	it('lista y revierte una reposición eliminando su egreso', async () => {
		const stockPrevio = tiendaMock.productos[0].stock;
		const datos: ReposicionStock = {
			producto_id: 1,
			cantidad: 2,
			costo_unitario: 1_500,
			detalle: 'Distribuidora Norte',
			fecha: '2026-11-10',
			medio: 'efectivo',
			operador: 'Ana'
		};
		const resultado = await ejecutarMock<ResultadoReposicion>('reponer_stock', { datos });
		const listados = await ejecutarMock<Reposicion[]>('listar_reposiciones', { limite: 50 });
		expect(listados).toHaveLength(1);
		expect(listados[0].detalle).toBe('Distribuidora Norte');

		const reversion = await ejecutarMock<ResultadoReversionReposicion>('revertir_reposicion', {
			movimiento_stock_id: resultado.movimiento_stock_id
		});
		expect(reversion.stock_nuevo).toBe(stockPrevio);
		expect(reversion.egreso_eliminado).toBe(true);
		expect(tiendaMock.egresos).toHaveLength(0);
		expect(await ejecutarMock<Reposicion[]>('listar_reposiciones', {})).toHaveLength(0);
	});

	it('usa el neto conciliado de MP en el resumen de finanzas', async () => {
		const venta = mockRegistrarVenta({
			items: [{ producto_id: 1, cantidad: 1, precio_unitario: 10_000 }],
			medio_pago: 'mercado_pago',
			monto_efectivo: 0,
			monto_mp: 10_000
		});
		tiendaMock.pagosMp.push({
			id: 1,
			mp_id: 'mp-neto',
			fecha_aprobacion: venta.hora,
			monto: 10_000,
			monto_neto: 9_500,
			descripcion: null,
			venta_id: venta.id,
			conciliado: true
		});
		await ejecutarMock('guardar_saldo_periodo', {
			saldo: {
				tipo: 'dia',
				inicio: venta.hora.slice(0, 10),
				efectivo_inicial: 0,
				mp_inicial: 1_000,
				efectivo_real: null,
				mp_real: null,
				notas: null
			}
		});

		const resumen = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'dia',
			referencia: venta.hora.slice(0, 10)
		});
		expect(resumen.mp_acreditado).toBe(9_500);
		expect(resumen.comisiones_mp).toBe(500);
		expect(resumen.mp_calculado).toBe(10_500);
	});

	it('rechaza fechas inexistentes en los comandos de finanzas', () => {
		expect(() =>
			ejecutarMock('resumen_finanzas', { tipo: 'mes', referencia: '2026-02-30' })
		).toThrow(/YYYY-MM-DD/);
		expect(() =>
			ejecutarMock('crear_egreso', {
				nuevo: egreso({ fecha: '2026-02-30' })
			})
		).toThrow(/YYYY-MM-DD/);
	});

	it('los pagos de fiados impactan en el calculado según su medio y en el saldo heredado', async () => {
		const ana = mockCrearPersona('Ana');
		const fiado = mockCrearFiado({
			persona_id: ana.id,
			producto_id: 1,
			cantidad: 1,
			importe: 10_000,
			fecha: '2026-11-20'
		});
		mockRegistrarPagoFiado({
			fiado_id: fiado.id,
			monto: 3_000,
			fecha: '2026-11-26',
			medio: 'efectivo'
		});
		mockRegistrarPagoFiado({
			fiado_id: fiado.id,
			monto: 2_000,
			fecha: '2026-11-27',
			medio: 'mercado_pago'
		});

		await ejecutarMock('guardar_saldo_periodo', {
			saldo: {
				tipo: 'dia',
				inicio: '2026-11-26',
				efectivo_inicial: 10_000,
				mp_inicial: 5_000,
				efectivo_real: null,
				mp_real: null,
				notas: null
			}
		});

		const resumen26 = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'dia',
			referencia: '2026-11-26'
		});
		expect(resumen26.pagos_fiados_efectivo).toBe(3_000);
		expect(resumen26.pagos_fiados_mp).toBe(0);
		expect(resumen26.efectivo_calculado).toBe(13_000);
		expect(resumen26.mp_calculado).toBe(5_000);

		const resumen27 = await ejecutarMock<ResumenFinanzas>('resumen_finanzas', {
			tipo: 'dia',
			referencia: '2026-11-27'
		});
		expect(resumen27.pagos_fiados_efectivo).toBe(0);
		expect(resumen27.pagos_fiados_mp).toBe(2_000);
		// El saldo del 26 se hereda con el pago en efectivo ya incluido.
		expect(resumen27.efectivo_inicial).toBe(13_000);
		expect(resumen27.mp_inicial).toBe(5_000);
		expect(resumen27.efectivo_calculado).toBe(13_000);
		expect(resumen27.mp_calculado).toBe(7_000);
		expect(resumen27.total_calculado).toBe(20_000);
		expect(resumen27.inicial_automatico).toBe(true);
	});
});

describe('mock: personas y fiados', () => {
	function persona(nombre = 'Ana'): Persona {
		return mockCrearPersona(nombre);
	}

	function fiado(overrides: Partial<NuevoFiado> = {}): NuevoFiado {
		const personaId = tiendaMock.personas[0]?.id ?? persona().id;
		return {
			persona_id: personaId,
			producto_id: 1,
			cantidad: 2,
			importe: 360000,
			fecha: '2026-11-27',
			...overrides
		};
	}

	it('arranca sin personas ni fiados', () => {
		expect(mockListarPersonas()).toEqual([]);
		expect(mockListarFiados()).toEqual([]);
	});

	it('crea personas y reutiliza variantes equivalentes del nombre', () => {
		const ana = mockCrearPersona('  Ana   María  ');
		expect(ana.nombre).toBe('Ana María');
		expect(mockCrearPersona('ANA MARIA')).toEqual(ana);

		const jose = mockCrearPersona('José');
		expect(mockCrearPersona('jose')).toEqual(jose);

		const pepe = mockCrearPersona('Pepe');
		const pepito = mockCrearPersona('Pepito');
		expect(pepito.id).not.toBe(pepe.id);
		expect(mockListarPersonas()).toHaveLength(4);
		expect(() => mockCrearPersona('   ')).toThrow(/Indicá el nombre/);
	});

	it('renombra personas y rechaza nombres equivalentes a otra', () => {
		const pepe = mockCrearPersona('Pepe');
		const jose = mockCrearPersona('José');

		const renombrada = mockRenombrarPersona(pepe.id, '  Pepe   Gómez ');
		expect(renombrada.nombre).toBe('Pepe Gómez');
		expect(() => mockRenombrarPersona(jose.id, 'pepe gomez')).toThrow(
			/Ya existe una persona/
		);
		expect(() => mockRenombrarPersona(999, 'Otro')).toThrow(/no existe/);
	});

	it('unifica personas moviendo fiados y conservando sus pagos', () => {
		const pepe = persona('Pepe');
		const pepito = persona('Pepito');
		const f1 = mockCrearFiado(fiado({ persona_id: pepe.id, importe: 200000 }));
		const f2 = mockCrearFiado(
			fiado({ persona_id: pepito.id, cantidad: 1, importe: 400000 })
		);
		mockRegistrarPagoFiado({
			fiado_id: f2.id,
			monto: 100000,
			fecha: '2026-11-28',
			medio: 'efectivo'
		});

		const principal = mockUnificarPersonas(pepe.id, pepito.id);
		expect(principal).toEqual({ id: pepe.id, nombre: 'Pepe' });
		expect(mockListarPersonas()).toEqual([pepe]);

		const grupos = mockListarFiados();
		expect(grupos).toHaveLength(1);
		expect(grupos[0]).toMatchObject({
			persona_id: pepe.id,
			persona: 'Pepe',
			cantidad: 2,
			total: 600000,
			pagado: 100000,
			saldo: 500000
		});
		expect(grupos[0].fiados.find((f) => f.fiado.id === f2.id)?.fiado).toMatchObject({
			persona_id: pepe.id,
			persona: 'Pepe',
			pagado: 100000,
			saldo: 300000
		});
		expect(f1.persona_id).toBe(pepe.id);
		expect(() => mockUnificarPersonas(pepe.id, pepe.id)).toThrow(/consigo misma/);
		expect(() => mockUnificarPersonas(pepe.id, 999)).toThrow(/no existe/);
	});

	it('crea un fiado con el nombre del producto y saldo pendiente', () => {
		const ana = persona('Ana');
		const creado = mockCrearFiado(fiado({ persona_id: ana.id }));

		expect(creado.id).toBe(1);
		expect(creado.persona_id).toBe(ana.id);
		expect(creado.persona).toBe('Ana');
		expect(creado.producto_nombre).toBe('Coca-Cola 500ml');
		expect(creado.cantidad).toBe(2);
		expect(creado.importe).toBe(360000);
		expect(creado.pagado).toBe(0);
		expect(creado.saldo).toBe(360000);
		expect(tiendaMock.fiados).toHaveLength(1);
		// El fiado retira stock del inventario, igual que una venta.
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(4);
	});

	it('rechaza un fiado sin persona existente o con stock insuficiente sin cambios', () => {
		expect(() => mockCrearFiado({ ...fiado(), persona_id: 999 })).toThrow(/persona no existe/);

		const anonimo = persona();
		const stockPrevio = tiendaMock.productos.find((p) => p.id === 1)!.stock;
		expect(() =>
			mockCrearFiado(
				fiado({ persona_id: anonimo.id, producto_id: 1, cantidad: stockPrevio + 1 })
			)
		).toThrow(/Stock insuficiente/);
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockPrevio);
		expect(tiendaMock.fiados).toHaveLength(0);
	});

	it('agrupa varios fiados por identidad de persona', () => {
		const ana = persona('Ana');
		const beto = persona('Beto');
		mockCrearFiado(
			fiado({ persona_id: ana.id, fecha: '2026-11-20', importe: 100000 })
		);
		mockCrearFiado(
			fiado({ persona_id: beto.id, fecha: '2026-11-21', importe: 50000 })
		);
		mockCrearFiado(
			fiado({ persona_id: persona('ANA').id, fecha: '2026-11-22', importe: 40000 })
		);

		const grupos = mockListarFiados();
		expect(grupos).toHaveLength(2);
		expect(grupos[0]).toMatchObject({
			persona_id: ana.id,
			persona: 'Ana',
			cantidad: 2,
			total: 140000,
			pagado: 0,
			saldo: 140000
		});
		// Detalle del grupo: fecha más reciente primero.
		expect(grupos[0].fiados.map((f) => f.fiado.fecha)).toEqual([
			'2026-11-22',
			'2026-11-20'
		]);
		expect(grupos[1]).toMatchObject({ persona_id: beto.id, persona: 'Beto' });
	});

	it('registra pagos parciales y descuenta el saldo', () => {
		const creado = mockCrearFiado(fiado({ persona_id: persona('Ana').id }));

		const primero = mockRegistrarPagoFiado({
			fiado_id: creado.id,
			monto: 100000,
			fecha: '2026-11-28',
			medio: 'efectivo'
		});
		expect(primero.fiado.pagado).toBe(100000);
		expect(primero.fiado.saldo).toBe(260000);
		expect(primero.pagos).toHaveLength(1);
		expect(primero.pagos[0].medio).toBe('efectivo');

		const segundo = mockRegistrarPagoFiado({
			fiado_id: creado.id,
			monto: 260000,
			fecha: '2026-11-29',
			medio: 'mercado_pago'
		});
		expect(segundo.fiado.pagado).toBe(360000);
		expect(segundo.fiado.saldo).toBe(0);
		expect(segundo.pagos[1].medio).toBe('mercado_pago');
		expect(mockListarFiados()[0].saldo).toBe(0);
	});

	it('rechaza un pago mayor al saldo y otro sobre un fiado ya pago', () => {
		const creado = mockCrearFiado(fiado({ persona_id: persona('Ana').id, importe: 100000 }));

		expect(() =>
			mockRegistrarPagoFiado({
				fiado_id: creado.id,
				monto: 100001,
				fecha: '2026-11-28',
				medio: 'efectivo'
			})
		).toThrow(/supera el saldo pendiente/);

		mockRegistrarPagoFiado({
			fiado_id: creado.id,
			monto: 100000,
			fecha: '2026-11-28',
			medio: 'efectivo'
		});
		expect(() =>
			mockRegistrarPagoFiado({
				fiado_id: creado.id,
				monto: 1,
				fecha: '2026-11-29',
				medio: 'mercado_pago'
			})
		).toThrow(/ya está pago/);
	});

	it('elimina el fiado, sus pagos y repone el stock', () => {
		const stockPrevio = tiendaMock.productos.find((p) => p.id === 1)!.stock;
		const creado = mockCrearFiado(fiado({ persona_id: persona('Ana').id }));
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockPrevio - 2);
		mockRegistrarPagoFiado({
			fiado_id: creado.id,
			monto: 1000,
			fecha: '2026-11-28',
			medio: 'efectivo'
		});

		mockEliminarFiado(creado.id);
		expect(mockListarFiados()).toEqual([]);
		expect(tiendaMock.pagosFiados).toHaveLength(0);
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockPrevio);
		expect(() => mockEliminarFiado(creado.id)).toThrow(/no existe/);
	});

	it('rechaza productos inactivos y fechas inválidas', () => {
		const anonimo = persona('Ana');
		tiendaMock.productos[0].activo = false;
		expect(() => mockCrearFiado(fiado({ persona_id: anonimo.id }))).toThrow(
			/no existe o está inactivo/
		);
		expect(() =>
			mockCrearFiado(fiado({ persona_id: anonimo.id, fecha: '2026-02-30' }))
		).toThrow(/YYYY-MM-DD/);
	});

	it('crear_fiados registra varios productos del carrito de forma atómica', async () => {
		const stockCoca = tiendaMock.productos.find((p) => p.id === 1)!.stock;
		const stockAgua = tiendaMock.productos.find((p) => p.id === 2)!.stock;
		const ana = mockCrearPersona('Ana Pérez');
		const creados = await ejecutarMock<Fiado[]>('crear_fiados', {
			nuevos: [
				fiado({ persona_id: ana.id, producto_id: 1, cantidad: 1, importe: 180000 }),
				fiado({ persona_id: ana.id, producto_id: 2, cantidad: 2, importe: 240000 })
			]
		});
		expect(creados).toHaveLength(2);
		expect(creados[0].persona_id).toBe(ana.id);
		expect(creados[0].persona).toBe('Ana Pérez');
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockCoca - 1);
		expect(tiendaMock.productos.find((p) => p.id === 2)?.stock).toBe(stockAgua - 2);
		expect(mockListarFiados()[0]).toMatchObject({
			persona_id: ana.id,
			persona: 'Ana Pérez',
			cantidad: 2,
			total: 420000,
			saldo: 420000
		});

		expect(() =>
			ejecutarMock('crear_fiados', {
				nuevos: [
					fiado({ persona_id: ana.id, producto_id: 1, cantidad: 1, importe: 180000 }),
					fiado({ persona_id: ana.id, producto_id: 999, cantidad: 1, importe: 100000 })
				]
			})
		).toThrow(/no existe o está inactivo/);
		// La transacción fallida no dejó un fiado ni un descuento a medias.
		expect(tiendaMock.fiados).toHaveLength(2);
		expect(mockListarFiados()[0].cantidad).toBe(2);
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockCoca - 1);

		expect(() =>
			ejecutarMock('crear_fiados', {
				nuevos: [
					fiado({ persona_id: ana.id, producto_id: 1, cantidad: 1, importe: 180000 }),
					fiado({
						persona_id: ana.id,
						producto_id: 2,
						cantidad: stockAgua + 1,
						importe: 100000
					})
				]
			})
		).toThrow(/Stock insuficiente/);
		expect(tiendaMock.fiados).toHaveLength(2);
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockCoca - 1);
		expect(tiendaMock.productos.find((p) => p.id === 2)?.stock).toBe(stockAgua - 2);
	});

	it('los commands de personas y fiados funcionan por IPC', async () => {
		const pepe = await ejecutarMock<Persona>('crear_persona', { nombre: 'Pepe' });
		expect(await ejecutarMock<Persona>('crear_persona', { nombre: 'PEPE' })).toEqual(pepe);
		const pepito = await ejecutarMock<Persona>('crear_persona', { nombre: 'Pepito' });
		expect(await ejecutarMock<Persona[]>('listar_personas', {})).toEqual([pepe, pepito]);

		const renombrada = await ejecutarMock<Persona>('renombrar_persona', {
			id: pepito.id,
			nombre: 'José'
		});
		expect(renombrada.nombre).toBe('José');
		await ejecutarMock('renombrar_persona', { id: pepito.id, nombre: 'Pepito' });

		const creado = await ejecutarMock<Fiado>('crear_fiado', {
			nuevo: fiado({ persona_id: pepe.id })
		});
		const listado = await ejecutarMock<PersonaFiados[]>('listar_fiados', {});
		expect(listado[0].fiados[0].fiado.id).toBe(creado.id);

		await ejecutarMock('registrar_pago_fiado', {
			pago: { fiado_id: creado.id, monto: 60000, fecha: '2026-11-28', medio: 'mercado_pago' }
		});
		const actualizado = await ejecutarMock<PersonaFiados[]>('listar_fiados', {});
		expect(actualizado[0].saldo).toBe(300000);
		expect(actualizado[0].fiados[0].pagos[0].medio).toBe('mercado_pago');

		await ejecutarMock('unificar_personas', {
			principal_id: pepe.id,
			duplicada_id: pepito.id
		});
		expect(await ejecutarMock<Persona[]>('listar_personas', {})).toEqual([pepe]);

		await ejecutarMock('eliminar_fiado', { id: creado.id });
		expect(await ejecutarMock<PersonaFiados[]>('listar_fiados', {})).toEqual([]);
	});

	it('la caja cerrada bloquea altas, pagos y eliminación de fiados', () => {
		const ana = persona('Ana');
		const fiadoCreado = mockCrearFiado(
			fiado({ persona_id: ana.id, fecha: '2026-11-27', importe: 10000, cantidad: 1 })
		);
		mockCerrarCaja('2026-11-27');
		const stockPrevio = tiendaMock.productos.find((p) => p.id === 1)!.stock;

		expect(() =>
			mockCrearFiado(fiado({ persona_id: ana.id, fecha: '2026-11-27' }))
		).toThrow(MENSAJE_CAJA_CERRADA_FIADO);
		expect(() =>
			mockCrearFiados([
				fiado({ persona_id: ana.id, fecha: '2026-11-27' }),
				fiado({ persona_id: ana.id, fecha: '2026-11-27', producto_id: 2 })
			])
		).toThrow(MENSAJE_CAJA_CERRADA_FIADO);
		expect(() =>
			mockRegistrarPagoFiado({
				fiado_id: fiadoCreado.id,
				monto: 1000,
				fecha: '2026-11-27',
				medio: 'efectivo'
			})
		).toThrow(MENSAJE_CAJA_CERRADA_FIADO);
		expect(() => mockEliminarFiado(fiadoCreado.id)).toThrow(MENSAJE_CAJA_CERRADA_FIADO);

		expect(tiendaMock.fiados).toHaveLength(1);
		expect(tiendaMock.pagosFiados).toHaveLength(0);
		expect(tiendaMock.productos.find((p) => p.id === 1)?.stock).toBe(stockPrevio);

		// Otro día abierto no se bloquea por el cierre del 27.
		mockRegistrarPagoFiado({
			fiado_id: fiadoCreado.id,
			monto: 1000,
			fecha: '2026-11-28',
			medio: 'mercado_pago'
		});
		expect(tiendaMock.pagosFiados[0].medio).toBe('mercado_pago');
	});

	it('rechaza un medio de pago de fiado inválido', () => {
		const ana = persona('Ana');
		const creado = mockCrearFiado(fiado({ persona_id: ana.id, importe: 10000 }));
		expect(() =>
			mockRegistrarPagoFiado({
				fiado_id: creado.id,
				monto: 1000,
				fecha: '2026-11-28',
				medio: 'tarjeta' as never
			})
		).toThrow(/efectivo o mercado_pago/);
	});
});

describe('mock: exportaciones y carpeta de copias', () => {
	it('listar_ventas_rango filtra por día local inclusivo y ordena más recientes primero', async () => {
		tiendaMock.ventas.push(
			crearVentaMock({ id: 1, items: [], total: 100, hora: '2026-09-10T10:00:00' }),
			crearVentaMock({ id: 2, items: [], total: 200, hora: '2026-09-11T10:00:00' }),
			crearVentaMock({ id: 3, items: [], total: 300, hora: '2026-09-12T10:00:00' })
		);
		const ids = async (desde: string, hasta: string) =>
			(await ejecutarMock<{ id: number }[]>('listar_ventas_rango', { desde, hasta })).map(
				(v) => v.id
			);

		expect(await ids('2026-09-11', '2026-09-12')).toEqual([3, 2]);
		expect(await ids('', '2026-09-10')).toEqual([1]);
		expect(await ids('2026-09-11', '')).toEqual([3, 2]);
		expect(await ids('', '')).toEqual([3, 2, 1]);
		await expect(ids('12/09/2026', '')).rejects.toThrow(/YYYY-MM-DD/);
		await expect(ids('2026-09-12', '2026-09-10')).rejects.toThrow(/posterior/);
	});

	it('listar_pagos_mp filtra por fecha local y valida el rango', async () => {
		tiendaMock.pagosMp.push(
			{
				id: 1,
				mp_id: 'p1',
				estado: 'approved',
				fecha_aprobacion: '2026-09-10T12:00:00',
				monto: 1000,
				monto_neto: 900,
				descripcion: null,
				venta_id: null,
				conciliado: false
			},
			{
				id: 2,
				mp_id: 'p2',
				estado: 'approved',
				fecha_aprobacion: '2026-09-12T12:00:00',
				monto: 2000,
				monto_neto: 1800,
				descripcion: null,
				venta_id: null,
				conciliado: false
			}
		);
		const ids = async (desde: string, hasta: string) =>
			(await ejecutarMock<{ id: number }[]>('listar_pagos_mp', { desde, hasta })).map((p) => p.id);

		expect(await ids('2026-09-11', '2026-09-12')).toEqual([2]);
		expect(await ids('', '2026-09-10')).toEqual([1]);
		expect(await ids('', '')).toEqual([2, 1]);
		await expect(ids('2026-09-13', '2026-09-10')).rejects.toThrow(/posterior/);
	});

	it('abrir_carpeta_backups avisa que solo está disponible en la app de escritorio', () => {
		expect(() => ejecutarMock('abrir_carpeta_backups')).toThrow(/app de escritorio/);
	});
});
