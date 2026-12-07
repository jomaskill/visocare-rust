//! Taking the patient's signature on a procedure's consent term, in the
//! clinic. The PHP app's `SignProcedureAgreement`: the same shape as a
//! patient document, keyed on the procedure, which never holds more than one
//! current term. The professional's guards, the guardian rules and the
//! evidence an in-clinic signature carries come from `patient_agreements`.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::{
    IdentityDocumentType, Patient, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory,
    SignatureEvent, SignerRole, User,
};
use crate::support::patient_agreements::{self, DocumentAlreadySigned, Guardian, SignerLacksCapacity};
use crate::support::pdf::PdfRenderer;
use crate::support::signatures::archiver::{self, Seal, SignedArchive};
use crate::support::signatures::evidence::{self, Signable, SignatureRequest};
use crate::support::signatures::terms_text;
use crate::support::signing_links::Origin;
use crate::support::{face_markers, identity, legal_time};

const PREVIEW_LAYOUT: &str = "agreements.preview-layout";

const SIGNED_LAYOUT: &str = "agreements.layout";

/// The value signature events store in `document_type`.
const DOCUMENT_TYPE: &str = "procedure";

/// The term written for each category. `Other` has none, so it cannot be
/// signed.
pub fn document_view(category: ProcedureCategory) -> Option<&'static str> {
    Some(match category {
        ProcedureCategory::BotulinumToxin => "agreements.procedure.toxina-botulinica",
        ProcedureCategory::BioStimulator => "agreements.procedure.bio-stimulator",
        ProcedureCategory::LipsFilling => "agreements.procedure.lips-filling",
        ProcedureCategory::FacialFilling => "agreements.procedure.facial-filling",
        ProcedureCategory::Skinbooster => "agreements.procedure.skinbooster",
        ProcedureCategory::Microagulhamento => "agreements.procedure.microagulhamento",
        ProcedureCategory::PdoLiso => "agreements.procedure.pdo-liso",
        ProcedureCategory::PdoFarpado => "agreements.procedure.pdo-farpado",
        ProcedureCategory::Peel => "agreements.procedure.peel",
        ProcedureCategory::Laser => "agreements.procedure.laser",
        ProcedureCategory::Melasma => "agreements.procedure.melasma",
        ProcedureCategory::LipoEnzimatica => "agreements.procedure.lipo-enzimatica",
        ProcedureCategory::Other => return None,
    })
}

/// The term in force: superseded versions stay on record but never answer
/// as "the" agreement.
pub async fn current(procedure: &Procedure) -> laravel::Result<Option<ProcedureAgreement>> {
    ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.eq(procedure.id))
        .filter(ProcedureAgreement::superseded_at.is_null())
        .order_by(ProcedureAgreement::version.desc())
        .order_by(ProcedureAgreement::id.desc())
        .first()
        .await
}

/// The evidence of an in-clinic signature on this procedure's term.
pub fn in_clinic_request<'a>(
    procedure: &Procedure,
    patient: &'a Patient,
    professional: &'a User,
    signature_data: String,
    guardian: Option<&Guardian>,
    identity_document_type: Option<IdentityDocumentType>,
    origin: &Origin,
) -> SignatureRequest<'a> {
    // The patient-document request only reads its kind for `document_type`,
    // which a procedure term overwrites with its own.
    let mut request = patient_agreements::in_clinic_request(
        patient,
        professional,
        PatientAgreementType::ImageAuthorization,
        signature_data,
        guardian,
        identity_document_type,
        origin,
    );

    request.document_type = DOCUMENT_TYPE.to_owned();
    request.document_subtype = Some(procedure.category.value().to_owned());

    request
}

/// The term as the clinic reads it before signing: the template the PDF is
/// printed from, on the preview layout, with blank dates and no signature.
pub fn preview(procedure: &Procedure, patient: &Patient, professional: &User) -> laravel::Result<Option<String>> {
    let Some(document) = document_view(procedure.category) else {
        return Ok(None);
    };

    let mut data = document_data(procedure, patient, professional);
    data["agreement_layout"] = json!(PREVIEW_LAYOUT);
    data["blank_dates"] = json!(true);
    data["signature_data"] = Value::Null;

    Ok(Some(view(document, data).render()?.into_string()))
}

/// Signs the term: renders and archives the PDF, then, in one transaction,
/// fills in an unsigned row, writes the first version or supersedes the
/// signed one, and records the evidence.
pub async fn sign(
    procedure: &Procedure,
    request: SignatureRequest<'_>,
    replaces_existing: bool,
) -> laravel::Result<ProcedureAgreement> {
    let Some(document) = document_view(procedure.category) else {
        return Err(laravel::Error::msg("this procedure has no consent term"));
    };
    let signed_at = Timestamp::from_second(laravel::now().timestamp().as_second())?;

    let current = current(procedure).await?;

    if current.as_ref().is_some_and(is_signed) && !replaces_existing {
        return Err(DocumentAlreadySigned("O termo de consentimento do procedimento").into());
    }

    if request.signer_role == SignerRole::Patient
        && request
            .patient
            .is_minor_at(signed_at.in_tz(legal_time::TIMEZONE)?.date())
    {
        return Err(SignerLacksCapacity(request.patient.name.clone()).into());
    }

    let seal = Seal::new().await?;
    let pdf = render(document, procedure, &request, &seal, signed_at).await?;
    let archive = archiver::archive(
        seal,
        &pdf,
        request.owner,
        request.patient,
        &format!("termo_{}", procedure.category.value()),
        signed_at,
    )
    .await?;

    db::transaction(async |_| {
        let (agreement, supersedes) = match current {
            Some(mut previous) if is_signed(&previous) => {
                let agreement = create_version(procedure, &request, &archive, signed_at, previous.version + 1).await?;
                let supersedes = signer_event(&previous).await?;

                update!(previous {
                    superseded_at: Some(signed_at),
                    superseded_by_id: Some(agreement.id),
                })
                .await?;

                (agreement, supersedes)
            }
            Some(mut unsigned) => {
                update!(unsigned {
                    signature_data: Some(request.signature_data_uri.clone()),
                    signed_at: Some(signed_at),
                    storage_disk: Some(archive.disk.to_owned()),
                    storage_path: Some(archive.path.clone()),
                    storage_url: None,
                    document_sha256: Some(archive.sha256.clone()),
                })
                .await?;

                (unsigned, None)
            }
            None => (create_version(procedure, &request, &archive, signed_at, 1).await?, None),
        };

        evidence::record(&request, &archive, &agreement, signed_at, supersedes.as_ref()).await?;

        Ok(agreement)
    })
    .await
}

fn is_signed(agreement: &ProcedureAgreement) -> bool {
    agreement.signed_at.is_some()
}

async fn create_version(
    procedure: &Procedure,
    request: &SignatureRequest<'_>,
    archive: &SignedArchive,
    signed_at: Timestamp,
    version: i32,
) -> laravel::Result<ProcedureAgreement> {
    create!(ProcedureAgreement {
        procedure_id: procedure.id,
        version: version,
        signature_data: Some(request.signature_data_uri.clone()),
        signed_at: Some(signed_at),
        storage_disk: Some(archive.disk.to_owned()),
        storage_path: Some(archive.path.clone()),
        document_sha256: Some(archive.sha256.clone()),
    })
    .await
}

/// The patient's or guardian's event on the version being replaced.
async fn signer_event(agreement: &ProcedureAgreement) -> laravel::Result<Option<SignatureEvent>> {
    SignatureEvent::query()
        .filter(SignatureEvent::signable_type.eq(Signable::PROCEDURE_AGREEMENT))
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .filter(SignatureEvent::signer_role.is_in([SignerRole::Patient, SignerRole::LegalGuardian]))
        .order_by(SignatureEvent::signed_at.desc())
        .order_by(SignatureEvent::id.desc())
        .first()
        .await
}

/// Renders the signed term once; its bytes are what gets hashed and archived.
async fn render(
    document: &str,
    procedure: &Procedure,
    request: &SignatureRequest<'_>,
    seal: &Seal,
    signed_at: Timestamp,
) -> laravel::Result<Vec<u8>> {
    let mut data = document_data(procedure, request.patient, request.owner);
    data["agreement_layout"] = json!(SIGNED_LAYOUT);
    data["blank_dates"] = json!(false);
    data["signature_data"] = json!(request.signature_data_uri);
    data["signed_at"] = json!(legal_time::legal(signed_at)?);

    let mut verification = serde_json::to_value(seal.verification())?;
    if let (Value::Object(verification), Value::Object(audit)) =
        (&mut verification, audit_trail(request, signed_at).await?)
    {
        verification.extend(audit);
    }
    data["verification"] = verification;

    laravel::resolve::<PdfRenderer>().await?.render(document, data).await
}

pub fn document_data(procedure: &Procedure, patient: &Patient, professional: &User) -> Value {
    json!({
        "procedure": {
            "id": procedure.id,
            "category_label": procedure.category.label(),
        },
        "patient": {
            "id": patient.id,
            "name": patient.name,
            "cpf": patient.cpf,
        },
        "generated_by": {
            "name": professional.name,
            "title": professional.title,
            "registration": professional.professional_registration(),
        },
        "face_marking": marking(procedure),
    })
}

/// The audit-trail page the signed PDF prints, as for a patient document.
async fn audit_trail(request: &SignatureRequest<'_>, signed_at: Timestamp) -> laravel::Result<Value> {
    let attested_by = match request.identity_attested_by_user_id {
        Some(id) => User::find(id).await?.map(|user| user.name),
        None => None,
    };

    let represents = request
        .represented_name
        .as_ref()
        .map(|name| match request.guardian_relationship {
            Some(relationship) => format!("{name} (na qualidade de {})", relationship.label()),
            None => name.clone(),
        });

    let terms = match (&request.terms_key, &request.terms_version) {
        (Some(key), Some(version)) => terms_text(key, version),
        _ => None,
    };

    Ok(json!({
        "signers": [{
            "name": request.signer_name,
            "role": request.signer_role.label(),
            "cpf": request.signer_cpf.as_deref().and_then(identity::mask),
            "channel": request.channel.label(),
            "identity": request.identity_outcome.label(),
            "ip": request.ip_address,
            "signed_at": legal_time::legal(signed_at)?,
            "signed_at_iso": legal_time::iso(signed_at),
            "identity_attested_by": attested_by,
            "identity_document": request.identity_document_type.map(IdentityDocumentType::label),
            "represents": represents,
        }],
        "content_sha256": request.signed_content_sha256,
        "terms": terms,
        "terms_version": request.terms_version,
        "signed_at": legal_time::legal(signed_at)?,
        "signed_at_iso": legal_time::iso(signed_at),
    }))
}

/// The drawing the PHP app's `FaceMarkingRenderer` paints from `face-draw.webp`
/// (2816 × 1536), scaled to its 900 px render width.
const MARKING_WIDTH: f64 = 900.0;
const MARKING_HEIGHT: f64 = 491.0;
const REFERENCE_PAD_WIDTH: f64 = 360.0;
const ARROW_HEAD_LENGTH_FACTOR: f64 = 4.0;
const ARROW_HEAD_ANGLE_DEGREES: f64 = 28.0;
const BADGE_COLOR: &str = "#2C2C2C";
const NOTE_PILL_FILL: &str = "#FFF9F4";

static FACE_DRAWING: LazyLock<String> = LazyLock::new(|| {
    format!(
        "data:image/webp;base64,{}",
        STANDARD.encode(include_bytes!("../../public/face-draw.webp"))
    )
});

/// What the term shows under "Marcação do Procedimento", or null when the
/// procedure has none. An old raster drawing, or a marking that is only that
/// raster, is shown as it was stored; anything else is drawn over the face
/// as SVG shapes, in creation order.
pub fn marking(procedure: &Procedure) -> Value {
    let Some(markers) = &procedure.markers else {
        return match procedure.face_drawing_data.as_deref() {
            Some(src) if !src.trim().is_empty() => json!({ "image": src }),
            _ => Value::Null,
        };
    };

    let normalized = face_markers::normalize(markers.as_array().map(Vec::as_slice).unwrap_or_default());

    if let [only] = normalized.as_slice()
        && only["type"] == "image"
    {
        return json!({ "image": only["src"] });
    }

    if normalized.is_empty() {
        return Value::Null;
    }

    let legacy = normalized
        .iter()
        .find(|marker| marker["type"] == "image")
        .map(|marker| marker["src"].clone());

    let mut badge = 0;
    let shapes: Vec<Value> = normalized
        .iter()
        .flat_map(|marker| {
            if marker["type"] == "badge" {
                badge += 1;
            }

            shapes_of(marker, badge)
        })
        .collect();

    json!({
        "width": MARKING_WIDTH as i64,
        "height": MARKING_HEIGHT as i64,
        "background": FACE_DRAWING.as_str(),
        "legacy": legacy,
        "shapes": shapes,
    })
}

fn shapes_of(marker: &Value, badge: usize) -> Vec<Value> {
    let number = |field: &str| marker[field].as_f64().unwrap_or_default();
    let x = |percent: f64| percent / 100.0 * MARKING_WIDTH;
    let y = |percent: f64| percent / 100.0 * MARKING_HEIGHT;
    let color = marker["color"].as_str().unwrap_or(face_markers::DEFAULT_COLOR);
    let thickness = number("width") * MARKING_WIDTH / REFERENCE_PAD_WIDTH;
    let path = |d: String| json!({ "kind": "path", "d": d, "color": color, "thickness": round(thickness) });

    match marker["type"].as_str().unwrap_or_default() {
        "stroke" => {
            let points: Vec<String> = marker["points"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .map(|(index, point)| {
                    let command = if index == 0 { "M" } else { "L" };
                    let px = x(point[0].as_f64().unwrap_or_default());
                    let py = y(point[1].as_f64().unwrap_or_default());

                    format!("{command} {} {}", round(px), round(py))
                })
                .collect();

            vec![path(points.join(" "))]
        }
        "line" => vec![path(format!(
            "M {} {} L {} {}",
            round(x(number("x1"))),
            round(y(number("y1"))),
            round(x(number("x2"))),
            round(y(number("y2")))
        ))],
        "arrow" => {
            let (x1, y1, x2, y2) = (x(number("x1")), y(number("y1")), x(number("x2")), y(number("y2")));
            let angle = (y2 - y1).atan2(x2 - x1);
            let head = ARROW_HEAD_LENGTH_FACTOR * thickness;
            let half = ARROW_HEAD_ANGLE_DEGREES.to_radians();
            let corner = |offset: f64| {
                format!(
                    "{},{}",
                    round(x2 - head * (angle + offset).cos()),
                    round(y2 - head * (angle + offset).sin())
                )
            };

            vec![
                path(format!(
                    "M {} {} L {} {}",
                    round(x1),
                    round(y1),
                    round(x2 - head * angle.cos()),
                    round(y2 - head * angle.sin())
                )),
                json!({
                    "kind": "polygon",
                    "points": format!("{},{} {} {}", round(x2), round(y2), corner(-half), corner(half)),
                    "color": color,
                }),
            ]
        }
        "ellipse" => {
            let (left, top, right, bottom) = (x(number("x1")), y(number("y1")), x(number("x2")), y(number("y2")));

            vec![json!({
                "kind": "ellipse",
                "cx": round((left + right) / 2.0),
                "cy": round((top + bottom) / 2.0),
                "rx": round((right - left) / 2.0),
                "ry": round((bottom - top) / 2.0),
                "color": color,
                "thickness": round(thickness),
            })]
        }
        "text" => {
            let text = marker["text"].as_str().unwrap_or_default();
            let font_size = (MARKING_WIDTH * 0.016).round();
            let max_width = (MARKING_WIDTH * 0.38).round();
            let text_width = (text.chars().count() as f64 * font_size * 0.56).min(max_width);
            let width = text_width + 2.0 * 10.0 + 6.0;
            let height = font_size + 2.0 * 6.0;

            vec![json!({
                "kind": "text",
                "x": round(x(number("x")) - width / 2.0),
                "y": round(y(number("y")) - height / 2.0),
                "width": round(width),
                "height": round(height),
                "text_x": round(x(number("x")) - width / 2.0 + 16.0),
                "text_y": round(y(number("y")) + font_size * 0.35),
                "text_width": round(text_width),
                "font_size": font_size,
                "text": text,
                "color": color,
                "fill": NOTE_PILL_FILL,
                "ink": face_markers::NOTE_TEXT_COLOR,
            })]
        }
        "badge" => {
            let side = 2.0 * (MARKING_WIDTH * 0.0135).round().max(9.0);

            vec![json!({
                "kind": "badge",
                "x": round(x(number("x")) - side / 2.0),
                "y": round(y(number("y")) - side / 2.0),
                "cx": round(x(number("x"))),
                "cy": round(y(number("y")) + side * 0.15),
                "side": side,
                "radius": (side * 0.1875).round(),
                "font_size": (side * 0.42).round(),
                "number": badge,
                "color": BADGE_COLOR,
            })]
        }
        _ => Vec::new(),
    }
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_category_but_other_has_a_term() {
        for category in ProcedureCategory::ALL {
            assert_eq!(document_view(category).is_none(), category == ProcedureCategory::Other);
        }
    }

    #[test]
    fn an_arrow_shaft_stops_short_of_its_head() {
        let shapes = shapes_of(
            &json!({ "type": "arrow", "x1": 0, "y1": 50, "x2": 50, "y2": 50, "color": "#1a1a1a", "width": 2 }),
            0,
        );

        assert_eq!(shapes[0]["d"], json!("M 0 245.5 L 430 245.5"));
        assert_eq!(shapes[1]["kind"], json!("polygon"));
    }
}
