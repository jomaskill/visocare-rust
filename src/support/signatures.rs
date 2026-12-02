//! The wording by which a signer admits the electronic means as valid.
//!
//! MP 2.200-2/2001 art. 10, § 2 is what makes a non-ICP-Brasil signature
//! binding between private parties, and it hinges on that acceptance. Every
//! acceptance stores the verbatim text's hash and its version, so the record
//! never depends on this module still returning the same words years later...

use sha2::{Digest, Sha256};

/// The professional's standing acceptance, held once on their account rather
/// than ticked per document.
pub mod professional_terms {
    pub const CURRENT_VERSION: &str = "2026-09-15";

    pub const CURRENT_TEXT: &str = "Declaro, para os fins do art. 10, § 2º, da Medida Provisória nº 2.200-2/2001, que admito como válida e juridicamente eficaz a assinatura eletrônica aposta nos documentos que emito nesta plataforma, reconhecendo o meio eletrônico como forma legítima de manifestação da minha vontade. Declaro que a imagem de assinatura cadastrada é pessoal e de meu uso exclusivo e que as credenciais de acesso à minha conta não são compartilhadas. Comprometo-me a conferir presencialmente a identidade dos signatários mediante documento oficial com foto quando a assinatura ocorrer na clínica, e assumo a responsabilidade pela guarda dos documentos assinados pelos prazos legais aplicáveis.";
}

pub fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text))
}
