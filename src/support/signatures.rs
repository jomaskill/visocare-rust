//! The wording by which a signer admits the electronic means as valid.
//!
//! MP 2.200-2/2001 art. 10, § 2 is what makes a non-ICP-Brasil signature
//! binding between private parties, and it hinges on that acceptance. Every
//! acceptance stores the verbatim text's hash and its version, so the record
//! never depends on this module still returning the same words years later...

pub mod archiver;
pub mod content_hash;
pub mod evidence;
pub mod integrity;
pub mod qr_code;
pub mod verification_code;

use sha2::{Digest, Sha256};

/// Stamped onto every signature event. Bump it whenever the legal text of any
/// agreement PDF changes, so an old event still says which wording it signed.
/// It also tells the PHP app's dompdf prints (`2026.09.20`) from the ones
/// Chromium prints here; both are verified against their archived bytes,
/// never against a reprint.
pub const TEMPLATE_VERSION: &str = "2026.12.07";

/// The professional's standing acceptance, held once on their account rather
/// than ticked per document.
pub mod professional_terms {
    pub const KEY: &str = "aceite_meio_eletronico_profissional";

    pub const CURRENT_VERSION: &str = "2026-09-15";

    pub const CURRENT_TEXT: &str = "Declaro, para os fins do art. 10, § 2º, da Medida Provisória nº 2.200-2/2001, que admito como válida e juridicamente eficaz a assinatura eletrônica aposta nos documentos que emito nesta plataforma, reconhecendo o meio eletrônico como forma legítima de manifestação da minha vontade. Declaro que a imagem de assinatura cadastrada é pessoal e de meu uso exclusivo e que as credenciais de acesso à minha conta não são compartilhadas. Comprometo-me a conferir presencialmente a identidade dos signatários mediante documento oficial com foto quando a assinatura ocorrer na clínica, e assumo a responsabilidade pela guarda dos documentos assinados pelos prazos legais aplicáveis.";

    pub const VERSIONS: &[(&str, &str)] = &[(CURRENT_VERSION, CURRENT_TEXT)];
}

/// The signer's acceptance, ticked on each document they sign.
pub mod electronic_means_terms {
    pub const KEY: &str = "aceite_meio_eletronico";

    pub const CURRENT_VERSION: &str = "2026-09-15";

    pub const CURRENT_TEXT: &str = "Declaro, para os fins do art. 10, § 2º, da Medida Provisória nº 2.200-2/2001, que admito como válida e juridicamente eficaz a assinatura eletrônica aposta neste documento, reconhecendo o meio eletrônico como forma legítima de manifestação da minha vontade, com as características da assinatura eletrônica avançada descrita no art. 4º, II, da Lei nº 14.063/2020. Declaro que li e compreendi integralmente o conteúdo do documento antes de assiná-lo e que tive oportunidade de esclarecer minhas dúvidas. Confirmo que os dados de identificação apresentados são verdadeiros e de meu uso exclusivo, que o dispositivo e o link utilizados estão sob o meu controle e não foram compartilhados com terceiros, e que sou civilmente capaz ou, quando assino como responsável legal, que detenho poderes para representar o(a) paciente identificado(a). Estou ciente de que, para comprovar a autoria e a integridade desta assinatura, são registrados o meu nome, CPF, data de nascimento, endereço IP, a identificação do dispositivo utilizado, a data e a hora e a imagem da assinatura, com fundamento no art. 7º, II e V, e no art. 11, II, \"f\", da Lei nº 13.709/2018.";

    pub const VERSIONS: &[(&str, &str)] = &[
        (
            "2026-08-01",
            "Declaro, para os fins do art. 10, § 2º, da Medida Provisória nº 2.200-2/2001 e da Lei nº 14.063/2020, que admito como válida e juridicamente eficaz a assinatura eletrônica aposta neste documento, reconhecendo o meio eletrônico como forma legítima de manifestação da minha vontade, e confirmo que os dados de identificação apresentados são verdadeiros e de meu uso exclusivo.",
        ),
        (CURRENT_VERSION, CURRENT_TEXT),
    ];
}

/// The verbatim wording of one version of the terms under `key`, so a version
/// a client submits can be checked against the ones actually on offer.
pub fn terms_text(key: &str, version: &str) -> Option<&'static str> {
    let versions = match key {
        electronic_means_terms::KEY => electronic_means_terms::VERSIONS,
        professional_terms::KEY => professional_terms::VERSIONS,
        _ => return None,
    };

    versions
        .iter()
        .find(|(candidate, _)| *candidate == version)
        .map(|(_, text)| *text)
}

pub fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The hashes the PHP app computed over config/signatures.php, which are
    // what production rows hold in `accepted_terms_hash`.

    #[test]
    fn the_wording_hashes_as_it_did_in_the_php_app() {
        assert_eq!(
            hash(terms_text(electronic_means_terms::KEY, "2026-08-01").expect("a version")),
            "3f9bb9757bee4d775728de3ece999daca981cdbb4cc2b863d3a418d723425996"
        );
        assert_eq!(
            hash(electronic_means_terms::CURRENT_TEXT),
            "59e6ce7fe828cac85d9495369899e8c5a0114bd8459e3bddc0b02f709ef1f1b7"
        );
        assert_eq!(
            hash(professional_terms::CURRENT_TEXT),
            "7a0154f1ac1db78a4d2a8a0ce8e3d1e6e12e8e876c32fbd44118c703d7bc0226"
        );
    }

    #[test]
    fn unknown_keys_and_versions_have_no_text() {
        assert!(terms_text("outro", "2026-09-15").is_none());
        assert!(terms_text(professional_terms::KEY, "2026-08-01").is_none());
        assert_eq!(
            terms_text(professional_terms::KEY, professional_terms::CURRENT_VERSION),
            Some(professional_terms::CURRENT_TEXT)
        );
    }
}
