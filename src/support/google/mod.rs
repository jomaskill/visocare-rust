//! The one boundary VisoCare crosses to reach Google: OAuth for signing in,
//! linking an account and granting calendar access, and the Calendar API the
//! agenda sync runs on. Requests go through the framework's HTTP client, so
//! tests fake them with `client::fake()`.
//!
//! Like the PHP app (Socialite's Google driver), no ID token is verified:
//! the identity comes from the userinfo endpoint, called with an access token
//! only the client secret and the matching PKCE verifier could obtain.

pub mod calendar;
pub mod events;
pub mod oauth;

pub use calendar::CalendarError;
pub use oauth::{AuthenticationFailed, Identity, Intent, PendingAuthorization};
