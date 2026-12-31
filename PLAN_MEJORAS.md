# Plan de mejoras — Códigos de barras múltiples, contraste y comodidades de archivos

> Ubicación: raíz del repositorio (`KiosquitodoApp/PLAN_MEJORAS.md`), junto a `README.md`, `SPEC.md` e `IMPLEMENTATION.md`.
> Estado: **plan aprobado en líneas generales, pendiente de ejecución**. No se hicieron `git add`, commits ni instalaciones de dependencias.

## Decisiones confirmadas con el usuario

1. **Código de barras opcional**: dejar de exigirlo. Si se carga un valor, se valida el formato (8, 12 o 13 dígitos); si no, se guarda sin código. Aplica al crear y al editar.
2. **Varios códigos de barras por producto**:
   - Modelo de datos nuevo con tabla de N códigos por producto, migración **no destructiva** (no se reescriben las migraciones 001–007).
   - **Unicidad global**: cada código es distinto; no se permite repetir un mismo código ni dentro de un producto ni entre productos (para que el escaneo siempre resuelva un único producto).
   - **Todos los códigos son equivalentes** (no hay código “principal”): escanear cualquiera de ellos resuelve al mismo producto. Objetivo: no crear un producto nuevo por sabor/variante cuando el precio y el producto son los mismos.
   - **UI en Inventario**: campo de texto para agregar códigos **uno por uno** (botón `+ Agregar` / Enter), lista de códigos con botón para quitar cada uno.
3. **Estilos**: por ahora **solo mejorar contraste de textos y textboxes** (muchos textos gris claro son difíciles de leer). Se omiten cambios de paleta, distribución y uso del color de categorías hasta que las funcionalidades esenciales estén terminadas.
4. **Comodidades de archivos**:
   - Botón **“Abrir carpeta”** que abra la carpeta de copia de seguridad en el explorador del sistema; eliminar la palabra “backup” de la interfaz visible (los identificadores internos/DB `backup_dir` se conservan por compatibilidad).
   - **Exportar a PDF** con librería dedicada (**opción 3**), **por separado**: `Productos`, `Ventas` y `Transferencias de Mercado Pago`.
   - **Productos**: todas las columnas.
   - **Ventas**: rango/fecha que elija el usuario.
   - **Transferencias de Mercado Pago**: datos de `mp_pagos`.
   - **Ubicación de los botones**: en **Configuración**, dentro de una sección de exportación de datos (donde el usuario ubica el botón de exportar a CSV; hoy ese botón está en `src/routes/cierre/+page.svelte`, así que también se replica el acceso a CSV en Configuración).

---

## 1) Código de barras opcional + múltiples códigos por producto

### 1.1 Base de datos — migración `008_producto_barcodes.sql`

No tocar `001_schema.sql` ni las migraciones 002–007. Nueva migración registrada en `src-tauri/src/infrastructure/db/migrations.rs`:

```sql
CREATE TABLE producto_barcodes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    producto_id INTEGER NOT NULL REFERENCES productos(id) ON DELETE CASCADE,
    barcode     TEXT NOT NULL UNIQUE,
    creado_en   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX idx_producto_barcodes_producto ON producto_barcodes(producto_id);

-- Migración de datos existentes: cada barcode actual pasa a la nueva tabla
INSERT INTO producto_barcodes (producto_id, barcode)
SELECT id, barcode FROM productos
WHERE barcode IS NOT NULL AND TRIM(barcode) <> '';

-- La columna legacy queda sin uso (NULL) pero se conserva por compatibilidad
-- con restauraciones de copias anteriores y para no recrear la tabla productos.
UPDATE productos SET barcode = NULL;
```

- `UNIQUE` en `producto_barcodes.barcode` garantiza unicidad global (decisión confirmada).
- La migración es idempotente dentro del mecanismo versionado de `migrations.rs` y no destructiva: ningún código existente se pierde.
- Base de pruebas en memoria (`src-tauri/src/infrastructure/db/mod.rs`) aplica la misma migración.

### 1.2 Dominio (`src-tauri/src/domain/producto.rs`)

- `Producto`: agregar `pub barcodes: Vec<String>`; conservar `pub barcode: Option<String>` como **dato derivado de solo lectura** (`barcodes.first().cloned()`) para no romper vistas/tests que aún lo consultan.
- `NuevoProducto`: reemplazar `barcode: Option<String>` por `pub barcodes: Vec<String>` (0..N códigos).
- `validar_barcode(&str)` se mantiene para validar cada código **solo si hay un valor**; `validar_nuevo_producto` pasa a:
  - nombre no vacío;
  - cada código de `barcodes` recortado y con formato válido (8/12/13 dígitos);
  - sin códigos duplicados dentro de la misma lista (normalizados con `trim`);
  - `0` códigos es válido;
  - precio / costo / stock / stock mínimo como hasta ahora.
- Tests nuevos: sin códigos, 1 código, N códigos, código inválido, duplicado interno, espacios alrededor.

### 1.3 Puertos, aplicación e infraestructura Rust

- `ports/producto_repo.rs`: la firma de `buscar_por_barcode` se mantiene; `crear`/`actualizar` reciben `NuevoProducto` / `Producto` con `barcodes`.
- `infrastructure/db/repos/producto_sqlite.rs`:
  - `buscar_por_barcode`: `SELECT p.* FROM productos p JOIN producto_barcodes b ON b.producto_id = p.id WHERE b.barcode = ?1 AND p.activo = 1`.
  - `listar` / `obtener_por_id`: cargar los códigos con una única consulta `SELECT producto_id, barcode FROM producto_barcodes ORDER BY id` (o `WHERE producto_id IN (...)`) y completar `Producto.barcodes` + `barcode` derivado.
  - `listar` con `filtro`: buscar por `nombre LIKE` **o** `EXISTS (SELECT 1 FROM producto_barcodes b WHERE b.producto_id = p.id AND b.barcode LIKE ?)`.
  - `crear` y `actualizar`: dentro de una **transacción**, escribir cabecera y reemplazar `producto_barcodes` (borrar del producto e insertar la lista). Detectar violación de `UNIQUE` y devolver `AppError::negocio("El código de barras ... ya pertenece a otro producto")`.
  - Tests de repo: alta sin códigos, alta con N códigos, búsqueda por cualquier código, edición que agrega/quita códigos, rechazo de código duplicado entre productos, filtro por código secundario, baja lógica oculta todos sus códigos.
- `application/producto_service.rs`: validar con `validar_nuevo_producto` y chequear duplicados globales vía repo antes de persistir (mensaje claro de error); actualizar tests del servicio.
- `infrastructure/api/producto_cmd.rs` y `lib.rs`: sin cambios de nombres de command (`crear_producto`, `actualizar_producto`, `buscar_producto_por_barcode`, `listar_productos`); solo los DTOs serializados incluyen `barcodes`.

### 1.4 Frontend (tipos, API, mock, pantallas)

- `src/lib/types/index.ts`:
  - `Producto`: `barcodes: string[]` + `barcode: string | null` derivado (compatibilidad).
  - `NuevoProducto`: `barcodes: string[]` (opcional en la práctica: `[]` = sin código).
- `src/lib/api/mock.ts`:
  - Stock inicial de prueba: dar **2 códigos** a un producto de ejemplo (p. ej. Coca-Cola 500ml / distinto sabor) para poder probar el escaneo de variantes sin crear productos nuevos.
  - `mockBuscarProductoPorBarcode`: buscar en `p.barcodes`.
  - `mockListarProductos`: filtrar por nombre o cualquier `barcodes`.
  - `mockCrearProducto` / `mockActualizarProducto`: validar 0..N códigos, formato, duplicados internos y duplicados globales; mensajes iguales al backend.
- `src/routes/inventario/+page.svelte`:
  - Estado `fBarcodes: string[]` + `fNuevoBarcode = ''`.
  - Modal: quitar `*` de “Código de barras” → nuevo bloque **“Códigos de barras (opcional)”** con campo de texto, botón `+ Agregar` (Enter también agrega), validación inmediata de formato y de duplicado en la lista, y chips/filas con cada código y botón `Quitar`.
  - `guardarProducto`: `fBarcodes` vacío = `barcodes: []` (válido); enviar `barcodes` en `crearProducto`/`actualizarProducto`.
  - Tabla: columna “Código” muestra todos los códigos del producto separados por salto/coma, o `—` si no tiene.
  - `abrirEditar`: carga `p.barcodes ?? (p.barcode ? [p.barcode] : [])`.
  - Escaneo desde Inventario (`seleccionarProductoEscaneado`): sigue usando `buscarProductoPorBarcode`, ahora resuelve cualquier código.
- `src/routes/+page.svelte` (POS):
  - `buscarProductoPorBarcode(codigo)` ya resuelve cualquier código del producto.
  - `resolverProducto` (filtro por texto): ampliar `(producto.barcode ?? '').includes(valor)` a `producto.barcodes.some(b => b.includes(valor))` (manteniendo compatibilidad si `barcodes` viniera ausente).
- Tests: `src/lib/api/mock.test.ts`, `src/routes/inventario.test.ts` y cualquier test del POS/mock que construya `Producto`/`NuevoProducto` (actualizar fixtures con `barcodes`).

---

## 2) Estilos: contraste de textos y textboxes (únicamente)

Alcance acotado según lo pedido: **no** cambiar paleta, layout ni usar el color de categorías por ahora.

- `src/app.css` (`@layer components` y `@layer base`):
  - `.input`, `.input-compact`, `.select`: `border-slate-300` (antes `slate-200`), `text-slate-900`, `placeholder:text-slate-500` (antes `slate-400`), `disabled:bg-slate-100 disabled:text-slate-600`, foco visible `border-indigo-500 ring-indigo-100`.
  - `.label`, `.section-subtitle`, `.page-subtitle`, `.stat-label`, `.table thead`: subir de `slate-500` a `slate-600`/`slate-700` para cumplir contraste AA (~4.5:1) sobre blanco/gris claro.
  - `.stat-hint`, `.badge-neutral`, `.kbd`, `.btn-ghost`: reemplazar `slate-400` por `slate-600`.
  - Estados de foco globales en `@layer base`: `border-indigo-500` + `ring-indigo-100`.
- Reemplazo puntual en `src/routes/**/*.svelte` y componentes: los `text-slate-400` usados como texto informativo/hint pasan a `text-slate-600`; los `text-slate-500` de cuerpo/botones a `text-slate-600`/`text-slate-700`. No tocar colores semánticos (éxito/alerta/peligro) ni fondo de tarjetas.
- Verificación visual en navegador de los formularios más usados (POS, Inventario, Fiados, Configuración, Caja) para confirmar legibilidad.

---

## 3) Comodidades de archivos

### 3.1 Abrir carpeta de copia de seguridad

- **Backend** (`src-tauri/src/infrastructure/api/config_cmd.rs`, registrado en `lib.rs`): nuevo comando `abrir_carpeta_backups`:
  - Resuelve `backup_dir_configurado(db)`; crea la carpeta si no existe (`create_dir_all`); lanza el explorador nativo **sin dependencias nuevas**:
    - Windows: `std::process::Command::new("explorer").arg(&ruta).spawn()`
    - macOS: `open`, Linux: `xdg-open`
  - Devuelve `Result<(), String>` con mensaje claro si falla.
- **Frontend**:
  - `src/lib/api/index.ts`: `export function abrirCarpetaBackups(): Promise<void>` → `ejecutar('abrir_carpeta_backups')`.
  - `src/lib/api/mock.ts`: caso `'abrir_carpeta_backups'` que registra la acción en el mock (y en navegador informa que la apertura del explorador solo aplica en la app de escritorio).
  - `src/routes/configuracion/+page.svelte`:
    - Bloque “Copia de seguridad” (reemplaza el texto “Respaldo de datos”, sin la palabra “backup” en UI).
    - Botones: `Elegir carpeta…` (existente) y **`Abrir carpeta`** (nuevo) que llama a `abrirCarpetaBackups()`, más la ruta/nombre de la carpeta elegida.
- Textos visibles restantes que mencionen “backup”: revisar `src/routes/**` y `src/lib/**` para asegurar que la UI no muestre esa palabra (los nombres internos y claves de configuración no cambian).

### 3.2 Exportación a PDF (opción 3 — librería dedicada)

**Dependencia propuesta (a instalar al ejecutar esta fase, previa confirmación del plan):**
- `pdf-lib` + `@pdf-lib/fontkit` + archivo de fuente TTF con licencia abierta (p. ej. `DejaVuSans.ttf`) en `KiosquitodoApp/static/fonts/`, para renderizar acentos yñ correctamente, paginación automática y tablas.
- Motivo: genera un `Uint8Array` en el frontend, funciona igual en **Tauri** (guardar con `@tauri-apps/plugin-dialog` `save` + `@tauri-apps/plugin-fs` `writeBinaryFile`, ya instalados) y en **modo navegador/mock** (descarga con `Blob`), sin agregar commands Rust ni dependencias Rust.

**Helper reutilizable** `src/lib/utils/pdf.ts`:
- `crearPdfTabla({ titulo, subtitulo, columnas, filas, anchoPorColumna })`:
  - Registrar `@pdf-lib/fontkit`, embeber la fuente TTF, encabezado con título + fecha de emisión, tabla con filas alternas, saltos de página automáticos con repetición de encabezado, pie con “Página X de Y”, montos formateados con `formatearPesos`.
  - `guardarPdf(bytes, nombreArchivo)`: en Tauri `save({ defaultPath: nombre, filters: [{ name: 'PDF', extensions: ['pdf'] }] })` + `writeBinaryFile`; en navegador descarga por `Blob`.

**Consultas / DTOs necesarios:**
- **Productos**: reutilizar `listarProductos('', null, 100000, 0)`; columnas (todas las del DTO): `ID`, `Nombre`, `Códigos de barras` (todos, uno por línea), `Categoría`, `Precio venta`, `Precio costo`, `Stock`, `Stock mínimo`, `Activo`. (Si se quiere incluir `creado_en`/`actualizado_en`, se exponen en el DTO; por defecto se exportan todas las columnas visibles del catálogo).
- **Ventas**: nuevo comando backend `listar_ventas_rango(desde: String, hasta: String) -> Result<Vec<Venta>, String>`:
  - `ports/venta_repo.rs`: nuevo método `listar_ventas_rango(&self, desde: &str, hasta: &str) -> AppResult<Vec<Venta>>` (por `hora` local, orden más reciente primero).
  - `infrastructure/db/repos/venta_sqlite.rs`: implementación reutilizando la carga de ítems de `listar_ventas_dia` (rango `>= desde` y `< hasta+1 día`, cuidando el formato UTC/hora local ya usado en el repo).
  - `application/venta_service.rs` + `infrastructure/api/venta_cmd.rs` + `lib.rs` + `src/lib/api/index.ts` (`listarVentasRango`) + `mock.ts` + tests.
  - Columnas del PDF: `ID`, `Fecha/hora`, `Medio`, `Efectivo`, `Mercado Pago`, `Total`, `Descripción MP`, `Ítems` (detalle `nombre × cantidad @ precio` resuelto contra el catálogo de productos; si el producto fue dado de baja, mostrar `Producto #id`).
  - Selector en Configuración: **“Fecha”** o **“Desde / Hasta”** para Ventas (ambos vacíos = todas). Se recomienda rango `Desde / Hasta` (una sola fecha se carga igual en ambos campos).
- **Transferencias de Mercado Pago**: nuevo comando backend `listar_pagos_mp(desde: String, hasta: String) -> Result<Vec<MpPago>, String>`:
  - Fuente: tabla `mp_pagos` (pagos importados/transferencias acreditadas); `domain/pago.rs::PagoMp` ya existe, ampliar DTO TS `MpPago` con `estado` si hace falta.
  - `ports/pago_repo.rs`, `infrastructure/db/repos/pago_sqlite.rs`, `application/conciliacion_service.rs` (o service que corresponda), `infrastructure/api/pago_cmd.rs` (o cmd nuevo) + `lib.rs` + `src/lib/api/index.ts` (`listarPagosMp`) + `mock.ts` (usa `tiendaMock.pagosMp`) + tests.
  - Columnas del PDF: `ID`, `MP ID`, `Fecha aprobación`, `Estado`, `Monto bruto`, `Monto neto`, `Descripción`, `Venta ID`, `Conciliado`.
  - Filtro opcional por rango de fechas (mismo que Ventas, o todos si está vacío).

**UI en `src/routes/configuracion/+page.svelte`** — nueva sección **“Exportar datos”**:
- Rango común `Desde` / `Hasta` (opcional, aplica a Ventas y Transferencias MP; Productos siempre completos).
- Tres botones independientes, uno por PDF:
  - `Exportar productos (PDF)`
  - `Exportar ventas (PDF)`
  - `Exportar transferencias de Mercado Pago (PDF)`
- Un cuarto botón `Exportar cierres (CSV)` que reutiliza `exportarCierresCsv` + flujo de guardado de `cierre/+page.svelte`, para que en Configuración esté también el botón CSV que el usuario mencionó (sin quitar el existente en Caja).
- Cada botón deshabilitado mientras genera, con `notificar` de éxito/error y nombre de archivo con fecha (`productos_YYYY-MM-DD.pdf`, `ventas_desde_hasta.pdf`, `transferencias_mp_desde_hasta.pdf`).
- Tests: helpers de PDF (generación de bytes no vacíos, tabla con acentos), wrappers de API/mock, y tests de UI de Configuración que verifiquen los 4 botones y la llamada con el rango elegido.

---

## Orden de ejecución propuesto

1. **Fase A — Códigos de barras**: migración 008 → dominio → repo/service/commands → tipos/API/mock → Inventario + POS → tests Rust y Vitest.
2. **Fase B — Contraste**: `app.css` + ajustes puntuales de `text-slate-400/500` → prueba visual.
3. **Fase C — Abrir carpeta + textos**: comando `abrir_carpeta_backups` → API/mock → botón en Configuración y renombre UI.
4. **Fase D — PDF**: instalar `pdf-lib`, `@pdf-lib/fontkit` y fuente TTF (confirmado por opción 3) → comandos de consulta de ventas y pagos MP → `lib/utils/pdf.ts` → sección “Exportar datos” en Configuración → tests.
5. **Verificación final** (ver checklist abajo) + resumen de archivos tocados y cómo probarlo.

## Checklist de verificación

- `cargo test` (todos los tests lib + integración) y `cargo fmt --check`.
- `npm test` (Vitest, todos los archivos).
- `npm run check` (0 errores / 0 advertencias).
- `npm run build`.
- Prueba visual en navegador (modo mock):
  - Producto **sin código**, producto con **varios códigos**, agregar/quitar códigos uno por uno, duplicado rechazado, escanear código secundario en POS e Inventario, filtro por código secundario.
  - Contraste de labels, inputs y textos de ayuda en POS, Inventario, Fiados y Configuración.
  - Botón “Abrir carpeta” (en navegador, mensaje esperado; en `tauri dev`, apertura real del explorador).
  - Descarga de los 3 PDFs por separado con rango de fechas y contenido legible (tildes/ñ, todas las columnas), más el CSV en Configuración.
- Sin `git add` ni commits; sin instalar dependencias antes de la Fase D.

## Notas / puntos a confirmar al ejecutar

- **Unicidad global** interpretada de “no, cada código es distinto”: un código no puede repetirse en ningún producto. Si en realidad se permitiera el mismo código en dos productos, el escaneo dejaría de ser determinista y habría que redefinirlo antes de migrar.
- La columna legacy `productos.barcode` se conserva vacía para no recrear la tabla `productos` (SQLite no permite `DROP COLUMN` sobre columnas con índice `UNIQUE`). Toda lectura/escritura pasa por `producto_barcodes`.
- Copias de seguridad antiguas restauradas se migran automáticamente al abrir la BD con la migración 008.
