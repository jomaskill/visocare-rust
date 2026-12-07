use std::io::Cursor;

use app::http::handlers::treatment_plans::pdf;
use app::models::{Patient, ProfessionalCouncil, TreatmentPlan, User};
use app::support::chromium::{self, ChromiumSettings, PrintOptions};
use app::support::storage::PHOTOS;
use image::{ImageFormat, RgbImage};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::civil;
use serde_json::{Value, json};

const SIGNATURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn pdf_url(plan: &TreatmentPlan) -> String {
    format!("/treatment-plans/{}/pdf", plan.id)
}

fn markers() -> Value {
    json!([
        { "id": "p2", "x": 60.0, "y": 40.0, "label": "Preenchimento", "unit": "ml", "quantity": 1.5, "unit_price": 120_000, "total": 180_000, "phase": 2 },
        { "id": "p1", "x": 50.0, "y": 50.0, "label": "Botox", "unit": "unidade", "quantity": 1, "unit_price": 10_000, "total": 10_000, "phase": 1 },
        { "id": "n1", "type": "text", "x": 20.0, "y": 20.0, "text": "Avaliar simetria" },
    ])
}

async fn plan_for(user: &User, background: Option<&str>) -> laravel::Result<TreatmentPlan> {
    let patient = create!(Patient::factory() { user: user, name: "Ana Costa", cpf: "529.982.247-25" }).await?;
    let mut plan = create!(TreatmentPlan::factory() {
        patient: &patient,
        user: user,
        title: "Plano Facial",
        markers: markers(),
        total_price: 190_000,
        background_image_path: background,
    })
    .await?;

    plan.load(TreatmentPlan::patient).await?;

    Ok(plan)
}

async fn professional() -> laravel::Result<User> {
    create!(User::factory() {
        name: "Ana Beatriz Lima",
        title: "Dra.",
        council: ProfessionalCouncil::Cro,
        council_registration: "MG-069427",
        signature_data: SIGNATURE,
    })
    .await
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());

    RgbImage::new(width, height)
        .write_to(&mut bytes, ImageFormat::Png)
        .expect("an encodable image");

    bytes.into_inner()
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) -> laravel::Result<()> {
    let plan = TreatmentPlan::factory().create().await?;

    app.get(pdf_url(&plan)).await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn another_professionals_plan_is_forbidden(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().create().await?;

    app.get(pdf_url(&plan)).acting_as(&user).await.assert_forbidden();
    app.post(pdf_url(&plan))
        .acting_as(&user)
        .form([("markers", "[]")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_draft_that_is_not_json_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let plan = TreatmentPlan::factory().recycle(&user).create().await?;

    app.post(pdf_url(&plan))
        .acting_as(&user)
        .form([("markers", "{not json")])
        .await
        .assert_invalid(&["markers"]);

    Ok(())
}

#[laravel::test]
async fn the_document_lists_the_plan_by_phase_with_the_professional(_app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let plan = plan_for(&user, None).await?;
    let markers = app::support::face_markers::normalize(plan.markers.as_array().unwrap());

    let pages = pdf::pages(&plan, &user, &markers, 190_000).await?;
    let html = pages.body;

    assert!(html.contains("@page :first"), "the shared page geometry");
    assert!(html.contains("Orçamento de Tratamento"));
    assert!(html.contains("Plano Facial"));
    assert!(html.contains("Dra. Ana Beatriz Lima · CRO MG-069427"));
    assert!(html.contains("Ana Costa"));
    assert!(html.contains("CPF: 529.982.247-25"));
    assert!(html.contains("14 dias"));
    assert!(html.contains("Fase 1"));
    assert!(html.contains("Fase 2"));
    assert!(html.find("Fase 1") < html.find("Fase 2"), "phases in order");
    assert!(html.contains("1.5 ml"));
    assert!(html.contains("R$ 1.200,00"));
    assert!(html.contains("R$ 1.800,00"));
    assert!(html.contains("R$ 1.900,00"));
    assert!(html.contains("2 procedimentos · 2 fases"));
    assert!(html.contains(SIGNATURE));
    assert!(!html.contains("Avaliar simetria</td>"), "notes are not priced");
    assert!(!html.contains("footer-inner"), "the footer is its own template");

    Ok(())
}

#[laravel::test]
async fn the_markers_are_drawn_over_the_face_drawing_without_a_photo(_app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let plan = plan_for(&user, None).await?;
    let markers = app::support::face_markers::normalize(plan.markers.as_array().unwrap());

    let html = pdf::pages(&plan, &user, &markers, 190_000).await?.body;

    assert!(html.contains("data:image/webp;base64,"));
    assert!(html.contains("<svg"));
    assert!(html.contains(">Botox</text>"));
    assert!(html.contains(">Avaliar simetria</text>"));
    assert!(html.contains("Plano visual com marcações"));

    Ok(())
}

#[laravel::test]
async fn the_plan_photo_comes_from_the_bucket(_app: Application) -> laravel::Result<()> {
    storage::fake(PHOTOS)?;
    let path = "user_dra-ana/patients/ana-costa/treatment-plans/backgrounds/bg_1.jpg";
    storage::disk(PHOTOS)?.put(path, png(1800, 1200)).await?;
    let user = professional().await?;
    let plan = plan_for(&user, Some(path)).await?;

    let html = pdf::pages(&plan, &user, &[], 0).await?.body;

    assert!(html.contains("data:image/png;base64,"));
    assert!(html.contains("viewBox") || !html.contains("<svg"));
    assert!(!html.contains("data:image/webp;base64,"));

    Ok(())
}

#[laravel::test]
async fn a_missing_or_legacy_photo_falls_back_to_the_face_drawing(_app: Application) -> laravel::Result<()> {
    storage::fake(PHOTOS)?;
    let user = professional().await?;

    for path in [
        "user_x/patients/y/treatment-plans/backgrounds/gone.jpg",
        "treatment-plans/old.jpg",
    ] {
        let plan = plan_for(&user, Some(path)).await?;
        let html = pdf::pages(&plan, &user, &[], 0).await?.body;

        assert!(html.contains("data:image/webp;base64,"), "{path}");
    }

    Ok(())
}

#[laravel::test]
async fn the_footer_names_the_author_and_the_plan_number(app: Application) -> laravel::Result<()> {
    let user = professional().await?;
    let plan = plan_for(&user, None).await?;

    app.travel_to(civil::date(2026, 12, 7).at(14, 30, 0, 0).in_tz("America/Sao_Paulo")?);

    let pages = pdf::pages(&plan, &user, &[], 0).await?;

    assert!(pages.footer.contains("VISO Care"));
    assert!(pages.footer.contains("Gerado por Dra. Ana Beatriz Lima"));
    assert!(pages.footer.contains("CRO MG-069427"));
    assert!(
        pages
            .footer
            .contains(&format!("Orçamento #{}", pdf::display_id(plan.id)))
    );
    assert!(pages.footer.contains("07/12/2026 14:30"), "Brasília time");
    assert!(pages.body.contains("07 de dezembro de 2026"));
    assert!(pages.body.contains("0 procedimentos · 0 fases"));

    Ok(())
}

/// Prints through a real Chromium, so it runs only where one is installed.
/// Set `PDF_RENDERING_OUT` to a directory to keep the PDF for a look.
#[laravel::test]
async fn the_plan_prints_inline_and_the_draft_downloads(app: Application) -> laravel::Result<()> {
    let settings = laravel::config().section::<ChromiumSettings>().clone();
    if chromium::executable(&settings).is_none() {
        eprintln!("skipped: no Chromium or Chrome binary found (set CHROMIUM_PATH to run it)");
        return Ok(());
    }

    let user = professional().await?;
    let plan = plan_for(&user, None).await?;

    let response = app.get(pdf_url(&plan)).acting_as(&user).await;
    response
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "inline; filename=\"orcamento_ana-costa_");
    assert!(response.text().starts_with("%PDF-"));

    let draft =
        json!([{ "id": "d1", "x": 30, "y": 30, "label": "Bioestimulador", "quantity": 2, "unit_price": 50_000 }]);
    let response = app
        .post(pdf_url(&plan))
        .acting_as(&user)
        .form([("markers", draft.to_string().as_str())])
        .await;
    response
        .assert_ok()
        .assert_header_contains("content-disposition", "attachment; filename=\"orcamento_ana-costa_");
    assert!(response.text().starts_with("%PDF-"));

    let stored = TreatmentPlan::find_or_fail(plan.id).await?;
    assert_eq!(stored.markers, markers(), "the draft is not saved");

    let markers = app::support::face_markers::normalize(plan.markers.as_array().unwrap());
    let pages = pdf::pages(&plan, &user, &markers, 190_000).await?;
    let printed = chromium::html_to_pdf(&pages.body, &PrintOptions::document(pages.footer)).await?;
    assert!(contains(&printed, b"/Subtype /Image"), "the plan photo is embedded");
    keep("treatment-plan.pdf", &printed);

    Ok(())
}

fn keep(name: &str, pdf: &[u8]) {
    if let Some(dir) = std::env::var_os("PDF_RENDERING_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), pdf).expect("the PDF is kept");
    }
}

fn contains(pdf: &[u8], needle: &[u8]) -> bool {
    pdf.windows(needle.len()).any(|window| window == needle)
}
