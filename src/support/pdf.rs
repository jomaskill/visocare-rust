//! Where a document view becomes PDF bytes.
//!
//! The renderer itself is foundation F4 (headless Chromium, see
//! `docs/spikes/F4-pdf-rendering.md`), which is not built yet. Until it is,
//! rendering refuses: a signature must never be archived over anything but the
//! PDF the signer is shown, so signing stops before any row or object is
//! written. Tests swap in [`PdfRenderer::fake`], which hands back stub bytes
//! and keeps what it was asked to render.

use std::sync::Mutex;

use laravel::container::singleton;
use serde_json::Value;

pub struct PdfRenderer {
    fake: Option<Mutex<Vec<RenderedDocument>>>,
}

/// A render the fake was asked for: the document view and its data.
#[derive(Clone, Debug)]
pub struct RenderedDocument {
    pub view: String,
    pub data: Value,
}

#[derive(Debug, thiserror::Error)]
#[error("No PDF renderer is available to render [{view}].")]
pub struct PdfRendererUnavailable {
    pub view: String,
}

#[singleton]
async fn pdf_renderer() -> laravel::Result<PdfRenderer> {
    Ok(PdfRenderer { fake: None })
}

impl PdfRenderer {
    pub fn fake() -> Self {
        Self {
            fake: Some(Mutex::default()),
        }
    }

    /// Renders `view` with `data` on the signed-document layout.
    pub async fn render(&self, view: &str, data: Value) -> laravel::Result<Vec<u8>> {
        let Some(rendered) = &self.fake else {
            return Err(PdfRendererUnavailable { view: view.to_owned() }.into());
        };

        let mut rendered = rendered
            .lock()
            .map_err(|_| laravel::Error::msg("the fake PDF renderer is poisoned"))?;
        let bytes = format!("%PDF-1.7 fake {view} #{}", rendered.len() + 1).into_bytes();

        rendered.push(RenderedDocument {
            view: view.to_owned(),
            data,
        });

        Ok(bytes)
    }

    /// What the fake rendered, oldest first.
    pub fn rendered(&self) -> Vec<RenderedDocument> {
        self.fake
            .as_ref()
            .and_then(|rendered| rendered.lock().ok().map(|rendered| rendered.clone()))
            .unwrap_or_default()
    }
}
