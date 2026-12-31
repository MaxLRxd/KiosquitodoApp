<script lang="ts">
	import { onMount, tick } from 'svelte';
	import {
		actualizarProducto,
		ajustarStock,
		buscarProductoPorBarcode,
		crearCategoria,
		crearProducto,
		eliminarProducto,
		listarCategorias,
		listarProductos,
		listarReposiciones,
		reponerStock,
		revertirReposicion
	} from '$lib/api';
	import { mensajeError, notificar } from '$lib/stores/app.svelte';
	import { crearListenerEscaneo, esCodigoBarras } from '$lib/utils/scanner';
	import { reproducirSonido } from '$lib/utils/sonido';
	import { centavosDesdePesos, formatearPesos, parsearCentavos } from '$lib/utils/moneda';
	import { fechaLocalIso } from '$lib/utils/periodos';
	import type { Categoria, Producto, Reposicion } from '$lib/types';

	const TAM_PAGINA = 20;
	const TAM_FETCH = 1000;

	let filtro = $state('');
	let categoriaId = $state<number | null>(null);
	let categorias = $state<Categoria[]>([]);
	let productos = $state<Producto[]>([]);
	let cargando = $state(false);
	let pagina = $state(1);

	let modalProducto = $state(false);
	let editandoId = $state<number | null>(null);
	let fNombre = $state('');
	let fBarcodes = $state<string[]>([]);
	let fNuevoBarcode = $state('');
	let fPrecioVenta = $state('');
	let fPrecioCosto = $state('');
	let fStock = $state('0');
	let fStockMinimo = $state('0');
	let fCategoriaId = $state<number | null>(null);
	let mostrarNuevaCategoria = $state(false);
	let fCatNombre = $state('');
	let fCatColor = $state('#3b82f6');
	let guardando = $state(false);

	let modalStock = $state(false);
	let stockProducto = $state<Producto | null>(null);
	let sNuevo = $state('0');
	let sMotivo = $state('');
	let sOperador = $state('');

	let modalReposicion = $state(false);
	let reposicionProducto = $state<Producto | null>(null);
	let rCantidad = $state('1');
	let rCosto = $state('');
	let rDetalle = $state('');
	let rFecha = $state('');
	let rMedio = $state<'efectivo' | 'mercado_pago'>('efectivo');
	let rSinCosto = $state(false);
	let reponiendo = $state(false);
	let reposiciones = $state<Reposicion[]>([]);
	let modalReposiciones = $state(false);
	let revirtiendoId = $state<number | null>(null);

	let codigoEscaneo = $state('');
	let inputEscaneo = $state<HTMLInputElement | null>(null);
	let secuenciaEscaneo = 0;

	let paginas = $derived(Math.max(1, Math.ceil(productos.length / TAM_PAGINA)));
	let paginados = $derived(productos.slice((pagina - 1) * TAM_PAGINA, pagina * TAM_PAGINA));

	let productoABaja = $state<Producto | null>(null);
	let dandoDeBaja = $state(false);

	function aPesos(centavos: number): string {
		return String(centavos / 100).replace('.', ',');
	}

	function estadoStock(producto: Producto): 'ok' | 'bajo' | 'agotado' {
		if (producto.stock === 0) return 'agotado';
		if (producto.stock <= producto.stock_minimo) return 'bajo';
		return 'ok';
	}

	function nombreCategoria(id: number | null): string {
		if (id === null) return '—';
		return categorias.find((c) => c.id === id)?.nombre ?? `#${id}`;
	}

	async function cargar(): Promise<void> {
		pagina = 1;
		cargando = true;
		try {
			productos = await listarProductos(filtro, categoriaId, TAM_FETCH, 0);
		} finally {
			cargando = false;
		}
	}

	async function cargarReposiciones(): Promise<void> {
		reposiciones = await listarReposiciones(100);
	}

	function barcodesProducto(p: Producto): string[] {
		if (Array.isArray(p.barcodes)) return p.barcodes;
		return p.barcode ? [p.barcode] : [];
	}

	function abrirNuevo(): void {
		editandoId = null;
		fNombre = '';
		fBarcodes = [];
		fNuevoBarcode = '';
		fPrecioVenta = '';
		fPrecioCosto = '';
		fStock = '0';
		fStockMinimo = '0';
		fCategoriaId = null;
		mostrarNuevaCategoria = false;
		modalProducto = true;
	}

	function abrirEditar(p: Producto): void {
		editandoId = p.id;
		fNombre = p.nombre;
		fBarcodes = [...barcodesProducto(p)];
		fNuevoBarcode = '';
		fPrecioVenta = aPesos(p.precio_venta);
		fPrecioCosto = p.precio_costo !== null ? aPesos(p.precio_costo) : '';
		fStock = String(p.stock);
		fStockMinimo = String(p.stock_minimo);
		fCategoriaId = p.categoria_id;
		mostrarNuevaCategoria = false;
		modalProducto = true;
	}

	function agregarBarcode(): boolean {
		const codigo = fNuevoBarcode.trim();
		if (codigo === '') return false;
		if (!esCodigoBarras(codigo)) {
			notificar('El código de barras debe tener 8, 12 o 13 dígitos', 'warn', true);
			return false;
		}
		if (fBarcodes.includes(codigo)) {
			notificar('Ese código de barras ya está en la lista', 'warn', true);
			return false;
		}
		fBarcodes = [...fBarcodes, codigo];
		fNuevoBarcode = '';
		return true;
	}

	function quitarBarcode(codigo: string): void {
		fBarcodes = fBarcodes.filter((b) => b !== codigo);
	}

	async function guardarProducto(): Promise<void> {
		if (guardando) return;
		if (fNombre.trim() === '') {
			notificar('El nombre del producto no puede estar vacío', 'warn', true);
			return;
		}
		if (fNuevoBarcode.trim() !== '' && !agregarBarcode()) return;
		const barcodes = fBarcodes.map((b) => b.trim()).filter((b) => b !== '');
		const precioVenta = centavosDesdePesos(fPrecioVenta);
		if (precioVenta <= 0) {
			notificar('El precio de venta debe ser mayor a cero', 'warn', true);
			return;
		}
		const precioCosto = fPrecioCosto.trim() !== '' ? centavosDesdePesos(fPrecioCosto) : null;
		if (precioCosto !== null && precioCosto < 0) {
			notificar('El precio de costo no puede ser negativo', 'warn', true);
			return;
		}

		guardando = true;
		try {
			if (editandoId === null) {
				await crearProducto({
					nombre: fNombre.trim(),
					barcodes,
					precio_venta: precioVenta,
					precio_costo: precioCosto,
					stock_inicial: Number(fStock) || 0,
					stock_minimo: Number(fStockMinimo) || 0,
					categoria_id: fCategoriaId
				});
				notificar(`Producto «${fNombre.trim()}» creado`, 'success');
			} else {
				const actual = productos.find((p) => p.id === editandoId);
				if (!actual) throw new Error('El producto no existe');
				await actualizarProducto({
					...actual,
					nombre: fNombre.trim(),
					barcode: barcodes[0] ?? null,
					barcodes,
					precio_venta: precioVenta,
					precio_costo: precioCosto,
					stock_minimo: Number(fStockMinimo) || 0,
					categoria_id: fCategoriaId,
					activo: true
				});
				notificar('Producto actualizado', 'success');
			}
			reproducirSonido('venta_ok');
			modalProducto = false;
			await cargar();
		} catch (e) {
			notificar(e, 'error', true);
			reproducirSonido('sistema_error');
		} finally {
			guardando = false;
		}
	}

	async function guardarCategoria(): Promise<void> {
		try {
			const creada = await crearCategoria({ nombre: fCatNombre, color: fCatColor });
			categorias = await listarCategorias();
			fCategoriaId = creada.id;
			fCatNombre = '';
			mostrarNuevaCategoria = false;
			notificar(`Categoría «${creada.nombre}» creada`, 'success');
		} catch (e) {
			notificar(e, 'error', true);
		}
	}

	function enfocarEscaneo(): void {
		void tick().then(() => inputEscaneo?.focus());
	}

	async function seleccionarProductoEscaneado(codigo: string): Promise<void> {
		const secuencia = ++secuenciaEscaneo;
		const limpio = codigo.trim();
		if (!esCodigoBarras(limpio)) {
			notificar(`Código de barras inválido: ${limpio}`, 'warn', true);
			reproducirSonido('scan_error');
			enfocarEscaneo();
			return;
		}
		try {
			const producto = await buscarProductoPorBarcode(limpio);
			if (secuencia !== secuenciaEscaneo) return;
			if (!producto) {
				notificar(`Producto no encontrado: ${limpio}`, 'warn', true);
				reproducirSonido('scan_error');
				return;
			}
			reproducirSonido('scan_ok');
			if (modalReposicion) abrirReposicion(producto);
			else abrirAjuste(producto);
		} catch (e) {
			notificar(mensajeError(e), 'error', true);
			reproducirSonido('scan_error');
		} finally {
			enfocarEscaneo();
		}
	}

	async function manejarEnterEscaneo(): Promise<void> {
		const codigo = codigoEscaneo.trim();
		codigoEscaneo = '';
		if (codigo === '') {
			enfocarEscaneo();
			return;
		}
		await seleccionarProductoEscaneado(codigo);
	}

	function manejarTeclasGlobal(evento: KeyboardEvent): void {
		if (evento.defaultPrevented || evento.key !== 'Escape') return;
		if (modalStock) {
			modalStock = false;
			evento.preventDefault();
		} else if (modalReposicion) {
			modalReposicion = false;
			evento.preventDefault();
		} else if (modalReposiciones) {
			modalReposiciones = false;
			evento.preventDefault();
		}
	}

	function abrirAjuste(p: Producto): void {
		modalReposicion = false;
		stockProducto = p;
		sNuevo = String(p.stock);
		sMotivo = '';
		sOperador = '';
		codigoEscaneo = '';
		modalStock = true;
		enfocarEscaneo();
	}

	async function guardarAjuste(): Promise<void> {
		if (!stockProducto || guardando) return;
		if (sMotivo.trim() === '') {
			notificar('Debe indicar un motivo para el ajuste de stock', 'warn', true);
			return;
		}
		guardando = true;
		try {
			await ajustarStock(
				stockProducto.id,
				Number(sNuevo) || 0,
				sMotivo.trim(),
				sOperador.trim() || null
			);
			notificar('Stock ajustado', 'success');
			modalStock = false;
			await cargar();
		} catch (e) {
			notificar(e, 'error', true);
		} finally {
			guardando = false;
		}
	}

	function abrirReposicion(p: Producto): void {
		modalStock = false;
		reposicionProducto = p;
		rCantidad = '1';
		rCosto = p.precio_costo !== null ? aPesos(p.precio_costo) : '';
		rDetalle = '';
		rFecha = fechaLocalIso(new Date());
		rMedio = 'efectivo';
		rSinCosto = false;
		codigoEscaneo = '';
		modalReposicion = true;
		enfocarEscaneo();
	}

	async function guardarReposicion(): Promise<void> {
		if (!reposicionProducto || reponiendo) return;
		const cantidad = Number(rCantidad);
		if (!Number.isInteger(cantidad) || cantidad <= 0) {
			notificar('La cantidad a reponer debe ser un entero mayor a cero', 'warn', true);
			return;
		}
		if (rDetalle.trim() === '') {
			notificar('Indicá un proveedor o detalle de la reposición', 'warn', true);
			return;
		}
		const costo = rCosto.trim() === '' ? 0 : parsearCentavos(rCosto);
		if (costo === null) {
			notificar('El costo unitario debe ser un monto válido', 'warn', true);
			return;
		}
		if (costo === 0 && !rSinCosto) {
			notificar('Confirmá que esta reposición no genera egreso', 'warn', true);
			return;
		}
		reponiendo = true;
		try {
			const resultado = await reponerStock({
				producto_id: reposicionProducto.id,
				cantidad,
				costo_unitario: costo,
				detalle: rDetalle.trim(),
				fecha: rFecha,
				medio: rMedio,
				operador: null,
				confirmar_sin_costo: costo === 0 && rSinCosto
			});
			notificar(
				resultado.egreso
					? `Stock repuesto (${resultado.stock_nuevo}). Egreso automático por ${formatearPesos(resultado.egreso.monto)}.`
					: `Stock repuesto (${resultado.stock_nuevo}) sin egreso: costo 0.`,
				'success'
			);
			modalReposicion = false;
			await Promise.all([cargar(), cargarReposiciones()]);
		} catch (e) {
			notificar(e, 'error', true);
		} finally {
			reponiendo = false;
		}
	}

	async function revertir(r: Reposicion): Promise<void> {
		if (revirtiendoId !== null) return;
		if (
			!window.confirm(
				`¿Revertir la reposición de ${r.cantidad} unidad(es) de «${r.producto_nombre}» del ${r.fecha}? Se descontará el stock y se eliminará su egreso automático.`
			)
		) {
			return;
		}
		revirtiendoId = r.movimiento_stock_id;
		try {
			const resultado = await revertirReposicion(r.movimiento_stock_id);
			notificar(`Reposición revertida. Stock actual: ${resultado.stock_nuevo}`, 'success');
			await Promise.all([cargar(), cargarReposiciones()]);
		} catch (e) {
			notificar(e, 'error', true);
		} finally {
			revirtiendoId = null;
		}
	}

	async function confirmarBaja(): Promise<void> {
		if (!productoABaja || dandoDeBaja) return;
		const p = productoABaja;
		dandoDeBaja = true;
		try {
			await eliminarProducto(p.id);
			notificar(`Producto «${p.nombre}» dado de baja`, 'info');
			productoABaja = null;
			await cargar();
		} catch (e) {
			notificar(e, 'error', true);
		} finally {
			dandoDeBaja = false;
		}
	}

	onMount(() => {
		void cargar();
		void cargarReposiciones();
		void listarCategorias().then((c) => (categorias = c));
		const offEscaneo = crearListenerEscaneo((codigo) => {
			void seleccionarProductoEscaneado(codigo);
		});
		window.addEventListener('keydown', manejarTeclasGlobal);
		return () => {
			offEscaneo();
			window.removeEventListener('keydown', manejarTeclasGlobal);
		};
	});
</script>

<div class="page flex h-full flex-col">
	<div class="page-header">
		<div>
			<p class="eyebrow">Catálogo</p>
			<h1 class="page-title mt-1">Inventario</h1>
			<p class="page-subtitle">Productos, precios y stock.</p>
		</div>
		<div class="flex items-center gap-2">
			<span class="badge-neutral">{productos.length} producto(s)</span>
			<button
				type="button"
				onclick={() => {
					modalReposiciones = true;
					void cargarReposiciones();
				}}
				class="btn-secondary"
			>
				Reposiciones
			</button>
			<button onclick={abrirNuevo} class="btn-primary">+ Nuevo producto</button>
		</div>
	</div>

	<div class="card mt-5 flex flex-wrap items-center gap-3 p-3.5">
		<div class="relative min-w-64 flex-1">
			<svg
				class="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-600"
				fill="none"
				viewBox="0 0 24 24"
				stroke-width="1.8"
				stroke="currentColor"
				aria-hidden="true"
			>
				<circle cx="11" cy="11" r="7" />
				<path d="m16.5 16.5 4 4" stroke-linecap="round" />
			</svg>
			<input
				bind:value={filtro}
				oninput={cargar}
				type="text"
				placeholder="Buscar por nombre o código de barras…"
				class="input !pl-11"
			/>
		</div>
		<select bind:value={categoriaId} onchange={cargar} class="select w-full sm:w-56">
			<option value={null}>Todas las categorías</option>
			{#each categorias as categoria (categoria.id)}
				<option value={categoria.id}>{categoria.nombre}</option>
			{/each}
		</select>
	</div>

	<div class="table-shell mt-5 flex min-h-0 flex-1 flex-col">
		<div class="min-h-0 flex-1 overflow-auto">
			<table class="table">
				<thead class="sticky top-0 z-10 backdrop-blur">
					<tr>
						<th>Producto</th>
						<th>Código</th>
						<th>Categoría</th>
						<th class="text-right">P. venta</th>
						<th class="text-right">Costo</th>
						<th class="text-right">Stock</th>
						<th class="text-right">Mínimo</th>
						<th>Acciones</th>
					</tr>
				</thead>
				<tbody>
					{#if cargando}
						<tr>
							<td colspan="8" class="py-12 text-center text-slate-600">Cargando…</td>
						</tr>
					{:else if paginados.length === 0}
						<tr>
							<td colspan="8" class="py-12 text-center text-slate-600">
								No hay productos con ese filtro.
							</td>
						</tr>
					{:else}
						{#each paginados as p (p.id)}
							<tr>
								<td class="font-semibold text-slate-800">
									<div class="flex items-center gap-2">
										<span>{p.nombre}</span>
										{#if estadoStock(p) === 'agotado'}
											<span class="badge-danger">Agotado</span>
										{:else if estadoStock(p) === 'bajo'}
											<span class="badge-warn">Stock bajo</span>
										{/if}
									</div>
								</td>
								<td class="font-mono text-xs text-slate-600">
									{#if barcodesProducto(p).length > 0}
										{#each barcodesProducto(p) as codigo (codigo)}
											<div>{codigo}</div>
										{/each}
									{:else}
										—
									{/if}
								</td>
								<td class="text-slate-600">{nombreCategoria(p.categoria_id)}</td>
								<td class="text-right font-medium tabular-nums">
									{formatearPesos(p.precio_venta)}
								</td>
								<td class="text-right tabular-nums text-slate-600">
									{p.precio_costo !== null ? formatearPesos(p.precio_costo) : '—'}
								</td>
								<td class="text-right font-bold tabular-nums text-slate-900">{p.stock}</td>
								<td class="text-right tabular-nums text-slate-600">{p.stock_minimo}</td>
								<td>
									<div class="flex gap-1.5">
										<button onclick={() => abrirEditar(p)} class="btn-secondary btn-sm">
											Editar
										</button>
										<button onclick={() => abrirReposicion(p)} class="btn-secondary btn-sm">
											Reponer
										</button>
										<button onclick={() => abrirAjuste(p)} class="btn-secondary btn-sm">
											Stock
										</button>
										<button
											onclick={() => (productoABaja = p)}
											class="btn-sm rounded-lg border border-rose-200 bg-white text-rose-600 transition hover:bg-rose-50"
										>
											Baja
										</button>
									</div>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>
	</div>

	<div class="mt-3 flex flex-wrap items-center justify-between gap-3 text-sm text-slate-600">
		<span>{productos.length} producto(s) en total</span>
		<div class="flex items-center gap-2">
			<button
				onclick={() => (pagina = Math.max(1, pagina - 1))}
				disabled={pagina <= 1}
				class="btn-secondary btn-sm"
			>
				‹ Anterior
			</button>
			<span class="px-2 text-xs font-semibold text-slate-600">
				Página {pagina} de {paginas}
			</span>
			<button
				onclick={() => (pagina = Math.min(paginas, pagina + 1))}
				disabled={pagina >= paginas}
				class="btn-secondary btn-sm"
			>
				Siguiente ›
			</button>
		</div>
	</div>
</div>

{#if modalProducto}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (modalProducto = false)}
		></button>
		<div
			class="modal-panel max-w-md"
			role="dialog"
			aria-modal="true"
			aria-labelledby="modal-producto-titulo"
		>
			<div class="mb-5">
				<p class="eyebrow">Inventario</p>
				<h2 id="modal-producto-titulo" class="modal-title mt-1">
					{editandoId === null ? 'Nuevo producto' : 'Editar producto'}
				</h2>
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void guardarProducto();
				}}
				class="space-y-4"
			>
				<label class="label">
					Nombre *
					<input bind:value={fNombre} type="text" class="input" />
				</label>
				<div>
					<p class="label">Códigos de barras (opcional)</p>
					<p class="mt-0.5 text-xs leading-relaxed text-slate-600">
						Podés agregar varios: cualquiera de
						ellos sirve para escanear el producto.
					</p>
					<div class="mt-2 flex gap-2">
						<input
							bind:value={fNuevoBarcode}
							type="text"
							inputmode="numeric"
							placeholder="Ej.: 7790001234567"
							aria-label="Código de barras"
							class="input flex-1"
							onkeydown={(e) => {
								if (e.key === 'Enter') {
									e.preventDefault();
									agregarBarcode();
								}
							}}
						/>
						<button
							type="button"
							onclick={() => agregarBarcode()}
							class="btn-secondary shrink-0"
							disabled={fNuevoBarcode.trim() === ''}
						>
							+ Agregar
						</button>
					</div>
					{#if fBarcodes.length > 0}
						<ul class="mt-2 space-y-1.5">
							{#each fBarcodes as codigo (codigo)}
								<li
									class="flex items-center justify-between gap-2 rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-sm"
								>
									<span class="font-mono text-slate-800">{codigo}</span>
									<button
										type="button"
										onclick={() => quitarBarcode(codigo)}
										class="text-xs font-semibold text-rose-600 transition hover:text-rose-700 hover:underline"
									>
										Quitar
									</button>
								</li>
							{/each}
						</ul>
					{:else}
						<p class="mt-2 text-xs text-slate-600">
							Sin códigos cargados. El producto se puede buscar por nombre.
						</p>
					{/if}
				</div>
				<div class="grid grid-cols-2 gap-3">
					<label class="label">
						Precio de costo ($)
						<input bind:value={fPrecioCosto} type="text" inputmode="decimal" class="input" />
					</label>
					<label class="label">
						Precio de venta ($) *
						<input bind:value={fPrecioVenta} type="text" inputmode="decimal" class="input" />
					</label>
				</div>
				<div class="grid grid-cols-2 gap-3">
					{#if editandoId === null}
						<label class="label">
							Stock inicial
							<input bind:value={fStock} type="number" min="0" class="input" />
						</label>
					{/if}
					<label class="label">
						Stock mínimo de alerta
						<input bind:value={fStockMinimo} type="number" min="0" class="input" />
					</label>
				</div>
				{#if editandoId !== null}
					<p class="rounded-xl bg-slate-50 px-3.5 py-2.5 text-xs leading-relaxed text-slate-600">
						El stock se modifica con la acción «Stock».
					</p>
				{/if}
				<label class="label">
					Categoría
					<select bind:value={fCategoriaId} class="select">
						<option value={null}>Sin categoría</option>
						{#each categorias as categoria (categoria.id)}
							<option value={categoria.id}>{categoria.nombre}</option>
						{/each}
					</select>
				</label>

				{#if mostrarNuevaCategoria}
					<div class="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
						<p class="text-xs font-bold uppercase tracking-wide text-slate-600">
							Nueva categoría
						</p>
						<div class="mt-2 flex gap-2">
							<input
								bind:value={fCatNombre}
								type="text"
								placeholder="Nombre"
								class="input flex-1"
							/>
							<input
								bind:value={fCatColor}
								type="color"
								class="h-10 w-12 rounded-lg border border-slate-200 bg-white p-1"
							/>
							<button onclick={() => void guardarCategoria()} type="button" class="btn-primary btn-sm">
								Guardar
							</button>
						</div>
					</div>
				{:else}
					<button
						type="button"
						onclick={() => (mostrarNuevaCategoria = true)}
						class="text-xs font-semibold text-indigo-600 hover:text-indigo-700 hover:underline"
					>
						+ Nueva categoría
					</button>
				{/if}

				<div class="flex justify-end gap-2 border-t border-slate-100 pt-4">
					<button type="button" onclick={() => (modalProducto = false)} class="btn-secondary">
						Cancelar
					</button>
					<button type="submit" disabled={guardando} class="btn-primary">
						{guardando ? 'Guardando…' : 'Guardar'}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}

{#if modalStock}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (modalStock = false)}
		></button>
		<div
			class="modal-panel max-w-sm"
			role="dialog"
			aria-modal="true"
			aria-labelledby="titulo-ajuste-stock"
		>
			<div class="mb-4">
				<p class="eyebrow">Stock</p>
				<h2 id="titulo-ajuste-stock" class="modal-title mt-1">Ajustar stock</h2>
				{#if stockProducto}
					<p class="mt-1 text-sm text-slate-600">
						{stockProducto.nombre} · actual:
						<span class="font-bold text-slate-800">{stockProducto.stock}</span>
					</p>
				{/if}
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void guardarAjuste();
				}}
				class="space-y-4"
			>
				<label class="label">
					Stock nuevo *
					<input bind:value={sNuevo} type="number" min="0" class="input" />
				</label>
				<label class="label">
					Motivo *
					<input
						bind:value={sMotivo}
						type="text"
						list="motivosComunes"
						placeholder="recuento, rotura, vencimiento…"
						class="input"
					/>
					<datalist id="motivosComunes">
						<option value="recuento"></option>
						<option value="rotura"></option>
						<option value="vencimiento"></option>
						<option value="error de carga"></option>
						<option value="devolución"></option>
					</datalist>
				</label>
				<label class="label">
					Operador
					<input bind:value={sOperador} type="text" placeholder="Opcional" class="input" />
				</label>
				<div class="flex justify-end gap-2 border-t border-slate-100 pt-4">
					<button type="button" onclick={() => (modalStock = false)} class="btn-secondary">
						Cancelar
					</button>
					<button type="submit" disabled={guardando} class="btn-success">
						{guardando ? 'Guardando…' : 'Confirmar'}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}

{#if modalReposicion}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (modalReposicion = false)}
		></button>
		<div
			class="modal-panel max-w-md"
			role="dialog"
			aria-modal="true"
			aria-labelledby="titulo-reposicion-stock"
		>
			<div class="mb-4">
				<p class="eyebrow">Compra de mercadería</p>
				<h2 id="titulo-reposicion-stock" class="modal-title mt-1">Reponer stock</h2>
				{#if reposicionProducto}
					<p class="mt-1 text-sm text-slate-600">
						{reposicionProducto.nombre} · actual:
						<span class="font-bold text-slate-800">{reposicionProducto.stock}</span>
					</p>
				{/if}
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void guardarReposicion();
				}}
				class="space-y-4"
			>
				<div class="grid grid-cols-2 gap-3">
					<label class="label">
						Cantidad *
						<input bind:value={rCantidad} type="number" min="1" step="1" class="input" />
					</label>
					<label class="label">
						Costo unitario
						<input
							bind:value={rCosto}
							type="text"
							inputmode="decimal"
							placeholder="0 = sin egreso"
							class="input"
						/>
					</label>
					<label class="label">
						Fecha
						<input bind:value={rFecha} type="date" class="input" />
					</label>
					<label class="label">
						Medio de pago
						<select bind:value={rMedio} class="input">
							<option value="efectivo">Efectivo</option>
							<option value="mercado_pago">Mercado Pago</option>
						</select>
					</label>
				</div>
				<label class="label">
					Proveedor / detalle *
					<input
						bind:value={rDetalle}
						type="text"
						placeholder="Ej.: Distribuidora Norte"
						class="input"
					/>
				</label>
				<label class="flex items-start gap-2 text-xs leading-relaxed text-slate-600">
					<input
						type="checkbox"
						bind:checked={rSinCosto}
						class="mt-0.5 h-4 w-4 rounded border-slate-300 text-indigo-600"
					/>
					<span>Confirmo que esta reposición no genera egreso (costo 0).</span>
				</label>
				<p class="text-xs leading-relaxed text-slate-600">
					Si cargás costo, se registra un egreso automático en Finanzas vinculado a este
					movimiento de stock.
				</p>
				<div class="flex justify-end gap-2 border-t border-slate-100 pt-4">
					<button type="button" onclick={() => (modalReposicion = false)} class="btn-secondary">
						Cancelar
					</button>
					<button type="submit" disabled={reponiendo} class="btn-success">
						{reponiendo ? 'Reponiendo…' : 'Reponer'}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}

{#if modalReposiciones}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (modalReposiciones = false)}
		></button>
		<div
			class="modal-panel max-w-2xl"
			role="dialog"
			aria-modal="true"
			aria-labelledby="titulo-reposiciones"
		>
			<div class="mb-4">
				<p class="eyebrow">Inventario</p>
				<h2 id="titulo-reposiciones" class="modal-title mt-1">Reposiciones recientes</h2>
				<p class="mt-1 text-sm text-slate-600">
					Podés revertir una reposición activa: se descuenta el stock y se elimina su egreso automático.
				</p>
			</div>
			{#if reposiciones.length === 0}
				<p class="py-8 text-center text-sm text-slate-600">No hay reposiciones activas.</p>
			{:else}
				<div class="max-h-96 overflow-auto">
					<table class="table">
						<thead class="sticky top-0 bg-white">
							<tr>
								<th>Fecha</th>
								<th>Producto</th>
								<th class="text-right">Unidades</th>
								<th>Detalle</th>
								<th></th>
							</tr>
						</thead>
						<tbody>
							{#each reposiciones as r (r.movimiento_stock_id)}
								<tr>
									<td class="whitespace-nowrap text-xs text-slate-600">{r.fecha}</td>
									<td class="font-semibold text-slate-800">{r.producto_nombre}</td>
									<td class="text-right tabular-nums">{r.cantidad}</td>
									<td class="text-xs text-slate-600">
										{r.detalle || '—'}
										{#if r.egreso_id !== null}
											<span class="badge badge-violet">Egreso</span>
										{/if}
									</td>
									<td class="text-right">
										<button
											type="button"
											onclick={() => void revertir(r)}
											disabled={revirtiendoId !== null}
											class="btn-sm rounded-lg border border-rose-200 bg-white text-rose-600 transition hover:bg-rose-50"
										>
											{revirtiendoId === r.movimiento_stock_id ? 'Revirtiendo…' : 'Revertir'}
										</button>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
			<div class="mt-4 flex justify-end">
				<button type="button" onclick={() => (modalReposiciones = false)} class="btn-secondary">
					Cerrar
				</button>
			</div>
		</div>
	</div>
{/if}

{#if productoABaja}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (productoABaja = null)}
		></button>
		<div
			class="modal-panel max-w-sm"
			role="alertdialog"
			aria-modal="true"
			aria-labelledby="titulo-baja"
			aria-describedby="texto-baja"
		>
			<h2 id="titulo-baja" class="modal-title">¿Dar de baja el producto?</h2>
			<p id="texto-baja" class="mt-2 text-sm text-slate-600">
				Vas a dar de baja «{productoABaja.nombre}». La venta conserva su historial.
			</p>
			<div class="mt-5 flex justify-end gap-2">
				<button type="button" onclick={() => (productoABaja = null)} class="btn-secondary">
					Cancelar
				</button>
				<button
					type="button"
					onclick={() => void confirmarBaja()}
					disabled={dandoDeBaja}
					class="rounded-lg bg-rose-600 px-4 py-2 text-sm font-semibold text-white hover:bg-rose-700 disabled:opacity-50"
				>
					{dandoDeBaja ? 'Dando de baja…' : 'Dar de baja'}
				</button>
			</div>
		</div>
	</div>
{/if}
