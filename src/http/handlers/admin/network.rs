use std::net::SocketAddr;

use laravel::axum::extract::ConnectInfo;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

/// Whether `request.ip()` agrees with the `CF-Connecting-IP` header Cloudflare
/// attaches at the edge, since the IP settled here is written on every
/// signature event as evidence. Only this request's headers and the
/// trusted-proxy setting are shown, never environment values or secrets.
pub async fn index(request: Request) -> laravel::Result<Page> {
    head::merge(Head::new().title("Diagnóstico de rede").hidden_from_robots());

    let resolved_ip = request.ip().to_string();
    let cf_connecting_ip = request.header("cf-connecting-ip");
    let trusted_proxies = trusted_proxies();
    let verdict = verdict(trusted_proxies, cf_connecting_ip, &resolved_ip);

    Ok(inertia::render(
        "admin/Network",
        props! {
            resolvedIp => resolved_ip,
            cfConnectingIp => cf_connecting_ip,
            forwardedFor => request.header("x-forwarded-for"),
            remoteAddr => remote_addr(&request),
            forwardedProto => request.header("x-forwarded-proto"),
            scheme => if request.is_secure() { "https" } else { "http" },
            host => request.host(),
            trustedProxies => trusted_proxies,
            verdict,
        },
    ))
}

/// `src/app.rs` lists no proxies, so the kernel trusts none of them, except
/// on Laravel Cloud, where it trusts every one...
fn trusted_proxies() -> &'static str {
    if laravel::config().app.laravel_cloud { "*" } else { "" }
}

/// Trusting `*` lets any client forge the IP written onto a signature, so it
/// wins over every other verdict, even when the addresses coincide.
fn verdict(trusted_proxies: &str, cf_connecting_ip: Option<&str>, resolved_ip: &str) -> &'static str {
    match cf_connecting_ip {
        _ if trusted_proxies.contains('*') => "proxy-curinga",
        None => "sem-cabecalho",
        Some(ip) if ip == resolved_ip => "coincide",
        Some(_) => "divergente",
    }
}

fn remote_addr(request: &Request) -> Option<String> {
    request
        .extension::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_canonical().to_string())
}
