//! Headless Chromium over the DevTools protocol: the engine that prints a
//! rendered view to PDF (foundation F4, `docs/spikes/F4-pdf-rendering.md`).
//!
//! One browser serves the whole process. It is launched on the first print,
//! reused after that and launched again when it dies. It speaks the protocol
//! over a pair of pipes (`--remote-debugging-pipe`), so no debugging port is
//! ever open on the host. Each print opens a tab with JavaScript off and the
//! network offline, sets the HTML, waits for the fonts and prints. Every image
//! a document shows is a `data:` URI, so a page never needs the network. The
//! DejaVu fonts the PHP app printed with ship in `resources/fonts` and are
//! inlined into every page and every header and footer template, so the output
//! never depends on the host's fonts.
//!
//! The protocol client is written here rather than taken from a crate:
//! `chromiumoxide` reads replies through an untagged serde enum, which breaks
//! under the `arbitrary_precision` feature the framework turns on for
//! `serde_json`, and every reply was dropped. Printing needs a handful of
//! commands and no events, which plain `serde_json::Value`s carry fine.

use std::collections::HashMap;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, OnceLock};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::config::Section;
use laravel::time::ExactDuration;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::unix::pipe;
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, Semaphore, oneshot};
use tokio::task::JoinHandle;

/// A4 in inches, the unit `printToPDF` takes.
pub const A4_WIDTH_IN: f64 = 210.0 / 25.4;
pub const A4_HEIGHT_IN: f64 = 297.0 / 25.4;

/// CSS pixels per inch, in Chromium as in dompdf.
const PX_PER_IN: f64 = 96.0;

/// How long a launched browser has to answer before it counts as broken.
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(20);

/// Where to find Chromium and how hard to push it.
#[derive(Debug, Clone, Section)]
pub struct ChromiumSettings {
    /// The Chromium or Chrome binary. Without it the browser is discovered.
    #[env("CHROMIUM_PATH")]
    pub path: Option<String>,

    /// The binary Puppeteer was told to use, honoured when it is set.
    #[env("PUPPETEER_EXECUTABLE_PATH")]
    pub puppeteer_path: Option<String>,

    /// Containers without user namespaces cannot start Chromium's sandbox.
    #[env("CHROMIUM_NO_SANDBOX", default = false)]
    pub no_sandbox: bool,

    /// How long one print may take, tab included, before it is abandoned.
    #[env("PDF_RENDER_TIMEOUT", seconds, default = 20)]
    pub timeout: ExactDuration,

    /// How many prints may share the browser at once.
    #[env("PDF_RENDER_CONCURRENCY", default = 2)]
    pub concurrency: usize,
}

/// How a page is printed. Margins are in CSS pixels; a stylesheet's own
/// `@page` margins win over them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrintOptions {
    /// HTML repeated at the top of every page, inside the top margin.
    pub header: Option<String>,
    /// HTML repeated at the bottom of every page, inside the bottom margin.
    pub footer: Option<String>,
    pub margin: Margin,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margin {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum ChromiumError {
    #[error("No Chromium binary was found. Set CHROMIUM_PATH to a Chromium or Chrome executable.")]
    NotFound,
    #[error("Chromium could not be launched from [{path}]: {reason}")]
    Launch { path: String, reason: String },
    #[error("Chromium failed to print the document: {0}")]
    Print(String),
    #[error("Chromium took longer than {0:?} to print the document.")]
    Timeout(Duration),
}

impl PrintOptions {
    /// A VisoCare document (`documents/page-geometry.html`): 28px reserved
    /// at the top, 80px at the bottom for the `footer` bar, no side margins
    /// because the gutter lives on `.page`.
    pub fn document(footer: impl Into<String>) -> Self {
        Self {
            header: None,
            footer: Some(footer.into()),
            margin: Margin {
                top: 28.0,
                right: 0.0,
                bottom: 80.0,
                left: 0.0,
            },
        }
    }

    /// The `Page.printToPDF` parameters: A4, backgrounds on, the
    /// stylesheet's `@page` size and margins honoured. Chromium prints its
    /// own date and title when it is asked for a footer without a header, or
    /// the reverse, so the missing one is printed empty.
    pub fn params(&self) -> Value {
        let mut params = json!({
            "paperWidth": A4_WIDTH_IN,
            "paperHeight": A4_HEIGHT_IN,
            "marginTop": self.margin.top / PX_PER_IN,
            "marginRight": self.margin.right / PX_PER_IN,
            "marginBottom": self.margin.bottom / PX_PER_IN,
            "marginLeft": self.margin.left / PX_PER_IN,
            "printBackground": true,
            "preferCSSPageSize": true,
            "displayHeaderFooter": false,
        });

        if self.header.is_some() || self.footer.is_some() {
            let template = |html: &Option<String>| match html {
                Some(html) => template(html),
                None => "<span></span>".to_owned(),
            };

            params["displayHeaderFooter"] = json!(true);
            params["headerTemplate"] = json!(template(&self.header));
            params["footerTemplate"] = json!(template(&self.footer));
        }

        params
    }
}

/// Prints `html` to PDF bytes. The bytes are not reproducible (Chromium
/// stamps the creation date), so a signed document is printed once, hashed
/// and archived, never compared with a reprint.
pub async fn html_to_pdf(html: &str, options: &PrintOptions) -> laravel::Result<Vec<u8>> {
    let settings = laravel::config().section::<ChromiumSettings>().clone();
    let html = with_fonts(html);
    let params = options.params();

    runtime()
        .spawn(print_with(settings, html, params))
        .await
        .map_err(|error| ChromiumError::Print(error.to_string()))?
}

/// The binary to launch: the configured one, then Puppeteer's, then the first
/// Chromium or Chrome on `PATH`, at a well-known install location, or in
/// Puppeteer's download cache.
pub fn executable(settings: &ChromiumSettings) -> Option<PathBuf> {
    if let Some(path) = settings.path.as_deref().filter(|path| !path.is_empty()) {
        return Some(PathBuf::from(path));
    }

    if let Some(path) = settings.puppeteer_path.as_deref().filter(|path| !path.is_empty()) {
        return Some(PathBuf::from(path));
    }

    on_path().or_else(installed).or_else(puppeteer_cache)
}

const BINARY_NAMES: [&str; 6] = [
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "google-chrome",
    "chrome",
    "chrome-headless-shell",
];

const INSTALL_PATHS: [&str; 7] = [
    "/usr/bin/chromium",
    "/usr/lib/chromium/chromium",
    "/usr/bin/chromium-browser",
    "/opt/google/chrome/chrome",
    "/snap/bin/chromium",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
];

fn on_path() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;

    std::env::split_paths(&path)
        .flat_map(|dir| BINARY_NAMES.map(|name| dir.join(name)))
        .find(|candidate| is_file(candidate))
}

fn installed() -> Option<PathBuf> {
    INSTALL_PATHS
        .map(PathBuf::from)
        .into_iter()
        .find(|candidate| is_file(candidate))
}

/// `~/.cache/puppeteer/chrome/linux-<version>/chrome-linux64/chrome`, the
/// newest version first, as `npx puppeteer browsers install` lays it out.
fn puppeteer_cache() -> Option<PathBuf> {
    let root = std::env::var_os("PUPPETEER_CACHE_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache/puppeteer")))?;

    [
        ("chrome", "chrome-linux64/chrome"),
        (
            "chrome-headless-shell",
            "chrome-headless-shell-linux64/chrome-headless-shell",
        ),
    ]
    .into_iter()
    .find_map(|(browser, binary)| {
        let mut versions: Vec<PathBuf> = std::fs::read_dir(root.join(browser))
            .ok()?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect();
        versions.sort();

        versions
            .into_iter()
            .rev()
            .map(|version| version.join(binary))
            .find(|candidate| is_file(candidate))
    })
}

fn is_file(path: &Path) -> bool {
    path.metadata().is_ok_and(|metadata| metadata.is_file())
}

/// The browser's connection is driven on a runtime of its own, so it outlives
/// whichever request, job or test launched it.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("chromium")
            .enable_all()
            .build()
            .expect("the Chromium runtime could not be started")
    })
}

async fn print_with(settings: ChromiumSettings, html: String, params: Value) -> laravel::Result<Vec<u8>> {
    let _permit = renders(&settings)
        .acquire()
        .await
        .map_err(|error| ChromiumError::Print(error.to_string()))?;
    let timeout = *settings.timeout;

    let chromium = browser(&settings).await?;
    match attempt(&chromium, &html, &params, timeout).await {
        Err(_) if !chromium.is_alive() => {
            let chromium = browser(&settings).await?;
            attempt(&chromium, &html, &params, timeout).await
        }
        printed => printed,
    }
}

fn renders(settings: &ChromiumSettings) -> &'static Semaphore {
    static RENDERS: OnceLock<Semaphore> = OnceLock::new();

    RENDERS.get_or_init(|| Semaphore::new(settings.concurrency.max(1)))
}

fn current() -> &'static Mutex<Option<Arc<Chromium>>> {
    static CURRENT: OnceLock<Mutex<Option<Arc<Chromium>>>> = OnceLock::new();

    CURRENT.get_or_init(Mutex::default)
}

/// The running browser, launched first when there is none or it has died.
async fn browser(settings: &ChromiumSettings) -> laravel::Result<Arc<Chromium>> {
    let mut current = current().lock().await;

    if let Some(chromium) = current.as_ref().filter(|chromium| chromium.is_alive()) {
        return Ok(chromium.clone());
    }

    let chromium = Arc::new(Chromium::launch(settings).await?);
    *current = Some(chromium.clone());

    Ok(chromium)
}

async fn attempt(chromium: &Arc<Chromium>, html: &str, params: &Value, timeout: Duration) -> laravel::Result<Vec<u8>> {
    match tokio::time::timeout(timeout, chromium.print(html, params.clone())).await {
        Ok(printed) => printed,
        Err(_) => Err(abandon(chromium, timeout).await),
    }
}

/// Forgets a browser that stopped answering, so the next print launches a
/// new one. Prints still holding it finish or time out on their own, and the
/// process is killed when the last of them lets go.
async fn abandon(chromium: &Arc<Chromium>, timeout: Duration) -> laravel::Error {
    let mut current = current().lock().await;

    if current.as_ref().is_some_and(|running| Arc::ptr_eq(running, chromium)) {
        *current = None;
    }

    ChromiumError::Timeout(timeout).into()
}

type Replies = Arc<std::sync::Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>>;

/// A launched browser and its end of the protocol pipes.
struct Chromium {
    child: Child,
    commands: Mutex<pipe::Sender>,
    replies: Replies,
    reader: JoinHandle<()>,
    next_id: AtomicU64,
    profile: PathBuf,
}

impl Chromium {
    async fn launch(settings: &ChromiumSettings) -> laravel::Result<Self> {
        static LAUNCHES: AtomicUsize = AtomicUsize::new(0);

        let path = executable(settings).ok_or(ChromiumError::NotFound)?;
        let failed = |reason: String| ChromiumError::Launch {
            path: path.display().to_string(),
            reason,
        };
        let profile = std::env::temp_dir().join(format!(
            "visocare-chromium-{}-{}",
            std::process::id(),
            LAUNCHES.fetch_add(1, Ordering::Relaxed)
        ));

        let (child_reads, commands) = io::pipe()?;
        let (replies_pipe, child_writes) = io::pipe()?;
        let (input, output) = (child_reads.as_raw_fd(), child_writes.as_raw_fd());

        let mut command = Command::new(&path);
        command
            .args(launch_args(settings, &profile))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // SAFETY: the closure only calls fcntl, dup2 and close, which are
        // async-signal-safe, as code between fork and exec must be.
        unsafe {
            command.pre_exec(move || hand_pipes_to_child(input, output));
        }
        let child = command.spawn().map_err(|error| failed(error.to_string()))?;
        drop((child_reads, child_writes));

        let replies = Replies::default();
        let receiver = pipe::Receiver::from_owned_fd(OwnedFd::from(replies_pipe))?;
        let chromium = Self {
            child,
            commands: Mutex::new(pipe::Sender::from_owned_fd(OwnedFd::from(commands))?),
            replies: replies.clone(),
            reader: tokio::spawn(read_replies(receiver, replies)),
            next_id: AtomicU64::new(1),
            profile,
        };

        match tokio::time::timeout(LAUNCH_TIMEOUT, chromium.call(None, "Browser.getVersion", json!({}))).await {
            Ok(Ok(_)) => Ok(chromium),
            Ok(Err(error)) => Err(failed(error.to_string()).into()),
            Err(_) => Err(failed(format!("no answer after {LAUNCH_TIMEOUT:?}")).into()),
        }
    }

    fn is_alive(&self) -> bool {
        !self.reader.is_finished()
    }

    async fn print(&self, html: &str, params: Value) -> laravel::Result<Vec<u8>> {
        let target = self
            .call(None, "Target.createTarget", json!({ "url": "about:blank" }))
            .await?;
        let target = target["targetId"].clone();

        let printed = self.print_in(&target, html, params).await;
        let _ = self
            .call(None, "Target.closeTarget", json!({ "targetId": target }))
            .await;

        printed
    }

    async fn print_in(&self, target: &Value, html: &str, params: Value) -> laravel::Result<Vec<u8>> {
        let session = self
            .call(
                None,
                "Target.attachToTarget",
                json!({ "targetId": target, "flatten": true }),
            )
            .await?;
        let session = session["sessionId"].as_str();
        let tab = |method, params| self.call(session, method, params);

        // No script runs and nothing leaves the machine: a template that let
        // unescaped input through still cannot act or phone home...
        tab("Emulation.setScriptExecutionDisabled", json!({ "value": true })).await?;
        tab("Network.enable", json!({})).await?;
        tab(
            "Network.emulateNetworkConditions",
            json!({ "offline": true, "latency": 0, "downloadThroughput": -1, "uploadThroughput": -1 }),
        )
        .await?;

        let frames = tab("Page.getFrameTree", json!({})).await?;
        tab(
            "Page.setDocumentContent",
            json!({ "frameId": frames["frameTree"]["frame"]["id"], "html": html }),
        )
        .await?;

        // Fonts load asynchronously even from data: URIs, and a page printed
        // before they finish falls back to whatever the host has...
        tab(
            "Runtime.evaluate",
            json!({ "expression": "document.fonts.ready.then(() => document.fonts.status)", "awaitPromise": true }),
        )
        .await?;

        let printed = tab("Page.printToPDF", params).await?;
        let data = printed["data"]
            .as_str()
            .ok_or_else(|| ChromiumError::Print("the reply carried no PDF".to_owned()))?;

        Ok(STANDARD.decode(data)?)
    }

    /// Sends one command and waits for its reply. Messages on the pipe are
    /// JSON terminated by a NUL byte.
    async fn call(&self, session: Option<&str>, method: &str, params: Value) -> laravel::Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, reply) = oneshot::channel();
        self.replies.lock().map_err(poisoned)?.insert(id, sender);

        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            message["sessionId"] = json!(session);
        }
        let mut bytes = serde_json::to_vec(&message)?;
        bytes.push(0);

        if let Err(error) = self.commands.lock().await.write_all(&bytes).await {
            self.replies.lock().map_err(poisoned)?.remove(&id);
            return Err(ChromiumError::Print(format!("{method}: {error}")).into());
        }

        match reply.await {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(message)) => Err(ChromiumError::Print(format!("{method}: {message}")).into()),
            Err(_) => Err(ChromiumError::Print(format!("{method}: Chromium closed the connection")).into()),
        }
    }
}

impl Drop for Chromium {
    fn drop(&mut self) {
        self.reader.abort();
        let _ = self.child.start_kill();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

/// Chromium reads commands from fd 3 and writes replies to fd 4. The pipe
/// ends are first copied above both, so moving one cannot close the other.
fn hand_pipes_to_child(input: RawFd, output: RawFd) -> io::Result<()> {
    let check = |result: i32| {
        if result < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(result)
        }
    };

    // SAFETY: plain descriptor calls on descriptors this process owns.
    unsafe {
        let input = check(libc::fcntl(input, libc::F_DUPFD, 10))?;
        let output = check(libc::fcntl(output, libc::F_DUPFD, 10))?;
        check(libc::dup2(input, 3))?;
        check(libc::dup2(output, 4))?;
        libc::close(input);
        libc::close(output);
    }

    Ok(())
}

async fn read_replies(mut pipe: pipe::Receiver, replies: Replies) {
    let mut buffer = Vec::new();
    let mut chunk = vec![0; 64 * 1024];
    let mut scanned = 0;

    while let Ok(read) = pipe.read(&mut chunk).await {
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);

        while let Some(end) = buffer[scanned..]
            .iter()
            .position(|byte| *byte == 0)
            .map(|at| scanned + at)
        {
            deliver(&buffer[..end], &replies);
            buffer.drain(..=end);
            scanned = 0;
        }
        scanned = buffer.len();
    }

    if let Ok(mut replies) = replies.lock() {
        replies.clear();
    }
}

/// Hands a reply to the command waiting on it. Events carry no id and
/// nothing here listens to them.
fn deliver(message: &[u8], replies: &Replies) {
    let Ok(mut message) = serde_json::from_slice::<Value>(message) else {
        return;
    };
    let Some(sender) = message["id"].as_u64().and_then(|id| replies.lock().ok()?.remove(&id)) else {
        return;
    };

    let reply = match message.get("error") {
        Some(error) => Err(error["message"].as_str().unwrap_or("unknown error").to_owned()),
        None => Ok(message["result"].take()),
    };
    let _ = sender.send(reply);
}

fn poisoned<T>(_: std::sync::PoisonError<T>) -> ChromiumError {
    ChromiumError::Print("the reply table is poisoned".to_owned())
}

/// Nothing a document prints needs a hostname, so none resolves. Chromium's
/// first-run, sync, crash reporting and background traffic stay off, and
/// `/dev/shm`, small in containers, is not used.
fn launch_args(settings: &ChromiumSettings, profile: &Path) -> Vec<String> {
    let mut args: Vec<String> = [
        "--headless",
        "--remote-debugging-pipe",
        "--host-resolver-rules=MAP * ~NOTFOUND",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-background-networking",
        "--disable-component-update",
        "--disable-default-apps",
        "--disable-extensions",
        "--disable-sync",
        "--disable-breakpad",
        "--disable-dev-shm-usage",
        "--disable-gpu",
        "--mute-audio",
        "--hide-scrollbars",
        "--metrics-recording-only",
        "--password-store=basic",
        "--use-mock-keychain",
        "--force-color-profile=srgb",
        "--font-render-hinting=none",
    ]
    .map(str::to_owned)
    .into();

    args.push(format!("--user-data-dir={}", profile.display()));
    if settings.no_sandbox {
        args.push("--no-sandbox".to_owned());
    }
    args.push("about:blank".to_owned());

    args
}

/// A header or footer template. Chromium lays these out as documents of their
/// own: they see none of the page's styles, start with a tiny default font
/// and drop backgrounds unless told to keep them.
fn template(html: &str) -> String {
    format!(
        "<style>{}html,body{{margin:0;padding:0;font-size:12px;\
         -webkit-print-color-adjust:exact;print-color-adjust:exact}}</style>{html}",
        *TEMPLATE_FONTS
    )
}

/// Puts the font faces first in the document's `<head>`, so its own styles
/// still override them.
pub(crate) fn with_fonts(html: &str) -> String {
    let style = format!("<style>{}</style>", *DOCUMENT_FONTS);
    let at = after_tag(html, "head").or_else(|| after_tag(html, "html")).unwrap_or(0);

    let mut document = String::with_capacity(html.len() + style.len());
    document.push_str(&html[..at]);
    document.push_str(&style);
    document.push_str(&html[at..]);

    document
}

/// Where the first `<name>` or `<name ...>` opening tag ends.
fn after_tag(html: &str, name: &str) -> Option<usize> {
    let lowered = html.to_ascii_lowercase();
    let opening = format!("<{name}");

    lowered.match_indices(&opening).find_map(|(start, _)| {
        let rest = &lowered[start + opening.len()..];
        match rest.chars().next() {
            Some('>') => Some(start + opening.len() + 1),
            Some(next) if next.is_ascii_whitespace() => rest.find('>').map(|end| start + opening.len() + end + 1),
            _ => None,
        }
    })
}

struct Face {
    family: &'static str,
    weight: u16,
    style: &'static str,
    ttf: &'static [u8],
}

const SANS: Face = Face {
    family: "DejaVu Sans",
    weight: 400,
    style: "normal",
    ttf: include_bytes!("../../resources/fonts/DejaVuSans.ttf"),
};

const SANS_BOLD: Face = Face {
    family: "DejaVu Sans",
    weight: 700,
    style: "normal",
    ttf: include_bytes!("../../resources/fonts/DejaVuSans-Bold.ttf"),
};

const SANS_OBLIQUE: Face = Face {
    family: "DejaVu Sans",
    weight: 400,
    style: "italic",
    ttf: include_bytes!("../../resources/fonts/DejaVuSans-Oblique.ttf"),
};

const MONO: Face = Face {
    family: "DejaVu Sans Mono",
    weight: 400,
    style: "normal",
    ttf: include_bytes!("../../resources/fonts/DejaVuSansMono.ttf"),
};

static DOCUMENT_FONTS: LazyLock<String> = LazyLock::new(|| font_faces(&[SANS, SANS_BOLD, SANS_OBLIQUE, MONO]));

/// Headers and footers print short brand lines, so they carry only the
/// upright faces.
static TEMPLATE_FONTS: LazyLock<String> = LazyLock::new(|| font_faces(&[SANS, SANS_BOLD]));

fn font_faces(faces: &[Face]) -> String {
    faces
        .iter()
        .map(|face| {
            format!(
                "@font-face{{font-family:'{}';font-weight:{};font-style:{};\
                 src:url(data:font/ttf;base64,{}) format('truetype')}}",
                face.family,
                face.weight,
                face.style,
                STANDARD.encode(face.ttf)
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> ChromiumSettings {
        ChromiumSettings {
            path: None,
            puppeteer_path: None,
            no_sandbox: false,
            timeout: Duration::from_secs(20).into(),
            concurrency: 2,
        }
    }

    #[test]
    fn prints_on_a4_with_backgrounds_and_the_stylesheet_page_size() {
        let params = PrintOptions::default().params();

        assert!((params["paperWidth"].as_f64().unwrap() - 8.2677).abs() < 0.001);
        assert!((params["paperHeight"].as_f64().unwrap() - 11.6929).abs() < 0.001);
        assert_eq!(params["printBackground"], json!(true));
        assert_eq!(params["preferCSSPageSize"], json!(true));
        assert_eq!(params["displayHeaderFooter"], json!(false));
        assert!(params.get("headerTemplate").is_none());
        assert!(params.get("footerTemplate").is_none());
    }

    #[test]
    fn margins_are_given_in_css_pixels() {
        let options = PrintOptions {
            margin: Margin {
                top: 28.0,
                right: 0.0,
                bottom: 80.0,
                left: 48.0,
            },
            ..PrintOptions::default()
        };
        let params = options.params();

        assert_eq!(params["marginTop"].as_f64(), Some(28.0 / 96.0));
        assert_eq!(params["marginBottom"].as_f64(), Some(80.0 / 96.0));
        assert_eq!(params["marginLeft"].as_f64(), Some(0.5));
        assert_eq!(params["marginRight"].as_f64(), Some(0.0));
    }

    #[test]
    fn a_document_reserves_the_footer_bar() {
        let options = PrintOptions::document("<div>VISO Care</div>");

        assert_eq!(options.margin.top, 28.0);
        assert_eq!(options.margin.bottom, 80.0);
        assert_eq!(options.margin.left, 0.0);
        assert_eq!(options.header, None);
    }

    #[test]
    fn a_footer_alone_still_gets_an_empty_header() {
        let options = PrintOptions {
            footer: Some("<div class=\"footer\">VISO Care</div>".to_owned()),
            ..PrintOptions::default()
        };
        let params = options.params();

        assert_eq!(params["displayHeaderFooter"], json!(true));

        let header = params["headerTemplate"].as_str().unwrap();
        let footer = params["footerTemplate"].as_str().unwrap();
        assert!(header.ends_with("<span></span>"));
        assert!(footer.ends_with("<div class=\"footer\">VISO Care</div>"));
        assert!(footer.contains("print-color-adjust:exact"));
        assert!(footer.contains("font-family:'DejaVu Sans';font-weight:700"));
        assert!(!footer.contains("DejaVu Sans Mono"));
    }

    #[test]
    fn fonts_go_first_in_the_head() {
        let html = with_fonts(
            "<!DOCTYPE html><HTML lang=\"pt-BR\"><Head><meta charset=\"UTF-8\"><style>body{}</style></head></html>",
        );

        assert!(
            html.starts_with("<!DOCTYPE html><HTML lang=\"pt-BR\"><Head><style>@font-face{font-family:'DejaVu Sans'")
        );
        assert!(html.contains("font-family:'DejaVu Sans Mono'"));
        assert!(html.contains("font-style:italic"));
        assert!(html.find("@font-face").unwrap() < html.find("body{}").unwrap());
    }

    #[test]
    fn fonts_go_after_the_html_tag_or_first_without_one() {
        assert!(with_fonts("<html><body>Oi</body></html>").starts_with("<html><style>@font-face"));
        assert!(with_fonts("<html><header>Oi</header></html>").starts_with("<html><style>@font-face"));
        assert!(with_fonts("<p>Oi</p>").starts_with("<style>@font-face"));
        assert!(with_fonts("<p>Oi</p>").ends_with("</style><p>Oi</p>"));
    }

    #[test]
    fn the_shipped_fonts_are_truetype() {
        for face in [SANS, SANS_BOLD, SANS_OBLIQUE, MONO] {
            assert_eq!(&face.ttf[..4], &[0, 1, 0, 0], "{} {}", face.family, face.weight);
        }
    }

    #[test]
    fn chromium_talks_over_pipes_with_no_hostnames_and_no_sandbox_only_when_asked() {
        let profile = Path::new("/tmp/profile");
        let args = launch_args(&settings(), profile);

        assert!(args.contains(&"--remote-debugging-pipe".to_owned()));
        assert!(args.contains(&"--host-resolver-rules=MAP * ~NOTFOUND".to_owned()));
        assert!(args.contains(&"--user-data-dir=/tmp/profile".to_owned()));
        assert!(!args.iter().any(|arg| arg.starts_with("--remote-debugging-port")));
        assert!(!args.contains(&"--no-sandbox".to_owned()));

        let unsandboxed = ChromiumSettings {
            no_sandbox: true,
            ..settings()
        };
        assert!(launch_args(&unsandboxed, profile).contains(&"--no-sandbox".to_owned()));
    }

    #[test]
    fn a_configured_path_wins_over_discovery() {
        let configured = ChromiumSettings {
            path: Some("/opt/chromium/chrome".to_owned()),
            puppeteer_path: Some("/usr/bin/chromium".to_owned()),
            ..settings()
        };

        assert_eq!(executable(&configured), Some(PathBuf::from("/opt/chromium/chrome")));
    }

    #[test]
    fn puppeteer_path_is_used_when_no_path_is_configured() {
        let puppeteer = ChromiumSettings {
            path: Some(String::new()),
            puppeteer_path: Some("/usr/bin/chromium".to_owned()),
            ..settings()
        };

        assert_eq!(executable(&puppeteer), Some(PathBuf::from("/usr/bin/chromium")));
    }

    #[test]
    fn replies_reach_the_command_that_asked_and_errors_say_why() {
        let replies = Replies::default();
        let (ok, mut ok_reply) = oneshot::channel();
        let (failing, mut failing_reply) = oneshot::channel();
        replies.lock().unwrap().insert(1, ok);
        replies.lock().unwrap().insert(2, failing);

        deliver(br#"{"method":"Page.loadEventFired","params":{}}"#, &replies);
        deliver(br#"{"id":1,"result":{"data":"JVBERi0="}}"#, &replies);
        deliver(br#"{"id":2,"error":{"code":-32000,"message":"No target"}}"#, &replies);

        assert_eq!(ok_reply.try_recv().unwrap(), Ok(json!({ "data": "JVBERi0=" })));
        assert_eq!(failing_reply.try_recv().unwrap(), Err("No target".to_owned()));
        assert!(replies.lock().unwrap().is_empty());
    }
}
