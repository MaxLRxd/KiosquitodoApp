# IMPLEMENTATION.md — Guía de implementación


## Cómo navegar el código

> **Nota de estado (25/11/2026)**: los bloques fechados el 12/09 quedaron
> obsoletos (declaraban stubs y errores ya resueltos). Estado real y decisiones
> vigentes en `Documentación/PLAN.md`. El backend P1–P14 está implementado, el
> árbol compila (`cargo test`: 155 tests unitarios + integración), `lib.rs:60-100`
> registra 39 commands y Mercado Pago sigue diferido.

| Documento SPEC | Código relacionado |
|---|---|
| SPEC §1 Requerimientos | `KiosquitodoApp/src/routes/` (módulos POS, inventario, conciliación, cierre, configuración, devoluciones) |
| SPEC §2 Stack y arquitectura | `KiosquitodoApp/src-tauri/src/` (capas `domain`, `ports`, `application`, `infrastructure`) |
| SPEC §3 Hardware + MP | `KiosquitodoApp/src/lib/utils/scanner.ts` (escáner, implementado) y `infrastructure/mercadopago` (API de MP, **pendiente**: solo el trait `ports/mp_cliente.rs`, sin cliente reqwest) |

## Convenciones de implementación vigentes

- **Montos en centavos**: `i64` en Rust / `INTEGER` en SQLite / `number` en TS. Conversión a decimal solo en presentación (`lib/utils/moneda.ts`). La API de MP entrega decimales → `(monto * 100.0).round() as i64` a la entrada.
- **Nombrado**: camelCase en Rust para `fn`/`var` (estándar) pero elementos JSON serde en `snake_case`; TS usa `snake_case` en DTOs compartidos. Entidades de dominio y tablas de BD en español.
- **Arquitectura**: capas con dependencias unidireccionales `domain → ports → application → infrastructure`. `infrastructure/api` son comandos Tauri delgados.
- **Errores**: toda la cadena retorna `AppResult<T>` (`errors::AppError`). Los comandos convierten a `Result<T, String>` solo en la frontera IPC.
- **Persistencia**: `rusqlite` bundled, WAL activado, `foreign_keys` ON, `busy_timeout`, migraciones versionadas (`schema_version`).

## Avance por módulo (Fase 2) — estado real al 25/11/2026

| Módulo | Contenido | Avance |
|---|---|---|
| `errors/` | `AppError`, `AppResult<T>`, `From` | ✅ Implementado |
| `config/` | Rutas data/backups/logs + defaults | ✅ Implementado (M5): PIN, token MP y carpeta de backups |
| `domain/*` | Producto, Categoria, Venta, VentaItem, Pago, Conciliacion, Cierre | ✅ Implementado (con tests) |
| `ports/*` | Traits `producto_repo`, `venta_repo`, `pago_repo`, `cierre_repo`, `mp_cliente`, `credencial_repo`, `config_repo` | ✅ Traits completos; `existe_pago` sigue sin uso en producción |
| `infrastructure/db` | Conexión, PRAGMAs, `migrations.rs`, `repos/*_sqlite.rs` | ✅ Implementado (migraciones v10). **Pendientes**: zona horaria en matching, N+1 en `listar_ventas_dia`, `actualizar_producto` sin stock, margen con costo actual, arqueo sin persistir |
| `infrastructure/api` | Comandos Tauri (producto/venta/caja/config/updater) | ✅ 39 commands registrados en `lib.rs:60-100`; sin sync MP |
| `infrastructure/mercadopago` | Cliente reqwest paginado | ⏸ Pendiente (diferido). `mod.rs` es stub; `mp_cliente.rs` sin adaptador |
| `infrastructure/system` | Logging, backup, keyring, autostart, updater | ✅ Cableado en `setup()`: backup diario con `VACUUM INTO`, keyring usado por PIN/token; updater con endpoint configurable y firma |
| Frontend `src/lib/utils/scanner.ts` | Discriminación escáner vs teclado | ✅ Implementado (emula teclado HID) |
| Frontend `src/routes/*` | Páginas de módulos | ✅ Implementadas salvo conciliación (placeholder M6); 85 tests frontend |

## Checklist de la Fase 2 (P1–P17)

Se completa a medida que se ejecuta el plan de `Documentación/fase-2.md`:

- [x] P1 `errors/` + `config/`
- [x] P2 `domain/producto.rs`
- [x] P3 `domain/venta.rs`
- [x] P4 `domain/pago.rs` + `conciliacion.rs` + `cierre.rs`
- [x] P5 `ports/*`
- [x] P6 `infrastructure/db` (conexión + migraciones)
- [x] P7 repos `producto_sqlite.rs`
- [x] P8 repos `venta_sqlite.rs`
- [x] P9 repos `pago_sqlite.rs`
- [x] P10 repos `cierre_sqlite.rs`
- [x] P11 `application/producto_service.rs`
- [x] P12 `application/venta_service.rs`
- [x] P13 `application/conciliacion_service.rs`
- [x] P14 `application/cierre_service.rs`
- [x] P15 `system/` — logging, backup diario, autostart, keyring y updater cableados en `setup()`
- [ ] P15b `mercadopago/client.rs` — sigue inexistente; integración MP diferida
- [x] P16 `infrastructure/api/*_cmd.rs` + `lib.rs` — 39 commands registrados en `lib.rs:60-100`
- [x] P17 Verificación automática (`cargo test`, `npm run check`, `npm test`)

**Pendientes vigentes (auditoría 25/11)**: integración MP (`client.rs`, sync,
refunds), conciliación UI, bug de zona horaria del matching, N+1 en
`listar_ventas_dia`, `actualizar_producto` sin stock, margen histórico calculado
con `productos.precio_costo`, arqueo sin persistir, cierre no atómico,
`existe_pago` muerto y mojibake cosmético en comentarios. Ya resuelto: tope
acumulado de devoluciones, precio original y CSP activa (`tauri.conf.json:26`).

## Verificaciones de regresión

| Comando | Alcance |
|---|---|
| `cargo check` | Compilación backend |
| `cargo test` | Tests unitarios (BD en memoria) |
| `npm run check` | Tipos y lints del frontend |
| `npm run build` | Bundle SPA |

## Registro de cambios

| Fecha | Cambio |
|---|---|
| Septiembre 2026 | Creación del documento; backend íntegramente en stubs (Fases P1–P17 pendientes) |
| 12/09/2026 | Actualización tras auditoría del commit `54b7ed1`: módulos P1–P14 marcados como implementados; estado real de P15/P16 (system sin cablear, api no compila, lib.rs sin wiring, MP diferido); hallazgos de correctitud agregados (zona horaria, N+1, stock, mojibake, CSP, etc.). Detalle en `Documentación/informe_estado_kiosquitodoapp.md` |
| 25/11/2026 | Actualización tras auditoría de simulaciones: wiring y compilación confirmados, 39 commands, CSP activa, system cableado; se corrigen comentarios `mock-only` obsoletos y se reubica el estado vigente en `Documentación/PLAN.md` |
| 25/11/2026 | Tope acumulado de devoluciones por producto, precio tomado de la línea original, reparto entre líneas repetidas y UI con saldo disponible |
| 27/11/2026 | Auto-update completo: endpoint y auto-check configurables, commands `estado_actualizacion`/`buscar_actualizacion`/`instalar_actualizacion`, progreso por evento, modal global, sección en Configuración, scripts `npm run release` + `latest.json` y tests de mock/store |