use crate::domain::pago::{desde_api, MpPagoApi, PagoMp};
use crate::errors::{AppError, AppResult};
use crate::ports::mp_cliente::MpCliente;
use reqwest::StatusCode;
use serde::Deserialize;
use std::future::Future;
use std::time::Duration;

const BASE_URL: &str = "https://api.mercadopago.com/v1/payments/search";

#[derive(Deserialize)]
struct Paginacion {
    total: usize,
}

#[derive(Deserialize)]
struct Busqueda {
    #[serde(default)]
    results: Vec<MpPagoApi>,
    paging: Option<Paginacion>,
}

pub struct MpApiCliente {
    client: reqwest::Client,
}

impl MpApiCliente {
    pub fn nuevo() -> AppResult<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self { client })
    }

    pub fn con_cliente(client: reqwest::Client) -> Self {
        Self { client }
    }
}

async fn responder(respuesta: reqwest::Response) -> AppResult<reqwest::Response> {
    let estado = respuesta.status();
    if estado == StatusCode::UNAUTHORIZED {
        return Err(AppError::MpTokenInvalido);
    }
    if !estado.is_success() {
        return Err(AppError::negocio(format!(
            "Mercado Pago respondió {estado}"
        )));
    }
    Ok(respuesta)
}

impl MpCliente for MpApiCliente {
    fn validar_token(&self, access_token: &str) -> impl Future<Output = AppResult<()>> + Send {
        let client = self.client.clone();
        let token = access_token.to_owned();
        async move {
            let respuesta = responder(
                client
                    .get(BASE_URL)
                    .bearer_auth(&token)
                    .query(&[("limit", "1")])
                    .send()
                    .await?,
            )
            .await?;
            respuesta.json::<serde_json::Value>().await?;
            Ok(())
        }
    }

    fn buscar_pagos(
        &self,
        access_token: &str,
        desde: &str,
        hasta: &str,
    ) -> impl Future<Output = AppResult<Vec<PagoMp>>> + Send {
        let client = self.client.clone();
        let token = access_token.to_owned();
        let desde = desde.to_owned();
        let hasta = hasta.to_owned();
        async move {
            const LIMITE: usize = 50;
            let mut offset = 0usize;
            let mut pagos = Vec::new();
            loop {
                let offset_txt = offset.to_string();
                let limite_txt = LIMITE.to_string();
                let respuesta = responder(
                    client
                        .get(BASE_URL)
                        .bearer_auth(&token)
                        .query(&[
                            ("range", "date"),
                            ("from", desde.as_str()),
                            ("to", hasta.as_str()),
                            ("limit", limite_txt.as_str()),
                            ("offset", offset_txt.as_str()),
                        ])
                        .send()
                        .await?,
                )
                .await?;
                let busqueda: Busqueda = respuesta.json().await?;
                let cantidad = busqueda.results.len();
                let total = busqueda.paging.map(|p| p.total).unwrap_or(cantidad);
                pagos.extend(busqueda.results.into_iter().filter_map(desde_api));
                if cantidad < LIMITE || offset + cantidad >= total {
                    break;
                }
                offset += LIMITE;
            }
            Ok(pagos)
        }
    }
}
