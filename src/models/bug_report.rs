use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// A problem a professional reported from inside the app, with an optional
/// screenshot archived in the private bucket.
#[model]
pub struct BugReport {
    pub id: i64,
    pub user_id: i64,
    pub description: String,
    pub attachment_disk: Option<String>,
    pub attachment_path: Option<String>,
    pub attachment_byte_size: Option<i64>,
    pub page_path: Option<String>,
    /// The PHP app's route name. This app has no route names, so its reports
    /// leave it empty.
    pub route_name: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(BugReport)]
pub struct BugReportFactory;

impl BugReportFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<BugReport> {
        create!(BugReport {
            user: User::factory(),
            description: fake.sentence(),
        })
    }
}
