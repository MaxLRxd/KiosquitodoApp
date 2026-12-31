<script lang="ts">
	import { onMount, tick } from 'svelte';
	import {
		crearFiado,
		crearPersona,
		eliminarFiado,
		listarFiados,
		listarPersonas,
		listarProductos,
		registrarPagoFiado,
		renombrarPersona,
		unificarPersonas
	} from '$lib/api';
	import { mensajeError, notificar } from '$lib/stores/app.svelte';
	import { formatearPesos, parsearCentavos } from '$lib/utils/moneda';
	import { fechaLocalIso, validarFechaIso } from '$lib/utils/periodos';
	import {
		limpiarNombrePersona,
		normalizarNombrePersona,
		ordenarPersonas,
		personasSimilares
	} from '$lib/utils/personas';
	import SelectorPersona from '$lib/components/SelectorPersona.svelte';
	import type {
		FiadoConPagos,
		MedioPagoFiado,
		NuevoFiado,
		NuevoPagoFiado,
		Persona,
		PersonaFiados,
		Producto
	} from '$lib/types';

	let personasCatalogo = $state<Persona[]>([]);
	let grupos = $state<PersonaFiados[]>([]);
	let productos = $state<Producto[]>([]);
	let cargando = $state(true);
	let expandidas = $state<Record<number, boolean>>({});

	// Alta de fiado.
	let fPersonaId = $state<number | null>(null);
	let fPersonaTexto = $state('');
	let fProductoId = $state('');
	let fCantidad = $state('1');
	let fImporte = $state('');
	let fFecha = $state(fechaLocalIso(new Date()));
	let guardando = $state(false);

	// Renombrar persona.
	let renombrandoId = $state<number | null>(null);
	let renombreTexto = $state('');
	let renombrando = $state(false);

	// Unificar personas duplicadas o alias.
	let unificarAbierto = $state(false);
	let unificarPrincipalId = $state<number | null>(null);
	let unificarDuplicadaId = $state<number | null>(null);
	let unificando = $state(false);

	// Pago total o parcial.
	let pagoAbierto = $state(false);
	let pagoFiado = $state<FiadoConPagos | null>(null);
	let pMonto = $state('');
	let pFecha = $state(fechaLocalIso(new Date()));
	let pMedio = $state<MedioPagoFiado>('efectivo');
	let pagando = $state(false);
	let montoPagoInput = $state<HTMLInputElement | null>(null);

	const totalAdeudado = $derived(grupos.reduce((acc, grupo) => acc + grupo.saldo, 0));
	const personasConDeuda = $derived(grupos.filter((grupo) => grupo.saldo > 0).length);
	const totalFiados = $derived(grupos.reduce((acc, grupo) => acc + grupo.cantidad, 0));
	const personaPrincipal = $derived(
		personasCatalogo.find((persona) => persona.id === unificarPrincipalId) ?? null
	);
	const personaDuplicada = $derived(
		personasCatalogo.find((persona) => persona.id === unificarDuplicadaId) ?? null
	);
	const puedeUnificar = $derived(
		!unificando &&
			personaPrincipal !== null &&
			personaDuplicada !== null &&
			personaPrincipal.id !== personaDuplicada.id
	);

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
			const [catalogo, listado] = await Promise.all([listarPersonas(), listarFiados()]);
			personasCatalogo = catalogo;
			grupos = listado;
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

	function estaExpandida(personaId: number): boolean {
		return expandidas[personaId] ?? false;
	}

	function alternar(personaId: number): void {
		expandidas[personaId] = !estaExpandida(personaId);
	}

	function resolverPersonaFiado(): Persona | null {
		if (fPersonaId !== null) {
			return personasCatalogo.find((p) => p.id === fPersonaId) ?? null;
		}
		const normalizado = normalizarNombrePersona(fPersonaTexto);
		if (!normalizado) return null;
		return (
			personasCatalogo.find((p) => normalizarNombrePersona(p.nombre) === normalizado) ?? null
		);
	}

	async function crearPersonaDesdeFiados(nombre: string): Promise<Persona | null> {
		try {
			const persona = await crearPersona(nombre);
			personasCatalogo = ordenarPersonas([
				...personasCatalogo.filter((p) => p.id !== persona.id),
				persona
			]);
			return persona;
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
			return null;
		}
	}

	async function guardarFiado(): Promise<void> {
		if (guardando) return;
		const persona = resolverPersonaFiado();
		if (!persona) {
			notificar('Elegí una persona de la lista o creá una nueva', 'warn', true);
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
			persona_id: persona.id,
			producto_id: productoId,
			cantidad,
			importe,
			fecha: fFecha
		};
		guardando = true;
		try {
			const creado = await crearFiado(nuevo);
			notificar(`Fiado registrado para ${persona.nombre}`, 'success');
			fPersonaId = null;
			fPersonaTexto = '';
			fCantidad = '1';
			fFecha = fechaLocalIso(new Date());
			recalcularImporte();
			await Promise.all([cargar(), cargarProductos()]);
			const grupo = grupos.find((g) => g.fiados.some((item) => item.fiado.id === creado.id));
			if (grupo) expandidas[grupo.persona_id] = true;
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			guardando = false;
		}
	}

	function iniciarRenombre(grupo: PersonaFiados): void {
		renombrandoId = grupo.persona_id;
		renombreTexto = grupo.persona;
	}

	async function guardarRenombre(grupo: PersonaFiados): Promise<void> {
		if (renombrando) return;
		const nombre = limpiarNombrePersona(renombreTexto);
		if (!nombre) {
			notificar('Indicá el nombre de la persona', 'warn', true);
			return;
		}
		if (nombre === grupo.persona) {
			renombrandoId = null;
			return;
		}
		const similares = personasSimilares(nombre, personasCatalogo).filter(
			(p) => p.id !== grupo.persona_id
		);
		if (similares.length > 0) {
			const confirmado = window.confirm(
				`«${nombre}» se parece a ${similares.map((p) => `«${p.nombre}»`).join(', ')}. ¿Renombrar igual?`
			);
			if (!confirmado) return;
		}
		renombrando = true;
		try {
			await renombrarPersona(grupo.persona_id, nombre);
			notificar('Persona renombrada', 'success');
			renombrandoId = null;
			await cargar();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			renombrando = false;
		}
	}

	function abrirUnificar(principalFijadoId?: number): void {
		if (personasCatalogo.length < 2) {
			notificar('Necesitás al menos dos personas para unificar', 'warn', true);
			return;
		}
		const principal =
			principalFijadoId === undefined
				? personasCatalogo[0]
				: (personasCatalogo.find((persona) => persona.id === principalFijadoId) ??
					personasCatalogo[0]);
		const similares = personasSimilares(principal.nombre, personasCatalogo).filter(
			(persona) => persona.id !== principal.id
		);
		const duplicada =
			similares[0] ?? personasCatalogo.find((persona) => persona.id !== principal.id)!;
		unificarPrincipalId = principal.id;
		unificarDuplicadaId = duplicada.id;
		unificarAbierto = true;
	}

	async function confirmarUnificacion(): Promise<void> {
		if (!puedeUnificar || !personaPrincipal || !personaDuplicada) return;
		unificando = true;
		try {
			await unificarPersonas(personaPrincipal.id, personaDuplicada.id);
			notificar(
				`«${personaDuplicada.nombre}» se unificó con «${personaPrincipal.nombre}»`,
				'success'
			);
			unificarAbierto = false;
			renombrandoId = null;
			await cargar();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			unificando = false;
		}
	}

	async function abrirPago(item: FiadoConPagos): Promise<void> {
		pagoFiado = item;
		pMonto = pesosParaInput(item.fiado.saldo);
		pFecha = fechaLocalIso(new Date());
		pMedio = 'efectivo';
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
		if (pMedio !== 'efectivo' && pMedio !== 'mercado_pago') {
			notificar('Elegí Efectivo o Mercado Pago como medio de pago', 'warn', true);
			return;
		}

		const pago: NuevoPagoFiado = {
			fiado_id: pagoFiado.fiado.id,
			monto,
			fecha: pFecha,
			medio: pMedio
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
		if (event.key !== 'Escape') return;
		if (pagoAbierto && !pagando) {
			pagoAbierto = false;
			event.preventDefault();
		} else if (unificarAbierto && !unificando) {
			unificarAbierto = false;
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
			<p class="page-subtitle">Registrá lo que cada persona debe y seguí el saldo pendiente.</p>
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
				<SelectorPersona
					personas={personasCatalogo}
					bind:value={fPersonaId}
					bind:texto={fPersonaTexto}
					oncrear={crearPersonaDesdeFiados}
					label="Persona *"
					placeholder="Buscar o crear una persona…"
				/>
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
				<p class="-mt-2 text-[11px] leading-relaxed text-slate-600">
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
					<p class="mt-1 text-xs text-slate-600">
						Clic en una persona para desplegar sus fiados y pagos.
					</p>
					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							class="btn-ghost btn-sm"
							disabled={personasCatalogo.length < 2}
							onclick={() => abrirUnificar()}
						>
							Unificar persona
						</button>
					</div>
				</div>
			</div>

			{#if cargando}
				<div class="mt-6 flex items-center gap-2 text-sm text-slate-600">
					<span class="h-2 w-2 animate-pulse-soft rounded-full bg-indigo-500"></span>
					Cargando fiados…
				</div>
			{:else if grupos.length === 0}
				<div class="empty-state mt-5">
					<p class="text-sm font-semibold text-slate-700">Todavía no hay fiados</p>
					<p class="mt-1 max-w-sm text-xs text-slate-600">
						Cargá el primero con el formulario de la izquierda. Podés anotar varias compras a
						nombre de la misma persona.
					</p>
				</div>
			{:else}
				<div class="mt-4 space-y-3">
					{#each grupos as grupo (grupo.persona_id)}
						{@const abierta = estaExpandida(grupo.persona_id)}
						<div class="overflow-hidden rounded-2xl border border-slate-200">
							<button
								type="button"
								class="flex w-full items-center gap-3 px-4 py-3 text-left transition hover:bg-slate-50"
								aria-expanded={abierta}
								onclick={() => alternar(grupo.persona_id)}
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
									<span class="block text-xs text-slate-600">
										{grupo.cantidad} {grupo.cantidad === 1 ? 'fiado' : 'fiados'}
										{#if grupo.pagado > 0}
											· Pagado {formatearPesos(grupo.pagado)}
										{/if}
									</span>
								</span>
								<span class="text-right">
									<span class="block text-[10px] font-bold uppercase tracking-wide text-slate-600">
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
									class="grid h-6 w-6 shrink-0 place-items-center rounded-lg bg-slate-100 text-xs font-bold text-slate-600"
									aria-hidden="true"
								>
									{abierta ? '−' : '+'}
								</span>
							</button>

							{#if abierta}
								<div class="border-t border-slate-100 bg-slate-50/60 p-3">
									{#if renombrandoId === grupo.persona_id}
										<div class="mb-3 flex flex-wrap items-center gap-2 rounded-xl border border-indigo-100 bg-white p-2">
											<input
												bind:value={renombreTexto}
												type="text"
												class="input min-w-0 flex-1 !py-1.5 text-sm"
												aria-label="Nuevo nombre"
											/>
											<button
												type="button"
												class="btn-primary btn-sm"
												disabled={renombrando}
												onclick={() => void guardarRenombre(grupo)}
											>
												{renombrando ? 'Guardando…' : 'Guardar nombre'}
											</button>
											<button
												type="button"
												class="btn-ghost btn-sm"
												disabled={renombrando}
												onclick={() => (renombrandoId = null)}
											>
												Cancelar
											</button>
										</div>
									{:else}
										<div class="mb-2 flex flex-wrap items-center justify-between gap-2 px-1">
											{#if grupo.pagado > 0}
												<p class="text-[11px] text-slate-600">
													Total fiado {formatearPesos(grupo.total)} · Total pagado {formatearPesos(
														grupo.pagado
													)}
												</p>
											{:else}
												<span></span>
											{/if}
											<div class="flex flex-wrap gap-1.5">
												<button
													type="button"
													class="btn-ghost btn-sm"
													onclick={() => iniciarRenombre(grupo)}
												>
													Renombrar
												</button>
												{#if personasCatalogo.length > 1}
													<button
														type="button"
														class="btn-ghost btn-sm"
														onclick={() => abrirUnificar(grupo.persona_id)}
													>
														Unir con otra…
													</button>
												{/if}
											</div>
										</div>
									{/if}
									<div class="space-y-2">
										{#each grupo.fiados as item (item.fiado.id)}
											<div class="rounded-xl border border-slate-200 bg-white p-3">
												<div class="flex flex-wrap items-start justify-between gap-2">
													<div class="min-w-0">
														<p class="text-sm font-bold text-slate-900">
															{item.fiado.producto_nombre}
														</p>
														<p class="mt-0.5 text-xs text-slate-600">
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
													<p class="mt-2 text-[11px] text-slate-600">
														Pagado: {formatearPesos(item.fiado.pagado)}
													</p>
												{/if}

												{#if item.pagos.length > 0}
													<ul class="mt-2 space-y-1 border-t border-slate-100 pt-2">
														{#each item.pagos as pago (pago.id)}
															<li
																class="flex items-center justify-between gap-2 text-[11px] text-slate-600"
															>
																<span
																	>Pago del {pago.fecha} · {pago.medio === 'mercado_pago'
																		? 'Mercado Pago'
																		: 'Efectivo'}</span
																>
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
				<p class="mt-1 text-sm text-slate-600">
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
				<label class="label">
					Medio de pago *
					<select bind:value={pMedio} class="input" required>
						<option value="efectivo">Efectivo</option>
						<option value="mercado_pago">Mercado Pago</option>
					</select>
				</label>
				<p class="text-[11px] leading-relaxed text-slate-600">
					Podés ingresar un pago parcial; el saldo baja automáticamente. El máximo es {formatearPesos(
						pagoFiado.fiado.saldo
					)}. El medio elegido se integra con Cierre de caja y Finanzas.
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

{#if unificarAbierto}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (unificarAbierto = false)}
		></button>
		<div
			class="modal-panel max-w-md"
			role="dialog"
			aria-modal="true"
			aria-labelledby="titulo-unificar-persona"
		>
			<div class="mb-4">
				<p class="eyebrow">Personas</p>
				<h2 id="titulo-unificar-persona" class="modal-title mt-1">Unificar persona</h2>
				<p class="mt-1 text-sm text-slate-600">
					Uní alias o nombres duplicados para que todos los fiados queden en una sola cuenta.
				</p>
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void confirmarUnificacion();
				}}
				class="space-y-4"
			>
				<label class="label">
					Persona principal (se conserva)
					<select bind:value={unificarPrincipalId} class="input">
						{#each personasCatalogo as persona (persona.id)}
							<option value={persona.id} disabled={persona.id === unificarDuplicadaId}>
								{persona.nombre}
							</option>
						{/each}
					</select>
				</label>
				<label class="label">
					Persona a unir (se elimina)
					<select bind:value={unificarDuplicadaId} class="input">
						{#each personasCatalogo as persona (persona.id)}
							<option value={persona.id} disabled={persona.id === unificarPrincipalId}>
								{persona.nombre}
							</option>
						{/each}
					</select>
				</label>
				{#if personaPrincipal && personaDuplicada}
					<p class="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs leading-relaxed text-amber-900">
						{`Los fiados y pagos de «${personaDuplicada.nombre}» pasarán a «${personaPrincipal.nombre}». «${personaDuplicada.nombre}» dejará de aparecer en el listado.`}
					</p>
				{/if}
				<div class="flex justify-end gap-2 pt-2">
					<button
						type="button"
						class="btn-ghost"
						disabled={unificando}
						onclick={() => (unificarAbierto = false)}
					>
						Cancelar
					</button>
					<button type="submit" class="btn-primary" disabled={!puedeUnificar}>
						{unificando ? 'Unificando…' : 'Unificar'}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}
