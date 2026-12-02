use laravel::prelude::*;
use serde_json::{Value, json};

use crate::support::cep;

/// The address for a CEP, or the message to show under the CEP field. A
/// lookup failure never blocks the form: the professional types it in...
pub async fn show(Params(code): Params<String>) -> Json<Value> {
    let Some(digits) = cep::digits(&code) else {
        return Json(json!({ "address": null, "error": null }));
    };

    match cep::lookup(&digits).await {
        Ok(Some(address)) => Json(json!({ "address": address, "error": null })),
        Ok(None) => Json(json!({
            "address": null,
            "error": "CEP não encontrado. Confira o número ou preencha o endereço manualmente.",
        })),
        Err(_) => Json(json!({
            "address": null,
            "error": "Não foi possível buscar o endereço agora. Preencha manualmente.",
        })),
    }
}
