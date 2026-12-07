use app::support::chromium::{self, ChromiumSettings, PrintOptions};
use laravel::testing::prelude::*;
use serde_json::Value;

/// Prints through a real Chromium, so it runs only where one is installed
/// (CI may have none). It is one test so the browser launches once. Set
/// `PDF_RENDERING_OUT` to a directory to keep the PDFs for a look.
#[laravel::test]
async fn documents_print_through_chromium(_app: Application) -> laravel::Result<()> {
    let settings = laravel::config().section::<ChromiumSettings>().clone();
    let Some(binary) = chromium::executable(&settings) else {
        eprintln!("skipped: no Chromium or Chrome binary found (set CHROMIUM_PATH to run it)");
        return Ok(());
    };
    eprintln!("printing with {}", binary.display());

    let started = std::time::Instant::now();
    let simple = chromium::html_to_pdf(
        "<!DOCTYPE html><html><head><style>@page { size: A4; margin: 0 }</style></head>\
         <body><p style=\"font-family: 'DejaVu Sans'\">Olá, VisoCare</p>\
         <p style=\"page-break-before: always\">Segunda página</p></body></html>",
        &PrintOptions::default(),
    )
    .await?;
    eprintln!("first print, launch included, in {} ms", started.elapsed().as_millis());
    assert!(simple.starts_with(b"%PDF-"));
    assert_eq!(page_count(&simple), 2);
    assert_a4(&simple);
    assert!(contains(&simple, b"DejaVuSans"), "the shipped font is embedded");
    keep("simple.pdf", &simple);

    let scripted = chromium::html_to_pdf(
        "<html><body>Sem scripts\
         <script>document.write('<p style=\"page-break-before: always\">ran</p>')</script></body></html>",
        &PrintOptions::default(),
    )
    .await?;
    assert_eq!(page_count(&scripted), 1, "the page's script ran");

    let data = signed_document();
    let body = view("agreements.layout", data.clone()).render()?.into_string();
    let footer = view("agreements.footer", data).render()?.into_string();
    let started = std::time::Instant::now();
    let signed = chromium::html_to_pdf(&body, &PrintOptions::document(footer)).await?;
    eprintln!(
        "signed layout printed in {} ms, {} bytes",
        started.elapsed().as_millis(),
        signed.len()
    );

    assert!(signed.starts_with(b"%PDF-"));
    assert_eq!(
        page_count(&signed),
        2,
        "the body, then the audit trail on a page of its own"
    );
    assert_a4(&signed);
    assert!(contains(&signed, b"DejaVuSans-Bold"));
    assert!(contains(&signed, b"DejaVuSansMono"));
    keep("signed-layout.pdf", &signed);

    Ok(())
}

#[laravel::test]
fn the_layout_prints_the_signature_evidence(_app: Application) -> laravel::Result<()> {
    let html = view("agreements.layout", signed_document()).render()?.into_string();

    assert!(html.contains("@page :first"));
    assert!(html.contains("Maria da Conceição Araújo"));
    assert!(html.contains("Toxina Botulínica"));
    assert!(html.contains("20/11/2026"));
    assert!(html.contains("20 de novembro de 2026,"));
    assert!(html.contains("data:image/png;base64,iVBORw0KGgo"));
    assert!(html.contains("Trilha de Auditoria"));
    assert!(html.contains("ABCD-2345-EFGH"));
    assert!(html.contains("https://app.visocare.test/verificar/ABCD2345EFGH"));
    assert!(html.contains("123.***.***-09"));
    assert!(html.contains("Conferida"));
    assert!(html.contains("(UTC 2026-11-20T14:32:05Z)"));
    assert!(html.contains("798552d3924a30ba1defcdd9c1619ec2faaabe3b3e345806ca9458033b535b7b"));
    assert!(html.contains("Aceite do meio eletrônico (versão 2026-01)"));
    assert!(!html.contains("CÓPIA REGERADA"));
    assert!(
        !html.contains("footer-inner"),
        "the footer is printed from its own template"
    );

    Ok(())
}

#[laravel::test]
fn a_blank_form_has_no_dates_signature_or_audit_trail(_app: Application) -> laravel::Result<()> {
    let data = json!({
        "patient": { "id": 1, "name": "Maria", "cpf": null },
        "generated_by": { "name": "Ana Lima", "title": "Dra.", "registration": "CRM-SP 12345" },
        "form_data": null,
        "blank_dates": true,
        "signature_data": null,
    });
    let html = view("agreements.layout", data.clone()).render()?.into_string();
    let footer = view("agreements.footer", data).render()?.into_string();

    assert!(html.contains("min-width:70px"));
    assert!(html.contains("Assinatura do paciente ou responsável legal"));
    assert!(!html.contains("Trilha de Auditoria"));
    assert!(footer.contains("Gerado por Dra. Ana Lima"));
    assert!(footer.contains("CRM-SP 12345"));
    assert!(footer.contains("__/__/____"));

    Ok(())
}

#[laravel::test]
fn the_footer_names_the_author_and_the_signing_time(_app: Application) -> laravel::Result<()> {
    let footer = view("agreements.footer", signed_document()).render()?.into_string();

    assert!(footer.contains("VISO Care"));
    assert!(footer.contains("Gerado por Dra. Ana Beatriz Lima"));
    assert!(footer.contains("Procedimento #7"));
    assert!(footer.contains("20/11/2026 11:32"));
    assert!(!footer.contains("11:32:05"));

    Ok(())
}

/// What the signing flow hands the layout (`patient_agreements::render` on
/// the image-authorization branch), with a procedure as consent terms add.
fn signed_document() -> Value {
    json!({
        "patient": { "id": 1, "name": "Maria da Conceição Araújo", "cpf": "12345678909" },
        "generated_by": { "name": "Ana Beatriz Lima", "title": "Dra.", "registration": null },
        "procedure": { "id": 7, "category_label": "Toxina Botulínica", "date": "20/11/2026" },
        "form_data": {},
        "blank_dates": false,
        "signature_data": PIXEL,
        "signed_at": "20/11/2026 11:32:05 (horário de Brasília)",
        "verification": {
            "ulid": "01JD0000000000000000000000",
            "code": "ABCD2345EFGH",
            "formattedCode": "ABCD-2345-EFGH",
            "url": "https://app.visocare.test/verificar/ABCD2345EFGH",
            "templateVersion": "2026.09.20",
            "qr": PIXEL,
            "signers": [{
                "name": "Maria da Conceição Araújo",
                "role": "Paciente",
                "cpf": "123.***.***-09",
                "channel": "Presencial",
                "identity": "Conferida",
                "ip": "203.0.113.7",
                "signed_at": "20/11/2026 11:32:05 (horário de Brasília)",
                "signed_at_iso": "2026-11-20T14:32:05Z",
                "identity_attested_by": "Ana Beatriz Lima",
                "identity_document": "RG",
                "represents": null,
            }],
            "content_sha256": "798552d3924a30ba1defcdd9c1619ec2faaabe3b3e345806ca9458033b535b7b",
            "terms": "Concordo em assinar este documento por meio eletrônico.",
            "terms_version": "2026-01",
            "signed_at": "20/11/2026 11:32:05 (horário de Brasília)",
            "signed_at_iso": "2026-11-20T14:32:05Z",
        },
    })
}

const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

/// Page objects, not the `/Pages` tree that holds them.
fn page_count(pdf: &[u8]) -> usize {
    let needle = b"/Type /Page";

    pdf.windows(needle.len() + 1)
        .filter(|window| window.starts_with(needle) && window[needle.len()] != b's')
        .count()
}

/// A4 is 595.28 × 841.89pt; Chromium rounds the paper to whole device pixels.
fn assert_a4(pdf: &[u8]) {
    let text = String::from_utf8_lossy(pdf);
    let start = text.find("/MediaBox [").expect("a MediaBox") + "/MediaBox [".len();
    let end = start + text[start..].find(']').unwrap();
    let numbers: Vec<f64> = text[start..end]
        .split_whitespace()
        .map(|number| number.parse().unwrap())
        .collect();

    assert!((numbers[2] - 595.28).abs() < 1.5, "width {}", numbers[2]);
    assert!((numbers[3] - 841.89).abs() < 1.5, "height {}", numbers[3]);
}

fn contains(pdf: &[u8], needle: &[u8]) -> bool {
    pdf.windows(needle.len()).any(|window| window == needle)
}

fn keep(name: &str, pdf: &[u8]) {
    if let Some(dir) = std::env::var_os("PDF_RENDERING_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), pdf).expect("the PDF is kept");
    }
}
