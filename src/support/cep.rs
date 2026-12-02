//! Brazilian postal code (CEP) lookups against ViaCEP, used to fill in the
//! street, district, city and state once the professional types a CEP.

use laravel::http::client;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Serialize)]
pub struct Address {
    pub logradouro: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
}

#[derive(Deserialize)]
struct ViaCep {
    #[serde(default)]
    erro: serde_json::Value,
    #[serde(default)]
    logradouro: String,
    #[serde(default)]
    bairro: String,
    #[serde(default)]
    localidade: String,
    #[serde(default)]
    uf: String,
}

pub fn digits(cep: &str) -> Option<String> {
    let digits: String = cep.chars().filter(char::is_ascii_digit).collect();

    (digits.len() == 8).then_some(digits)
}

/// `None` for a well-formed CEP that ViaCEP doesn't know, which it reports as
/// a `200` with `{"erro": true}`. Transport and server failures are errors...
pub async fn lookup(digits: &str) -> laravel::Result<Option<Address>> {
    let response = client::get(format!("https://viacep.com.br/ws/{digits}/json/"))
        .timeout(5.seconds())
        .await?;

    if !response.successful() {
        return Err(laravel::Error::msg(format!("ViaCEP answered {}", response.status())));
    }

    let body: ViaCep = response.json()?;

    if !body.erro.is_null() && body.erro != false {
        return Ok(None);
    }

    Ok(Some(Address {
        logradouro: body.logradouro,
        bairro: body.bairro,
        cidade: body.localidade,
        uf: body.uf,
    }))
}
