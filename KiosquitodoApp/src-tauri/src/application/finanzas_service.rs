//! Casos de uso de finanzas: resumen por período, saldos y egresos.

use crate::domain::finanzas::{
    calcular_resumen, parsear_fecha, validar_egreso, validar_reposicion, validar_saldo, Egreso,
    NuevoEgreso, Reposicion, ReposicionStock, ResultadoReposicion, ResultadoReversionReposicion,
    ResumenDatos, SaldoPeriodo, TipoPeriodo, TotalesMedio,
};
use crate::errors::{AppError, AppResult};
use crate::ports::finanzas_repo::FinanzasRepo;
use chrono::Duration;

/// Casos de uso de finanzas de caja.
pub struct FinanzasService<F: FinanzasRepo> {
    repo: F,
}

impl<F: FinanzasRepo> FinanzasService<F> {
    pub fn new(repo: F) -> Self {
        Self { repo }
    }

    /// Resumen del período que contiene `referencia` (día/semana/mes/...).
    pub fn resumen(
        &self,
        tipo: TipoPeriodo,
        referencia: &str,
    ) -> AppResult<crate::domain::finanzas::ResumenFinanzas> {
        let fecha = parsear_fecha(referencia).map_err(AppError::negocio)?;
        let (inicio, fin) = tipo.rango(fecha);
        let inicio_txt = inicio.format("%Y-%m-%d").to_string();
        let fin_txt = fin.format("%Y-%m-%d").to_string();

        let ResumenDatos {
            saldo,
            saldo_existente,
            ventas,
            devoluciones,
            egresos,
            pagos_fiados,
            mp_acreditado,
            comisiones_mp,
        } = self.repo.resumen_datos(tipo, &inicio_txt, &fin_txt)?;

        let (saldo, inicial_automatico) = if saldo_existente {
            (saldo, false)
        } else if let Some(heredado) = self.saldo_heredado(tipo, inicio)? {
            (heredado, true)
        } else {
            (saldo, false)
        };

        Ok(calcular_resumen(
            tipo,
            inicio,
            fin,
            &saldo,
            ventas,
            devoluciones,
            egresos,
            pagos_fiados,
            mp_acreditado,
            comisiones_mp,
            inicial_automatico,
        ))
    }

    /// Calcula el inicial del período a partir del último saldo guardado.
    ///
    /// - Si el saldo anterior ya cerró y tiene ambos valores reales, usa esos
    ///   valores como punto de partida.
    /// - Si no, parte del inicial del saldo anterior y suma/resta todos los
    ///   movimientos hasta el día anterior al período consultado.
    fn saldo_heredado(
        &self,
        tipo: TipoPeriodo,
        inicio: chrono::NaiveDate,
    ) -> AppResult<Option<SaldoPeriodo>> {
        let inicio_txt = inicio.format("%Y-%m-%d").to_string();
        let Some(anterior) = self.repo.saldo_anterior(&inicio_txt)? else {
            return Ok(None);
        };

        let fecha_anterior = parsear_fecha(&anterior.inicio).map_err(AppError::negocio)?;
        let (inicio_anterior, fin_anterior) = anterior.tipo.rango(fecha_anterior);

        let mut base_efectivo = anterior.efectivo_inicial;
        let mut base_mp = anterior.mp_inicial;
        let mut desde = inicio_anterior;

        if fin_anterior < inicio && anterior.efectivo_real.is_some() && anterior.mp_real.is_some() {
            base_efectivo = anterior.efectivo_real.unwrap_or(base_efectivo);
            base_mp = anterior.mp_real.unwrap_or(base_mp);
            desde = fin_anterior + Duration::days(1);
        }

        let hasta = inicio - Duration::days(1);
        let (ventas, devoluciones, egresos, pagos_fiados, mp_acreditado) = if desde <= hasta {
            let desde_txt = desde.format("%Y-%m-%d").to_string();
            let hasta_txt = hasta.format("%Y-%m-%d").to_string();
            (
                self.repo.ventas_periodo(&desde_txt, &hasta_txt)?,
                self.repo.devoluciones_periodo(&desde_txt, &hasta_txt)?,
                self.repo.egresos_periodo(&desde_txt, &hasta_txt)?,
                self.repo.pagos_fiados_periodo(&desde_txt, &hasta_txt)?,
                self.repo.mp_periodo(&desde_txt, &hasta_txt)?.0,
            )
        } else {
            (
                TotalesMedio::default(),
                TotalesMedio::default(),
                TotalesMedio::default(),
                TotalesMedio::default(),
                0,
            )
        };

        Ok(Some(SaldoPeriodo {
            tipo,
            inicio: inicio_txt,
            efectivo_inicial: base_efectivo + ventas.efectivo
                - devoluciones.efectivo
                - egresos.efectivo
                + pagos_fiados.efectivo,
            mp_inicial: base_mp + mp_acreditado - devoluciones.mp - egresos.mp + pagos_fiados.mp,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        }))
    }

    /// Guarda el saldo inicial/real del período. Normaliza `inicio` al primer
    /// día del período para que la navegación no duplique registros.
    pub fn guardar_saldo(&self, mut saldo: SaldoPeriodo) -> AppResult<SaldoPeriodo> {
        validar_saldo(&saldo)?;
        let fecha = parsear_fecha(&saldo.inicio).map_err(AppError::negocio)?;
        let (inicio, _) = saldo.tipo.rango(fecha);
        saldo.inicio = inicio.format("%Y-%m-%d").to_string();
        self.repo.guardar_saldo(&saldo)
    }

    /// Egresos del período que contiene `referencia`.
    pub fn listar_egresos(&self, tipo: TipoPeriodo, referencia: &str) -> AppResult<Vec<Egreso>> {
        let fecha = parsear_fecha(referencia).map_err(AppError::negocio)?;
        let (inicio, fin) = tipo.rango(fecha);
        self.repo.listar_egresos(
            &inicio.format("%Y-%m-%d").to_string(),
            &fin.format("%Y-%m-%d").to_string(),
        )
    }

    /// Crea un egreso manual. Un duplicado exacto se rechaza siempre;
    /// `permitir_duplicado` solo confirma un gasto distinto del mismo monto/día.
    pub fn crear_egreso(
        &self,
        mut nuevo: NuevoEgreso,
        permitir_duplicado: bool,
    ) -> AppResult<Egreso> {
        validar_egreso(&nuevo)?;
        let fecha = parsear_fecha(&nuevo.fecha).map_err(AppError::negocio)?;
        nuevo.fecha = fecha.format("%Y-%m-%d").to_string();

        if self.repo.existe_egreso_identico(&nuevo)? {
            return Err(AppError::negocio(format!(
                "Ya existe un egreso idéntico registrado ({} del {} por ${}.{:02}). No se agregó para evitar duplicados.",
                nuevo.detalle.trim(),
                nuevo.fecha,
                nuevo.monto / 100,
                nuevo.monto % 100,
            )));
        }

        if !permitir_duplicado {
            if let Some(similar) =
                self.repo
                    .buscar_egreso_similar(nuevo.monto, &nuevo.fecha, &nuevo.detalle)?
            {
                return Err(AppError::negocio(format!(
                    "Posible duplicado: ya existe un egreso similar ({} del {} por ${}.{:02}). Si es un gasto distinto, confirmá el duplicado.",
                    similar.detalle,
                    similar.fecha,
                    similar.monto / 100,
                    similar.monto % 100,
                )));
            }
        }

        self.repo.crear_egreso(&nuevo, None)
    }

    pub fn eliminar_egreso(&self, id: i64) -> AppResult<()> {
        self.repo.eliminar_egreso(id)
    }

    pub fn buscar_egreso_similar(
        &self,
        monto: i64,
        fecha: &str,
        detalle: &str,
    ) -> AppResult<Option<Egreso>> {
        let fecha = parsear_fecha(fecha).map_err(AppError::negocio)?;
        self.repo
            .buscar_egreso_similar(monto, &fecha.format("%Y-%m-%d").to_string(), detalle)
    }

    /// Repone stock y genera el egreso automático vinculado.
    pub fn reponer_stock(&self, datos: ReposicionStock) -> AppResult<ResultadoReposicion> {
        validar_reposicion(&datos)?;
        if datos.costo_unitario == 0 && !datos.confirmar_sin_costo {
            return Err(AppError::negocio(
                "Reposición sin costo: no se generará egreso. Confirmá para continuar.",
            ));
        }
        let fecha = parsear_fecha(&datos.fecha).map_err(AppError::negocio)?;
        let datos = ReposicionStock {
            fecha: fecha.format("%Y-%m-%d").to_string(),
            ..datos
        };
        self.repo.reponer_stock(&datos)
    }

    pub fn listar_reposiciones(&self, limite: i64) -> AppResult<Vec<Reposicion>> {
        if !(1..=500).contains(&limite) {
            return Err(AppError::negocio(
                "El límite de reposiciones debe estar entre 1 y 500",
            ));
        }
        self.repo.listar_reposiciones(limite)
    }

    pub fn revertir_reposicion(
        &self,
        movimiento_stock_id: i64,
    ) -> AppResult<ResultadoReversionReposicion> {
        if movimiento_stock_id <= 0 {
            return Err(AppError::negocio("Identificador de reposición inválido"));
        }
        self.repo.revertir_reposicion(movimiento_stock_id)
    }
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finanzas::{CategoriaEgreso, MedioEgreso};
    use crate::infrastructure::db::repos::FinanzasSqlite;
    use crate::infrastructure::db::DbConn;

    fn servicio() -> (FinanzasService<FinanzasSqlite>, DbConn) {
        let db = DbConn::abrir_en_memoria().unwrap();
        (FinanzasService::new(FinanzasSqlite::new(db.clone())), db)
    }

    fn egreso(monto: i64, detalle: &str) -> NuevoEgreso {
        NuevoEgreso {
            fecha: "2026-11-27".into(),
            monto,
            detalle: detalle.into(),
            categoria: CategoriaEgreso::Proveedor,
            medio: MedioEgreso::Efectivo,
        }
    }

    #[test]
    fn resumen_sin_datos_queda_en_cero() {
        let (svc, _db) = servicio();
        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.total_calculado, 0);
        assert_eq!(resumen.inicio, "2026-11-27");
        assert_eq!(resumen.fin, "2026-11-27");
    }

    #[test]
    fn guarda_saldo_y_lo_usa_en_el_resumen() {
        let (svc, _db) = servicio();
        let saldo = svc
            .guardar_saldo(SaldoPeriodo {
                tipo: TipoPeriodo::Mes,
                // Cualquier día del mes se normaliza al día 1.
                inicio: "2026-11-15".into(),
                efectivo_inicial: 10_000,
                mp_inicial: 5_000,
                efectivo_real: Some(12_000),
                mp_real: Some(4_000),
                notas: Some("Arqueo inicial".into()),
            })
            .unwrap();
        assert_eq!(saldo.inicio, "2026-11-01");

        let resumen = svc.resumen(TipoPeriodo::Mes, "2026-11-20").unwrap();
        assert_eq!(resumen.efectivo_inicial, 10_000);
        assert_eq!(resumen.total_calculado, 15_000);
        assert_eq!(resumen.diferencia_total, Some(1_000));
        assert_eq!(resumen.notas.as_deref(), Some("Arqueo inicial"));
    }

    #[test]
    fn hereda_el_inicial_del_periodo_anterior() {
        let (svc, _db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-26".into(),
            efectivo_inicial: 10_000,
            mp_inicial: 5_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();
        svc.crear_egreso(
            NuevoEgreso {
                fecha: "2026-11-26".into(),
                ..egreso(2_000, "Gasto del 26")
            },
            false,
        )
        .unwrap();

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.efectivo_inicial, 8_000);
        assert_eq!(resumen.mp_inicial, 5_000);
        assert!(resumen.inicial_automatico);
        assert_eq!(resumen.total_calculado, 13_000);
    }

    #[test]
    fn hereda_el_real_del_periodo_anterior_si_esta_cargado() {
        let (svc, _db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-26".into(),
            efectivo_inicial: 10_000,
            mp_inicial: 5_000,
            efectivo_real: Some(12_000),
            mp_real: Some(6_000),
            notas: None,
        })
        .unwrap();

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.efectivo_inicial, 12_000);
        assert_eq!(resumen.mp_inicial, 6_000);
        assert!(resumen.inicial_automatico);
    }

    #[test]
    fn hereda_el_mp_acreditado_del_periodo_anterior() {
        let (svc, db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-26".into(),
            efectivo_inicial: 5_000,
            mp_inicial: 10_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                 VALUES (1000, 'mercado_pago', 0, 1000, '2026-11-26T15:00:00Z')",
                [],
            )
            .unwrap();
            let venta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO mp_pagos \
                 (mp_id, estado, fecha_aprobacion, monto_bruto, monto_neto, venta_id, conciliado) \
                 VALUES ('mp-heredado', 'approved', '2026-11-26T15:00:00Z', 1000, 950, ?1, 1)",
                [venta_id],
            )
            .unwrap();
        }

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.mp_inicial, 10_950);
        assert!(resumen.inicial_automatico);
    }

    #[test]
    fn el_saldo_propio_tiene_prioridad_sobre_el_heredado() {
        let (svc, _db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-26".into(),
            efectivo_inicial: 10_000,
            mp_inicial: 5_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-27".into(),
            efectivo_inicial: 1_000,
            mp_inicial: 0,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.efectivo_inicial, 1_000);
        assert!(!resumen.inicial_automatico);
    }

    #[test]
    fn crea_y_lista_egresos_del_periodo() {
        let (svc, _db) = servicio();
        svc.crear_egreso(egreso(2_500, "Proveedor"), false).unwrap();
        svc.crear_egreso(
            NuevoEgreso {
                fecha: "2026-12-01".into(),
                ..egreso(9_000, "Otro mes")
            },
            false,
        )
        .unwrap();

        let egresos = svc.listar_egresos(TipoPeriodo::Mes, "2026-11-10").unwrap();
        assert_eq!(egresos.len(), 1);
        assert_eq!(egresos[0].monto, 2_500);

        let resumen = svc.resumen(TipoPeriodo::Mes, "2026-11-10").unwrap();
        assert_eq!(resumen.egresos_efectivo, 2_500);
        assert_eq!(resumen.total_calculado, -2_500);
    }

    #[test]
    fn avisa_si_hay_un_egreso_automatico_igual() {
        let (svc, db) = servicio();
        // La reposición crea un egreso automático de 3.000.
        svc.reponer_stock(ReposicionStock {
            producto_id: crear_producto(&db),
            cantidad: 2,
            costo_unitario: 1_500,
            detalle: "Proveedor".into(),
            fecha: "2026-11-27".into(),
            medio: MedioEgreso::Efectivo,
            operador: None,
            confirmar_sin_costo: false,
        })
        .unwrap();

        let error = svc
            .crear_egreso(egreso(3_000, "Carga manual"), false)
            .unwrap_err();
        assert!(error.to_string().contains("Posible duplicado:"));

        // Con confirmación explícita se guarda igual.
        svc.crear_egreso(egreso(3_000, "Carga manual"), true)
            .unwrap();
    }

    #[test]
    fn avisa_si_hay_un_egreso_manual_parecido() {
        let (svc, _db) = servicio();
        svc.crear_egreso(egreso(3_000, "Distribuidora Norte"), false)
            .unwrap();

        let error = svc
            .crear_egreso(
                NuevoEgreso {
                    fecha: "2026-11-29".into(),
                    monto: 3_500,
                    ..egreso(3_500, "distribuidora norte")
                },
                false,
            )
            .unwrap_err();
        assert!(error.to_string().contains("Posible duplicado:"));

        // Con confirmación se guarda.
        svc.crear_egreso(
            NuevoEgreso {
                fecha: "2026-11-29".into(),
                monto: 3_500,
                ..egreso(3_500, "distribuidora norte")
            },
            true,
        )
        .unwrap();
    }

    #[test]
    fn avisa_si_hay_un_egreso_parecido_en_otra_fecha() {
        let (svc, _db) = servicio();
        svc.crear_egreso(
            NuevoEgreso {
                fecha: "2026-11-25".into(),
                ..egreso(3_000, "Distribuidora Norte")
            },
            false,
        )
        .unwrap();

        let error = svc
            .crear_egreso(
                NuevoEgreso {
                    fecha: "2026-11-27".into(),
                    ..egreso(3_200, "Distribuidora Norte")
                },
                false,
            )
            .unwrap_err();
        assert!(error.to_string().contains("Posible duplicado:"));
    }

    #[test]
    fn descuenta_comisiones_mp_del_neto() {
        let (svc, db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-27".into(),
            efectivo_inicial: 0,
            mp_inicial: 10_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                 VALUES (1000, 'mercado_pago', 0, 1000, '2026-11-27T15:00:00Z')",
                [],
            )
            .unwrap();
            let venta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO mp_pagos \
                 (mp_id, estado, fecha_aprobacion, monto_bruto, monto_neto, venta_id, conciliado) \
                 VALUES ('mp-1', 'approved', '2026-11-27T15:00:00Z', 1000, 950, ?1, 1)",
                [venta_id],
            )
            .unwrap();
        }

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.ventas_mp, 1_000);
        assert_eq!(resumen.mp_acreditado, 950);
        assert_eq!(resumen.comisiones_mp, 50);
        assert_eq!(resumen.mp_calculado, 10_950);
        assert_eq!(resumen.total_calculado, 10_950);
    }

    #[test]
    fn venta_mp_no_conciliada_usa_el_bruto_sin_duplicar_el_pago() {
        let (svc, db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-27".into(),
            efectivo_inicial: 0,
            mp_inicial: 1_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO ventas (total, medio_pago, monto_efectivo, monto_mp, hora) \
                 VALUES (2000, 'mercado_pago', 0, 2000, '2026-11-27T15:00:00Z')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO mp_pagos \
                 (mp_id, estado, fecha_aprobacion, monto_bruto, monto_neto) \
                 VALUES ('mp-huerfano', 'approved', '2026-11-27T15:00:00Z', 2000, 1900)",
                [],
            )
            .unwrap();
        }

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.mp_acreditado, 2_000);
        assert_eq!(resumen.comisiones_mp, 0);
        assert_eq!(resumen.mp_calculado, 3_000);
    }

    #[test]
    fn rechaza_duplicado_exacto_aun_con_confirmacion() {
        let (svc, _db) = servicio();
        svc.crear_egreso(egreso(2_500, "Luz"), false).unwrap();

        let error = svc.crear_egreso(egreso(2_500, "Luz"), true).unwrap_err();
        assert!(error.to_string().contains("idéntico"));
        assert_eq!(
            svc.listar_egresos(TipoPeriodo::Dia, "2026-11-27")
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn no_permite_borrar_egreso_automatico() {
        let (svc, db) = servicio();
        let resultado = svc
            .reponer_stock(ReposicionStock {
                producto_id: crear_producto(&db),
                cantidad: 1,
                costo_unitario: 1_000,
                detalle: "Proveedor".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::MercadoPago,
                operador: None,
                confirmar_sin_costo: false,
            })
            .unwrap();
        let egreso = resultado.egreso.unwrap();
        let error = svc.eliminar_egreso(egreso.id).unwrap_err();
        assert!(error.to_string().contains("Inventario"));
    }

    #[test]
    fn reposicion_sin_costo_requiere_confirmacion() {
        let (svc, db) = servicio();
        let error = svc
            .reponer_stock(ReposicionStock {
                producto_id: crear_producto(&db),
                cantidad: 1,
                costo_unitario: 0,
                detalle: "Sin costo".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: None,
                confirmar_sin_costo: false,
            })
            .unwrap_err();
        assert!(error.to_string().contains("Reposición sin costo"));
    }

    #[test]
    fn reposicion_sin_costo_no_crea_egreso() {
        let (svc, db) = servicio();
        let resultado = svc
            .reponer_stock(ReposicionStock {
                producto_id: crear_producto(&db),
                cantidad: 4,
                costo_unitario: 0,
                detalle: "Sin costo".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: None,
                confirmar_sin_costo: true,
            })
            .unwrap();
        assert!(resultado.egreso.is_none());
        assert_eq!(resultado.stock_nuevo, 4);
    }

    #[test]
    fn rechaza_reposicion_de_producto_inexistente() {
        let (svc, _db) = servicio();
        let error = svc
            .reponer_stock(ReposicionStock {
                producto_id: 999,
                cantidad: 1,
                costo_unitario: 1_000,
                detalle: "Proveedor".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: None,
                confirmar_sin_costo: false,
            })
            .unwrap_err();
        assert!(error.to_string().contains("no existe"));
    }

    #[test]
    fn lista_y_revierte_una_reposicion_con_su_egreso() {
        let (svc, db) = servicio();
        let resultado = svc
            .reponer_stock(ReposicionStock {
                producto_id: crear_producto(&db),
                cantidad: 4,
                costo_unitario: 1_250,
                detalle: "Distribuidora Norte".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: Some("Ana".into()),
                confirmar_sin_costo: false,
            })
            .unwrap();

        let reposiciones = svc.listar_reposiciones(50).unwrap();
        assert_eq!(reposiciones.len(), 1);
        assert_eq!(reposiciones[0].cantidad, 4);
        assert_eq!(reposiciones[0].costo_unitario, 1_250);
        assert_eq!(reposiciones[0].detalle, "Distribuidora Norte");

        let reversion = svc
            .revertir_reposicion(resultado.movimiento_stock_id)
            .unwrap();
        assert_eq!(reversion.stock_nuevo, 0);
        assert!(reversion.egreso_eliminado);
        assert!(svc.listar_reposiciones(50).unwrap().is_empty());
        assert!(svc
            .revertir_reposicion(resultado.movimiento_stock_id)
            .is_err());
    }

    #[test]
    fn no_revierte_una_reposicion_si_el_stock_ya_se_consumio() {
        let (svc, db) = servicio();
        let producto_id = crear_producto(&db);
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE productos SET stock = 1 WHERE id = ?1",
                [producto_id],
            )
            .unwrap();
        }
        let resultado = svc
            .reponer_stock(ReposicionStock {
                producto_id,
                cantidad: 4,
                costo_unitario: 1_000,
                detalle: "Proveedor".into(),
                fecha: "2026-11-27".into(),
                medio: MedioEgreso::Efectivo,
                operador: None,
                confirmar_sin_costo: false,
            })
            .unwrap();
        {
            let conn = db.conn.lock().unwrap();
            conn.execute(
                "UPDATE productos SET stock = 2 WHERE id = ?1",
                [producto_id],
            )
            .unwrap();
        }

        let error = svc
            .revertir_reposicion(resultado.movimiento_stock_id)
            .unwrap_err();
        assert!(error.to_string().contains("stock actual"));
    }

    /// Crea un producto mínimo y devuelve su id.
    fn crear_producto(db: &DbConn) -> i64 {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock) VALUES ('Test', 100, 0)",
            [],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn insertar_fiado_con_pagos(
        db: &DbConn,
        fecha_fiado: &str,
        importe: i64,
        pagos: &[(i64, &str, &str)],
    ) {
        let conn = db.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO productos (nombre, precio_venta, stock) VALUES ('Fiado', 1000, 100)",
            [],
        )
        .unwrap();
        let producto_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO personas (nombre, nombre_normalizado) VALUES ('Ana', 'ana')",
            [],
        )
        .unwrap();
        let persona_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO fiados \
             (persona_id, persona, producto_id, producto_nombre, cantidad, importe, fecha) \
             VALUES (?1, 'Ana', ?2, 'Fiado', 1, ?3, ?4)",
            rusqlite::params![persona_id, producto_id, importe, fecha_fiado],
        )
        .unwrap();
        let fiado_id = conn.last_insert_rowid();
        for (monto, medio, fecha) in pagos {
            conn.execute(
                "INSERT INTO fiado_pagos (fiado_id, monto, fecha, medio) \
                 VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![fiado_id, monto, fecha, medio],
            )
            .unwrap();
        }
    }

    #[test]
    fn pagos_de_fiados_suman_al_calculado_y_al_saldo_heredado() {
        let (svc, db) = servicio();
        svc.guardar_saldo(SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-26".into(),
            efectivo_inicial: 10_000,
            mp_inicial: 5_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        })
        .unwrap();
        insertar_fiado_con_pagos(
            &db,
            "2026-11-20",
            10_000,
            &[
                (3_000, "efectivo", "2026-11-26"),
                (2_000, "mercado_pago", "2026-11-27"),
            ],
        );

        let resumen = svc.resumen(TipoPeriodo::Dia, "2026-11-27").unwrap();
        assert_eq!(resumen.pagos_fiados_efectivo, 0);
        assert_eq!(resumen.pagos_fiados_mp, 2_000);
        // El pago en efectivo del 26 se suma al inicial heredado del 27.
        assert_eq!(resumen.efectivo_inicial, 13_000);
        assert_eq!(resumen.mp_inicial, 5_000);
        assert_eq!(resumen.efectivo_calculado, 13_000);
        assert_eq!(resumen.mp_calculado, 7_000);
        assert_eq!(resumen.total_calculado, 20_000);
        assert!(resumen.inicial_automatico);

        let resumen_26 = svc.resumen(TipoPeriodo::Dia, "2026-11-26").unwrap();
        assert_eq!(resumen_26.pagos_fiados_efectivo, 3_000);
        assert_eq!(resumen_26.efectivo_calculado, 13_000);
        assert!(!resumen_26.inicial_automatico);
    }
}
