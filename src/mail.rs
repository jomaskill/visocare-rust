use laravel::mail::Mailable;

use crate::models::User;

#[derive(Mailable)]
#[mail(subject = "Redefinição de senha")]
pub struct ResetYourPassword {
    pub name: String,
    pub url: String,
    pub minutes: u32,
}

impl ResetYourPassword {
    pub fn new(user: &User, url: String) -> Self {
        Self {
            name: user.name.clone(),
            url,
            minutes: 60,
        }
    }
}

#[derive(Mailable)]
#[mail(subject = "Verifique seu endereço de e-mail")]
pub struct VerifyYourEmail {
    pub name: String,
    pub url: String,
    pub minutes: u32,
}

impl VerifyYourEmail {
    pub fn new(user: &User, url: String) -> Self {
        Self {
            name: user.name.clone(),
            url,
            minutes: 60,
        }
    }
}
