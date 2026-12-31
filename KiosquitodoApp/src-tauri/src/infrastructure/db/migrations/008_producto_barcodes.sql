-- Varios códigos de barras por producto.
-- Cada código es único a nivel global (no se repite entre productos ni dentro
-- del mismo producto). La columna legacy `productos.barcode` deja de usarse y
-- queda en NULL para no recrear la tabla `productos`.

CREATE TABLE producto_barcodes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    producto_id INTEGER NOT NULL REFERENCES productos(id) ON DELETE CASCADE,
    barcode     TEXT NOT NULL UNIQUE,
    creado_en   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

CREATE INDEX idx_producto_barcodes_producto ON producto_barcodes(producto_id);

-- Migración de códigos existentes.
INSERT INTO producto_barcodes (producto_id, barcode)
SELECT id, TRIM(barcode) FROM productos
WHERE barcode IS NOT NULL AND TRIM(barcode) <> '';

UPDATE productos SET barcode = NULL;
