-- Fiados: deudas por cliente/persona con pagos parciales.
-- Montos en CENTAVOS. `fecha` es el día operativo local (YYYY-MM-DD).

CREATE TABLE fiados (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    persona         TEXT NOT NULL,
    producto_id     INTEGER NOT NULL REFERENCES productos(id),
    -- Nombre del producto al momento del fiado (sobrevive a ediciones/bajas).
    producto_nombre TEXT NOT NULL,
    cantidad        INTEGER NOT NULL CHECK (cantidad > 0),
    importe         INTEGER NOT NULL CHECK (importe > 0),
    fecha           TEXT NOT NULL,
    creado_en       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX idx_fiados_persona ON fiados(persona);
CREATE INDEX idx_fiados_fecha ON fiados(fecha);

CREATE TABLE fiado_pagos (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    fiado_id  INTEGER NOT NULL REFERENCES fiados(id) ON DELETE CASCADE,
    monto     INTEGER NOT NULL CHECK (monto > 0),
    fecha     TEXT NOT NULL,
    creado_en TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX idx_fiado_pagos_fiado ON fiado_pagos(fiado_id);
