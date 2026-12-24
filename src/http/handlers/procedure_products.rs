use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil;
use serde::Serialize;

use crate::models::{Patient, Procedure, ProcedureProduct, User, normalized_lot};

/// How many of the professional's latest products the form offers to repeat.
const RECENT_SHOWN: usize = 12;

#[laravel::input]
#[validate(authenticated)]
pub struct ProductUsed {
    #[validate(
        required.message("Informe o produto."),
        max_length(255).message("O produto não deve ter mais de :max caracteres."),
    )]
    pub name: String,
    #[validate(max_length(255).message("O fabricante não deve ter mais de :max caracteres."))]
    pub manufacturer: Option<String>,
    #[validate(
        required.message("Informe o lote."),
        max_length(60).message("O lote não deve ter mais de :max caracteres."),
    )]
    pub lot: String,
    #[validate(invalid = "Informe uma validade válida.")]
    pub expires_on: Option<civil::Date>,
    #[validate(
        required.message("Informe a quantidade."),
        max_length(40).message("A quantidade não deve ter mais de :max caracteres."),
    )]
    pub amount: String,
    #[validate(max_length(255).message("A região não deve ter mais de :max caracteres."))]
    pub region: Option<String>,
}

/// A product as the professional's and the patient's pages list it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductEntry {
    id: i64,
    name: String,
    manufacturer: Option<String>,
    lot: String,
    expires_on: Option<civil::Date>,
    /// `31/12/2027`.
    expiry_label: Option<String>,
    amount: String,
    region: Option<String>,
}

impl From<&ProcedureProduct> for ProductEntry {
    fn from(product: &ProcedureProduct) -> Self {
        Self {
            id: product.id,
            name: product.name.clone(),
            manufacturer: product.manufacturer.clone(),
            lot: product.lot.clone(),
            expires_on: product.expires_on,
            expiry_label: product.expires_on.map(|day| day.strftime("%d/%m/%Y").to_string()),
            amount: product.amount.clone(),
            region: product.region.clone(),
        }
    }
}

/// In the order they were recorded.
pub fn entries(products: &[ProcedureProduct]) -> Vec<ProductEntry> {
    let mut ordered: Vec<_> = products.iter().collect();
    ordered.sort_by_key(|product| product.id);

    ordered.into_iter().map(ProductEntry::from).collect()
}

/// The professional's latest products, each lot once, so the same vial is
/// not typed again for every patient.
pub async fn recent(user: &User) -> laravel::Result<Vec<ProductEntry>> {
    let latest = ProcedureProduct::query()
        .filter(ProcedureProduct::procedure.exists_where(Procedure::patient.exists_where(Patient::user_id.eq(user.id))))
        .order_by(ProcedureProduct::id.desc())
        .limit(100)
        .get()
        .await?;
    let mut distinct: Vec<ProcedureProduct> = Vec::new();

    for product in latest {
        if distinct.len() < RECENT_SHOWN
            && !distinct
                .iter()
                .any(|kept| kept.lot == product.lot && kept.name == product.name)
        {
            distinct.push(product);
        }
    }

    Ok(distinct.iter().map(ProductEntry::from).collect())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    Valid(input): Valid<ProductUsed>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    create!(ProcedureProduct {
        procedure: &procedure,
        lot: normalized_lot(&input.lot),
        name: input.name,
        manufacturer: input.manufacturer,
        expires_on: input.expires_on,
        amount: input.amount,
        region: input.region,
    })
    .await?;

    inertia::flash("toast", "Produto registrado!")?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    mut product: ProcedureProduct,
    Valid(input): Valid<ProductUsed>,
) -> laravel::Result<Redirect> {
    authorize(&user, &patient, &procedure, &product)?;

    update!(product {
        lot: normalized_lot(&input.lot),
        name: input.name,
        manufacturer: input.manufacturer,
        expires_on: input.expires_on,
        amount: input.amount,
        region: input.region,
    })
    .await?;

    inertia::flash("toast", "Produto atualizado.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
    product: ProcedureProduct,
) -> laravel::Result<Redirect> {
    authorize(&user, &patient, &procedure, &product)?;

    product.delete().await?;

    inertia::flash("toast", "Produto removido.")?;

    Ok(Redirect::back())
}

fn authorize(user: &User, patient: &Patient, procedure: &Procedure, product: &ProcedureProduct) -> laravel::Result<()> {
    laravel::abort_unless(
        patient.is_active_for(user) && procedure.patient_id == patient.id && product.procedure_id == procedure.id,
        404,
    )
}
