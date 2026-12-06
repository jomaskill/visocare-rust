use laravel::config::Section;

/// Which upstream addresses may rewrite the client IP through
/// `X-Forwarded-For`, read from `TRUSTED_PROXIES` as the PHP app's
/// `config/proxies.php` reads it.
///
/// This is not a routing detail: `request.ip()` is written onto every
/// signature event as evidence, and trusting every proxy lets the signer pick
/// the address that lands in their own audit trail. Without this setting the
/// framework trusts every proxy on Laravel Cloud.
///
/// The value is a comma-separated list of addresses and networks. The token
/// `cloudflare` expands to [`CLOUDFLARE`], so a deployment behind Cloudflare
/// and a load balancer reads `cloudflare,10.0.0.0/8`. `*` trusts everything
/// and belongs only in local development; an empty value trusts nothing.
#[derive(Debug, Clone, Section)]
pub struct TrustedProxies {
    #[env("TRUSTED_PROXIES", default = "cloudflare")]
    pub setting: String,
}

/// Cloudflare's published ranges (<https://www.cloudflare.com/ips/>), the
/// same list as the PHP app's `proxies.cloudflare`, reviewed 2026-09.
pub const CLOUDFLARE: [&str; 22] = [
    "173.245.48.0/20",
    "103.21.244.0/22",
    "103.22.200.0/22",
    "103.31.4.0/22",
    "141.101.64.0/18",
    "108.162.192.0/18",
    "190.93.240.0/20",
    "188.114.96.0/20",
    "197.234.240.0/22",
    "198.41.128.0/17",
    "162.158.0.0/15",
    "104.16.0.0/13",
    "104.24.0.0/14",
    "172.64.0.0/13",
    "131.0.72.0/22",
    "2400:cb00::/32",
    "2606:4700::/32",
    "2803:f800::/32",
    "2405:b500::/32",
    "2405:8100::/32",
    "2a06:98c0::/29",
    "2c0f:f248::/32",
];

impl TrustedProxies {
    /// The proxies to trust: `["*"]` for everything, an empty list for none.
    pub fn proxies(&self) -> Vec<String> {
        let setting = self.setting.trim();

        if setting == "*" {
            return vec!["*".to_owned()];
        }

        let mut proxies: Vec<String> = Vec::new();

        for entry in setting.split(',').map(str::trim).filter(|entry| !entry.is_empty()) {
            let expanded = if entry == "cloudflare" {
                CLOUDFLARE.to_vec()
            } else {
                vec![entry]
            };

            for proxy in expanded {
                if !proxies.iter().any(|known| known == proxy) {
                    proxies.push(proxy.to_owned());
                }
            }
        }

        proxies
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxies(setting: &str) -> Vec<String> {
        TrustedProxies {
            setting: setting.to_owned(),
        }
        .proxies()
    }

    #[test]
    fn cloudflare_expands_to_its_ranges() {
        assert_eq!(proxies("cloudflare"), CLOUDFLARE.map(str::to_owned).to_vec());
    }

    #[test]
    fn entries_are_trimmed_merged_and_deduplicated() {
        let trusted = proxies(" cloudflare , 10.0.0.0/8,,10.0.0.0/8, cloudflare ");

        assert_eq!(trusted.len(), CLOUDFLARE.len() + 1);
        assert_eq!(trusted.last().map(String::as_str), Some("10.0.0.0/8"));
    }

    #[test]
    fn a_star_trusts_everything_and_nothing_trusts_nothing() {
        assert_eq!(proxies(" * "), ["*"]);
        assert!(proxies("").is_empty());
        assert!(proxies(" , ").is_empty());
    }
}
