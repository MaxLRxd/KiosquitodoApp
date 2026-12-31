//! Pago importado de Mercado Pago: elegibilidad (approved + accredited) y
//! dedupe por `mp_id`.
//!
//! Módulo **puro**: la conversión de decimales (API) a centavos y el filtro de
//! elegibilidad ocurren aquí, a la entrada del sistema.

use chrono::{DateTime, NaiveDateTime};
use serde::{Deserialize, Serialize};

/// Pago importado de la API de Mercado Pago. `monto` siempre en centavos.
///
/// Alineado con la tabla `mp_pagos` y el DTO `MpPago` del frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagoMp {
    /// Id local de la tabla `mp_pagos` (0 para pagos recién importados).
    #[serde(default)]
    pub id: i64,
    /// ID único del pago en MP (clave de idempotencia, R5).
    pub mp_id: String,
    /// Estado del pago en MP (`approved`, `refunded`, `charged_back`, ...).
    #[serde(default = "estado_por_defecto")]
    pub estado: String,
    /// Timestamp de aprobación **normalizado a UTC** (`YYYY-MM-DDTHH:MM:SSZ`,
    /// opcional si la API no lo manda).
    ///
    /// Se convierte desde el ISO 8601 con offset que devuelve MP (ver
    /// [`normalizar_fecha_utc`]) para que coincida con `ventas.hora`, que
    /// también se guarda en UTC. Así `strftime('%s', ...)` compara instantes
    /// iguales y el matching de conciliación (R7) funciona.
    pub fecha_aprobacion: Option<String>,
    /// Monto en centavos (`(transaction_amount * 100.0).round() as i64`, R6).
    pub monto: i64,
    pub monto_neto: Option<i64>,
    /// Descripción que ingresó el pagador.
    pub descripcion: Option<String>,
    /// Venta vinculada (null durante la importación inicial).
    pub venta_id: Option<i64>,
    pub conciliado: bool,
}

fn estado_por_defecto() -> String {
    "approved".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct MpDetalleTransaccion {
    #[serde(default)]
    pub net_received_amount: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MpDetalleComision {
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub fee_payer: String,
}

/// Respuesta cruda de la API de MP para un pago individual.
/// Solo los campos necesarios para la importación.
#[derive(Debug, Clone, Deserialize)]
pub struct MpPagoApi {
    pub id: u64,
    #[serde(default)]
    pub date_approved: Option<String>,
    pub transaction_amount: f64,
    #[serde(default)]
    pub transaction_details: Option<MpDetalleTransaccion>,
    #[serde(default)]
    pub fee_details: Vec<MpDetalleComision>,
    #[serde(default)]
    pub description: Option<String>,
    pub status: String,
    pub status_detail: String,
}

/// Regla R5: solo son importables los pagos `approved` **y** `accredited`.
/// `status = approved` no garantiza que el dinero esté acreditado.
pub fn es_elegible(status: &str, status_detail: &str) -> bool {
    status == "approved" && status_detail == "accredited"
}

/// Regla R6: convierte un monto decimal (f64 de la API) a centavos con
/// redondeo para absorber ruido de punto flotante (1500.0000001 → 1500).
pub fn a_centavos(transaction_amount: f64) -> i64 {
    (transaction_amount * 100.0).round() as i64
}

pub fn monto_neto_desde_api(pago: &MpPagoApi) -> i64 {
    let bruto = a_centavos(pago.transaction_amount);
    if let Some(neto) = pago
        .transaction_details
        .as_ref()
        .and_then(|detalle| detalle.net_received_amount)
    {
        return a_centavos(neto);
    }
    let comisiones: i64 = pago
        .fee_details
        .iter()
        .filter(|fee| fee.fee_payer == "collector")
        .map(|fee| a_centavos(fee.amount))
        .sum();
    (bruto - comisiones).max(0)
}

/// Normaliza el timestamp de aprobación de MP (ISO 8601 con offset, ej.
/// `2026-09-07T10:30:00.000-03:00`) al formato **UTC** que usa la columna
/// `ventas.hora` (`YYYY-MM-DDTHH:MM:SSZ`).
///
/// Es crucial para el matching de conciliación (R7): ambos timestamps quedan en
/// la misma base (UTC), y `strftime('%s', ...)` los compara como instantes
/// absolutos sin el desplazamiento de la zona del equipo.
///
/// Una fecha naive (sin offset) se asume UTC. Idempotente: una fecha ya
/// normalizada se devuelve igual. Si el texto no se puede parsear, se devuelve
/// sin cambios.
pub fn normalizar_fecha_utc(fecha: &str) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(fecha) {
        return dt
            .with_timezone(&chrono::Utc)
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(fecha, "%Y-%m-%dT%H:%M:%S%.f") {
        return naive.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    }
    fecha.to_string()
}

/// Convierte y filtra una respuesta de la API en un `PagoMp` elegible.
/// Devuelve `None` si el pago no cumple `approved` + `accredited`.
pub fn desde_api(pago: MpPagoApi) -> Option<PagoMp> {
    if !es_elegible(&pago.status, &pago.status_detail) {
        return None;
    }
    Some(PagoMp {
        id: 0,
        mp_id: pago.id.to_string(),
        estado: "approved".to_string(),
        fecha_aprobacion: pago.date_approved.as_deref().map(normalizar_fecha_utc),
        monto: a_centavos(pago.transaction_amount),
        monto_neto: Some(monto_neto_desde_api(&pago)),
        descripcion: pago.description,
        venta_id: None,
        conciliado: false,
    })
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn pago_api(id: u64, monto: f64, status: &str, status_detail: &str) -> MpPagoApi {
        MpPagoApi {
            id,
            date_approved: Some("2026-09-07T10:30:00.000-03:00".to_string()),
            transaction_amount: monto,
            transaction_details: None,
            fee_details: Vec::new(),
            description: Some("Compra kiosco".to_string()),
            status: status.to_string(),
            status_detail: status_detail.to_string(),
        }
    }

    #[test]
    fn elegible_solo_approved_y_accredited() {
        assert!(es_elegible("approved", "accredited"));
        assert!(!es_elegible("approved", "pending"));
        assert!(!es_elegible("pending", "accredited"));
        assert!(!es_elegible("rejected", "accredited"));
    }

    #[test]
    fn conversion_a_centavos_redondea() {
        assert_eq!(a_centavos(1500.0), 150000);
        assert_eq!(a_centavos(1500.0000001), 150000);
        assert_eq!(a_centavos(1.99), 199);
        assert_eq!(a_centavos(0.005), 1); // 0.5 centavos → redondea a 1
    }

    #[test]
    fn desde_api_elegible() {
        let p = desde_api(pago_api(42, 15.00, "approved", "accredited")).unwrap();
        assert_eq!(p.mp_id, "42");
        assert_eq!(p.monto, 1500);
        assert_eq!(p.monto_neto, Some(1500));
        assert_eq!(p.venta_id, None);
        assert!(!p.conciliado);
    }

    #[test]
    fn desde_api_rechaza_no_acreditado() {
        assert!(desde_api(pago_api(43, 15.00, "approved", "pending")).is_none());
        assert!(desde_api(pago_api(44, 15.00, "rejected", "accredited")).is_none());
    }

    #[test]
    fn descripcion_y_fecha_opcionales() {
        let mut api = pago_api(45, 10.0, "approved", "accredited");
        api.description = None;
        api.date_approved = None;
        let p = desde_api(api).unwrap();
        assert_eq!(p.descripcion, None);
        assert_eq!(p.fecha_aprobacion, None);
    }

    #[test]
    fn normalizar_convierte_offset_a_utc() {
        // El mismo instante con offsets distintos debe dar el mismo texto UTC.
        let con_offset = normalizar_fecha_utc("2026-09-07T10:30:00.000-03:00");
        let en_utc = normalizar_fecha_utc("2026-09-07T13:30:00.000+00:00");
        assert_eq!(con_offset, en_utc);
        assert_eq!(con_offset, "2026-09-07T13:30:00Z");
        // Formato `YYYY-MM-DDTHH:MM:SSZ` (20 chars, sin milisegundos).
        assert_eq!(con_offset.len(), 20);
        assert!(con_offset.ends_with('Z'));
    }

    #[test]
    fn normalizar_es_idempotente_y_tolera_texto_invalido() {
        assert_eq!(
            normalizar_fecha_utc("2026-09-07T10:30:00"),
            "2026-09-07T10:30:00Z"
        );
        assert_eq!(
            normalizar_fecha_utc("2026-09-07T10:30:00Z"),
            "2026-09-07T10:30:00Z"
        );
        assert_eq!(normalizar_fecha_utc("no-es-fecha"), "no-es-fecha");
    }

    #[test]
    fn monto_neto_usa_transaction_details_cuando_viene() {
        let mut api = pago_api(46, 100.0, "approved", "accredited");
        api.transaction_details = Some(MpDetalleTransaccion {
            net_received_amount: Some(94.53),
        });
        assert_eq!(monto_neto_desde_api(&api), 9453);
    }

    #[test]
    fn monto_neto_resta_comisiones_del_collector() {
        let mut api = pago_api(47, 100.0, "approved", "accredited");
        api.fee_details = vec![
            MpDetalleComision {
                amount: 5.0,
                fee_payer: "collector".to_string(),
            },
            MpDetalleComision {
                amount: 2.0,
                fee_payer: "payer".to_string(),
            },
        ];
        assert_eq!(monto_neto_desde_api(&api), 9500);
    }

    #[test]
    fn monto_neto_no_puede_ser_negativo() {
        let mut api = pago_api(48, 10.0, "approved", "accredited");
        api.fee_details = vec![MpDetalleComision {
            amount: 20.0,
            fee_payer: "collector".to_string(),
        }];
        assert_eq!(monto_neto_desde_api(&api), 0);
    }
}
