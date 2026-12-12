# Análisis de lógica de negocio — Módulo Finanzas

**Fecha:** 2026-11-28  
**Alcance:** revisión del planteo de negocio de Finanzas, no del estilo de código.  
**Estado:** análisis. No se modificaron archivos de código.

---

## 1. Resumen ejecutivo

El planteo general de Finanzas es **correcto**: separa el neto calculado del neto real, distingue efectivo de Mercado Pago, modela los egresos como una entidad propia y vincula los egresos generados por reposición de stock con su movimiento de inventario.

Sin embargo, **no lo daría por cerrado todavía** porque hay dos cuestiones de negocio que pueden afectar la confianza del número que ve el operador:

1. **El saldo inicial es independiente por tipo de período** (`día`, `semana`, `mes`, etc.), por lo que el mismo momento físico de caja puede tener iniciales distintos según la vista elegida.
2. **Mercado Pago se contabiliza con `ventas.monto_mp`**, es decir, con el importe bruto de la venta, no con `mp_pagos.monto_neto` (lo que realmente acredita Mercado Pago después de comisiones). Esto se cruza directamente con el módulo M6 de conciliación.

El resto de los puntos son mejoras o ajustes de alcance medio/bajo.

---

## 2. Verificación de dudas previas

Antes de concluir, verifiqué tres puntos que podían cambiar el análisis.

### 2.1 Las notas de crédito NO se descuentan de caja

En `KiosquitodoApp/src-tauri/src/infrastructure/db/repos/finanzas_sqlite.rs`, la consulta `SQL_DEVOLUCIONES_PERIODO` suma únicamente:

- `di.monto_devuelto` cuando `d.medio_reintegro = 'efectivo'`
- `di.monto_devuelto` cuando `d.medio_reintegro = 'mercado_pago'`

Una devolución con `medio_reintegro = 'nota_credito'` no se descuenta del efectivo ni de Mercado Pago.

**Conclusión:** correcto. Una nota de crédito no es salida de dinero de caja, sino un crédito para el cliente.

### 2.2 La reposición de stock SÍ es transaccional

En `FinanzasSqlite::reponer_stock` se usa `conn.unchecked_transaction()` y dentro de la misma transacción se:

1. lee el stock anterior,
2. actualiza `productos.stock` y, si corresponde, `productos.precio_costo`,
3. inserta el `movimientos_stock`,
4. crea el egreso automático vinculado al `movimiento_stock_id`,
5. ejecuta `tx.commit()`.

**Conclusión:** correcto. No puede quedar stock incrementado sin egreso, ni egreso sin movimiento de stock, salvo error de transacción.

### 2.3 El egreso automático usa el costo informado en la reposición

`ReposicionStock::monto_egreso()` calcula:

```text
monto = cantidad * costo_unitario
```

cuando `costo_unitario > 0`. Ese es el monto que se inserta en `egresos`.

Además, la reposición actualiza `productos.precio_costo` con el costo informado, pero las ventas ya registradas conservan su `venta_items.costo_unitario` histórico.

**Conclusión:** correcto para reflejar “lo que pagué ahora” sin alterar márgenes históricos.

---

## 3. Lo que está bien planteado

| Aspecto | Evaluación |
|---|---|
| Fórmula del neto | `inicial + ventas − devoluciones − egresos`, separada por efectivo y MP. Coherente. |
| Contraste calculado/real | `efectivo_real` y `mp_real` son opcionales; la diferencia se calcula solo cuando hay real cargado. Bien. |
| Egresos | Tienen monto, detalle libre, fecha, categoría y medio. Cubre lo pedido. |
| Reposición vinculada | El egreso automático queda atado a `movimiento_stock_id`. Bien. |
| Unicidad | `movimiento_stock_id` es `UNIQUE` en `egresos`: evita dos egresos para una misma reposición. Bien. |
| Protección del egreso automático | `eliminar_egreso` rechaza borrar egresos vinculados a stock. La restricción está en backend, no solo en la UI. Bien. |
| Duplicado exacto | `existe_egreso_identico` compara monto + fecha + detalle + medio. Bien. |
| Períodos | Día, semana (lunes–domingo), mes, trimestre y cuatrimestre calendario. Correcto siempre que se documente en la UI. |
| Transaccionalidad | Reposición + egreso automático ocurren en una sola transacción. Bien. |

---

## 4. Riesgos y mejoras

### R1 — Falta continuidad del saldo inicial entre períodos

**Prioridad:** alta.

La tabla `saldos_periodo` tiene:

```sql
UNIQUE (tipo, inicio)
```

Esto significa que el saldo inicial de cada vista se guarda por separado. Si se carga un inicial para noviembre y otro para el día 28, el sistema acepta ambos aunque representen el mismo dinero físico.

**Problema de negocio:** las comparativas entre períodos pueden no cuadrar. El usuario ve un inicial distinto según elija “Mes”, “Semana” o “Día”.

**Ejemplo:**

- Inicial de octubre: `$80.000`.
- Final calculado de octubre: `$103.000`.
- Noviembre debería arrancar en `$103.000`, pero hoy hay que cargarlo manualmente.
- Si además se carga un inicial distinto para una semana de noviembre, esa semana arranca de otro número.

**Recomendación:** mantener `saldos_periodo` como *override manual*, pero si no existe fila para `(tipo, inicio)`, derivar el inicial automáticamente desde el saldo calculado o real del período inmediatamente anterior.

---

### R2 — Mercado Pago se mide en bruto, no en neto

**Prioridad:** alta. Relacionado con M6.

Hoy:

```text
mp_calculado = mp_inicial + ventas.monto_mp − devoluciones.mp − egresos.mp
```

Pero el esquema de `mp_pagos` ya define:

```sql
monto_neto INTEGER -- lo que realmente acredita MP (sin comisión)
```

Si Mercado Pago descuenta comisiones, el saldo mostrado es mayor al dinero realmente disponible.

Además, cuando M6 importe `mp_pagos`, existirán dos fuentes para el mismo dinero:

- `ventas.monto_mp`
- `mp_pagos.monto_neto`

Si no se define la precedencia, puede haber doble conteo o dos reportes discrepantes.

**Recomendación:** definir `mp_pagos.monto_neto` de pagos aprobados como fuente de verdad para el saldo de MP, y usar `ventas.monto_mp` solo para operaciones aún no conciliadas. La conciliación debe evitar sumar ambas.

---

### R3 — El egreso automático se bloquea, pero no hay camino de corrección

**Prioridad:** media.

El backend devuelve:

> “Este egreso se generó al reponer stock. Gestioná la corrección desde Inventario.”

En `KiosquitodoApp/src/routes/inventario/+page.svelte` existe la acción **Reponer**, pero no se encontró una acción para corregir o revertir una reposición ni su egreso asociado.

**Problema:** el mensaje envía al usuario a un lugar donde hoy no puede corregir el dato.

**Recomendación:** agregar una reversión/corrección de reposición en Inventario, o cambiar el mensaje para indicar una alternativa real, por ejemplo: “Registrá un egreso/ajuste manual con una nota aclaratoria”.

---

### R4 — El aviso de duplicado “parecido” es más estricto de lo pedido

**Prioridad:** media.

Comportamiento actual:

- **Duplicado exacto** (`monto + fecha + detalle + medio`): se rechaza siempre.
- **Duplicado similar**: `buscar_egreso_similar` solo busca egresos automáticos con el mismo `monto` y la misma `fecha`.

No se detectan casos como:

- mismo proveedor y monto, pero fecha distinta,
- mismo detalle con otro monto,
- egreso manual parecido a otro egreso manual.

**Recomendación:** ampliar la búsqueda similar por detalle/proveedor + monto cercano en una ventana de días. Debe ser solo un aviso, no un bloqueo.

---

### R5 — Reponer con costo 0 crea stock sin egreso

**Prioridad:** media.

`ReposicionStock::monto_egreso()` devuelve `None` cuando `costo_unitario <= 0`, por lo que no se crea egreso.

Puede ser válido para mercadería obsequiada o sin costo informado, pero también puede ser un olvido del operador. El efecto es que entra stock “gratis” y el margen queda distorsionado.

**Recomendación:** permitirlo, pero exigir una aclaración en el detalle o mostrar una confirmación explícita: “Esta reposición no genera egreso”.

---

### R6 — Terminología calculado vs. real

**Prioridad:** baja.

La pantalla describe:

> “Neto real de caja por período: saldo inicial + ventas − devoluciones − egresos. El sistema calcula el esperado y vos podés ingresar lo que realmente hay para contrastar.”

Pero la tarjeta principal muestra el valor calculado.

**Recomendación:** renombrar explícitamente:

- “Neto calculado del período”
- “Neto real ingresado”
- “Diferencia”

Así queda claro qué número produjo el sistema y cuál cargó el operador.

---

## 5. Recomendación de cierre

Antes de cerrar Finanzas, resolvería en este orden:

1. **R1 — continuidad del saldo inicial.** Es la base para que las comparativas entre día/semana/mes sean creíbles.
2. **R2 — definir bruto vs. neto de MP.** Es necesario para que M6 no entre en conflicto con Finanzas.
3. **R3 — camino de corrección del egreso automático.**
4. **R4 — aviso de duplicados parecidos.**
5. **R5 y R6 — ajustes de claridad.**

Los puntos 1 y 2 son los que yo trataría como bloqueantes de negocio. Los demás son mejoras recomendables.

---

## 6. Archivos relevantes revisados

- `KiosquitodoApp/src-tauri/src/domain/finanzas.rs`
  - Períodos, validaciones, cálculo del resumen, reposición.
- `KiosquitodoApp/src-tauri/src/application/finanzas_service.rs`
  - Casos de uso y detección de duplicados.
- `KiosquitodoApp/src-tauri/src/ports/finanzas_repo.rs`
  - Contrato de persistencia.
- `KiosquitodoApp/src-tauri/src/infrastructure/db/repos/finanzas_sqlite.rs`
  - SQL de ventas, devoluciones, egresos, saldos y reposición transaccional.
- `KiosquitodoApp/src-tauri/src/infrastructure/db/migrations/001_schema.sql`
  - `ventas`, `devoluciones`, `mp_pagos`, `movimientos_stock`.
- `KiosquitodoApp/src-tauri/src/infrastructure/db/migrations/002_finanzas.sql`
  - `egresos` y `saldos_periodo`.
- `KiosquitodoApp/src/routes/finanzas/+page.svelte`
  - UI de saldos, egresos y reposición.
- `KiosquitodoApp/src/routes/inventario/+page.svelte`
  - Acción “Reponer”; sin corrección/reversión de reposiciones.

---

## 7. Próximo paso sugerido

Definir cuál de estos dos temas se ataca primero:

- **A.** Continuidad del saldo inicial entre períodos.
- **B.** Base de cálculo de Mercado Pago para M6 (bruto de ventas vs. neto acreditado).

Una vez decidido, implementar ese cambio, ajustar tests y recién entonces cerrar formalmente el módulo Finanzas.
