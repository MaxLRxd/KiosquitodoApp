-- Medio con el que se pagó un fiado: impacta la conciliación MP (delta_mp)
-- y los cálculos de Finanzas (efectivo_calculado / mp_calculado).
-- Los pagos existentes quedan como 'efectivo'.
ALTER TABLE fiado_pagos ADD COLUMN medio TEXT NOT NULL DEFAULT 'efectivo'
    CHECK (medio IN ('efectivo', 'mercado_pago'));
CREATE INDEX idx_fiado_pagos_fecha ON fiado_pagos(fecha);
CREATE INDEX idx_fiado_pagos_medio_fecha ON fiado_pagos(medio, fecha);
