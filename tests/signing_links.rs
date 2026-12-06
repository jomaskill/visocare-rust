use app::models::{
    LinkDeliveryChannel, Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement,
    SigningLinkIssuance, User,
};
use app::support::signing_links::{self, Origin};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

/// The key Laravel's own URL signing tests use, so the vector below can be
/// recomputed with `hash_hmac('sha256', $url, $key)` in PHP.
const KEY: &str = "base64:2fl+Ktvkfl+Fuz4Qp/A75G2RTiWVA/ZoKZvp6fiiM10=";

/// `URL::temporarySignedRoute('public.sign', 2000000000, ['type' => 'anamnese', 'modelId' => 7])`
/// as the PHP app mints it.
const PHP_LINK: &str = "http://localhost/assinar/anamnese/7?expires=2000000000\
                        &signature=e92858492ce8b304a430063310a96fda0c04de46196ea2beb92097393d48c552";

fn keyed_app() -> Application {
    app::testing::configure()
        .with_envs([("APP_KEY", KEY), ("APP_URL", "http://localhost")])
        .create()
}

fn relaxed_app() -> Application {
    app::testing::configure()
        .with_env("SIGNATURES_REQUIRE_CHALLENGE_DATA", "false")
        .create()
}

async fn professional_with_patient() -> laravel::Result<(User, Patient)> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory().challengeable() {
        user: &user,
        phone: "(31) 98765-4321",
    })
    .await?;

    Ok((user, patient))
}

fn anamnese_of(patient: &Patient) -> serde_json::Value {
    json!({ "document_type": "anamnese", "model_id": patient.id })
}

async fn issuances() -> laravel::Result<Vec<SigningLinkIssuance>> {
    SigningLinkIssuance::query().get().await
}

fn origin() -> Origin {
    Origin {
        ip_address: "203.0.113.10".to_owned(),
        user_agent: Some("Mozilla/5.0".to_owned()),
    }
}

#[laravel::test(app = keyed_app)]
async fn links_are_signed_as_the_php_app_signs_them() -> laravel::Result<()> {
    let expires_at = Timestamp::from_second(2_000_000_000)?;

    assert_eq!(signing_links::signed_url("anamnese", 7, expires_at)?, PHP_LINK);

    Ok(())
}

#[laravel::test]
async fn the_first_tap_issues_a_link_and_records_where_it_came_from(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, patient) = professional_with_patient().await?;

    let response = app
        .post(format!("/patients/{}/signing-links", patient.id))
        .acting_as(&user)
        .json(anamnese_of(&patient))
        .await;
    response.assert_ok().assert_json_path("notice", serde_json::Value::Null);

    let [issuance] = <[SigningLinkIssuance; 1]>::try_from(issuances().await?).expect("one issuance");
    let url = response.json()["link"]["url"].as_str().expect("a url").to_owned();

    assert_eq!(response.json()["link"]["ulid"], issuance.ulid.to_string());
    assert!(url.contains(&format!("/assinar/anamnese/{}?expires=", patient.id)));
    assert_eq!(issuance.issued_by_user_id, Some(user.id));
    assert_eq!(issuance.patient_id, Some(patient.id));
    assert_eq!(issuance.document_type, "anamnese");
    assert_eq!(issuance.model_id, patient.id);
    assert_eq!(issuance.expires_at, laravel::now().plus(7.days()).timestamp());
    assert_eq!(issuance.link_fingerprint, signing_links::fingerprint(&url));
    assert_eq!(issuance.signed_url()?, url);
    assert!(issuance.ip_address.is_some());

    Ok(())
}

#[laravel::test]
async fn later_taps_reuse_the_live_link(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let tap = async || {
        app.post(format!("/patients/{}/signing-links", patient.id))
            .acting_as(&user)
            .json(anamnese_of(&patient))
            .await
            .json()["link"]["ulid"]
            .clone()
    };

    let first = tap().await;
    app.travel(1.hour());
    let second = tap().await;

    assert_eq!(first, second);
    assert_eq!(issuances().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn another_professionals_patient_gets_no_link(app: Application) -> laravel::Result<()> {
    let (_, patient) = professional_with_patient().await?;
    let stranger = User::factory().create().await?;

    app.post(format!("/patients/{}/signing-links", patient.id))
        .acting_as(&stranger)
        .json(anamnese_of(&patient))
        .await
        .assert_not_found();

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_document_must_belong_to_the_patient(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let other = create!(Patient::factory().challengeable() { user: &user }).await?;
    let procedure = create!(Procedure::factory() { patient: &other }).await?;

    for (document_type, model_id) in [("procedure", procedure.id), ("anamnese", other.id)] {
        app.post(format!("/patients/{}/signing-links", patient.id))
            .acting_as(&user)
            .json(json!({ "document_type": document_type, "model_id": model_id }))
            .await
            .assert_forbidden();
    }

    app.post(format!("/patients/{}/signing-links", patient.id))
        .acting_as(&user)
        .json(json!({ "document_type": "receita", "model_id": patient.id }))
        .await
        .assert_not_found();

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_signed_document_answers_no_link_and_issues_nothing(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::Anamnese,
        signed_at: laravel::now(),
    })
    .await?;
    let procedure = create!(Procedure::factory() { patient: &patient }).await?;
    create!(ProcedureAgreement::factory() {
        procedure: &procedure,
        signed_at: laravel::now(),
    })
    .await?;

    for body in [
        anamnese_of(&patient),
        json!({ "document_type": "procedure", "model_id": procedure.id }),
    ] {
        app.post(format!("/patients/{}/signing-links", patient.id))
            .acting_as(&user)
            .json(body)
            .await
            .assert_ok()
            .assert_exact_json(json!({ "link": null, "notice": null }));
    }

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_clinic_contract_is_shared_only_as_an_unsigned_draft(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let signed = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
        signed_at: laravel::now(),
    })
    .await?;
    let draft = create!(PatientAgreement::factory() {
        patient: &patient,
        kind: PatientAgreementType::ContratoPrestacaoServicos,
    })
    .await?;
    let share = |id: i64| {
        app.post(format!("/patients/{}/signing-links", patient.id))
            .acting_as(&user)
            .json(json!({ "document_type": "contrato-prestacao-servicos", "model_id": id }))
    };

    share(signed.id).await.assert_forbidden();
    share(draft.id)
        .await
        .assert_ok()
        .assert_json_path_where("link.url", |url: String| {
            url.contains(&format!("/assinar/contrato-prestacao-servicos/{}?", draft.id))
        });

    Ok(())
}

#[laravel::test]
async fn a_patient_the_clinic_cannot_challenge_gets_no_link(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/signing-links", patient.id))
        .acting_as(&user)
        .json(anamnese_of(&patient))
        .await
        .assert_forbidden();

    assert!(issuances().await?.is_empty());

    Ok(())
}

#[laravel::test(app = relaxed_app)]
async fn a_clinic_that_relaxed_the_challenge_still_gets_its_link_with_a_warning(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post(format!("/patients/{}/signing-links", patient.id))
        .acting_as(&user)
        .json(anamnese_of(&patient))
        .await
        .assert_ok()
        .assert_json_path("notice", signing_links::INCOMPLETE_CADASTRO_NOTICE)
        .assert_json_path_where("link.ulid", |ulid: String| !ulid.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_tap_sends_the_link_the_page_has_while_it_still_works(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let (issuance, url) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    app.post(format!("/signing-links/{}/refresh", issuance.ulid))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "link": { "ulid": issuance.ulid.to_string(), "url": url }, "notice": null }));

    assert_eq!(issuances().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_tap_after_the_link_ran_out_sends_a_replacement(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let (expired, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    app.travel(8.days());

    let response = app
        .post(format!("/signing-links/{}/refresh", expired.ulid))
        .acting_as(&user)
        .await;
    response.assert_ok();

    let ulid = response.json()["link"]["ulid"]
        .as_str()
        .expect("a replacement")
        .to_owned();
    assert_ne!(ulid, expired.ulid.to_string());
    assert_eq!(issuances().await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn a_tap_reaches_for_another_live_link_before_minting_one(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let expired = create!(SigningLinkIssuance::factory() {
        patient: &patient,
        document_type: "anamnese",
        model_id: patient.id,
        expires_at: laravel::now().minus(1.day()).timestamp(),
    })
    .await?;
    let (alive, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    app.post(format!("/signing-links/{}/refresh", expired.ulid))
        .acting_as(&user)
        .await
        .assert_json_path("link.ulid", alive.ulid.to_string());

    assert_eq!(issuances().await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn revoked_consumed_and_foreign_links_are_never_replaced(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let revoked = create!(SigningLinkIssuance::factory().revoked() {
        patient: &patient,
        document_type: "anamnese",
        model_id: patient.id,
    })
    .await?;
    let consumed = create!(SigningLinkIssuance::factory() {
        patient: &patient,
        document_type: "anamnese",
        model_id: patient.id,
        consumed_at: laravel::now(),
    })
    .await?;
    let foreign = SigningLinkIssuance::factory().create().await?;

    for ulid in [
        revoked.ulid.to_string(),
        consumed.ulid.to_string(),
        foreign.ulid.to_string(),
        "nope".to_owned(),
    ] {
        app.post(format!("/signing-links/{ulid}/refresh"))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_exact_json(json!({ "link": null, "notice": null }));
    }

    assert_eq!(issuances().await?.len(), 3);

    Ok(())
}

#[laravel::test]
async fn a_whatsapp_send_records_the_channel_and_a_masked_number(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let (issuance, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    app.post(format!("/signing-links/{}/deliveries", issuance.ulid))
        .acting_as(&user)
        .json(json!({ "channel": "whatsapp" }))
        .await
        .assert_no_content();

    let issuance = SigningLinkIssuance::find_or_fail(issuance.id).await?;
    assert_eq!(issuance.delivery_channel, Some(LinkDeliveryChannel::WhatsApp));
    assert!(issuance.delivered_at.is_some());
    assert_eq!(issuance.recipient_phone_masked.as_deref(), Some("(31) 9****-4321"));
    assert_eq!(
        issuance.recipient_phone_sha256,
        Some(hex::encode(Sha256::digest("31987654321")))
    );

    app.post(format!("/signing-links/{}/deliveries", issuance.ulid))
        .acting_as(&user)
        .json(json!({ "channel": "copy" }))
        .await
        .assert_no_content();

    let after = SigningLinkIssuance::find_or_fail(issuance.id).await?;
    assert_eq!(after.delivery_channel, Some(LinkDeliveryChannel::WhatsApp));
    assert_eq!(after.delivered_at, issuance.delivered_at);
    assert_eq!(after.recipient_phone_masked, issuance.recipient_phone_masked);

    Ok(())
}

#[laravel::test]
async fn a_copy_is_recorded_without_a_number(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let (issuance, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    app.post(format!("/signing-links/{}/deliveries", issuance.ulid))
        .acting_as(&user)
        .json(json!({ "channel": "copy" }))
        .await
        .assert_no_content();

    let issuance = SigningLinkIssuance::find_or_fail(issuance.id).await?;
    assert_eq!(issuance.delivery_channel, Some(LinkDeliveryChannel::Copy));
    assert_eq!(issuance.recipient_phone_masked, None);

    Ok(())
}

#[laravel::test]
async fn made_up_channels_and_foreign_links_record_nothing(app: Application) -> laravel::Result<()> {
    let (user, patient) = professional_with_patient().await?;
    let (issuance, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;
    let stranger = User::factory().create().await?;

    for channel in ["displayed", "carrier-pigeon"] {
        app.post(format!("/signing-links/{}/deliveries", issuance.ulid))
            .acting_as(&user)
            .json(json!({ "channel": channel }))
            .await
            .assert_no_content();
    }

    app.post(format!("/signing-links/{}/deliveries", issuance.ulid))
        .acting_as(&stranger)
        .json(json!({ "channel": "whatsapp" }))
        .await
        .assert_no_content();

    let issuance = SigningLinkIssuance::find_or_fail(issuance.id).await?;
    assert_eq!(issuance.delivery_channel, None);
    assert_eq!(issuance.delivered_at, None);

    Ok(())
}

#[laravel::test]
async fn two_issues_inside_one_second_are_one_link(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, patient) = professional_with_patient().await?;

    let (first, first_url) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;
    let (second, second_url) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    assert_eq!(first.id, second.id);
    assert_eq!(first_url, second_url);
    assert_eq!(issuances().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_used_link_is_never_revived_by_a_reissue(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let (user, patient) = professional_with_patient().await?;

    let (mut delivered, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;
    signing_links::record_delivery(&mut delivered, LinkDeliveryChannel::Copy, None).await?;
    let (mut revoked, _) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;
    update!(revoked {
        revoked_at: laravel::now().timestamp(),
    })
    .await?;

    let (fresh, url) = signing_links::issue(&user, &patient, "anamnese", patient.id, &origin()).await?;

    assert_ne!(delivered.id, revoked.id);
    assert!(fresh.id != delivered.id && fresh.id != revoked.id);
    assert_eq!(fresh.expires_at, delivered.expires_at.plus(2.seconds()));
    assert_eq!(fresh.link_fingerprint, signing_links::fingerprint(&url));
    assert_eq!(
        SigningLinkIssuance::find_or_fail(delivered.id).await?.delivery_channel,
        Some(LinkDeliveryChannel::Copy)
    );

    Ok(())
}
