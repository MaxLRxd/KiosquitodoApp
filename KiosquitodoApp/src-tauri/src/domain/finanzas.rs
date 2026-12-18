//! Finanzas de caja: períodos, saldos iniciales/reales y egresos.
//!
//! Módulo **puro**: define el rango de cada período, valida egresos y calcula
//! el saldo esperado (calculado) contra el saldo real ingresado por el
//! operador. No conoce SQL ni Tauri.

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// Período de análisis financiero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoPeriodo {
    Dia,
    Semana,
    Mes,
    Trimestre,
    Cuatrimestre,
}

impl TipoPeriodo {
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Dia => "dia",
            Self::Semana => "semana",
            Self::Mes => "mes",
            Self::Trimestre => "trimestre",
            Self::Cuatrimestre => "cuatrimestre",
        }
    }

    pub fn desde_str(valor: &str) -> Option<Self> {
        match valor.trim() {
            "dia" => Some(Self::Dia),
            "semana" => Some(Self::Semana),
            "mes" => Some(Self::Mes),
            "trimestre" => Some(Self::Trimestre),
            "cuatrimestre" => Some(Self::Cuatrimestre),
            _ => None,
        }
    }

    /// Primer y último día del período que contiene `referencia`.
    pub fn rango(self, referencia: NaiveDate) -> (NaiveDate, NaiveDate) {
        match self {
            Self::Dia => (referencia, referencia),
            Self::Semana => {
                let inicio =
                    referencia - Duration::days(referencia.weekday().num_days_from_monday() as i64);
                (inicio, inicio + Duration::days(6))
            }
            Self::Mes => {
                let inicio = NaiveDate::from_ymd_opt(referencia.year(), referencia.month(), 1)
                    .expect("mes válido");
                (inicio, fin_de_mes(referencia.year(), referencia.month()))
            }
            Self::Trimestre => {
                let mes_inicio = (referencia.month0() / 3) * 3 + 1;
                let inicio =
                    NaiveDate::from_ymd_opt(referencia.year(), mes_inicio, 1).expect("mes válido");
                (inicio, fin_de_mes(referencia.year(), mes_inicio + 2))
            }
            Self::Cuatrimestre => {
                let mes_inicio = (referencia.month0() / 4) * 4 + 1;
                let inicio =
                    NaiveDate::from_ymd_opt(referencia.year(), mes_inicio, 1).expect("mes válido");
                (inicio, fin_de_mes(referencia.year(), mes_inicio + 3))
            }
        }
    }
}

fn fin_de_mes(anio: i32, mes: u32) -> NaiveDate {
    let (anio_siguiente, mes_siguiente) = if mes == 12 {
        (anio + 1, 1)
    } else {
        (anio, mes + 1)
    };
    NaiveDate::from_ymd_opt(anio_siguiente, mes_siguiente, 1).expect("mes válido")
        - Duration::days(1)
}

/// Parsea una fecha operativa `YYYY-MM-DD`.
pub fn parsear_fecha(fecha: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(fecha.trim(), "%Y-%m-%d")
        .map_err(|_| "La fecha debe tener formato YYYY-MM-DD".to_string())
}

/// Categoría de un egreso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategoriaEgreso {
    Proveedor,
    Servicios,
    Retiro,
    Otros,
}

impl CategoriaEgreso {
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Proveedor => "proveedor",
            Self::Servicios => "servicios",
            Self::Retiro => "retiro",
            Self::Otros => "otros",
        }
    }

    pub fn desde_str(valor: &str) -> Option<Self> {
        match valor.trim() {
            "proveedor" => Some(Self::Proveedor),
            "servicios" => Some(Self::Servicios),
            "retiro" => Some(Self::Retiro),
            "otros" => Some(Self::Otros),
            _ => None,
        }
    }
}

/// Medio con el que se pagó un egreso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MedioEgreso {
    Efectivo,
    MercadoPago,
}

impl MedioEgreso {
    pub fn como_str(self) -> &'static str {
        match self {
            Self::Efectivo => "efectivo",
            Self::MercadoPago => "mercado_pago",
        }
    }

    pub fn desde_str(valor: &str) -> Option<Self> {
        match valor.trim() {
            "efectivo" => Some(Self::Efectivo),
            "mercado_pago" => Some(Self::MercadoPago),
            _ => None,
        }
    }
}

/// Egreso persistido. `movimiento_stock_id` distingue los automáticos por
/// reposición de stock (no editables desde Finanzas) de los manuales.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Egreso {
    pub id: i64,
    pub fecha: String,
    pub monto: i64,
    pub detalle: String,
    pub categoria: CategoriaEgreso,
    pub medio: MedioEgreso,
    pub movimiento_stock_id: Option<i64>,
    pub creado_en: String,
}

/// Datos para crear un egreso manual.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoEgreso {
    pub fecha: String,
    pub monto: i64,
    pub detalle: String,
    pub categoria: CategoriaEgreso,
    pub medio: MedioEgreso,
}

/// Saldo inicial y saldo real (contraste) de un período.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaldoPeriodo {
    pub tipo: TipoPeriodo,
    /// Primer día del período (`YYYY-MM-DD`).
    pub inicio: String,
    pub efectivo_inicial: i64,
    pub mp_inicial: i64,
    /// `None` = el operador todavía no ingresó el saldo real.
    pub efectivo_real: Option<i64>,
    pub mp_real: Option<i64>,
    pub notas: Option<String>,
}

impl SaldoPeriodo {
    pub fn nuevo(tipo: TipoPeriodo, inicio: &str) -> Self {
        Self {
            tipo,
            inicio: inicio.to_string(),
            efectivo_inicial: 0,
            mp_inicial: 0,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        }
    }
}

/// Totales por medio de pago de un conjunto de movimientos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotalesMedio {
    pub efectivo: i64,
    pub mp: i64,
    pub cantidad: i64,
}

impl TotalesMedio {
    pub fn total(self) -> i64 {
        self.efectivo + self.mp
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenDatos {
    pub saldo: SaldoPeriodo,
    /// `true` si el período tenía un saldo guardado explícitamente.
    pub saldo_existente: bool,
    pub ventas: TotalesMedio,
    pub devoluciones: TotalesMedio,
    pub egresos: TotalesMedio,
    /// Pagos de fiados del rango, separados por medio (impactan caja/MP).
    pub pagos_fiados: TotalesMedio,
    pub mp_acreditado: i64,
    /// Comisiones de Mercado Pago informadas por la conciliación (M6).
    pub comisiones_mp: i64,
}

/// Resumen financiero de un período (espejo del DTO del frontend).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumenFinanzas {
    pub tipo: TipoPeriodo,
    pub inicio: String,
    pub fin: String,
    pub efectivo_inicial: i64,
    pub mp_inicial: i64,
    pub ventas_efectivo: i64,
    pub ventas_mp: i64,
    pub devoluciones_efectivo: i64,
    pub devoluciones_mp: i64,
    pub egresos_efectivo: i64,
    pub egresos_mp: i64,
    /// Pagos de fiados cobrados en efectivo dentro del período.
    pub pagos_fiados_efectivo: i64,
    /// Pagos de fiados cobrados por Mercado Pago dentro del período.
    pub pagos_fiados_mp: i64,
    pub mp_acreditado: i64,
    /// Comisiones de Mercado Pago descontadas del neto MP.
    pub comisiones_mp: i64,
    pub efectivo_calculado: i64,
    pub mp_calculado: i64,
    pub total_calculado: i64,
    pub efectivo_real: Option<i64>,
    pub mp_real: Option<i64>,
    pub total_real: Option<i64>,
    pub diferencia_efectivo: Option<i64>,
    pub diferencia_mp: Option<i64>,
    pub diferencia_total: Option<i64>,
    pub cantidad_ventas: i64,
    pub cantidad_egresos: i64,
    pub notas: Option<String>,
    /// `true` si el saldo inicial se heredó del último período registrado.
    pub inicial_automatico: bool,
}

/// Calcula el resumen del período a partir de los saldos y los totales.
#[allow(clippy::too_many_arguments)]
pub fn calcular_resumen(
    tipo: TipoPeriodo,
    inicio: NaiveDate,
    fin: NaiveDate,
    saldo: &SaldoPeriodo,
    ventas: TotalesMedio,
    devoluciones: TotalesMedio,
    egresos: TotalesMedio,
    pagos_fiados: TotalesMedio,
    mp_acreditado: i64,
    comisiones_mp: i64,
    inicial_automatico: bool,
) -> ResumenFinanzas {
    // Los pagos de fiados son ingresos reales de caja: suman al calculado
    // según el medio con el que se cobraron. En MP no se descuenta comisión
    // porque la conciliación no la informa para estos cobros.
    let efectivo_calculado =
        saldo.efectivo_inicial + ventas.efectivo - devoluciones.efectivo - egresos.efectivo
            + pagos_fiados.efectivo;
    let mp_calculado =
        saldo.mp_inicial + mp_acreditado - devoluciones.mp - egresos.mp + pagos_fiados.mp;
    let total_calculado = efectivo_calculado + mp_calculado;

    let total_real = match (saldo.efectivo_real, saldo.mp_real) {
        (Some(efectivo), Some(mp)) => Some(efectivo + mp),
        _ => None,
    };
    let diferencia_efectivo = saldo.efectivo_real.map(|real| real - efectivo_calculado);
    let diferencia_mp = saldo.mp_real.map(|real| real - mp_calculado);
    let diferencia_total = match (diferencia_efectivo, diferencia_mp) {
        (Some(efectivo), Some(mp)) => Some(efectivo + mp),
        _ => None,
    };

    ResumenFinanzas {
        tipo,
        inicio: inicio.format("%Y-%m-%d").to_string(),
        fin: fin.format("%Y-%m-%d").to_string(),
        efectivo_inicial: saldo.efectivo_inicial,
        mp_inicial: saldo.mp_inicial,
        ventas_efectivo: ventas.efectivo,
        ventas_mp: ventas.mp,
        devoluciones_efectivo: devoluciones.efectivo,
        devoluciones_mp: devoluciones.mp,
        egresos_efectivo: egresos.efectivo,
        egresos_mp: egresos.mp,
        pagos_fiados_efectivo: pagos_fiados.efectivo,
        pagos_fiados_mp: pagos_fiados.mp,
        mp_acreditado,
        comisiones_mp,
        efectivo_calculado,
        mp_calculado,
        total_calculado,
        efectivo_real: saldo.efectivo_real,
        mp_real: saldo.mp_real,
        total_real,
        diferencia_efectivo,
        diferencia_mp,
        diferencia_total,
        cantidad_ventas: ventas.cantidad,
        cantidad_egresos: egresos.cantidad,
        notas: saldo.notas.clone(),
        inicial_automatico,
    }
}

/// Valida un egreso manual antes de persistirlo.
pub fn validar_egreso(nuevo: &NuevoEgreso) -> Result<(), String> {
    if nuevo.monto <= 0 {
        return Err("El monto del egreso debe ser mayor a cero".to_string());
    }
    if nuevo.detalle.trim().is_empty() {
        return Err("El detalle del egreso no puede estar vacío".to_string());
    }
    parsear_fecha(&nuevo.fecha)?;
    Ok(())
}

pub fn es_egreso_identico(nuevo: &NuevoEgreso, egreso: &Egreso) -> bool {
    nuevo.monto == egreso.monto
        && nuevo.fecha.trim() == egreso.fecha.trim()
        && nuevo.detalle.trim() == egreso.detalle.trim()
        && nuevo.medio == egreso.medio
}

/// Valida el saldo de un período.
pub fn validar_saldo(saldo: &SaldoPeriodo) -> Result<(), String> {
    if saldo.efectivo_inicial < 0 || saldo.mp_inicial < 0 {
        return Err("El saldo inicial no puede ser negativo".to_string());
    }
    if saldo.efectivo_real.is_some_and(|m| m < 0) || saldo.mp_real.is_some_and(|m| m < 0) {
        return Err("El saldo real no puede ser negativo".to_string());
    }
    parsear_fecha(&saldo.inicio)?;
    Ok(())
}

/// Datos para reponer stock generando un egreso automático.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReposicionStock {
    pub producto_id: i64,
    pub cantidad: i64,
    /// Costo unitario en centavos. 0 = sin egreso (mercadería sin costo registrado).
    pub costo_unitario: i64,
    pub detalle: String,
    pub fecha: String,
    pub medio: MedioEgreso,
    pub operador: Option<String>,
    /// Confirma que una reposición con costo 0 no generará egreso.
    #[serde(default)]
    pub confirmar_sin_costo: bool,
}

impl ReposicionStock {
    pub fn monto_egreso(&self) -> Option<i64> {
        if self.costo_unitario <= 0 {
            return None;
        }
        Some(self.cantidad.saturating_mul(self.costo_unitario))
    }
}

/// Resultado de una reposición de stock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoReposicion {
    pub movimiento_stock_id: i64,
    pub stock_nuevo: i64,
    pub egreso: Option<Egreso>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reposicion {
    pub movimiento_stock_id: i64,
    pub producto_id: i64,
    pub producto_nombre: String,
    pub cantidad: i64,
    pub costo_unitario: i64,
    pub detalle: String,
    pub fecha: String,
    pub medio: MedioEgreso,
    pub operador: Option<String>,
    pub egreso_id: Option<i64>,
    pub creado_en: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultadoReversionReposicion {
    pub movimiento_stock_id: i64,
    pub stock_nuevo: i64,
    pub egreso_eliminado: bool,
}

/// Valida una reposición antes de tocar stock.
pub fn validar_reposicion(datos: &ReposicionStock) -> Result<(), String> {
    if datos.cantidad <= 0 {
        return Err("La cantidad a reponer debe ser mayor a cero".to_string());
    }
    if datos.costo_unitario < 0 {
        return Err("El costo unitario no puede ser negativo".to_string());
    }
    if datos.detalle.trim().is_empty() {
        return Err("Indicá un detalle o proveedor para la reposición".to_string());
    }
    parsear_fecha(&datos.fecha)?;
    Ok(())
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn fecha(anio: i32, mes: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(anio, mes, dia).unwrap()
    }

    #[test]
    fn rango_dia_es_el_mismo_dia() {
        let referencia = fecha(2026, 11, 27);
        assert_eq!(TipoPeriodo::Dia.rango(referencia), (referencia, referencia));
    }

    #[test]
    fn rango_semana_va_de_lunes_a_domingo() {
        // 27/11/2026 es viernes.
        let (inicio, fin) = TipoPeriodo::Semana.rango(fecha(2026, 11, 27));
        assert_eq!(inicio, fecha(2026, 11, 23));
        assert_eq!(fin, fecha(2026, 11, 29));
    }

    #[test]
    fn rango_mes_completo() {
        let (inicio, fin) = TipoPeriodo::Mes.rango(fecha(2026, 2, 15));
        assert_eq!(inicio, fecha(2026, 2, 1));
        assert_eq!(fin, fecha(2026, 2, 28));
    }

    #[test]
    fn rango_trimestre_calendario() {
        let (inicio, fin) = TipoPeriodo::Trimestre.rango(fecha(2026, 11, 27));
        assert_eq!(inicio, fecha(2026, 10, 1));
        assert_eq!(fin, fecha(2026, 12, 31));
    }

    #[test]
    fn rango_cuatrimestre_calendario() {
        let (inicio, fin) = TipoPeriodo::Cuatrimestre.rango(fecha(2026, 11, 27));
        assert_eq!(inicio, fecha(2026, 9, 1));
        assert_eq!(fin, fecha(2026, 12, 31));

        let (inicio, fin) = TipoPeriodo::Cuatrimestre.rango(fecha(2026, 1, 5));
        assert_eq!(inicio, fecha(2026, 1, 1));
        assert_eq!(fin, fecha(2026, 4, 30));
    }

    #[test]
    fn resumen_suma_ventas_y_resta_egresos() {
        let saldo = SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-27".into(),
            efectivo_inicial: 10_000,
            mp_inicial: 5_000,
            efectivo_real: Some(20_000),
            mp_real: Some(9_000),
            notas: None,
        };
        let resumen = calcular_resumen(
            TipoPeriodo::Dia,
            fecha(2026, 11, 27),
            fecha(2026, 11, 27),
            &saldo,
            TotalesMedio {
                efectivo: 15_000,
                mp: 8_000,
                cantidad: 3,
            },
            TotalesMedio {
                efectivo: 1_000,
                mp: 500,
                cantidad: 1,
            },
            TotalesMedio {
                efectivo: 4_000,
                mp: 3_000,
                cantidad: 2,
            },
            TotalesMedio::default(),
            7_750,
            250,
            false,
        );

        // efectivo: 10.000 + 15.000 − 1.000 − 4.000 = 20.000
        // MP: 5.000 + 7.750 acreditados − 500 − 3.000 = 9.250
        assert_eq!(resumen.mp_calculado, 9_250);
        assert_eq!(resumen.mp_acreditado, 7_750);
        assert_eq!(resumen.total_calculado, 29_250);
        assert_eq!(resumen.diferencia_efectivo, Some(0));
        assert_eq!(resumen.diferencia_mp, Some(-250));
        assert_eq!(resumen.diferencia_total, Some(-250));
        assert_eq!(resumen.comisiones_mp, 250);
    }

    #[test]
    fn sin_saldo_real_no_hay_diferencia() {
        let saldo = SaldoPeriodo::nuevo(TipoPeriodo::Mes, "2026-11-01");
        let resumen = calcular_resumen(
            TipoPeriodo::Mes,
            fecha(2026, 11, 1),
            fecha(2026, 11, 30),
            &saldo,
            TotalesMedio::default(),
            TotalesMedio::default(),
            TotalesMedio::default(),
            TotalesMedio::default(),
            0,
            0,
            false,
        );
        assert_eq!(resumen.total_calculado, 0);
        assert_eq!(resumen.diferencia_total, None);
        assert_eq!(resumen.total_real, None);
    }

    #[test]
    fn pagos_de_fiados_suman_al_calculado_segun_medio() {
        let saldo = SaldoPeriodo {
            tipo: TipoPeriodo::Dia,
            inicio: "2026-11-27".into(),
            efectivo_inicial: 10_000,
            mp_inicial: 5_000,
            efectivo_real: None,
            mp_real: None,
            notas: None,
        };
        let resumen = calcular_resumen(
            TipoPeriodo::Dia,
            fecha(2026, 11, 27),
            fecha(2026, 11, 27),
            &saldo,
            TotalesMedio::default(),
            TotalesMedio::default(),
            TotalesMedio::default(),
            TotalesMedio {
                efectivo: 3_000,
                mp: 2_000,
                cantidad: 2,
            },
            0,
            0,
            false,
        );
        assert_eq!(resumen.pagos_fiados_efectivo, 3_000);
        assert_eq!(resumen.pagos_fiados_mp, 2_000);
        assert_eq!(resumen.efectivo_calculado, 13_000);
        assert_eq!(resumen.mp_calculado, 7_000);
        assert_eq!(resumen.total_calculado, 20_000);
    }

    #[test]
    fn valida_egreso_basico() {
        let valido = NuevoEgreso {
            fecha: "2026-11-27".into(),
            monto: 1_500,
            detalle: "Proveedor".into(),
            categoria: CategoriaEgreso::Proveedor,
            medio: MedioEgreso::Efectivo,
        };
        assert!(validar_egreso(&valido).is_ok());

        let sin_detalle = NuevoEgreso {
            detalle: "   ".into(),
            ..valido.clone()
        };
        assert!(validar_egreso(&sin_detalle).is_err());

        let monto_cero = NuevoEgreso { monto: 0, ..valido };
        assert!(validar_egreso(&monto_cero).is_err());
    }

    #[test]
    fn reposicion_calcula_monto_y_rechaza_cantidad_cero() {
        let datos = ReposicionStock {
            producto_id: 1,
            cantidad: 10,
            costo_unitario: 1_500,
            detalle: "Proveedor".into(),
            fecha: "2026-11-27".into(),
            medio: MedioEgreso::MercadoPago,
            operador: None,
            confirmar_sin_costo: false,
        };
        assert_eq!(datos.monto_egreso(), Some(15_000));
        assert!(validar_reposicion(&datos).is_ok());

        let cantidad_cero = ReposicionStock {
            cantidad: 0,
            ..datos
        };
        assert!(validar_reposicion(&cantidad_cero).is_err());
    }

    #[test]
    fn reposicion_sin_costo_no_genera_egreso() {
        let datos = ReposicionStock {
            producto_id: 1,
            cantidad: 5,
            costo_unitario: 0,
            detalle: "Donación".into(),
            fecha: "2026-11-27".into(),
            medio: MedioEgreso::Efectivo,
            operador: None,
            confirmar_sin_costo: true,
        };
        assert_eq!(datos.monto_egreso(), None);
    }
}
