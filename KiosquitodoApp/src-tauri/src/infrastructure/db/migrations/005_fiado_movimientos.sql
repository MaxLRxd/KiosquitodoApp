-- Vincula los movimientos de stock con el fiado que los originó para poder
-- reponer el stock al eliminar un fiado registrado después de esta migración.
ALTER TABLE movimientos_stock ADD COLUMN fiado_id INTEGER;
CREATE INDEX idx_mov_stock_fiado ON movimientos_stock(fiado_id);
