# F4 spike: HTML→PDF rendering (replaces dompdf)

**Status:** decided, 2026-12-04; engine built 2026-12-06 (see §7)
**Decision:** render PDFs with **headless Chromium driven over CDP**
(`chromiumoxide`), fed by the same Jinja views the app already renders. On
Laravel Cloud, Chromium comes from the **Puppeteer build add-on**. Fonts ship
with the app. A signed PDF is rendered once, hashed once and archived, exactly
as the PHP app does it today.

---

## 1. What the PHP app produces

`barryvdh/laravel-dompdf ^3.1` is the only PDF engine (`composer.json`). No
`config/dompdf.php`, so the defaults apply: DejaVu fonts from
`vendor/dompdf/dompdf/lib/fonts`, remote fetches off, 96 dpi. Every image a
template prints is an inline `data:` URI, so nothing is fetched at render time.

Five call sites render a PDF:

| # | Producer | Template(s) | Lines | Where the bytes go |
| --- | --- | --- | --- | --- |
| 1 | `Livewire/Patients/Prontuario::generate` (port piece **2.7**) | `prontuario/template` | 604 | `streamDownload`, nothing kept |
| 2 | `Support/Rendering/TreatmentPlanPdf::content` (piece **7.8**), via `TreatmentPlans/PdfController` (inline) and `TreatmentPlans/Edit::downloadPdf` (download) | `treatment-plans/pdf` | 614 | response only, nothing kept |
| 3 | `Support/Signatures/DocumentArchiver::archive`, called by `SignPatientAgreement` and `SignProcedureAgreement` (signature core **F5**, public signing) | 5 patient documents (`agreements/patient/*`) and 12 procedure consent terms (`agreements/<category>`), all on `agreements/layout` + `agreements/partials/audit-trail` | layout 485, audit trail 163, documents 56–518 | private R2 disk; **sha256 of the bytes stored as `document_sha256`**; the stored size is read back and compared |
| 4 | `Actions/Agreements/DraftPrepaidContract::persist` | `agreements/patient/contrato-pagamento-antecipado` | 518 | private R2 disk as an unsigned draft, not hashed, deleted when superseded |
| 5 | `Http/Controllers/Documents/PrintController` (piece **7.3**): anamnese, image authorization (+ `-legacy`), service contract, prepaid contract, withdrawal, procedure terms; blank (`?blank=1`, `anamnese-print`) or signed | same templates as #3/#4 | — | inline response. A signed copy **streams the archived bytes from R2** and only re-renders (with a "regenerated" warning) when the archive is missing |

21 Blade templates in all, about 4,450 lines with partials. They share one
style of CSS, written against dompdf's limits:

- **Fonts:** `DejaVu Sans` body, `monospace` and `Helvetica` in the audit
  trail. Headings ask for `font-weight: 900`, which DejaVu doesn't have, so
  dompdf falls back to **Times-Bold**. The serif headings in today's PDFs
  come from that fallback, not from any design choice.
- **Layout:** `display: table` / `table-cell` everywhere (no flex or grid),
  `table-layout: fixed`, `border-radius`, `opacity`, `letter-spacing`,
  `text-transform`.
- **Page geometry** (`Support/Documents/PageGeometry::css()`): `@page { size:
  A4; margin: 28px 0 80px }`, a top bar pulled into the margin with
  `margin-top: -28px`, and a footer bar `position: fixed; bottom: -80px` that
  dompdf repeats on every page. The class docblock records these as
  dompdf-specific measurements (`html` is the page box, px→pt is 0.75, only
  `@page` repeats).
- **Watermark:** `position: fixed` layer with three `transform: rotate(-35deg)`
  texts at 3–4.5% opacity.
- **Page breaks:** `page-break-before: always` (the audit trail always starts
  a page), `page-break-inside: avoid` on `tr`, `.keep-together` and signer
  tables.
- **Images, all PNG data URIs:**
  - drawn signatures (`signature_data`, patient and professional)
  - the verification **QR code**, deliberately PNG because "dompdf's SVG
    support is partial" (`Support/Signatures/QrCode`)
  - **face markings and the treatment-plan background with markers**, which
    are rasterised server-side with GD and DejaVu TTFs
    (`FaceMarkingRenderer`, `TreatmentPlanVisualRenderer`)
- **No** headers or footers through dompdf's script API, no page numbers, no
  SVG, no remote assets.

### What is hashed, and whether the renderer must be deterministic

The brief assumed the signature core hashes a re-render. It doesn't, and the
PHP app was built on purpose so it never needs to:

- `DocumentArchiver` says dompdf "stamps a /CreationDate into every render, so
  `output()` is NOT reproducible". It renders **once**, hashes those bytes,
  uploads them, verifies the stored size, and only then writes the row.
- `PrintController::streamArchive` serves "the exact bytes that were signed
  and hashed". It never re-renders a signed document to prove anything.
  `DownloadSignedDocumentController` and `DocumentIntegrity` compare the hash
  with the **stored object**.
- The other hash, `pending_signatures.content_sha256` /
  `signature_events.signed_content_sha256`, is `ContentHash::of($formData)`:
  canonical JSON of the form data. It has nothing to do with PDF bytes.

So the port needs **render once, hash those bytes, archive them**, not a
byte-stable renderer. The spike measured both engines anyway (§3).

## 2. Options

| Option | Fidelity to today's HTML/CSS | Byte-stable? | Runs on Laravel Cloud? | Memory / latency | Licence | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| **Headless Chromium over CDP** (`chromiumoxide` 0.9, or `headless_chrome`) | Highest. Real CSS engine, renders every template as-is apart from dompdf's page-geometry tricks. Native SVG would remove the PNG workarounds later. | Identical except `/CreationDate` and `/ModDate` (measured: 2 bytes differ between runs, even across browser launches). | **Yes, via the Puppeteer build add-on**: "Chromium 157.0.8103.38, with the browser libraries and fonts that Puppeteer needs", Growth plan and up, **all languages including Rust**. | One long-lived browser per instance, a tab per render. Measured locally: 90–280 ms for a 3-page agreement once warm; launch 0.25 s warm, 2 s cold. Chromium memory is the real cost (§4). | crate MIT/Apache-2.0; Chromium BSD | **Chosen** |
| Chrome CLI `--headless --print-to-pdf` through `laravel::process` | Same engine, but no header/footer templates, so the repeating footer needs CSS workarounds. | As above. | Yes (same add-on). | A full browser launch per document (0.5–1 s, all of Chromium's memory per call). | — | Fallback if a CDP crate proves troublesome. Easy to fake with `process::fake`. |
| Cloudflare Browser Rendering (what Laravel Cloud's "Generating PDFs" guide recommends; its Cashier note says "Dompdf does not work in Laravel Cloud") | Same engine (Chromium). | As above. | Nothing to install, plain HTTP call. | Network round trip; runs on Cloudflare's quota. | Paid service | **Rejected for now:** every prontuário, anamnese and contract (CPF, health history, signatures) would go to a third-party processor. That is an LGPD and contract decision, not a technical one. Keep it as the escape hatch if the add-on is unavailable. |
| Gotenberg (Chromium/LibreOffice in a container) | Same engine. | As above. | **No.** Cloud runs one app image plus add-ons and has no sidecar containers, so Gotenberg would be hosted elsewhere. | Separate service to run and secure. | MIT | Rejected: an extra service holding the same sensitive data. |
| wkhtmltopdf | Old QtWebKit. Some of today's CSS (`transform`, `opacity` layers) is shaky in it. | No. | Yes (add-on 0.12.6.1-3, with Xvfb). | Process per call. | LGPL | Rejected: upstream archived in 2023, unmaintained engine. |
| Typst (as a library) | **None.** Every template would be rewritten in Typst markup, so there would be two template languages in the app. | Yes, can be fully deterministic. | Yes, pure Rust, no binary. | Fast, small. | Apache-2.0 | Rejected for now. Byte-stability isn't needed (§1), and rewriting 4,450 lines of legal text and layout risks the wording of documents patients sign. Reconsider only if Chromium can't run on Cloud and Cloudflare is ruled out. |
| `printpdf` / `genpdf` | None. Hand-placed text and boxes, no HTML. | Yes. | Yes. | Tiny. | MIT | Rejected: far too low-level for multi-page legal documents with tables and page breaks. |
| (WeasyPrint, Prince, etc.) | — | — | No add-on, or a commercial licence. | — | — | Not considered further. |

## 3. Prototype

A throwaway prototype was built outside the repo, in the session's scratch
directory. No crate was added to this project.

1. `render.php` boots the PHP app **without its `.env`** (env loaded from a
   file that doesn't exist, in-memory SQLite, array cache). It renders the real
   **toxina-botulínica consent term** through `agreements/layout` and the
   audit trail, with a drawn-signature PNG, a real `QrCode::dataUri`, one
   signer and a content hash. It then renders the same HTML with dompdf for
   comparison.
2. `f4-proto`, a 150-line Rust binary on `chromiumoxide` 0.9 + tokio, drives
   the local Chrome 158 over CDP. It prints the HTML twice:
   - **as-is**
   - **with a Chrome page geometry:** DejaVu Sans / Sans Mono as base64
     `@font-face` from dompdf's own TTFs, the dompdf `.top-bar` / `.footer-bar`
     tricks hidden, and the same footer markup passed to `printToPDF`'s
     `footerTemplate`, with the top bar as `headerTemplate`
     (`displayHeaderFooter: true`, `printBackground: true`,
     `preferCSSPageSize: true`)

What happened:

- **As-is HTML: close, but not shippable.** Text, tables, the QR code,
  signature, watermark, patient box and audit-trail tables all render
  correctly. Two problems:
  - Without the fonts installed, Chrome fell back to Arial.
  - dompdf's negative-offset page geometry breaks in Chrome. The fixed footer
    lands on the top of pages 2–3 and the top bar's negative margin clips the
    brand header.

  This confirms that only `PageGeometry` is dompdf-specific, not the
  templates.
- **With the Chrome geometry: faithful.**
  - Same 3 pages: body, signature, audit trail on its own page.
  - Same fonts (DejaVu embedded and subset, versus dompdf embedding the full
    fonts).
  - Footer on every page and watermark on every page.
  - The QR code still scans as an image.
- **Differences left:**
  - Chrome's line boxes are slightly tighter, so page 1 holds a few more
    paragraphs and page breaks move. Nothing overflows.
  - Headings use real DejaVu Bold instead of dompdf's accidental Times-Bold
    fallback.
  - Header and footer templates are separate documents. They don't see the
    page's `@font-face`, so the footer printed in a serif fallback until its
    template gets its own inlined fonts.
  - The first footer template overlapped the last line of body text. It needs
    to be laid out from the top of its margin box (a column flex body), and
    then it sits where dompdf put it.
- **Size:** dompdf 870 KB (full DejaVu embedded), Chrome 109 KB.
- **Speed:** dompdf 183 ms. Chrome 90–280 ms per render on a warm browser.
- **Determinism:**
  - dompdf: two renders differ.
  - Chrome: 5 renders over 2 browser processes differ **only** in
    `/CreationDate` and `/ModDate`. With those two values masked, the SHA-256
    is identical across runs and launches.
  - If a byte-stable re-render is ever wanted, pin those two Info-dictionary
    values after printing (for example with `lopdf`). Nothing in the current
    design needs it.
- **Memory:** about 970 MB summed RSS across Chrome's processes on macOS
  during a render. That is the full desktop browser with a GPU process, and
  summed RSS double-counts shared pages. Headless Chromium on Linux is usually
  a few hundred MB, but **this wasn't measured on Cloud**.

## 4. Recommendation

1. **Engine:** `chromiumoxide` (MIT/Apache-2.0) driving Chromium over CDP.
   - One browser per app process, launched lazily on first use. Relaunch it if
     the connection drops.
   - Open a new tab per render and close it afterwards. A small semaphore (2
     concurrent renders) and a timeout (~20 s) per render.
   - Harden each tab before setting content: JavaScript execution off,
     network emulated offline. Templates only use `data:` URIs.
   - Pass `--no-sandbox` only if Cloud's container needs it.
   - The executable comes from config (`CHROME_PATH`), falling back to the
     add-on's path on Cloud and a system Chrome locally.
2. **Input:** the port's own Jinja views, rendered to a string with
   `view(..).render()` (framework `views.md`). Templates are ported from the
   Blade files almost line for line, CSS included.
3. **Page geometry:** a Chrome version of `PageGeometry`.
   - `@page { size: A4; margin: <top> 0 <bottom> }` stays.
   - The repeating footer bar (and top bar) move to `printToPDF`'s
     `footerTemplate` / `headerTemplate` instead of fixed elements at negative
     offsets.
   - This is the one CSS file that differs from the PHP app.
4. **Fonts:** ship DejaVu Sans, Bold, Oblique and Sans Mono in the repo (for
   example under `resources/fonts/`) and inline them with `@font-face`, so
   output doesn't depend on the host's fontconfig. Map `Helvetica` and
   `monospace` to them as well.
5. **Signed documents:** keep the PHP rule exactly.
   - Render once, `sha256` the bytes, upload, read the size back, then persist.
   - A signed print streams the archive. Never compare against a re-render.
   - **Bump `signatures.template_version`** when the Rust renderer starts
     signing, so the audit trail tells dompdf-era documents from
     Chromium-era ones.
6. **Deployment:** enable the **Puppeteer build add-on** on each Cloud
   environment that renders PDFs (Growth plan or higher). If the plan doesn't
   include it, the fallback is Cloudflare Browser Rendering, and only after
   someone signs off on sending patient data to it.

## 5. Open risks

1. **The Cloud plan and the binary on Cloud are unverified.** The add-on needs
   the Growth plan. Neither the Chromium path it installs nor whether it runs
   inside the instance's sandbox has been checked. First step of the build:
   - deploy a preview environment with the add-on
   - run `which chromium chromium-browser` and `chromium --version` from the
     Commands tab
   - print one document

   This is the **biggest risk**. If it fails, the fallback is a third-party
   renderer that sees patient data.
2. **Memory on small instances.** Chromium alongside the app on a 512 MB Flex
   instance may not fit. Measure on Cloud. If it is tight, render PDFs on a
   worker cluster or a larger app instance. Scale-to-zero adds a browser
   launch to the first PDF after waking.
3. **Visual drift from dompdf.** Page breaks and headings won't match today's
   PDFs pixel for pixel (Times-Bold fallback, tighter line boxes). Every
   template needs a side-by-side review when it is ported. Contracts must keep
   their 12pt body (CDC art. 54 §3, already in the CSS).
4. **Face-marking and plan rasters** are drawn with GD + DejaVu in PHP
   (`FaceMarkingRenderer`, `TreatmentPlanVisualRenderer`, `FaceMarkingStyle`).
   They are not part of the HTML→PDF step, but 2.7 and 7.8 can't ship without
   them. Two ways forward:
   - port them to the `image` crate the repo already uses, plus a glyph
     rasteriser
   - draw markers as inline SVG, which Chromium renders. They must stay
     consistent with the plan editor and public view.
5. **Chromium updates change output.** Harmless for integrity, since hashes
   are over archived bytes. Anyone expecting a re-render to match an archive
   will be surprised, as they would be with dompdf today.
6. **Tests.** The PHP `PageGeometryTest` measures dompdf frames and doesn't
   port. Feature tests should fake the renderer, return stub bytes and assert
   on the HTML handed to it. Keep one real-Chrome test gated behind an env
   flag for CI machines that have Chrome.

## 6. How the dependent pieces proceed

- **F4 (build the foundation next):**
  - a `pdf` support module: browser lifecycle, `render(view, data) ->
    Vec<u8>`, header/footer support, test fake
  - DejaVu fonts and the Chrome page-geometry partial
  - `CHROME_PATH` config
  - the Cloud add-on check from risk 1
  - adds `chromiumoxide` (plus `futures`) to `Cargo.toml`
- **2.7 Prontuário:** after F4 and 2.4. Port `prontuario/template` to Jinja
  on the shared geometry. Port the face-marking raster (risk 4). Respond as a
  download. Nothing is stored.
- **7.8 Plan PDF:** after F4 and 7.5. Port `treatment-plans/pdf`, plus the
  plan background and marker raster. Serve it inline and as a download.
- **7.3 Printing, signed agreements and F5:**
  - Port `agreements/layout`, the audit-trail partial and the 17 document
    templates.
  - The archiver in F5 mirrors `DocumentArchiver`: render once, then hash,
    upload, check size and persist.
  - The QR code stays a PNG data URI for now. SVG is fine under Chromium, but
    changing it isn't needed.
  - Printing a signed copy streams the R2 archive and only re-renders, with
    the warning, when the archive is missing.
  - The prepaid-contract draft uses the same renderer and is stored unhashed.

## 7. What F4 built

- **Engine:** `src/support/chromium.rs`, `html_to_pdf(html, &PrintOptions)`.
  It does **not** use `chromiumoxide` after all. That crate reads every
  reply through an untagged serde enum, and the framework turns on
  `serde_json`'s `arbitrary_precision` feature, under which such enums fail
  to parse numbers. Inside the app every reply was dropped and the first
  `new_page` hung; the spike's standalone binary never had the feature on.
  Printing needs eleven protocol commands and no events, so the module
  speaks CDP itself over `--remote-debugging-pipe` (fds 3 and 4), with
  `serde_json::Value`s. No debugging port is opened, and no crate beyond
  `libc` (for the fd hand-over) was added.
- **Lifecycle:** one browser per process, launched on first use on a
  runtime of its own, relaunched when its pipe closes, abandoned after a
  timeout. A tab per print, closed afterwards. JavaScript off
  (`Emulation.setScriptExecutionDisabled`), network emulated offline, every
  hostname mapped to nothing (`--host-resolver-rules`).
- **Config** (`ChromiumSettings`): `CHROMIUM_PATH`, then
  `PUPPETEER_EXECUTABLE_PATH`, then `chromium`/`google-chrome`/… on `PATH`,
  well-known install paths and Puppeteer's download cache.
  `CHROMIUM_NO_SANDBOX`, `PDF_RENDER_TIMEOUT` (20 s),
  `PDF_RENDER_CONCURRENCY` (2).
- **Fonts:** DejaVu Sans, Sans Bold, Sans Oblique and Sans Mono 2.37 (from
  dompdf's copies, the faces today's PDFs print with) under
  `resources/fonts`, with the DejaVu licence. Inlined as base64
  `@font-face` into every page and footer template.
- **Geometry:** `resources/views/documents/page-geometry.html`. Page 1
  starts at the paper edge (`@page :first`) so the top bar sits flush and
  only on page 1, as dompdf printed it; later pages keep the 28px reserve.
  The footer bar is a footer template pinned to the paper edge in the 80px
  bottom margin. Checked against the dompdf renders: same placement.
- **Layout:** `agreements/layout.html`, `agreements/footer.html` and
  `agreements/partials/audit-trail.html`, ported from Blade.
- **Still open:** the Chromium path the Puppeteer add-on installs is not
  documented by Laravel Cloud; risk 1 above stands until a preview
  environment runs `which chromium chromium-browser google-chrome` and
  prints one document.

## 8. Production renders on Cloudflare (2026-12-08)

Laravel Cloud's image lacks Chromium's system libraries, so the browser does
not launch there, and the user chose Cloudflare Browser Rendering for
production; this supersedes the deployment advice in §4.6 and the open risk
in §7. `PDF_RENDERER` picks the engine (`src/support/pdf.rs`,
`html_to_pdf`): `chromium` (default, local, dev and tests) or `cloudflare`
(`src/support/browser_rendering.rs`), which posts the same HTML, inlined
fonts and `printToPDF` parameters to `/browser-rendering/pdf` with
`CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` (Browser Rendering - Edit).
JavaScript is off, every `http(s)`/`ws(s)`/`ftp`/`file` request is rejected
and `cacheTTL=0` keeps Cloudflare from caching the documents.
`landing:check-launch` checks the credentials instead of a Chromium binary.
