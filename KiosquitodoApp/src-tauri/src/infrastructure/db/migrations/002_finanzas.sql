-- Finanzas de caja: egresos manuales/automáticos y saldos por período.
-- Montos en CENTAVOS. `fecha` es el día operativo local (YYYY-MM-DD).

CREATE TABLE egresos (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    fecha               TEXT NOT NULL,
    monto               INTEGER NOT NULL CHECK (monto > 0),
    detalle             TEXT NOT NULL,
    categoria           TEXT NOT NULL CHECK (categoria IN
                          ('proveedor','servicios','retiro','otros')),
    medio               TEXT NOT NULL CHECK (medio IN ('efectivo','mercado_pago')),
    -- NULL = egreso manual; con valor = generado al reponer stock (uno por movimiento).
    movimiento_stock_id INTEGER UNIQUE REFERENCES movimientos_stock(id),
    creado_en           TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX idx_egresos_fecha ON egresos(fecha);
CREATE INDEX idx_egresos_medio ON egresos(medio);

CREATE TABLE saldos_periodo (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    tipo              TEXT NOT NULL CHECK (tipo IN
                        ('dia','semana','mes','trimestre','cuatrimestre')),
    inicio            TEXT NOT NULL,             -- primer día del período (YYYY-MM-DD)
    efectivo_inicial  INTEGER NOT NULL DEFAULT 0 CHECK (efectivo_inicial >= 0),
    mp_inicial        INTEGER NOT NULL DEFAULT 0 CHECK (mp_inicial >= 0),
    efectivo_real     INTEGER CHECK (efectivo_real IS NULL OR efectivo_real >= 0),
    mp_real           INTEGER CHECK (mp_real IS NULL OR mp_real >= 0),
    notas             TEXT,
    creado_en         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    actualizado_en    TEXT,
    UNIQUE (tipo, inicio)
) STRICT;
CREATE INDEX idx_saldos_inicio ON saldos_periodo(inicio);
