//! Fiados: deudas de clientes agrupadas por persona, con pagos parciales.
//!
//! Módulo **puro**: valida altas y pagos, calcula saldos y agrupa por persona.
//! No conoce SQL ni Tauri.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Parsea una fecha operativa `YYYY-MM-DD`.
pub fn parsear_fecha(fecha: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(fecha.trim(), "%Y-%m-%d")
        .map_err(|_| "La fecha debe tener formato YYYY-MM-DD".to_string())
}

/// Convierte una letra acentuada en su equivalente sin acento.
fn sin_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        _ => c,
    }
}

/// Devuelve el nombre visible de una persona con espacios colapsados.
pub fn limpiar_nombre_persona(nombre: &str) -> Result<String, String> {
    let limpio = nombre.split_whitespace().collect::<Vec<_>>().join(" ");
    if limpio.is_empty() {
        return Err("Indicá el nombre de la persona".to_string());
    }
    Ok(limpio)
}

/// Clave única para detectar personas equivalentes: sin mayúsculas, acentos
/// ni diferencias de espacios. «Pepito» sigue siendo distinto de «Pepe».
pub fn normalizar_nombre_persona(nombre: &str) -> String {
    nombre
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .flat_map(char::to_lowercase)
        .map(sin_acento)
        .collect()
}

/// Persona del catálogo de fiados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Persona {
    pub id: i64,
    pub nombre: String,
}

/// Fiado persistido con la suma de sus pagos y el saldo pendiente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fiado {
    pub id: i64,
    pub persona_id: i64,
    pub persona: String,
    pub producto_id: i64,
    pub producto_nombre: String,
    pub cantidad: i64,
    /// Total del fiado en centavos (puede editarse respecto de precio × cantidad).
    pub importe: i64,
    pub fecha: String,
    /// Suma de los pagos registrados.
    pub pagado: i64,
    /// `importe - pagado`.
    pub saldo: i64,
    pub creado_en: String,
}

/// Datos para registrar un fiado nuevo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoFiado {
    pub persona_id: i64,
    pub producto_id: i64,
    pub cantidad: i64,
    pub importe: i64,
    pub fecha: String,
}

/// Medio con el que se pagó un fiado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MedioPagoFiado {
    Efectivo,
    MercadoPago,
}

impl MedioPagoFiado {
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

/// Pago (total o parcial) aplicado a un fiado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagoFiado {
    pub id: i64,
    pub fiado_id: i64,
    pub monto: i64,
    pub fecha: String,
    pub medio: MedioPagoFiado,
    pub creado_en: String,
}

/// Datos para registrar un pago sobre un fiado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoPagoFiado {
    pub fiado_id: i64,
    pub monto: i64,
    pub fecha: String,
    pub medio: MedioPagoFiado,
}

/// Un fiado junto con el detalle de sus pagos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiadoConPagos {
    pub fiado: Fiado,
    pub pagos: Vec<PagoFiado>,
}

/// Grupo de fiados de una misma persona (vista previa del listado).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaFiados {
    pub persona_id: i64,
    pub persona: String,
    /// Suma de los importes de todos sus fiados.
    pub total: i64,
    /// Suma de los pagos registrados.
    pub pagado: i64,
    /// Suma de los saldos pendientes.
    pub saldo: i64,
    /// Cantidad de fiados de la persona.
    pub cantidad: i64,
    pub fiados: Vec<FiadoConPagos>,
}

/// Valida un fiado nuevo antes de persistirlo.
pub fn validar_fiado(nuevo: &NuevoFiado) -> Result<(), String> {
    if nuevo.persona_id <= 0 {
        return Err("Elegí una persona".to_string());
    }
    if nuevo.producto_id <= 0 {
        return Err("Elegí un producto del inventario".to_string());
    }
    if nuevo.cantidad <= 0 {
        return Err("La cantidad del fiado debe ser mayor a cero".to_string());
    }
    if nuevo.importe <= 0 {
        return Err("El importe del fiado debe ser mayor a cero".to_string());
    }
    parsear_fecha(&nuevo.fecha)?;
    Ok(())
}

/// Valida un pago antes de persistirlo.
pub fn validar_pago(pago: &NuevoPagoFiado) -> Result<(), String> {
    if pago.fiado_id <= 0 {
        return Err("El fiado indicado no es válido".to_string());
    }
    if pago.monto <= 0 {
        return Err("El monto del pago debe ser mayor a cero".to_string());
    }
    parsear_fecha(&pago.fecha)?;
    Ok(())
}

/// Agrupa los fiados por persona y calcula los totales de cada grupo.
///
/// El resultado queda ordenado por persona (sin distinguir mayúsculas) y los
/// fiados de cada persona por fecha descendente y luego por id descendente.
pub fn agrupar_por_persona(mut fiados: Vec<FiadoConPagos>) -> Vec<PersonaFiados> {
    for item in &mut fiados {
        item.fiado.pagado = item.pagos.iter().map(|p| p.monto).sum();
        item.fiado.saldo = item.fiado.importe - item.fiado.pagado;
    }
    // Agrupa por identidad de persona (no por texto libre).
    fiados.sort_by(|a, b| {
        a.fiado
            .persona
            .to_lowercase()
            .cmp(&b.fiado.persona.to_lowercase())
            .then_with(|| a.fiado.persona_id.cmp(&b.fiado.persona_id))
            .then_with(|| a.fiado.id.cmp(&b.fiado.id))
    });

    let mut grupos: Vec<PersonaFiados> = Vec::new();
    for item in fiados {
        let misma_persona = grupos
            .last()
            .is_some_and(|grupo| grupo.persona_id == item.fiado.persona_id);
        if !misma_persona {
            grupos.push(PersonaFiados {
                persona_id: item.fiado.persona_id,
                persona: item.fiado.persona.clone(),
                total: 0,
                pagado: 0,
                saldo: 0,
                cantidad: 0,
                fiados: Vec::new(),
            });
        }
        let grupo = grupos.last_mut().expect("grupo recién creado");
        grupo.total += item.fiado.importe;
        grupo.pagado += item.fiado.pagado;
        grupo.saldo += item.fiado.saldo;
        grupo.cantidad += 1;
        grupo.fiados.push(item);
    }

    for grupo in &mut grupos {
        grupo.fiados.sort_by(|a, b| {
            b.fiado
                .fecha
                .cmp(&a.fiado.fecha)
                .then_with(|| b.fiado.id.cmp(&a.fiado.id))
        });
    }
    grupos
}

// ── Tests ────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(
        id: i64,
        persona_id: i64,
        persona: &str,
        fecha: &str,
        importe: i64,
        pagos: &[i64],
    ) -> FiadoConPagos {
        let pagos: Vec<PagoFiado> = pagos
            .iter()
            .enumerate()
            .map(|(i, monto)| PagoFiado {
                id: i as i64 + 1,
                fiado_id: id,
                monto: *monto,
                fecha: fecha.into(),
                medio: MedioPagoFiado::Efectivo,
                creado_en: format!("{fecha}T12:00:00Z"),
            })
            .collect();
        let pagado: i64 = pagos.iter().map(|p| p.monto).sum();
        FiadoConPagos {
            fiado: Fiado {
                id,
                persona_id,
                persona: persona.into(),
                producto_id: 1,
                producto_nombre: "Producto".into(),
                cantidad: 1,
                importe,
                fecha: fecha.into(),
                pagado,
                saldo: importe - pagado,
                creado_en: format!("{fecha}T12:00:00Z"),
            },
            pagos,
        }
    }

    #[test]
    fn agrupa_varios_fiados_de_la_misma_persona() {
        let grupos = agrupar_por_persona(vec![
            fixture(1, 1, "Ana", "2026-11-20", 10_000, &[]),
            fixture(2, 2, "Beto", "2026-11-21", 5_000, &[2_000]),
            fixture(3, 1, "Ana", "2026-11-22", 4_000, &[1_000]),
        ]);

        assert_eq!(grupos.len(), 2);
        // Ordenados por persona sin distinguir mayúsculas.
        assert_eq!(grupos[0].persona_id, 1);
        assert_eq!(grupos[0].persona, "Ana");
        assert_eq!(grupos[0].cantidad, 2);
        assert_eq!(grupos[0].total, 14_000);
        assert_eq!(grupos[0].pagado, 1_000);
        assert_eq!(grupos[0].saldo, 13_000);
        // Fiados de la persona: fecha más reciente primero.
        assert_eq!(
            grupos[0]
                .fiados
                .iter()
                .map(|f| f.fiado.id)
                .collect::<Vec<_>>(),
            vec![3, 1]
        );
        assert_eq!(grupos[1].persona_id, 2);
        assert_eq!(grupos[1].persona, "Beto");
        assert_eq!(grupos[1].saldo, 3_000);
    }

    #[test]
    fn calcula_pagado_y_saldo_de_cada_fiado() {
        let grupos = agrupar_por_persona(vec![fixture(
            1,
            1,
            "Ana",
            "2026-11-20",
            10_000,
            &[2_500, 2_500],
        )]);
        let fiado = &grupos[0].fiados[0].fiado;
        assert_eq!(fiado.pagado, 5_000);
        assert_eq!(fiado.saldo, 5_000);
    }

    #[test]
    fn normaliza_nombres_de_persona_para_evitar_duplicados() {
        assert_eq!(
            limpiar_nombre_persona("  Ana   María  ").unwrap(),
            "Ana María"
        );
        assert_eq!(normalizar_nombre_persona("  Ana   María  "), "ana maria");
        assert_eq!(normalizar_nombre_persona("JOSÉ Pérez"), "jose perez");
        assert_eq!(normalizar_nombre_persona("Jose Perez"), "jose perez");
        assert_eq!(normalizar_nombre_persona("Pepe"), "pepe");
        assert_ne!(
            normalizar_nombre_persona("Pepe"),
            normalizar_nombre_persona("Pepito")
        );
        assert!(limpiar_nombre_persona("   ").is_err());
    }

    #[test]
    fn valida_fiado_completo() {
        let valido = NuevoFiado {
            persona_id: 1,
            producto_id: 1,
            cantidad: 2,
            importe: 3_600,
            fecha: "2026-11-27".into(),
        };
        assert!(validar_fiado(&valido).is_ok());

        assert!(validar_fiado(&NuevoFiado {
            persona_id: 0,
            ..valido.clone()
        })
        .is_err());
        assert!(validar_fiado(&NuevoFiado {
            producto_id: 0,
            ..valido.clone()
        })
        .is_err());
        assert!(validar_fiado(&NuevoFiado {
            cantidad: 0,
            ..valido.clone()
        })
        .is_err());
        assert!(validar_fiado(&NuevoFiado {
            importe: 0,
            ..valido.clone()
        })
        .is_err());
        assert!(validar_fiado(&NuevoFiado {
            fecha: "27/11/2026".into(),
            ..valido
        })
        .is_err());
    }

    #[test]
    fn valida_pago() {
        let valido = NuevoPagoFiado {
            fiado_id: 1,
            monto: 1_000,
            fecha: "2026-11-27".into(),
            medio: MedioPagoFiado::Efectivo,
        };
        assert!(validar_pago(&valido).is_ok());
        assert!(validar_pago(&NuevoPagoFiado {
            fiado_id: 0,
            ..valido.clone()
        })
        .is_err());
        assert!(validar_pago(&NuevoPagoFiado {
            monto: 0,
            ..valido.clone()
        })
        .is_err());
        assert!(validar_pago(&NuevoPagoFiado {
            fecha: "2026-13-01".into(),
            ..valido.clone()
        })
        .is_err());
        assert!(validar_pago(&NuevoPagoFiado {
            medio: MedioPagoFiado::MercadoPago,
            ..valido
        })
        .is_ok());
    }

    #[test]
    fn medio_pago_fiado_ida_y_vuelta() {
        assert_eq!(MedioPagoFiado::Efectivo.como_str(), "efectivo");
        assert_eq!(MedioPagoFiado::MercadoPago.como_str(), "mercado_pago");
        assert_eq!(
            MedioPagoFiado::desde_str("mercado_pago"),
            Some(MedioPagoFiado::MercadoPago)
        );
        assert_eq!(
            MedioPagoFiado::desde_str(" efectivo "),
            Some(MedioPagoFiado::Efectivo)
        );
        assert_eq!(MedioPagoFiado::desde_str("otro"), None);
    }
}
