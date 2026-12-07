use app::models::{
    GuardianRelationship, IdentityChallengeOutcome, Patient, Procedure, ProcedureAgreement, ProcedureCategory,
    ProfessionalCouncil, SignatureEvent, SignerRole, SigningChannel, User,
};
use app::support::pdf::PdfRenderer;
use app::support::signatures::professional_terms;
use app::support::storage::DOCUMENTS;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,YXNzaW5hdHVyYQ==";

/// A real 1x1 PNG.
const LEGACY_RASTER: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

fn page_of(procedure: &Procedure) -> String {
    format!("/procedures/{}/agreement", procedure.id)
}

async fn professional() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Dra. Emily Souza",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
        electronic_terms_accepted_at: laravel::now(),
        electronic_terms_version: professional_terms::CURRENT_VERSION,
    })
    .await
}

async fn procedure_of(user: &User, category: ProcedureCategory) -> laravel::Result<Procedure> {
    let patient = create!(Patient::factory().challengeable() { user: user, name: "Maria Silva" }).await?;

    create!(Procedure::factory() { patient: &patient, category: category }).await
}

fn signed_form<'a>(extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut fields = vec![
        ("signature_data", SIGNATURE),
        ("accepted_electronic_terms", "1"),
        ("identity_attested", "1"),
    ];

    for (field, value) in extra {
        fields.retain(|(existing, _)| existing != field);
        fields.push((field, value));
    }

    fields
}

async fn agreements_of(procedure: &Procedure) -> laravel::Result<Vec<ProcedureAgreement>> {
    ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.eq(procedure.id))
        .order_by(ProcedureAgreement::id)
        .get()
        .await
}

#[laravel::test]
async fn guests_are_sent_to_log_in(app: Application) -> laravel::Result<()> {
    let procedure = Procedure::factory().create().await?;

    app.get(page_of(&procedure)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn the_preview_shows_the_full_term(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::BotulinumToxin).await?;

    app.get(page_of(&procedure))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("procedures/Agreement")
        .equals("procedure.categoryLabel", "Toxina Botulínica")
        .equals("patient.name", "Maria Silva")
        .equals("signedAt", Value::Null)
        .equals("printUrl", format!("/print/procedure/{}", procedure.id))
        .equals("signing.requiresGuardian", false)
        .satisfies("preview", |html: String| {
            html.contains("INTRODUÇÃO:")
                && html.contains("INDICAÇÕES PARA O PRÉ-TRATAMENTO:")
                && html.contains("TERMO DE COMPREENSÃO:")
                && html.contains("Maria Silva")
                && html.contains("portador(a) do CPF nº 529.982.247-25")
                && html.contains(&format!("Procedimento #{}", procedure.id))
                && html.contains("Gerado por Dra. Emily Souza")
                && !html.contains("Marcação do Procedimento")
        });

    Ok(())
}

#[laravel::test]
async fn every_category_with_a_term_renders_it(app: Application) -> laravel::Result<()> {
    let user = professional().await?;

    for category in ProcedureCategory::ALL {
        if category == ProcedureCategory::Other {
            continue;
        }

        let procedure = procedure_of(&user, category).await?;

        app.get(page_of(&procedure))
            .acting_as(&user)
            .await
            .assert_inertia()
            .satisfies("preview", |html: String| html.contains("Maria Silva"));
    }

    Ok(())
}

#[laravel::test]
async fn a_category_without_a_template_says_so(app: Application) -> laravel::Result<()> {
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::Other).await?;

    app.get(page_of(&procedure))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("preview", Value::Null);

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_old_raster_drawing_is_shown_as_it_was_stored(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::Peel,
        face_drawing_data: LEGACY_RASTER,
    })
    .await?;

    app.get(page_of(&procedure))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("preview", |html: String| {
            html.contains("Marcação do Procedimento") && html.contains("<img src=\"data:image/png;base64,")
        });

    Ok(())
}

#[laravel::test]
async fn the_marking_is_drawn_over_the_face(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::LipsFilling,
        markers: json!([
            { "id": "a1", "type": "arrow", "x1": 10, "y1": 20, "x2": 50, "y2": 60, "color": "#4a90d9", "width": 2 },
            { "id": "b1", "type": "badge", "x": 30, "y": 30 },
            { "id": "t1", "type": "text", "x": 60, "y": 40, "text": "<b>2 ml</b>", "color": "#3F3333" },
        ]),
    })
    .await?;

    app.get(page_of(&procedure))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("preview", |html: String| {
            html.contains("Marcação do Procedimento")
                && html.contains("data:image/webp;base64,")
                && html.contains("<polygon")
                && html.contains("stroke=\"#4A90D9\"")
                && html.contains("&lt;b&gt;2 ml&lt;/b&gt;")
                && !html.contains("<b>2 ml</b>")
        });

    Ok(())
}

#[laravel::test]
async fn signing_archives_the_term_and_records_the_evidence(app: Application) -> laravel::Result<()> {
    let documents = storage::fake(DOCUMENTS)?;
    let pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::BotulinumToxin).await?;

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[("identity_document_type", "rg")]))
        .follow_redirects()
        .await
        .assert_inertia()
        .component("procedures/Agreement")
        .flash("toast", "Termo assinado com sucesso!")
        .satisfies("signedAt", |signed_at: String| signed_at.contains(" às "));

    let agreements = agreements_of(&procedure).await?;
    assert_eq!(agreements.len(), 1);
    let agreement = &agreements[0];

    let rendered = pdf.rendered();
    assert_eq!(rendered.len(), 1);
    assert_eq!(rendered[0].view, "agreements.procedure.toxina-botulinica");
    assert_eq!(rendered[0].data["agreement_layout"], json!("agreements.layout"));
    assert_eq!(rendered[0].data["signature_data"], json!(SIGNATURE));
    assert_eq!(rendered[0].data["procedure"]["id"], json!(procedure.id));
    assert_eq!(
        rendered[0].data["verification"]["signers"][0]["name"],
        json!("Maria Silva")
    );

    let path = agreement.storage_path.clone().expect("an archived PDF");
    assert!(path.contains("termo_toxina_botulinica"));
    assert!(documents.exists(&path).await?);
    assert_eq!(agreement.version, 1);
    assert_eq!(agreement.signature_data.as_deref(), Some(SIGNATURE));
    assert_eq!(agreement.storage_disk.as_deref(), Some(DOCUMENTS));
    assert_eq!(agreement.storage_url, None);
    assert!(agreement.document_sha256.is_some());

    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_type.eq(r"App\Models\ProcedureAgreement"))
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.document_type, "procedure");
    assert_eq!(event.document_subtype.as_deref(), Some("toxina_botulinica"));
    assert_eq!(event.signer_role, SignerRole::Patient);
    assert_eq!(event.signing_channel, SigningChannel::InClinic);
    assert_eq!(event.identity_challenge, IdentityChallengeOutcome::AttestedInPerson);
    assert_eq!(event.identity_attested_by_user_id, Some(user.id));
    assert_eq!(Some(event.document_sha256), agreement.document_sha256.clone());

    Ok(())
}

#[laravel::test]
async fn the_signature_needs_the_terms_and_the_identity_check(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::BotulinumToxin).await?;

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[
            ("accepted_electronic_terms", "0"),
            ("identity_attested", "0"),
            ("signature_data", "not-a-data-uri"),
        ]))
        .await
        .assert_invalid_messages(&[
            ("accepted_electronic_terms", "aceitar a assinatura eletrônica"),
            ("identity_attested", "conferiu a identidade"),
            ("signature_data", "Assine no campo acima"),
        ]);

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[("signature_data", "")]))
        .await
        .assert_invalid(&["signature_data"]);

    assert!(agreements_of(&procedure).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_signed_term_is_only_replaced_by_a_new_via(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::BioStimulator).await?;

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect_to(page_of(&procedure));

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid_messages(&[("signature_data", "Este documento já foi assinado")]);

    assert_eq!(agreements_of(&procedure).await?.len(), 1);

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[("replaces_existing", "1")]))
        .await
        .assert_redirect_to(page_of(&procedure));

    let agreements = agreements_of(&procedure).await?;
    let (original, current) = (&agreements[0], &agreements[1]);

    assert_eq!(agreements.len(), 2);
    assert_eq!(current.version, 2);
    assert!(original.superseded_at.is_some());
    assert_eq!(original.superseded_by_id, Some(current.id));

    let replaced = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(original.id))
        .first()
        .await?
        .expect("the first evidence");
    let replacing = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(current.id))
        .first()
        .await?
        .expect("the second evidence");

    assert_eq!(replacing.supersedes_id, Some(replaced.id));

    Ok(())
}

#[laravel::test]
async fn an_unsigned_term_is_filled_in(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::Peel).await?;
    let unsigned = create!(ProcedureAgreement::factory() { procedure: &procedure }).await?;

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_redirect();

    let agreements = agreements_of(&procedure).await?;

    assert_eq!(agreements.len(), 1);
    assert_eq!(agreements[0].id, unsigned.id);
    assert!(agreements[0].signed_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_minor_signs_through_their_guardian(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let _pdf = app.swap(PdfRenderer::fake());
    let user = professional().await?;
    let today = laravel::now().timestamp().in_tz("America/Sao_Paulo")?.date();
    let patient = create!(Patient::factory() {
        user: &user,
        name: "Bia Lima",
        birth_date: civil::date(today.year() - 15, 1, 1),
    })
    .await?;
    let procedure = create!(Procedure::factory() {
        patient: &patient,
        category: ProcedureCategory::Skinbooster,
    })
    .await?;

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid(&["guardian_name", "guardian_cpf", "guardian_relationship"]);

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[
            ("guardian_name", "Carla Lima"),
            ("guardian_cpf", "111.444.777-35"),
            ("guardian_relationship", "mae"),
        ]))
        .await
        .assert_redirect_to(page_of(&procedure));

    let patient = Patient::find_or_fail(patient.id).await?;
    assert_eq!(patient.guardian_relationship, Some(GuardianRelationship::Mae));

    let agreement = agreements_of(&procedure).await?.remove(0);
    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .first()
        .await?
        .expect("the evidence");

    assert_eq!(event.signer_role, SignerRole::LegalGuardian);
    assert_eq!(event.signer_name, "Carla Lima");
    assert_eq!(event.represented_name.as_deref(), Some("Bia Lima"));

    Ok(())
}

/// Chromium at a path where there is none, so every print fails to launch.
fn without_chromium() -> Application {
    app::testing::configure()
        .with_env("CHROMIUM_PATH", "/nonexistent/chromium")
        .create()
}

#[laravel::test(app = without_chromium)]
async fn nothing_is_signed_when_the_pdf_cannot_be_printed(app: Application) -> laravel::Result<()> {
    let _documents = storage::fake(DOCUMENTS)?;
    let user = professional().await?;
    let procedure = procedure_of(&user, ProcedureCategory::Laser).await?;

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_invalid_messages(&[("signature_data", "Não foi possível gerar o PDF")]);

    assert!(agreements_of(&procedure).await?.is_empty());
    assert_eq!(SignatureEvent::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn another_professionals_procedure_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let procedure = Procedure::factory().create().await?;

    app.get(page_of(&procedure)).acting_as(&user).await.assert_forbidden();

    app.post(page_of(&procedure))
        .acting_as(&user)
        .form(signed_form(&[]))
        .await
        .assert_forbidden();

    Ok(())
}
