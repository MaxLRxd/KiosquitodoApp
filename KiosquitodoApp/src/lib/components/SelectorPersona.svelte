<script lang="ts">
	import { onDestroy } from 'svelte';
	import type { Persona } from '$lib/types';
	import {
		limpiarNombrePersona,
		normalizarNombrePersona,
		personasSimilares
	} from '$lib/utils/personas';

	interface Props {
		personas: Persona[];
		value?: number | null;
		texto?: string;
		oncrear: (nombre: string) => Promise<Persona | null>;
		label?: string;
		placeholder?: string;
		disabled?: boolean;
	}

	let {
		personas,
		value = $bindable<number | null>(null),
		texto = $bindable(''),
		oncrear,
		label = 'Persona',
		placeholder = 'Buscar o crear una persona…',
		disabled = false
	}: Props = $props();

	let abierto = $state(false);
	let creando = $state(false);
	let confirmandoCreacion = $state(false);
	let inputEl = $state<HTMLInputElement | undefined>();
	let temporizadorCierre: ReturnType<typeof setTimeout> | null = null;

	const consulta = $derived(normalizarNombrePersona(texto));
	const filtradas = $derived(
		personas
			.filter((p) => consulta === '' || normalizarNombrePersona(p.nombre).includes(consulta))
			.slice(0, 8)
	);
	const coincidenciaExacta = $derived(
		consulta === ''
			? null
			: (personas.find((p) => normalizarNombrePersona(p.nombre) === consulta) ?? null)
	);
	const seleccionada = $derived(
		value === null ? null : (personas.find((p) => p.id === value) ?? null)
	);
	const similares = $derived(
		consulta === '' || coincidenciaExacta
			? []
			: personasSimilares(texto, personas).slice(0, 3)
	);
	const puedeCrear = $derived(
		!disabled &&
			!creando &&
			!confirmandoCreacion &&
			consulta !== '' &&
			texto.trim() !== '' &&
			coincidenciaExacta === null
	);

	export function enfocar(): void {
		inputEl?.focus();
	}

	onDestroy(() => {
		if (temporizadorCierre) clearTimeout(temporizadorCierre);
	});

	function alEscribir(): void {
		if (value !== null) value = null;
		confirmandoCreacion = false;
		abierto = true;
	}

	function alEnfocar(): void {
		if (temporizadorCierre) {
			clearTimeout(temporizadorCierre);
			temporizadorCierre = null;
		}
		if (!disabled) abierto = true;
	}

	function alPerderFoco(): void {
		if (temporizadorCierre) clearTimeout(temporizadorCierre);
		temporizadorCierre = setTimeout(() => {
			abierto = false;
			temporizadorCierre = null;
		}, 120);
	}

	function mantenerFoco(evento: MouseEvent): void {
		evento.preventDefault();
	}

	function seleccionar(persona: Persona): void {
		value = persona.id;
		texto = persona.nombre;
		confirmandoCreacion = false;
		abierto = false;
	}

	function solicitarCreacion(): void {
		if (!puedeCrear) return;
		if (similares.length > 0) {
			confirmandoCreacion = true;
			return;
		}
		void crear();
	}

	async function crear(): Promise<void> {
		if (disabled || creando) return;
		creando = true;
		try {
			const persona = await oncrear(limpiarNombrePersona(texto));
			if (persona) seleccionar(persona);
			else confirmandoCreacion = false;
		} finally {
			creando = false;
		}
	}

	function alTeclear(evento: KeyboardEvent): void {
		if (evento.key === 'Enter') {
			evento.preventDefault();
			if (!abierto) return;
			if (coincidenciaExacta) seleccionar(coincidenciaExacta);
			else if (filtradas.length === 1 && !confirmandoCreacion) seleccionar(filtradas[0]);
			return;
		}
		if (evento.key === 'Escape' && abierto) {
			evento.preventDefault();
			evento.stopPropagation();
			if (confirmandoCreacion) confirmandoCreacion = false;
			else abierto = false;
		}
	}
</script>

<div class="relative">
	<label class="label">
		{label}
		<input
			bind:this={inputEl}
			bind:value={texto}
			oninput={alEscribir}
			onfocus={alEnfocar}
			onblur={alPerderFoco}
			onkeydown={alTeclear}
			type="text"
			placeholder={placeholder}
			autocomplete="off"
			class="input"
			{disabled}
		/>
	</label>

	{#if seleccionada}
		<p class="mt-1 text-[11px] font-medium text-emerald-700">
			Persona seleccionada: {seleccionada.nombre}
		</p>
	{:else if abierto && coincidenciaExacta}
		<p class="mt-1 text-[11px] text-slate-500">
			Ya existe: {coincidenciaExacta.nombre}. Seleccionala para usarla.
		</p>
	{:else if similares.length > 0}
		<p class="mt-1 text-[11px] text-amber-700">
			Se parece a: {similares.map((p) => `«${p.nombre}»`).join(', ')}.
		</p>
	{/if}

	{#if abierto && !disabled}
		<div
			class="absolute left-0 right-0 z-30 mt-1 overflow-hidden rounded-xl border border-slate-200 bg-white shadow-lg"
		>
			{#if filtradas.length > 0}
				<ul class="max-h-56 overflow-auto py-1">
					{#each filtradas as persona (persona.id)}
						<li>
							<button
								type="button"
								class="block w-full px-3 py-2 text-left text-sm transition hover:bg-indigo-50 {persona.id ===
								value
									? 'bg-indigo-50 font-semibold text-indigo-700'
									: 'text-slate-700'}"
								onmousedown={mantenerFoco}
								onclick={() => seleccionar(persona)}
							>
								{persona.nombre}
							</button>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="px-3 py-2 text-xs text-slate-500">
					{consulta === ''
						? 'Todavía no hay personas. Escribí un nombre para crearla.'
						: 'No hay personas con ese nombre.'}
				</p>
			{/if}

			{#if confirmandoCreacion && similares.length > 0}
				<div class="border-t border-amber-200 bg-amber-50 p-3">
					<p class="text-xs font-semibold text-amber-900">
						«{limpiarNombrePersona(texto)}» se parece a una persona existente.
					</p>
					<div class="mt-2 flex flex-wrap gap-1.5">
						{#each similares as similar (similar.id)}
							<button
								type="button"
								class="rounded-lg border border-amber-300 bg-white px-2 py-1 text-xs font-semibold text-amber-900 transition hover:bg-amber-100"
								onmousedown={mantenerFoco}
								onclick={() => seleccionar(similar)}
							>
								Usar «{similar.nombre}»
							</button>
						{/each}
					</div>
					<p class="mt-2 text-[11px] text-amber-800">
						Si es otra persona, podés crearla igual y unificarlas más adelante desde Fiados.
					</p>
					<div class="mt-2 flex justify-end gap-2">
						<button
							type="button"
							class="btn-ghost btn-sm"
							onmousedown={mantenerFoco}
							onclick={() => (confirmandoCreacion = false)}
						>
							Volver
						</button>
						<button
							type="button"
							class="btn-primary btn-sm"
							disabled={creando}
							onmousedown={mantenerFoco}
							onclick={() => void crear()}
						>
							{creando ? 'Creando…' : `Crear «${limpiarNombrePersona(texto)}» igual`}
						</button>
					</div>
				</div>
			{:else if puedeCrear}
				<button
					type="button"
					class="flex w-full items-center gap-2 border-t border-slate-100 px-3 py-2 text-left text-sm font-semibold text-indigo-700 transition hover:bg-indigo-50 disabled:opacity-60"
					onmousedown={mantenerFoco}
					onclick={solicitarCreacion}
					disabled={creando}
				>
					{creando ? 'Creando…' : `+ Crear persona «${limpiarNombrePersona(texto)}»`}
				</button>
			{/if}
		</div>
	{/if}
</div>
