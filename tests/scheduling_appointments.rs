use app::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentVisitType, Patient, ProcedureCategory, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

fn booking(patient: &Patient, date: &str, time: &str) -> Vec<(&'static str, String)> {
    vec![
        ("patient_id", patient.id.to_string()),
        ("scheduled_on", date.to_owned()),
        ("starts_at", time.to_owned()),
        ("duration_minutes", "60".to_owned()),
        ("visit_type", "procedimento".to_owned()),
        ("category", String::new()),
    ]
}

fn with(mut form: Vec<(&'static str, String)>, field: &'static str, value: &str) -> Vec<(&'static str, String)> {
    form.retain(|(name, _)| *name != field);
    form.push((field, value.to_owned()));
    form
}

async fn only_appointment_of(patient: &Patient) -> laravel::Result<Appointment> {
    let mut booked = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .get()
        .await?;

    assert_eq!(booked.len(), 1);

    Ok(booked.remove(0))
}

#[laravel::test]
async fn a_visit_is_booked_for_the_brasilia_wall_clock(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    app.post("/appointments")
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form(with(
            booking(&patient, "2026-09-21", "14:30"),
            "category",
            "toxina_botulinica",
        ))
        .await
        .assert_redirect_back_without_errors();

    let appointment = only_appointment_of(&patient).await?;

    assert_eq!(appointment.user_id, user.id);
    assert_eq!(appointment.scheduled_on, civil::date(2026, 9, 21));
    assert_eq!(appointment.starts_at, Some("2026-09-21T17:30:00Z".parse()?));
    assert_eq!(appointment.local_time()?.as_deref(), Some("14:30"));
    assert_eq!(appointment.duration_minutes, 60);
    assert_eq!(appointment.visit_type, AppointmentVisitType::Procedimento);
    assert_eq!(appointment.category, Some(ProcedureCategory::BotulinumToxin));
    assert_eq!(appointment.origin, AppointmentOrigin::Scheduled);
    assert!(appointment.google_sync_pending_at.is_some());

    Ok(())
}

#[laravel::test]
async fn an_untimed_visit_keeps_only_the_day(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;

    let form = with(booking(&patient, "2026-09-21", "9h"), "without_time", "true");

    app.post("/appointments")
        .acting_as(&user)
        .form(with(form, "visit_type", "avaliacao"))
        .await
        .assert_redirect()
        .assert_valid(&["starts_at"]);

    let appointment = only_appointment_of(&patient).await?;

    assert!(appointment.is_untimed());
    assert_eq!(appointment.scheduled_on, civil::date(2026, 9, 21));
    assert_eq!(appointment.visit_type, AppointmentVisitType::Avaliacao);

    Ok(())
}

#[laravel::test]
async fn the_dialog_explains_each_mistake_in_portuguese(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let valid = || booking(&patient, "2026-09-21", "14:00");

    let cases = [
        ("scheduled_on", "", "Informe a data."),
        ("scheduled_on", "21/09/2026", "Informe uma data válida."),
        ("starts_at", "", "Informe o horário ou marque Sem horário."),
        ("starts_at", "9h", "Informe um horário válido."),
        ("duration_minutes", "", "Informe a duração em minutos."),
        ("duration_minutes", "4", "A duração deve ser de pelo menos 5 minutos."),
        (
            "duration_minutes",
            "721",
            "A duração deve ser de no máximo 720 minutos.",
        ),
        (
            "duration_minutes",
            "1.5",
            "A duração deve ser um número inteiro de minutos.",
        ),
        ("visit_type", "", "Escolha o tipo de visita."),
        ("visit_type", "outro", "Escolha um tipo de visita da lista."),
        ("category", "invalida", "Escolha uma categoria da lista."),
    ];

    for (field, value, message) in cases {
        app.post("/appointments")
            .acting_as(&user)
            .form(with(valid(), field, value))
            .await
            .assert_invalid_messages(&[(field, message)]);
    }

    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_the_professionals_active_patients_can_be_booked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let someone_elses = Patient::factory().create().await?;
    let archived = create!(Patient::factory().archived() { user: &user }).await?;

    app.post("/appointments")
        .acting_as(&user)
        .form(with(booking(&patient, "2026-09-21", "14:00"), "patient_id", ""))
        .await
        .assert_invalid_messages(&[("patient_id", "Selecione um paciente.")]);

    for other in [&someone_elses, &archived] {
        app.post("/appointments")
            .acting_as(&user)
            .form(booking(other, "2026-09-21", "14:00"))
            .await
            .assert_invalid_messages(&[("patient_id", "Selecione um paciente da lista.")]);
    }

    assert_eq!(Appointment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_book(app: Application) -> laravel::Result<()> {
    let patient = Patient::factory().create().await?;

    app.post("/appointments")
        .form(booking(&patient, "2026-09-21", "14:00"))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn an_overlapping_visit_still_saves_and_says_which_one_clashes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let beatriz = create!(Patient::factory() { user: &user, name: "Beatriz Nunes" }).await?;
    let other = create!(Patient::factory() { user: &user, name: "Outro Paciente" }).await?;
    Appointment::factory()
        .recycle(&user)
        .for_(Appointment::patient, &beatriz)
        .on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0)))
        .create()
        .await?;

    app.post("/appointments")
        .acting_as(&user)
        .from(&format!("/patients/{}", other.id))
        .form(booking(&other, "2026-09-21", "14:30"))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash(
            "toast",
            "Agendamento salvo. Este horário já tem outro agendamento (Beatriz Nunes, 14:00).",
        );

    assert_eq!(Appointment::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn the_conflict_check_warns_before_saving(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let beatriz = create!(Patient::factory() { user: &user, name: "Beatriz Nunes" }).await?;
    let existing = Appointment::factory()
        .recycle(&user)
        .for_(Appointment::patient, &beatriz)
        .on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0)))
        .create()
        .await?;
    Appointment::factory()
        .recycle(&user)
        .on(civil::date(2026, 9, 21), Some(civil::time(16, 0, 0, 0)))
        .cancelled()
        .create()
        .await?;
    Appointment::factory()
        .on(civil::date(2026, 9, 21), Some(civil::time(18, 0, 0, 0)))
        .create()
        .await?;

    let check = |time: &str, duration: &str| {
        format!("/appointments/conflict?scheduled_on=2026-09-21&starts_at={time}&duration_minutes={duration}")
    };

    app.get(check("14:30", "60"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path(
            "warning",
            "Este horário já tem outro agendamento (Beatriz Nunes, 14:00). Deseja continuar mesmo assim?",
        );

    // Touching edges, a cancelled visit and another professional's visit leave the slot free.
    for (time, duration) in [("15:00", "60"), ("13:00", "60"), ("16:00", "60"), ("18:00", "60")] {
        app.get(check(time, duration))
            .acting_as(&user)
            .await
            .assert_json(json!({ "warning": null }));
    }

    app.get(format!("{}&appointment={}", check("14:30", "60"), existing.id))
        .acting_as(&user)
        .await
        .assert_json(json!({ "warning": null }));

    Ok(())
}

#[laravel::test]
async fn editing_a_visit_moves_it_and_remembers_where_it_was(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let original_start = Appointment::local_start(civil::date(2026, 9, 21), civil::time(14, 0, 0, 0))?;
    let appointment = Appointment::factory()
        .recycle(&user)
        .for_(Appointment::patient, &patient)
        .on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0)))
        .create()
        .await?;
    let someone_else = create!(Patient::factory() { user: &user }).await?;

    let form = with(booking(&someone_else, "2026-09-22", "09:15"), "duration_minutes", "30");

    app.put(format!("/appointments/{}", appointment.id))
        .acting_as(&user)
        .form(with(form, "visit_type", "retorno"))
        .await
        .assert_redirect()
        .assert_valid(&["patient_id"]);

    let edited = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(edited.patient_id, patient.id, "an edit never changes the patient");
    assert_eq!(edited.scheduled_on, civil::date(2026, 9, 22));
    assert_eq!(edited.local_time()?.as_deref(), Some("09:15"));
    assert_eq!(edited.duration_minutes, 30);
    assert_eq!(edited.visit_type, AppointmentVisitType::Retorno);
    assert_eq!(edited.previous_scheduled_on, Some(civil::date(2026, 9, 21)));
    assert_eq!(edited.previous_starts_at, Some(original_start));
    assert!(edited.rescheduled_at.is_some());

    Ok(())
}

#[laravel::test]
async fn editing_only_the_details_is_not_a_reschedule(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let appointment = Appointment::factory()
        .recycle(&user)
        .for_(Appointment::patient, &patient)
        .on(civil::date(2026, 9, 21), Some(civil::time(14, 0, 0, 0)))
        .create()
        .await?;

    app.put(format!("/appointments/{}", appointment.id))
        .acting_as(&user)
        .from(&format!("/patients/{}", patient.id))
        .form(with(booking(&patient, "2026-09-21", "14:00"), "category", "peel"))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast", "Agendamento salvo.");

    let edited = Appointment::find_or_fail(appointment.id).await?;

    assert_eq!(edited.category, Some(ProcedureCategory::Peel));
    assert_eq!(edited.rescheduled_at, None);
    assert_eq!(edited.previous_scheduled_on, None);

    Ok(())
}

#[laravel::test]
async fn a_closed_visit_cannot_be_rescheduled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let patient = create!(Patient::factory() { user: &user }).await?;
    let missed = create!(Appointment::factory().recycle(&user).for_(Appointment::patient, &patient) {
        outcome: AppointmentOutcome::Faltou,
    })
    .await?;

    app.put(format!("/appointments/{}", missed.id))
        .acting_as(&user)
        .form(booking(&patient, "2026-09-30", "10:00"))
        .await
        .assert_invalid_messages(&[(
            "appointment",
            "Este atendimento já foi encerrado. Crie um novo agendamento.",
        )]);

    assert_eq!(
        Appointment::find_or_fail(missed.id).await?.scheduled_on,
        missed.scheduled_on
    );

    Ok(())
}

#[laravel::test]
async fn another_professionals_visit_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let theirs = Appointment::factory().create().await?;
    let their_patient = Patient::find_or_fail(theirs.patient_id).await?;

    app.put(format!("/appointments/{}", theirs.id))
        .acting_as(&user)
        .form(booking(&their_patient, "2026-09-30", "10:00"))
        .await
        .assert_not_found();

    assert_eq!(
        Appointment::find_or_fail(theirs.id).await?.scheduled_on,
        theirs.scheduled_on
    );

    Ok(())
}

#[laravel::test]
async fn the_patient_picker_searches_only_active_patients_by_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let beatriz = create!(Patient::factory() { user: &user, name: "Beatriz Nunes" }).await?;
    let ana = create!(Patient::factory() { user: &user, name: "Ana Beatriz" }).await?;
    create!(Patient::factory() { user: &user, name: "Carla Dias" }).await?;
    create!(Patient::factory().archived() { user: &user, name: "Beatriz Arquivada" }).await?;
    create!(Patient::factory() { name: "Beatriz de Outra Profissional" }).await?;

    app.get("/scheduling/patients?busca=Beatriz")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_exact_json(json!([
            { "id": ana.id, "name": "Ana Beatriz" },
            { "id": beatriz.id, "name": "Beatriz Nunes" },
        ]));

    app.get("/scheduling/patients")
        .acting_as(&user)
        .await
        .assert_json_count(3);

    Ok(())
}
