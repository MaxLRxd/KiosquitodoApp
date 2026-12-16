-- Catálogo de personas para evitar fiados duplicados por variantes del nombre.
-- `nombre_normalizado` es la clave única (sin mayúsculas, acentos ni espacios
-- repetidos) calculada por la aplicación. `fiados.persona` queda como espejo
-- histórico del nombre al crear el fiado; la UI lee siempre `personas.nombre`.

CREATE TABLE personas (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre             TEXT NOT NULL,
    nombre_normalizado TEXT NOT NULL UNIQUE,
    creado_en          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX idx_personas_nombre ON personas(nombre);

ALTER TABLE fiados ADD COLUMN persona_id INTEGER REFERENCES personas(id);
CREATE INDEX idx_fiados_persona_id ON fiados(persona_id);

CREATE TRIGGER trg_fiados_persona_requerida
BEFORE INSERT ON fiados
WHEN NEW.persona_id IS NULL
BEGIN
    SELECT RAISE(ABORT, 'El fiado requiere una persona');
END;
