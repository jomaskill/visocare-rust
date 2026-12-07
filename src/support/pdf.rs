//! Where a document view becomes PDF bytes.
//!
//! The view is rendered on the layout its data names (`agreement_layout`),
//! and `agreements.footer` is rendered with the same data as the footer
//! Chromium repeats on every page (`docs/spikes/F4-pdf-rendering.md`). A
//! browser that cannot be launched or fails to print surfaces as
//! [`PdfRendererUnavailable`], so signing stops before any row or object is written:
//! a signature must never be archived over anything but the PDF the signer is
//! shown. Tests swap in [`PdfRenderer::fake`], which hands back stub bytes and
//! keeps what it was asked to render.

use std::sync::Mutex;

use laravel::container::singleton;
use laravel::prelude::*;
use serde_json::Value;

use crate::support::chromium::{self, PrintOptions};

const FOOTER: &str = "agreements.footer";

pub struct PdfRenderer {
    fake: Option<Mutex<Vec<RenderedDocument>>>,
}

/// A render the fake was asked for: the document view and its data.
#[derive(Clone, Debug)]
pub struct RenderedDocument {
    pub view: String,
    pub data: Value,
}

/// Chromium could not print the document. The cause is logged; the signer
/// is only told the PDF could not be generated.
#[derive(Debug, thiserror::Error)]
#[error("The PDF for [{view}] could not be printed.")]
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
    pub async fn render(&self, view_name: &str, data: Value) -> laravel::Result<Vec<u8>> {
        let Some(rendered) = &self.fake else {
            let body = view(view_name, data.clone()).render()?.into_string();
            let footer = view(FOOTER, data).render()?.into_string();

            return chromium::html_to_pdf(&body, &PrintOptions::document(footer))
                .await
                .map_err(|error| {
                    tracing::error!(%error, view = view_name, "could not print a document to PDF");

                    PdfRendererUnavailable {
                        view: view_name.to_owned(),
                    }
                    .into()
                });
        };

        let mut rendered = rendered
            .lock()
            .map_err(|_| laravel::Error::msg("the fake PDF renderer is poisoned"))?;
        let bytes = format!("%PDF-1.7 fake {view_name} #{}", rendered.len() + 1).into_bytes();

        rendered.push(RenderedDocument {
            view: view_name.to_owned(),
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
