# Plan de acción — correcciones pendientes

Estado analizado a partir de `correcciones.txt` y del working tree actual. No se modificaró código todavía.

## Estado actual

- **Corrección 1 — escáner al actualizar stock:** no iniciada. El lector existe en `KiosquitodoApp/src/lib/utils/scanner.ts` y se usa en POS y en la consulta global de precio, pero `KiosquitodoApp/src/routes/inventario/+page.svelte` no lo usa: ni importa `crearListenerEscaneo`, ni registra listener, ni ofrece escaneo en los modales «Ajustar stock» ni «Reponer stock». El backend ya tiene `buscar_producto_por_barcode`, `ajustar_stock` y `reponer_stock`, por lo que el cambio es solo frontend.
- **Correcciones 2 y 3 — finanzas, saldos y egresos:** implementadas de extremo a extremo (migración 002, dominio, puerto, repositorio SQLite, servicio, 7 comandos Tauri, página `/finanzas`, API, mock, tipos, F7 e ícono), pero con fallos y detalles pendientes:
  - Deadlock en `KiosquitodoApp/src-tauri/src/infrastructure/db/repos/finanzas_sqlite.rs:205-227`: `guardar_saldo` mantiene el `MutexGuard` y vuelve a hacer `lock()` al llamar a `obtener_saldo`.
  - Fixture SQL inválido en `finanzas_sqlite.rs:344-345`: inserta en `venta_items` con `producto_id = NULL` y sin `descripcion`, violando un `CHECK` de `001_schema.sql`.
  - El resumen no es un snapshot consistente (`KiosquitodoApp/src-tauri/src/application/finanzas_service.rs:27-44`).
  - Validación de fechas distinta entre Rust (`domain/finanzas.rs:89-93`) y el mock (`src/lib/api/mock.ts:555-566`).
  - Mensaje de duplicado del mock con formato de moneda distinto (`mock.ts:930-934`).
  - Faltan tests de los 7 comandos nuevos y de casos límite de períodos.
- **Duplicados por reposición:** hoy solo se avisa si coinciden monto y fecha con un egreso automático (`finanzas_service.rs:79-89`) y el usuario puede confirmar el duplicado. Además, `ajustar_stock` con motivo `reposicion` puede aumentar stock sin generar egreso.
- **Mercado Pago:** el egreso con `medio='mercado_pago'` se persiste y descuenta del saldo MP, pero no existe operación contra la API de MP; `ports/mp_cliente.rs` solo expone búsqueda de pagos.
- **Checklist de token MP:** ya se cumplen keyring, no-logging, no-secreto-en-build y no-telemetría. Faltan validación HTTP antes de guardar (`config_cmd.rs:158-168`), aviso sanitizado ante 401, logging dev/prod real (`logging.rs:10-13`) y documentar migración de PC en `README.md`.
- No se ejecutaron `cargo test` ni `npm test/check` durante el análisis porque escriben `target/` y `.svelte-kit/`. No hay script `lint`; la validación estática frontend disponible es `npm run check`.

## Decisiones tomadas

- **Egresos en Mercado Pago:** solo registro contable en la app (`medio='mercado_pago'`), sin llamadas nuevas a la API de MP.
- **Duplicados:** bloquear el duplicado exacto cuando coincidan monto, fecha, detalle y medio; permitir confirmación solo para gastos claramente distintos; cerrar el bypass de `ajustar_stock` con motivo `reposicion`.
- **Token MP:** incluir el checklist completo en esta entrega.
- **Escáner de stock:** debe funcionar en ambos modales. Sin modal abierto, abre «Ajustar stock»; con un modal abierto, reemplaza el producto seleccionado y reinicia los campos.

## Plan de acción

1. **Arreglar bloqueantes del backend de finanzas**
   - Liberar el `MutexGuard` antes de volver a tomar el lock en `guardar_saldo` (`finanzas_sqlite.rs:205-227`), o reutilizar la misma conexión.
   - Corregir el fixture de `venta_items` en el test `totales_de_ventas_y_devoluciones_por_rango` (`finanzas_sqlite.rs:344-345`) para cumplir el esquema.
   - Unificar la lectura del resumen bajo un solo lock/transacción de lectura, siguiendo el patrón de `CierreSqlite::resumen_dia`.
   - Agregar tests de regresión para el upsert de saldo, el resumen y la reposición.

2. **Cerrar la política de duplicados**
   - Ampliar `buscar_egreso_similar` para comparar monto, fecha, detalle/proveedor y medio, tanto en Rust como en el mock.
   - Rechazar el alta manual cuando el duplicado sea exacto; mantener el flag `permitir_duplicado` solo para el caso confirmado por el operador.
   - Evitar que `ajustar_stock` con motivo `reposicion` sustituya al flujo de `reponer_stock`: redirigir al nuevo flujo o rechazar ese motivo cuando implique compra de mercadería.
   - Unificar el mensaje de duplicado del mock con el formato de moneda usado por Rust/frontend.

3. **Implementar el escáner en Inventario**
   - Importar `crearListenerEscaneo`, `esCodigoBarras` y `buscarProductoPorBarcode` en `src/routes/inventario/+page.svelte`; reemplazar la validación local duplicada `barcodeValido` por `esCodigoBarras`.
   - Extraer la selección de producto hoy repetida en `abrirAjuste` y `abrirReposicion` en una función común, reutilizable desde el escáner y desde los botones de fila.
   - Registrar el listener en `onMount` con cleanup, igual que POS; reproducir `scan_ok`/`scan_error` y notificar cuando no se encuentre el producto.
   - Sin modal abierto: abrir «Ajustar stock» con el producto escaneado. Con «Ajustar stock» abierto: reemplazar `stockProducto` y reiniciar campos. Con «Reponer stock» abierto: reemplazar `reposicionProducto` y reiniciar cantidad/costo/detalle/fecha/medio.
   - Agregar un campo de escaneo visible y enfocado al abrir cada modal, con manejo de `Enter` manual (`preventDefault()` para no duplicar el evento global), re-focus tras cada lectura y `Escape` para cerrar el modal.
   - Evitar que el listener global de `src/routes/+layout.svelte` muestre simultáneamente la consulta de precio en `/inventario` cuando el escaneo ya abrió o cambió un modal de stock.
   - Crear `src/routes/inventario.test.ts` siguiendo `pos.test.ts`: escaneo en ambos modales, código inexistente, ingreso manual con Enter, foco y sin doble disparo.

4. **Terminar Finanzas (UI, mock y datos)**
   - Validar montos y fechas en los tres formularios (saldo, egreso y reposición), corrigiendo la interpretación de `"1.234"` en `centavosDesdePesos`.
   - Alinear `parsearFechaLocal`/`validarFecha` con `NaiveDate::parse_from_str` para rechazar fechas inexistentes como `2026-02-30`.
   - Mostrar `diferencia_efectivo` y `diferencia_mp`, y definir el comportamiento cuando solo se carga un saldo real.
   - Evitar respuestas fuera de orden en el `$effect` de carga y no sobrescribir el formulario de saldo mientras el operador edita.
   - Accesibilidad mínima: `aria-label` en el selector de fecha, `aria-pressed` en los botones de período, `role="dialog"`/`aria-modal`/foco/Escape en los modales y nombres para encabezados de tabla.
   - Quitar imports sin usar en `mock.ts` y ampliar `periodos.test.ts` con cruces de año, Q1-Q3, cuatrimestre 2, fechas inválidas y delta cero/negativo.
   - Agregar tests en `mock.test.ts` para los 7 comandos de finanzas: resumen, upsert de saldo, alta/baja de egresos, duplicado exacto y reposición con/sin costo.

5. **Completar el checklist del token de Mercado Pago**
   - Validar el token antes de guardarlo con un request de prueba (`GET /v1/payments/search?limit=1`) desde el backend, sin persistirlo si falla.
   - Agregar un error tipado y sanitizado para 401/token revocado, con aviso claro en `src/routes/configuracion/+page.svelte`; nunca incluir el token ni headers en logs, mensajes ni payloads.
   - Mantener el token leyéndose desde keyring dentro del backend; no pasarlo como argumento IPC en comandos nuevos.
   - Configurar logging con detalle en dev e `info` en producción, corrigiendo el comentario engañoso de `logging.rs`.
   - Documentar en `README.md` que keyring liga el token al usuario/perfil de Windows y que hay que volver a cargarlo tras reinstalar, cambiar de PC o cambiar de usuario.
   - Agregar tests de que un token inválido no se guarda y de que los mensajes de error no contienen el secreto.

6. **Verificación final**
   - `cargo test` en `KiosquitodoApp/src-tauri`.
   - `npm test` en `KiosquitodoApp`.
   - `npm run check` en `KiosquitodoApp`.
   - Revisar `git status` y `git diff` para confirmar que solo se tocaron los archivos previstos. No hacer commit salvo pedido explícito.
