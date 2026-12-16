<script lang="ts">
	import { onMount, tick } from 'svelte';
	import {
		crearFiado,
		eliminarFiado,
		listarFiados,
		listarProductos,
		registrarPagoFiado
	} from '$lib/api';
	import { mensajeError, notificar } from '$lib/stores/app.svelte';
	import { formatearPesos, parsearCentavos } from '$lib/utils/moneda';
	import { fechaLocalIso, validarFechaIso } from '$lib/utils/periodos';
	import type {
		FiadoConPagos,
		NuevoFiado,
		NuevoPagoFiado,
		PersonaFiados,
		Producto
	} from '$lib/types';

	let personas = $state<PersonaFiados[]>([]);
	let productos = $state<Producto[]>([]);
	let cargando = $state(true);
	let expandidas = $state<Record<string, boolean>>({});

	// Alta de fiado.
	let fPersona = $state('');
	let fProductoId = $state('');
	let fCantidad = $state('1');
	let fImporte = $state('');
	let fFecha = $state(fechaLocalIso(new Date()));
	let guardando = $state(false);
	let personaInput = $state<HTMLInputElement | null>(null);

	// Pago total o parcial.
	let pagoAbierto = $state(false);
	let pagoFiado = $state<FiadoConPagos | null>(null);
	let pMonto = $state('');
	let pFecha = $state(fechaLocalIso(new Date()));
	let pagando = $state(false);
	let montoPagoInput = $state<HTMLInputElement | null>(null);

	const totalAdeudado = $derived(personas.reduce((acc, grupo) => acc + grupo.saldo, 0));
	const personasConDeuda = $derived(personas.filter((grupo) => grupo.saldo > 0).length);
	const totalFiados = $derived(personas.reduce((acc, grupo) => acc + grupo.cantidad, 0));

	function pesosParaInput(centavos: number): string {
		return (centavos / 100).toFixed(2).replace('.', ',');
	}

	function esFechaValida(fecha: string, etiqueta: string): boolean {
		const error = validarFechaIso(fecha);
		if (error) notificar(`${etiqueta}: ${error}`, 'warn', true);
		return error === null;
	}

	async function cargar(): Promise<void> {
		cargando = true;
		try {
			personas = await listarFiados();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			cargando = false;
		}
	}

	async function cargarProductos(): Promise<void> {
		try {
			const lista = await listarProductos('', null, 500, 0);
			productos = lista.filter((p) => p.activo);
			if (!productos.some((p) => String(p.id) === fProductoId)) {
				fProductoId = productos[0] ? String(productos[0].id) : '';
				recalcularImporte();
			}
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		}
	}

	function recalcularImporte(): void {
		const producto = productos.find((p) => String(p.id) === fProductoId);
		const cantidad = Number(fCantidad);
		if (!producto || !Number.isInteger(cantidad) || cantidad <= 0) return;
		fImporte = pesosParaInput(producto.precio_venta * cantidad);
	}

	function estaExpandida(persona: string): boolean {
		return expandidas[persona] ?? false;
	}

	function alternar(persona: string): void {
		expandidas[persona] = !estaExpandida(persona);
	}

	async function guardarFiado(): Promise<void> {
		if (guardando) return;
		const persona = fPersona.trim();
		if (!persona) {
			notificar('Indicá el nombre de la persona', 'warn', true);
			return;
		}
		const productoId = Number(fProductoId);
		if (!productoId) {
			notificar('Elegí un producto del inventario', 'warn', true);
			return;
		}
		const cantidad = Number(fCantidad);
		if (!Number.isInteger(cantidad) || cantidad <= 0) {
			notificar('La cantidad debe ser un entero mayor a cero', 'warn', true);
			return;
		}
		const importe = parsearCentavos(fImporte);
		if (importe === null || importe <= 0) {
			notificar('El importe debe ser un monto mayor a cero', 'warn', true);
			return;
		}
		if (!esFechaValida(fFecha, 'La fecha del fiado')) return;

		const nuevo: NuevoFiado = {
			persona,
			producto_id: productoId,
			cantidad,
			importe,
			fecha: fFecha
		};
		guardando = true;
		try {
			const creado = await crearFiado(nuevo);
			notificar('Fiado registrado', 'success');
			fPersona = '';
			fCantidad = '1';
			fFecha = fechaLocalIso(new Date());
			recalcularImporte();
			await Promise.all([cargar(), cargarProductos()]);
			const grupo = personas.find((g) =>
				g.fiados.some((item) => item.fiado.id === creado.id)
			);
			if (grupo) expandidas[grupo.persona] = true;
			personaInput?.focus();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			guardando = false;
		}
	}

	async function abrirPago(item: FiadoConPagos): Promise<void> {
		pagoFiado = item;
		pMonto = pesosParaInput(item.fiado.saldo);
		pFecha = fechaLocalIso(new Date());
		pagoAbierto = true;
		await tick();
		montoPagoInput?.select();
	}

	async function confirmarPago(): Promise<void> {
		if (pagando || !pagoFiado) return;
		const monto = parsearCentavos(pMonto);
		if (monto === null || monto <= 0) {
			notificar('El monto del pago debe ser mayor a cero', 'warn', true);
			return;
		}
		if (!esFechaValida(pFecha, 'La fecha del pago')) return;

		const pago: NuevoPagoFiado = {
			fiado_id: pagoFiado.fiado.id,
			monto,
			fecha: pFecha
		};
		pagando = true;
		try {
			await registrarPagoFiado(pago);
			notificar('Pago registrado', 'success');
			pagoAbierto = false;
			await cargar();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			pagando = false;
		}
	}

	async function borrarFiado(item: FiadoConPagos): Promise<void> {
		const confirmado = window.confirm(
			`¿Eliminar el fiado de ${item.fiado.producto_nombre} por ${formatearPesos(
				item.fiado.importe
			)}? Se borran también sus pagos.`
		);
		if (!confirmado) return;
		try {
			await eliminarFiado(item.fiado.id);
			notificar('Fiado eliminado', 'success');
			await Promise.all([cargar(), cargarProductos()]);
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		}
	}

	function manejarTeclas(event: KeyboardEvent): void {
		if (event.key === 'Escape' && pagoAbierto && !pagando) {
			pagoAbierto = false;
			event.preventDefault();
		}
	}

	onMount(() => {
		void cargarProductos();
		void cargar();
	});
</script>

<svelte:window onkeydown={manejarTeclas} />

<div class="page">
	<div class="page-header">
		<div>
			<p class="eyebrow">Cuentas por cobrar</p>
			<h1 class="page-title mt-1">Fiados</h1>
			<p class="page-subtitle">
				Registrá lo que cada persona debe. En la vista previa ves solo el total adeudado;
				hacé clic en la persona para desplegar el detalle de sus fiados y pagos.
			</p>
		</div>
	</div>

	<div class="mt-5 grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
		<div class="stat-card">
			<p class="stat-label">Total adeudado</p>
			<p class="stat-value">{formatearPesos(totalAdeudado)}</p>
			<p class="stat-hint">Saldo pendiente de todos los fiados</p>
		</div>
		<div class="stat-card">
			<p class="stat-label">Personas con deuda</p>
			<p class="stat-value">{personasConDeuda}</p>
			<p class="stat-hint">
				{personasConDeuda === 1
					? '1 persona debe dinero'
					: `${personasConDeuda} personas deben dinero`}
			</p>
		</div>
		<div class="stat-card">
			<p class="stat-label">Fiados registrados</p>
			<p class="stat-value">{totalFiados}</p>
			<p class="stat-hint">Incluye los ya pagados</p>
		</div>
	</div>

	<div class="mt-5 grid gap-4 xl:grid-cols-[1fr_1.25fr]">
		<div class="card-pad">
			<p class="eyebrow">Nuevo registro</p>
			<h2 class="card-title mt-1">Cargar un fiado</h2>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void guardarFiado();
				}}
				class="mt-4 space-y-4"
			>
				<label class="label">
					Persona *
					<input
						bind:value={fPersona}
						bind:this={personaInput}
						list="personas-fiados"
						type="text"
						placeholder="Ej.: Ana"
						autocomplete="off"
						class="input"
					/>
					<datalist id="personas-fiados">
						{#each personas as grupo (grupo.persona)}
							<option value={grupo.persona}></option>
						{/each}
					</datalist>
				</label>
				<label class="label">
					Producto *
					<select bind:value={fProductoId} onchange={recalcularImporte} class="input">
						{#if productos.length === 0}
							<option value="">Sin productos disponibles</option>
						{/if}
						{#each productos as producto (producto.id)}
							<option value={String(producto.id)}>
								{producto.nombre} · {formatearPesos(producto.precio_venta)} · Stock: {producto.stock}
							</option>
						{/each}
					</select>
				</label>
				<div class="grid grid-cols-2 gap-3">
					<label class="label">
						Cantidad *
						<input
							bind:value={fCantidad}
							oninput={recalcularImporte}
							type="number"
							min="1"
							step="1"
							class="input"
						/>
					</label>
					<label class="label">
						Importe total *
						<input
							bind:value={fImporte}
							type="text"
							inputmode="decimal"
							placeholder="0,00"
							class="input"
						/>
					</label>
				</div>
				<p class="-mt-2 text-[11px] leading-relaxed text-slate-500">
					Se calcula con el precio de venta × cantidad; podés corregirlo si acordaste otro
					importe.
				</p>
				<label class="label">
					Fecha *
					<input bind:value={fFecha} type="date" class="input" />
				</label>
				<div class="flex justify-end pt-1">
					<button type="submit" disabled={guardando} class="btn-primary">
						{guardando ? 'Guardando…' : 'Registrar fiado'}
					</button>
				</div>
			</form>
		</div>

		<div class="card-pad">
			<div class="flex flex-wrap items-start justify-between gap-3">
				<div>
					<p class="eyebrow">Vista previa</p>
					<h2 class="card-title mt-1">Personas</h2>
					<p class="mt-1 text-xs text-slate-500">
						Clic en una persona para desplegar sus fiados y pagos.
					</p>
				</div>
			</div>

			{#if cargando}
				<div class="mt-6 flex items-center gap-2 text-sm text-slate-500">
					<span class="h-2 w-2 animate-pulse-soft rounded-full bg-indigo-500"></span>
					Cargando fiados…
				</div>
			{:else if personas.length === 0}
				<div class="empty-state mt-5">
					<p class="text-sm font-semibold text-slate-700">Todavía no hay fiados</p>
					<p class="mt-1 max-w-sm text-xs text-slate-500">
						Cargá el primero con el formulario de la izquierda. Podés anotar varias compras a
						nombre de la misma persona.
					</p>
				</div>
			{:else}
				<div class="mt-4 space-y-3">
					{#each personas as grupo (grupo.persona)}
						{@const abierta = expandidas[grupo.persona] ?? false}
						<div class="overflow-hidden rounded-2xl border border-slate-200">
							<button
								type="button"
								class="flex w-full items-center gap-3 px-4 py-3 text-left transition hover:bg-slate-50"
								aria-expanded={abierta}
								onclick={() => alternar(grupo.persona)}
							>
								<span
									class="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-indigo-50 text-sm font-black text-indigo-700"
								>
									{grupo.persona.trim().charAt(0).toUpperCase()}
								</span>
								<span class="min-w-0 flex-1">
									<span class="block truncate text-sm font-bold text-slate-900">
										{grupo.persona}
									</span>
									<span class="block text-xs text-slate-500">
										{grupo.cantidad} {grupo.cantidad === 1 ? 'fiado' : 'fiados'}
										{#if grupo.pagado > 0}
											· Pagado {formatearPesos(grupo.pagado)}
										{/if}
									</span>
								</span>
								<span class="text-right">
									<span class="block text-[10px] font-bold uppercase tracking-wide text-slate-400">
										{grupo.saldo > 0 ? 'Debe' : 'Al día'}
									</span>
									<span
										class="block text-base font-black tabular-nums {grupo.saldo > 0
											? 'text-rose-600'
											: 'text-emerald-600'}"
									>
										{formatearPesos(grupo.saldo)}
									</span>
								</span>
								<span
									class="grid h-6 w-6 shrink-0 place-items-center rounded-lg bg-slate-100 text-xs font-bold text-slate-500"
									aria-hidden="true"
								>
									{abierta ? '−' : '+'}
								</span>
							</button>

							{#if abierta}
								<div class="border-t border-slate-100 bg-slate-50/60 p-3">
									{#if grupo.pagado > 0}
										<p class="mb-2 px-1 text-[11px] text-slate-500">
											Total fiado {formatearPesos(grupo.total)} · Total pagado {formatearPesos(
												grupo.pagado
											)}
										</p>
									{/if}
									<div class="space-y-2">
										{#each grupo.fiados as item (item.fiado.id)}
											<div class="rounded-xl border border-slate-200 bg-white p-3">
												<div class="flex flex-wrap items-start justify-between gap-2">
													<div class="min-w-0">
														<p class="text-sm font-bold text-slate-900">
															{item.fiado.producto_nombre}
														</p>
														<p class="mt-0.5 text-xs text-slate-500">
															{item.fiado.cantidad}
															{item.fiado.cantidad === 1 ? 'unidad' : 'unidades'} · {item.fiado
																.fecha}
														</p>
													</div>
													<div class="text-right">
														<p class="text-sm font-black tabular-nums text-slate-900">
															{formatearPesos(item.fiado.importe)}
														</p>
														{#if item.fiado.saldo > 0}
															<p class="text-[11px] font-semibold text-rose-600">
																Saldo {formatearPesos(item.fiado.saldo)}
															</p>
														{:else}
															<span class="badge-success mt-1">Pagado</span>
														{/if}
													</div>
												</div>

												{#if item.fiado.pagado > 0}
													<p class="mt-2 text-[11px] text-slate-500">
														Pagado: {formatearPesos(item.fiado.pagado)}
													</p>
												{/if}

												{#if item.pagos.length > 0}
													<ul class="mt-2 space-y-1 border-t border-slate-100 pt-2">
														{#each item.pagos as pago (pago.id)}
															<li
																class="flex items-center justify-between gap-2 text-[11px] text-slate-500"
															>
																<span>Pago del {pago.fecha}</span>
																<span class="font-semibold tabular-nums text-emerald-700">
																	{formatearPesos(pago.monto)}
																</span>
															</li>
														{/each}
													</ul>
												{/if}

												<div class="mt-3 flex flex-wrap justify-end gap-2">
													{#if item.fiado.saldo > 0}
														<button
															type="button"
															class="btn-success btn-sm"
															onclick={() => abrirPago(item)}
														>
															Registrar pago
														</button>
													{/if}
													<button
														type="button"
														class="btn-ghost btn-sm text-rose-600"
														onclick={() => borrarFiado(item)}
													>
														Eliminar
													</button>
												</div>
											</div>
										{/each}
									</div>
								</div>
							{/if}
						</div>
					{/each}
				</div>
			{/if}
		</div>
	</div>
</div>

{#if pagoAbierto && pagoFiado}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (pagoAbierto = false)}
		></button>
		<div
			class="modal-panel max-w-md"
			role="dialog"
			aria-modal="true"
			aria-labelledby="titulo-pago-fiado"
		>
			<div class="mb-4">
				<p class="eyebrow">Fiados</p>
				<h2 id="titulo-pago-fiado" class="modal-title mt-1">Registrar pago</h2>
				<p class="mt-1 text-sm text-slate-500">
					{pagoFiado.fiado.persona} · {pagoFiado.fiado.producto_nombre} · Saldo pendiente {formatearPesos(
						pagoFiado.fiado.saldo
					)}
				</p>
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void confirmarPago();
				}}
				class="space-y-4"
			>
				<div class="grid grid-cols-2 gap-3">
					<label class="label">
						Monto *
						<input
							bind:value={pMonto}
							bind:this={montoPagoInput}
							type="text"
							inputmode="decimal"
							class="input"
						/>
					</label>
					<label class="label">
						Fecha *
						<input bind:value={pFecha} type="date" class="input" />
					</label>
				</div>
				<p class="text-[11px] leading-relaxed text-slate-500">
					Podés ingresar un pago parcial; el saldo baja automáticamente. El máximo es {formatearPesos(
						pagoFiado.fiado.saldo
					)}.
				</p>
				<div class="flex justify-end gap-2 pt-2">
					<button
						type="button"
						class="btn-ghost"
						disabled={pagando}
						onclick={() => (pagoAbierto = false)}
					>
						Cancelar
					</button>
					<button type="submit" disabled={pagando} class="btn-primary">
						{pagando ? 'Registrando…' : 'Registrar pago'}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}
