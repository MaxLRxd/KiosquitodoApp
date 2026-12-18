<script lang="ts">
	import { onMount, tick } from 'svelte';
	import {
		crearEgreso,
		eliminarEgreso,
		guardarSaldoPeriodo,
		listarEgresosPeriodo,
		listarProductos,
		reponerStock,
		resumenFinanzas
	} from '$lib/api';
	import { mensajeError, notificar } from '$lib/stores/app.svelte';
	import { formatearPesos, parsearCentavos } from '$lib/utils/moneda';
	import {
		etiquetaPeriodo,
		fechaLocalIso,
		parsearFechaLocal,
		rangoPeriodo,
		sumarPeriodo,
		validarFechaIso
	} from '$lib/utils/periodos';
	import type {
		CategoriaEgreso,
		Egreso,
		MedioEgreso,
		NuevoEgreso,
		Producto,
		ReposicionStock,
		ResumenFinanzas,
		SaldoPeriodo,
		TipoPeriodo
	} from '$lib/types';

	const TIPOS: { valor: TipoPeriodo; etiqueta: string }[] = [
		{ valor: 'dia', etiqueta: 'Día' },
		{ valor: 'semana', etiqueta: 'Semana' },
		{ valor: 'mes', etiqueta: 'Mes' },
		{ valor: 'trimestre', etiqueta: 'Trimestre' },
		{ valor: 'cuatrimestre', etiqueta: 'Cuatrimestre' }
	];

	const CATEGORIAS: { valor: CategoriaEgreso; etiqueta: string }[] = [
		{ valor: 'proveedor', etiqueta: 'Proveedor' },
		{ valor: 'servicios', etiqueta: 'Servicios' },
		{ valor: 'retiro', etiqueta: 'Retiro' },
		{ valor: 'otros', etiqueta: 'Otros' }
	];

	let tipo = $state<TipoPeriodo>('mes');
	let referencia = $state(fechaLocalIso(new Date()));
	let resumen = $state<ResumenFinanzas | null>(null);
	let egresos = $state<Egreso[]>([]);
	let productos = $state<Producto[]>([]);
	let cargando = $state(false);

	// Saldo inicial / real del período.
	let eInicial = $state('');
	let mpInicial = $state('');
	let eReal = $state('');
	let mpReal = $state('');
	let notas = $state('');
	let guardandoSaldo = $state(false);

	// Alta de egreso manual.
	let modalEgreso = $state(false);
	let fFecha = $state(fechaLocalIso(new Date()));
	let fMonto = $state('');
	let fDetalle = $state('');
	let fCategoria = $state<CategoriaEgreso>('proveedor');
	let fMedio = $state<MedioEgreso>('efectivo');
	let guardandoEgreso = $state(false);

	// Reposición de stock (prueba aislada del egreso automático).
	let modalReposicion = $state(false);
	let rProductoId = $state('');
	let rCantidad = $state('1');
	let rCosto = $state('');
	let rDetalle = $state('');
	let rFecha = $state(fechaLocalIso(new Date()));
	let rMedio = $state<MedioEgreso>('efectivo');
	let rSinCosto = $state(false);
	let reponiendo = $state(false);

	// Variables NO reactivas: se usan solo para coordinar cargas y no deben
	// crear dependencias dentro del `$effect` (si fueran `$state`, el
	// `++secuenciaCarga` dentro de `cargar()` re-dispararía el efecto en bucle).
	let secuenciaCarga = 0;
	let saldoEditado = false;
	let fechaEgresoInput = $state<HTMLInputElement | null>(null);
	let productoReposicionInput = $state<HTMLSelectElement | null>(null);

	function pesosParaInput(centavos: number): string {
		return (centavos / 100).toFixed(2).replace('.', ',');
	}

	type MontoLeido = { valido: boolean; centavos: number | null };

	function leerMonto(valor: string, etiqueta: string, permitirVacio: boolean): MontoLeido {
		if (permitirVacio && valor.trim() === '') return { valido: true, centavos: null };
		const centavos = parsearCentavos(valor);
		if (centavos === null || centavos < 0) {
			notificar(`${etiqueta} debe ser un monto válido`, 'warn', true);
			return { valido: false, centavos: null };
		}
		return { valido: true, centavos };
	}

	function fechaValida(fecha: string, etiqueta: string): boolean {
		const error = validarFechaIso(fecha);
		if (error) notificar(`${etiqueta}: ${error}`, 'warn', true);
		return error === null;
	}

	function cargarFormularioSaldo(r: ResumenFinanzas): void {
		eInicial = pesosParaInput(r.efectivo_inicial);
		mpInicial = pesosParaInput(r.mp_inicial);
		eReal = r.efectivo_real === null ? '' : pesosParaInput(r.efectivo_real);
		mpReal = r.mp_real === null ? '' : pesosParaInput(r.mp_real);
		notas = r.notas ?? '';
	}

	async function cargar(forzarFormulario = false): Promise<void> {
		const secuencia = ++secuenciaCarga;
		cargando = true;
		try {
			const [r, e] = await Promise.all([
				resumenFinanzas(tipo, referencia),
				listarEgresosPeriodo(tipo, referencia)
			]);
			if (secuencia !== secuenciaCarga) return;
			resumen = r;
			egresos = e;
			if (forzarFormulario || !saldoEditado) cargarFormularioSaldo(r);
		} catch (err) {
			if (secuencia === secuenciaCarga) notificar(mensajeError(err), 'error', true);
		} finally {
			if (secuencia === secuenciaCarga) cargando = false;
		}
	}

	async function cargarProductos(): Promise<void> {
		try {
			const lista = await listarProductos('', null, 500, 0);
			productos = lista.filter((p) => p.activo);
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		}
	}

	async function guardarSaldo(): Promise<void> {
		if (guardandoSaldo) return;
		if (!fechaValida(referencia, 'La fecha de referencia')) return;
		const inicialEfectivo = leerMonto(eInicial, 'El efectivo inicial', false);
		const inicialMp = leerMonto(mpInicial, 'El saldo MP inicial', false);
		const realEfectivo = leerMonto(eReal, 'El efectivo real', true);
		const realMp = leerMonto(mpReal, 'El saldo MP real', true);
		if (
			!inicialEfectivo.valido ||
			!inicialMp.valido ||
			!realEfectivo.valido ||
			!realMp.valido
		) {
			return;
		}
		const inicio =
			resumen?.inicio ?? rangoPeriodo(tipo, parsearFechaLocal(referencia)).inicio;
		const saldo: SaldoPeriodo = {
			tipo,
			inicio,
			efectivo_inicial: inicialEfectivo.centavos ?? 0,
			mp_inicial: inicialMp.centavos ?? 0,
			efectivo_real: realEfectivo.centavos,
			mp_real: realMp.centavos,
			notas: notas.trim() === '' ? null : notas.trim()
		};
		guardandoSaldo = true;
		try {
			await guardarSaldoPeriodo(saldo);
			notificar('Saldo del período guardado', 'success');
			saldoEditado = false;
			await cargar(true);
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			guardandoSaldo = false;
		}
	}

	function usarCalculadoComoReal(): void {
		if (!resumen) return;
		eReal = pesosParaInput(resumen.efectivo_calculado);
		mpReal = pesosParaInput(resumen.mp_calculado);
		saldoEditado = true;
	}

	async function abrirEgreso(): Promise<void> {
		fFecha = referencia;
		fMonto = '';
		fDetalle = '';
		fCategoria = 'proveedor';
		fMedio = 'efectivo';
		modalEgreso = true;
		await tick();
		fechaEgresoInput?.focus();
	}

	async function guardarEgreso(): Promise<void> {
		if (guardandoEgreso) return;
		if (!fechaValida(fFecha, 'La fecha del egreso')) return;
		const importe = leerMonto(fMonto, 'El monto del egreso', false);
		if (!importe.valido || (importe.centavos ?? 0) <= 0) {
			if (importe.valido) notificar('El monto del egreso debe ser mayor a cero', 'warn', true);
			return;
		}
		if (fDetalle.trim() === '') {
			notificar('Indicá un detalle para el egreso', 'warn', true);
			return;
		}
		const nuevo: NuevoEgreso = {
			fecha: fFecha,
			monto: importe.centavos ?? 0,
			detalle: fDetalle.trim(),
			categoria: fCategoria,
			medio: fMedio
		};

		guardandoEgreso = true;
		try {
			try {
				await crearEgreso(nuevo, false);
			} catch (err) {
				const mensaje = mensajeError(err);
				if (!mensaje.includes('Posible duplicado:')) throw err;
				if (!window.confirm(`${mensaje}\n\n¿Registrar el egreso igual?`)) return;
				await crearEgreso(nuevo, true);
			}
			notificar('Egreso registrado', 'success');
			modalEgreso = false;
			await cargar();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			guardandoEgreso = false;
		}
	}

	async function borrarEgreso(egreso: Egreso): Promise<void> {
		if (
			!window.confirm(
				`¿Eliminar el egreso "${egreso.detalle}" por ${formatearPesos(egreso.monto)}?`
			)
		) {
			return;
		}
		try {
			await eliminarEgreso(egreso.id);
			notificar('Egreso eliminado', 'success');
			await cargar();
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		}
	}

	async function abrirReposicion(): Promise<void> {
		rProductoId = productos[0] ? String(productos[0].id) : '';
		rCantidad = '1';
		rCosto = '';
		rDetalle = '';
		rFecha = referencia;
		rMedio = 'efectivo';
		rSinCosto = false;
		modalReposicion = true;
		await tick();
		productoReposicionInput?.focus();
	}

	async function confirmarReposicion(): Promise<void> {
		if (reponiendo) return;
		if (!fechaValida(rFecha, 'La fecha de la reposición')) return;
		const costo = leerMonto(rCosto, 'El costo unitario', true);
		if (!costo.valido) return;
		const productoId = Number(rProductoId);
		const cantidad = Number(rCantidad);
		if (!productoId) {
			notificar('Elegí un producto para reponer', 'warn', true);
			return;
		}
		if (!Number.isInteger(cantidad) || cantidad <= 0) {
			notificar('La cantidad debe ser un entero mayor a cero', 'warn', true);
			return;
		}
		if (rDetalle.trim() === '') {
			notificar('Indicá un proveedor o detalle de la reposición', 'warn', true);
			return;
		}
		if ((costo.centavos ?? 0) === 0 && !rSinCosto) {
			notificar('Confirmá que esta reposición no genera egreso', 'warn', true);
			return;
		}
		const datos: ReposicionStock = {
			producto_id: productoId,
			cantidad,
			costo_unitario: costo.centavos ?? 0,
			detalle: rDetalle.trim(),
			fecha: rFecha,
			medio: rMedio,
			operador: null,
			confirmar_sin_costo: (costo.centavos ?? 0) === 0 && rSinCosto
		};
		reponiendo = true;
		try {
			const resultado = await reponerStock(datos);
			notificar(
				resultado.egreso
					? `Stock repuesto (${resultado.stock_nuevo}). Egreso automático por ${formatearPesos(resultado.egreso.monto)}.`
					: `Stock repuesto (${resultado.stock_nuevo}) sin egreso: costo 0.`,
				'success'
			);
			modalReposicion = false;
			await Promise.all([cargar(), cargarProductos()]);
		} catch (err) {
			notificar(mensajeError(err), 'error', true);
		} finally {
			reponiendo = false;
		}
	}

	function etiquetaMedio(medio: MedioEgreso): string {
		return medio === 'efectivo' ? 'Efectivo' : 'Mercado Pago';
	}

	function manejarTeclasGlobal(event: KeyboardEvent): void {
		if (event.key !== 'Escape') return;
		if (modalEgreso) {
			modalEgreso = false;
			event.preventDefault();
		} else if (modalReposicion) {
			modalReposicion = false;
			event.preventDefault();
		}
	}

	$effect(() => {
		tipo;
		referencia;
		saldoEditado = false;
		void cargar(true);
	});

	onMount(() => {
		void cargarProductos();
	});
</script>

<svelte:window onkeydown={manejarTeclasGlobal} />

<div class="page">
	<div class="page-header">
		<div>
			<p class="eyebrow">Caja y resultados</p>
			<h1 class="page-title mt-1">Finanzas</h1>
			<p class="page-subtitle">
				Ingresos, egresos y saldo del período. Podés ingresar el neto real para contrastar.
			</p>
		</div>
		<button onclick={abrirReposicion} class="btn-secondary">Reponer stock</button>
	</div>

	<div class="card mt-5 flex flex-wrap items-center justify-between gap-3 p-4">
		<div class="flex flex-wrap items-center gap-1 rounded-xl bg-slate-100 p-1">
			{#each TIPOS as t (t.valor)}
				<button
					type="button"
					aria-pressed={tipo === t.valor}
					onclick={() => (tipo = t.valor)}
					class="rounded-lg px-3 py-1.5 text-xs font-bold transition {tipo === t.valor
						? 'bg-white text-slate-900 shadow-sm'
						: 'text-slate-500 hover:text-slate-800'}"
				>
					{t.etiqueta}
				</button>
			{/each}
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<button
				type="button"
				class="btn-ghost btn-sm"
				onclick={() => (referencia = sumarPeriodo(tipo, referencia, -1))}
			>
				← Anterior
			</button>
			<input
				type="date"
				bind:value={referencia}
				aria-label="Fecha de referencia del período"
				class="input-compact"
			/>
			<button
				type="button"
				class="btn-ghost btn-sm"
				onclick={() => (referencia = sumarPeriodo(tipo, referencia, 1))}
			>
				Siguiente →
			</button>
			<button
				type="button"
				class="btn-secondary btn-sm"
				onclick={() => (referencia = fechaLocalIso(new Date()))}
			>
				Hoy
			</button>
		</div>

		{#if resumen}
			<p class="text-xs font-semibold uppercase tracking-wide text-slate-500">
				{etiquetaPeriodo(tipo, { inicio: resumen.inicio, fin: resumen.fin })}
			</p>
		{/if}
	</div>

	{#if cargando}
		<div class="card mt-5 flex items-center gap-2 p-6 text-sm text-slate-500">
			<span class="h-2 w-2 animate-pulse-soft rounded-full bg-indigo-500"></span>
			Calculando finanzas…
		</div>
	{:else if resumen}
		<div class="mt-5 grid gap-4 xl:grid-cols-[1.15fr_1fr]">
			<div class="card-pad">
				<p class="eyebrow">Neto calculado del período</p>
				<p class="mt-2 text-4xl font-black tracking-tight text-slate-900">
					{formatearPesos(resumen.total_calculado)}
				</p>
				<div class="mt-4 grid grid-cols-2 gap-3">
					<div class="rounded-xl border border-emerald-100 bg-emerald-50/60 px-3 py-2">
						<p class="text-[10px] font-bold uppercase tracking-wide text-emerald-700">
							Efectivo
						</p>
						<p class="text-lg font-bold text-emerald-800">
							{formatearPesos(resumen.efectivo_calculado)}
						</p>
					</div>
					<div class="rounded-xl border border-sky-100 bg-sky-50/60 px-3 py-2">
						<p class="text-[10px] font-bold uppercase tracking-wide text-sky-700">
							Mercado Pago
						</p>
						<p class="text-lg font-bold text-sky-800">
							{formatearPesos(resumen.mp_calculado)}
						</p>
					</div>
				</div>

				<div class="mt-4 rounded-xl border border-slate-200 bg-slate-50 px-3 py-3">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<p class="text-xs font-bold uppercase tracking-wide text-slate-500">
							Neto real ingresado
						</p>
						{#if resumen.diferencia_total !== null}
							<span class="flex items-center gap-2">
								<span class="text-[10px] font-bold uppercase tracking-wide text-slate-500">
									Diferencia
								</span>
								<span
									class="badge {resumen.diferencia_total === 0
										? 'badge-success'
										: resumen.diferencia_total > 0
											? 'badge-info'
											: 'badge-danger'}"
								>
									{resumen.diferencia_total > 0 ? '+' : ''}{formatearPesos(
										resumen.diferencia_total
									)}
								</span>
							</span>
						{/if}
					</div>
					<div class="mt-2 grid gap-2 sm:grid-cols-2">
						{#if resumen.diferencia_efectivo !== null}
							<p class="text-xs text-slate-600">
								Diferencia efectivo:
								<span class="font-bold {resumen.diferencia_efectivo >= 0 ? 'text-emerald-700' : 'text-rose-600'}">
									{resumen.diferencia_efectivo > 0 ? '+' : ''}{formatearPesos(
										resumen.diferencia_efectivo
									)}
								</span>
							</p>
						{/if}
						{#if resumen.diferencia_mp !== null}
							<p class="text-xs text-slate-600">
								Diferencia MP:
								<span class="font-bold {resumen.diferencia_mp >= 0 ? 'text-sky-700' : 'text-rose-600'}">
									{resumen.diferencia_mp > 0 ? '+' : ''}{formatearPesos(
										resumen.diferencia_mp
									)}
								</span>
							</p>
						{/if}
					</div>
					{#if resumen.total_real !== null}
						<p class="mt-1 text-lg font-bold text-slate-900">
							{formatearPesos(resumen.total_real)}
						</p>
						<p class="text-xs text-slate-500">
							Efectivo {formatearPesos(resumen.efectivo_real ?? 0)} · MP {formatearPesos(
								resumen.mp_real ?? 0
							)}
						</p>
					{:else}
						<p class="mt-2 text-xs text-slate-500">
							{#if resumen.efectivo_real !== null || resumen.mp_real !== null}
								Hay un solo saldo real cargado: se compara ese medio. El total real y su
								diferencia aparecen cuando se cargan ambos.
							{:else}
								Sin saldo real ingresado. Cargalo abajo para comparar contra lo calculado.
							{/if}
						</p>
					{/if}
				</div>
			</div>

			<div class="card-pad">
				<div class="flex items-start justify-between gap-3">
					<div>
					<p class="eyebrow">Saldo del período</p>
					<h2 class="card-title mt-1">Inicial y real</h2>
					{#if resumen.inicial_automatico}
						<span class="badge badge-info mt-2">Inicial heredado</span>
					{/if}
				</div>

					<button type="button" class="btn-ghost btn-sm" onclick={usarCalculadoComoReal}>
						Usar calculado
					</button>
				</div>

				<form
					onsubmit={(e) => {
						e.preventDefault();
						void guardarSaldo();
					}}
					class="mt-4 space-y-3"
				>
					<div class="grid grid-cols-2 gap-3">
						<label class="label">
							Efectivo inicial
							<input
								bind:value={eInicial}
								oninput={() => (saldoEditado = true)}
								type="text"
								inputmode="decimal"
								class="input"
							/>
						</label>
						<label class="label">
							MP inicial
							<input
								bind:value={mpInicial}
								oninput={() => (saldoEditado = true)}
								type="text"
								inputmode="decimal"
								class="input"
							/>
						</label>
						<label class="label">
							Efectivo real
							<input
								bind:value={eReal}
								oninput={() => (saldoEditado = true)}
								type="text"
								inputmode="decimal"
								placeholder="Vacío = sin control"
								class="input"
							/>
						</label>
						<label class="label">
							MP real
							<input
								bind:value={mpReal}
								oninput={() => (saldoEditado = true)}
								type="text"
								inputmode="decimal"
								placeholder="Vacío = sin control"
								class="input"
							/>
						</label>
					</div>
					<label class="label">
						Notas
						<input
						bind:value={notas}
						oninput={() => (saldoEditado = true)}
						type="text"
						placeholder="Opcional"
						class="input"
					/>
					</label>
					<div class="flex justify-end">
						<button type="submit" disabled={guardandoSaldo} class="btn-primary">
							{guardandoSaldo ? 'Guardando…' : 'Guardar saldo'}
						</button>
					</div>
				</form>
			</div>
		</div>

		<div class="mt-5 grid gap-4 xl:grid-cols-2">
			<div class="table-shell">
				<div class="border-b border-slate-200 px-4 py-3">
					<p class="eyebrow">Composición</p>
					<h2 class="card-title mt-1">Cómo se forma el neto</h2>
				</div>
				<table class="table">
					<thead>
						<tr>
							<th scope="col">Concepto</th>
							<th scope="col" class="text-right">Efectivo</th>
							<th scope="col" class="text-right">Mercado Pago</th>
							<th scope="col" class="text-right">Total</th>
						</tr>
					</thead>
					<tbody>
						<tr>
							<td>Saldo inicial</td>
							<td class="text-right">{formatearPesos(resumen.efectivo_inicial)}</td>
							<td class="text-right">{formatearPesos(resumen.mp_inicial)}</td>
							<td class="text-right font-semibold">
								{formatearPesos(resumen.efectivo_inicial + resumen.mp_inicial)}
							</td>
						</tr>
						<tr>
							<td>Ventas ({resumen.cantidad_ventas}, bruto)</td>
							<td class="text-right text-emerald-700">
								+{formatearPesos(resumen.ventas_efectivo)}
							</td>
							<td class="text-right text-emerald-700">
								+{formatearPesos(resumen.ventas_mp)}
							</td>
							<td class="text-right font-semibold text-emerald-700">
								+{formatearPesos(resumen.ventas_efectivo + resumen.ventas_mp)}
							</td>
						</tr>
						<tr>
							<td>
								Comisiones MP
								<span class="ml-1 text-[11px] font-normal text-slate-400">
									(MP neto acreditado: {formatearPesos(resumen.mp_acreditado)})
								</span>
							</td>
							<td class="text-right text-slate-300">—</td>
							<td class="text-right text-rose-600">
								−{formatearPesos(resumen.comisiones_mp)}
							</td>
							<td class="text-right font-semibold text-rose-600">
								−{formatearPesos(resumen.comisiones_mp)}
							</td>
						</tr>
						<tr>
							<td>
								Pagos de fiados
								<span class="ml-1 text-[11px] font-normal text-slate-400">
									(cobros del período)
								</span>
							</td>
							<td class="text-right text-emerald-700">
								+{formatearPesos(resumen.pagos_fiados_efectivo)}
							</td>
							<td class="text-right text-emerald-700">
								+{formatearPesos(resumen.pagos_fiados_mp)}
							</td>
							<td class="text-right font-semibold text-emerald-700">
								+{formatearPesos(
									resumen.pagos_fiados_efectivo + resumen.pagos_fiados_mp
								)}
							</td>
						</tr>
						<tr>
							<td>Devoluciones</td>
							<td class="text-right text-rose-600">
								−{formatearPesos(resumen.devoluciones_efectivo)}
							</td>
							<td class="text-right text-rose-600">
								−{formatearPesos(resumen.devoluciones_mp)}
							</td>
							<td class="text-right font-semibold text-rose-600">
								−{formatearPesos(
									resumen.devoluciones_efectivo + resumen.devoluciones_mp
								)}
							</td>
						</tr>
						<tr>
							<td>Egresos ({resumen.cantidad_egresos})</td>
							<td class="text-right text-rose-600">
								−{formatearPesos(resumen.egresos_efectivo)}
							</td>
							<td class="text-right text-rose-600">
								−{formatearPesos(resumen.egresos_mp)}
							</td>
							<td class="text-right font-semibold text-rose-600">
								−{formatearPesos(resumen.egresos_efectivo + resumen.egresos_mp)}
							</td>
						</tr>
					</tbody>
					<tfoot>
						<tr class="border-t-2 border-slate-200">
							<td class="font-bold text-slate-900">Neto calculado</td>
							<td class="text-right font-bold text-slate-900">
								{formatearPesos(resumen.efectivo_calculado)}
							</td>
							<td class="text-right font-bold text-slate-900">
								{formatearPesos(resumen.mp_calculado)}
							</td>
							<td class="text-right text-base font-black text-slate-900">
								{formatearPesos(resumen.total_calculado)}
							</td>
						</tr>
					</tfoot>
				</table>
			</div>

			<div class="table-shell">
				<div class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-4 py-3">
					<div>
						<p class="eyebrow">Movimientos</p>
						<h2 class="card-title mt-1">Egresos del período</h2>
					</div>
					<button type="button" onclick={abrirEgreso} class="btn-primary btn-sm">
						+ Nuevo egreso
					</button>
				</div>
				{#if egresos.length === 0}
					<p class="px-4 py-10 text-center text-sm text-slate-400">
						No hay egresos registrados en este período.
					</p>
				{:else}
					<table class="table">
						<thead>
							<tr>
								<th scope="col">Fecha</th>
								<th scope="col">Detalle</th>
								<th scope="col">Categoría</th>
								<th scope="col">Medio</th>
								<th scope="col" class="text-right">Monto</th>
								<th scope="col"></th>
							</tr>
						</thead>
						<tbody>
							{#each egresos as egreso (egreso.id)}
								<tr>
									<td class="whitespace-nowrap text-xs text-slate-500">{egreso.fecha}</td>
									<td class="font-semibold text-slate-800">
										<div class="flex flex-wrap items-center gap-2">
											<span>{egreso.detalle}</span>
											{#if egreso.movimiento_stock_id !== null}
												<span class="badge badge-violet">Automático</span>
											{/if}
										</div>
									</td>
									<td class="capitalize text-xs text-slate-500">{egreso.categoria}</td>
									<td class="text-xs text-slate-500">{etiquetaMedio(egreso.medio)}</td>
									<td class="text-right font-bold text-slate-900">
										{formatearPesos(egreso.monto)}
									</td>
									<td class="text-right">
										{#if egreso.movimiento_stock_id === null}
											<button
												type="button"
												class="btn-ghost btn-sm text-rose-600"
												onclick={() => borrarEgreso(egreso)}
											>
												Eliminar
											</button>
										{:else}
											<span class="text-[11px] text-slate-400">Desde Inventario</span>
										{/if}
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				{/if}
			</div>
		</div>
	{/if}
</div>

{#if modalEgreso}
	<div class="modal-overlay">
		<button
			type="button"
			aria-label="Cerrar"
			class="absolute inset-0"
			onclick={() => (modalEgreso = false)}
		></button>
		<div
			class="modal-panel max-w-md"
			role="dialog"
			aria-modal="true"
			aria-labelledby="titulo-nuevo-egreso"
		>
			<div class="mb-4">
				<p class="eyebrow">Salida de caja</p>
				<h2 id="titulo-nuevo-egreso" class="modal-title mt-1">Nuevo egreso</h2>
				<p class="mt-1 text-sm text-slate-500">
					Si coincide con una reposición de stock, te avisamos antes de duplicarlo.
				</p>
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void guardarEgreso();
				}}
				class="space-y-4"
			>
				<div class="grid grid-cols-2 gap-3">
					<label class="label">
						Fecha *
						<input
							bind:value={fFecha}
							bind:this={fechaEgresoInput}
							aria-label="Fecha del egreso"
							type="date"
							class="input"
						/>
					</label>
					<label class="label">
						Monto *
						<input bind:value={fMonto} type="text" inputmode="decimal" class="input" />
					</label>
				</div>
				<label class="label">
					Detalle *
					<input
						bind:value={fDetalle}
						type="text"
						placeholder="Ej.: Coca-Cola 24 unidades"
						class="input"
					/>
				</label>
				<div class="grid grid-cols-2 gap-3">
					<label class="label">
						Categoría
						<select bind:value={fCategoria} class="input">
							{#each CATEGORIAS as c (c.valor)}
								<option value={c.valor}>{c.etiqueta}</option>
							{/each}
						</select>
					</label>
					<label class="label">
						Medio
						<select bind:value={fMedio} class="input">
							<option value="efectivo">Efectivo</option>
							<option value="mercado_pago">Mercado Pago</option>
						</select>
					</label>
				</div>
				<div class="flex justify-end gap-2 pt-2">
					<button type="button" class="btn-ghost" onclick={() => (modalEgreso = false)}>
						Cancelar
					</button>
					<button type="submit" disabled={guardandoEgreso} class="btn-primary">
						{guardandoEgreso ? 'Guardando…' : 'Registrar egreso'}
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
			aria-labelledby="titulo-reponer-stock"
		>
			<div class="mb-4">
				<p class="eyebrow">Inventario</p>
				<h2 id="titulo-reponer-stock" class="modal-title mt-1">Reponer stock</h2>
				<p class="mt-1 text-sm text-slate-500">
					Suma unidades y, si cargás costo, genera el egreso automático vinculado.
				</p>
			</div>
			<form
				onsubmit={(e) => {
					e.preventDefault();
					void confirmarReposicion();
				}}
				class="space-y-4"
			>
				<label class="label">
					Producto *
					<select bind:value={rProductoId} bind:this={productoReposicionInput} class="input">
						{#if productos.length === 0}
							<option value="">Sin productos disponibles</option>
						{/if}
						{#each productos as p (p.id)}
							<option value={String(p.id)}>{p.nombre} · stock {p.stock}</option>
						{/each}
					</select>
				</label>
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
						<input
							bind:value={rFecha}
							aria-label="Fecha de la reposición"
							type="date"
							class="input"
						/>
					</label>
					<label class="label">
						Medio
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
				<div class="flex justify-end gap-2 pt-2">
					<button type="button" class="btn-ghost" onclick={() => (modalReposicion = false)}>
						Cancelar
					</button>
					<button type="submit" disabled={reponiendo} class="btn-primary">
						{reponiendo ? 'Reponiendo…' : 'Reponer stock'}
					</button>
				</div>
			</form>
		</div>
	</div>
{/if}
