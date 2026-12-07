use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Patient, PhotoLabel, Procedure, ProcedurePhoto, User};
use crate::support::storage;

#[laravel::input]
#[validate(authenticated)]
pub struct NewPhotos {
    #[validate(
        required.message("Escolha ao menos uma foto."),
        max_items(20).message("O campo :attribute não deve conter mais de :max elementos."),
        image.message("Envie apenas imagens (JPEG, PNG ou WebP)."),
        max_kilobytes(20480).message("Cada foto pode ter no máximo 20 MB."),
    )]
    pub photos: Vec<UploadedFile>,
    pub labels: Option<Vec<PhotoLabel>>,
}

/// Each photo is stored on its own: one that fails is logged and skipped, as
/// the Livewire page did, so the rest of the batch still lands.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    Valid(input): Valid<NewPhotos>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    let saved = store_each(&input.photos, input.labels.as_deref(), &user, &patient, &procedure).await;

    let toast = match saved {
        0 => "Não foi possível salvar as fotos. Tente novamente.".to_string(),
        1 => "1 foto adicionada!".to_string(),
        count => format!("{count} fotos adicionadas!"),
    };

    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}

/// Stores each photo with the label at its position, "Antes" when there is
/// none, and returns how many made it. One that fails is logged and skipped.
pub async fn store_each(
    photos: &[UploadedFile],
    labels: Option<&[PhotoLabel]>,
    user: &User,
    patient: &Patient,
    procedure: &Procedure,
) -> usize {
    let mut saved = 0;

    for (index, photo) in photos.iter().enumerate() {
        let label = labels
            .and_then(|labels| labels.get(index))
            .copied()
            .unwrap_or(PhotoLabel::Before);

        match save(photo, label, user, patient, procedure).await {
            Ok(()) => saved += 1,
            Err(error) => tracing::error!(%error, procedure_id = procedure.id, "could not store a procedure photo"),
        }
    }

    saved
}

async fn save(
    photo: &UploadedFile,
    label: PhotoLabel,
    user: &User,
    patient: &Patient,
    procedure: &Procedure,
) -> laravel::Result<()> {
    let bytes = photo.bytes().await?;
    let stored = storage::upload_photo(&bytes, user, patient, procedure.id, label, laravel::now().timestamp()).await?;

    create!(ProcedurePhoto {
        procedure: procedure,
        storage_path: stored.storage_path,
        storage_url: stored.storage_url,
        label: label,
    })
    .await?;

    Ok(())
}

/// The bucket file goes first; if that fails the row is still removed, as on
/// the Livewire page, so a broken upload never sticks to the procedure.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    photo: ProcedurePhoto,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(
        patient.is_active_for(&user) && procedure.patient_id == patient.id && photo.procedure_id == procedure.id,
        404,
    )?;

    if let Err(error) = storage::delete_photo(&photo.storage_path).await {
        tracing::warn!(%error, photo_id = photo.id, "could not delete a procedure photo from storage");
    }

    photo.delete().await?;

    inertia::flash("toast", "Foto removida.")?;

    Ok(Redirect::back())
}
