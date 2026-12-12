ALTER TABLE movimientos_stock
  ADD COLUMN detalle TEXT;

ALTER TABLE movimientos_stock
  ADD COLUMN medio TEXT;

ALTER TABLE movimientos_stock
  ADD COLUMN fecha TEXT;

ALTER TABLE movimientos_stock
  ADD COLUMN revertido INTEGER NOT NULL DEFAULT 0 CHECK (revertido IN (0,1));

ALTER TABLE movimientos_stock
  ADD COLUMN revertido_en TEXT;

CREATE INDEX idx_mov_stock_reposicion ON movimientos_stock(tipo, revertido, id DESC);
