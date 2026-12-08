//! Cloudflare Browser Rendering: the PDF engine for hosts that cannot run
//! Chromium themselves, such as Laravel Cloud's image (`PDF_RENDERER=cloudflare`).
//!
//! The page goes to Cloudflare's `/browser-rendering/pdf` endpoint as HTML and
//! comes back as PDF bytes, printed with the same parameters the local
//! Chromium gets from [`PrintOptions::params`]. It is hardened the same way:
//! the DejaVu fonts are inlined into the page and its footer, JavaScript is
//! off, every request that would leave the page is rejected (every image a
//! document shows is already a `data:` URI) and Cloudflare is told not to
//! cache the result, since the documents carry patient data.

use std::time::Duration;

use laravel::config::Section;
use laravel::http::client::{self, Response};
use serde_json::{Value, json};

use crate::support::chromium::{self, ChromiumSettings, PrintOptions};

const ENDPOINT: &str = "https://api.cloudflare.com/client/v4/accounts/{account_id}/browser-rendering/pdf";

/// Every scheme that reaches the network; `data:` and `about:` still load.
pub const OUTBOUND_REQUESTS: &str = "^(?:https?|wss?|ftp|file):";

/// Request types no document makes, rejected whatever their URL.
pub const REJECTED_RESOURCE_TYPES: [&str; 11] = [
    "script",
    "xhr",
    "fetch",
    "websocket",
    "eventsource",
    "media",
    "manifest",
    "prefetch",
    "ping",
    "texttrack",
    "signedexchange",
];

/// The longest page load Cloudflare accepts in `gotoOptions.timeout`.
const MAX_LOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// The account that prints and a token with the "Browser Rendering - Edit"
/// permission on it. Neither is ever logged.
#[derive(Clone, Section)]
pub struct CloudflareSettings {
    #[env("CLOUDFLARE_ACCOUNT_ID")]
    pub account_id: Option<String>,

    #[env("CLOUDFLARE_API_TOKEN")]
    pub api_token: Option<String>,
}

impl CloudflareSettings {
    /// The variables still to be set before a document can print.
    pub fn missing(&self) -> Vec<&'static str> {
        let blank = |value: &Option<String>| value.as_deref().is_none_or(|value| value.trim().is_empty());

        [
            ("CLOUDFLARE_ACCOUNT_ID", &self.account_id),
            ("CLOUDFLARE_API_TOKEN", &self.api_token),
        ]
        .into_iter()
        .filter(|(_, value)| blank(value))
        .map(|(name, _)| name)
        .collect()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BrowserRenderingError {
    #[error("PDF_RENDERER is cloudflare but {} is not set.", .0.join(" and "))]
    MissingCredentials(Vec<&'static str>),
    #[error("Cloudflare Browser Rendering rate-limited the print (429, retry after {retry_after}): {reason}")]
    RateLimited { retry_after: String, reason: String },
    #[error(
        "Cloudflare Browser Rendering refused the print ({status}); check CLOUDFLARE_ACCOUNT_ID and that \
         CLOUDFLARE_API_TOKEN has the Browser Rendering - Edit permission: {reason}"
    )]
    Unauthorized { status: u16, reason: String },
    #[error("Cloudflare Browser Rendering rejected the print ({status}): {reason}")]
    Rejected { status: u16, reason: String },
    #[error("Cloudflare Browser Rendering failed to print the document ({status}): {reason}")]
    Failed { status: u16, reason: String },
    #[error("Cloudflare Browser Rendering took longer than {0:?} to print the document.")]
    Timeout(Duration),
    #[error("Cloudflare Browser Rendering could not be reached: {0}")]
    Unreachable(String),
    #[error("Cloudflare Browser Rendering answered without a PDF: {0}")]
    NotPdf(String),
}

/// Prints `html` to PDF bytes on Cloudflare, within `PDF_RENDER_TIMEOUT`.
pub async fn html_to_pdf(html: &str, options: &PrintOptions) -> laravel::Result<Vec<u8>> {
    let (settings, timeout) = {
        let config = laravel::config();
        (
            config.section::<CloudflareSettings>().clone(),
            config.section::<ChromiumSettings>().timeout,
        )
    };

    let missing = settings.missing();
    if !missing.is_empty() {
        return Err(BrowserRenderingError::MissingCredentials(missing).into());
    }
    let account_id = settings.account_id.as_deref().unwrap_or_default().trim();
    let token = settings.api_token.as_deref().unwrap_or_default().trim();

    let sent = client::post(ENDPOINT)
        .url_parameters([("account_id", account_id)])
        .query([("cacheTTL", 0)])
        .token(token)
        .timeout(timeout)
        .json(body(html, options, *timeout))
        .await;

    match sent {
        Ok(response) => pdf_from(response),
        Err(error) if error.is_timeout() => Err(BrowserRenderingError::Timeout(*timeout).into()),
        Err(client::Error::Connection(error)) => Err(BrowserRenderingError::Unreachable(error.to_string()).into()),
        Err(error) => Err(error.into()),
    }
}

/// The request body: the page with its fonts, scripts and outbound requests
/// off, printed with the local engine's parameters.
pub fn body(html: &str, options: &PrintOptions, timeout: Duration) -> Value {
    json!({
        "html": chromium::with_fonts(html),
        "setJavaScriptEnabled": false,
        "rejectRequestPattern": [OUTBOUND_REQUESTS],
        "rejectResourceTypes": REJECTED_RESOURCE_TYPES,
        "gotoOptions": {
            "waitUntil": "load",
            "timeout": millis(timeout.min(MAX_LOAD_TIMEOUT)),
        },
        "pdfOptions": pdf_options(&options.params(), timeout),
    })
}

/// Puppeteer's `page.pdf()` options for the `Page.printToPDF` parameters
/// Chromium is given locally. Lengths keep their inches, the unit those
/// parameters are in.
fn pdf_options(params: &Value, timeout: Duration) -> Value {
    let inches = |name: &str| format!("{}in", params[name].as_f64().unwrap_or_default());

    let mut options = json!({
        "width": inches("paperWidth"),
        "height": inches("paperHeight"),
        "margin": {
            "top": inches("marginTop"),
            "right": inches("marginRight"),
            "bottom": inches("marginBottom"),
            "left": inches("marginLeft"),
        },
        "printBackground": params["printBackground"],
        "preferCSSPageSize": params["preferCSSPageSize"],
        "displayHeaderFooter": params["displayHeaderFooter"],
        "timeout": millis(timeout),
    });

    for template in ["headerTemplate", "footerTemplate"] {
        if let Some(html) = params.get(template) {
            options[template] = html.clone();
        }
    }

    options
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

fn pdf_from(response: Response) -> laravel::Result<Vec<u8>> {
    let status = response.status().as_u16();
    let reason = || reason(&response);

    let error = match status {
        200..=299 if response.bytes().starts_with(b"%PDF-") => return Ok(response.bytes().to_vec()),
        200..=299 => BrowserRenderingError::NotPdf(reason()),
        429 => BrowserRenderingError::RateLimited {
            retry_after: response
                .header("retry-after")
                .map_or_else(|| "an unspecified wait".to_owned(), |after| format!("{after}s")),
            reason: reason(),
        },
        401 | 403 => BrowserRenderingError::Unauthorized {
            status,
            reason: reason(),
        },
        400..=499 => BrowserRenderingError::Rejected {
            status,
            reason: reason(),
        },
        _ => BrowserRenderingError::Failed {
            status,
            reason: reason(),
        },
    };

    Err(error.into())
}

/// Cloudflare's own `errors[].message`, or the start of whatever came back.
fn reason(response: &Response) -> String {
    let messages: Vec<String> = response
        .json::<Value>()
        .ok()
        .and_then(|body| body["errors"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|error| {
            let message = error["message"].as_str()?;

            Some(match error["code"].as_i64() {
                Some(code) => format!("{message} (code {code})"),
                None => message.to_owned(),
            })
        })
        .collect();

    if !messages.is_empty() {
        return messages.join("; ");
    }

    let text = response.text();
    let text = text.trim();
    if text.is_empty() {
        return "no details given".to_owned();
    }

    match text.char_indices().nth(200) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> Value {
        body(
            "<html><head></head><body>Oi</body></html>",
            &PrintOptions::document("<div class=\"footer\">VISO Care</div>"),
            Duration::from_secs(20),
        )
    }

    #[test]
    fn the_page_carries_its_fonts_and_nothing_can_leave_it() {
        let body = document();

        assert!(
            body["html"]
                .as_str()
                .unwrap()
                .starts_with("<html><head><style>@font-face{font-family:'DejaVu Sans'")
        );
        assert_eq!(body["setJavaScriptEnabled"], json!(false));
        assert_eq!(body["rejectRequestPattern"], json!([OUTBOUND_REQUESTS]));
        assert!(
            body["rejectResourceTypes"]
                .as_array()
                .unwrap()
                .contains(&json!("script"))
        );
        assert!(
            !body["rejectResourceTypes"]
                .as_array()
                .unwrap()
                .contains(&json!("image"))
        );
        assert!(!body["rejectResourceTypes"].as_array().unwrap().contains(&json!("font")));
    }

    #[test]
    fn pdf_options_mirror_the_local_print_parameters() {
        let options = &document()["pdfOptions"];

        assert_eq!(options["width"], json!(format!("{}in", 210.0 / 25.4)));
        assert_eq!(options["height"], json!(format!("{}in", 297.0 / 25.4)));
        assert_eq!(options["margin"]["top"], json!(format!("{}in", 28.0 / 96.0)));
        assert_eq!(options["margin"]["bottom"], json!(format!("{}in", 80.0 / 96.0)));
        assert_eq!(options["margin"]["left"], json!("0in"));
        assert_eq!(options["printBackground"], json!(true));
        assert_eq!(options["preferCSSPageSize"], json!(true));
        assert_eq!(options["displayHeaderFooter"], json!(true));
        assert_eq!(options["timeout"], json!(20_000));
        assert!(
            options.get("format").is_none(),
            "format would override the exact A4 size"
        );

        let footer = options["footerTemplate"].as_str().unwrap();
        assert!(footer.ends_with("<div class=\"footer\">VISO Care</div>"));
        assert!(footer.contains("font-family:'DejaVu Sans';font-weight:700"));
        assert!(options["headerTemplate"].as_str().unwrap().ends_with("<span></span>"));
    }

    #[test]
    fn without_a_footer_no_templates_are_sent() {
        let options = &body("<p>Oi</p>", &PrintOptions::default(), Duration::from_secs(20))["pdfOptions"];

        assert_eq!(options["displayHeaderFooter"], json!(false));
        assert!(options.get("footerTemplate").is_none());
        assert!(options.get("headerTemplate").is_none());
    }

    #[test]
    fn the_page_load_timeout_stays_within_cloudflares_limit() {
        let body = body("<p>Oi</p>", &PrintOptions::default(), Duration::from_secs(90));

        assert_eq!(body["gotoOptions"]["timeout"], json!(60_000));
        assert_eq!(body["pdfOptions"]["timeout"], json!(90_000));
    }

    #[test]
    fn blank_credentials_are_missing() {
        let settings = CloudflareSettings {
            account_id: Some("abc123".to_owned()),
            api_token: Some("  ".to_owned()),
        };

        assert_eq!(settings.missing(), ["CLOUDFLARE_API_TOKEN"]);
        assert_eq!(
            CloudflareSettings {
                account_id: None,
                api_token: None,
            }
            .missing(),
            ["CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN"]
        );
    }
}
