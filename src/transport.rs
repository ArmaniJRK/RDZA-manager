use crate::format;
use reqwest::blocking::Client;

pub(crate) fn valid_tor_proxy(value: &str) -> bool {
    let Some(authority) = value.strip_prefix("socks5h://") else { return false; };
    if authority.is_empty() || authority.contains(['/', '?', '#', '@', ' ']) { return false; }
    let Some((host, port)) = authority.rsplit_once(':') else { return false; };
    let valid_host = if host.starts_with('[') && host.ends_with(']') {
        host.len() > 2
    } else {
        !host.is_empty() && !host.contains(':')
    };
    valid_host && port.parse::<u16>().is_ok_and(|port| port > 0)
}

pub(crate) fn tor_settings(config: &format::Document) -> (bool, String) {
    let section = config.block("transport");
    let enabled = section.and_then(|block| block.get_bool("tor")).unwrap_or(false);
    let proxy = std::env::var("RDZA_TOR_PROXY").ok().or_else(|| {
        section.and_then(|block| block.get_str("proxy")).map(str::to_owned)
    }).unwrap_or_else(|| "socks5h://127.0.0.1:9050".into());
    (enabled, proxy)
}

pub(crate) fn client(config: &format::Document) -> Result<Client, String> {
    let (enabled, proxy) = tor_settings(config);
    let mut builder = Client::builder().user_agent(concat!("cola/", env!("CARGO_PKG_VERSION")));
    if enabled {
        if !valid_tor_proxy(&proxy) {
            return Err("Tor proxy must use socks5h:// so DNS lookups also go through Tor".into());
        }
        let proxy = reqwest::Proxy::all(&proxy).map_err(|e| format!("invalid Tor SOCKS proxy: {e}"))?;
        builder = builder.proxy(proxy);
    }
    builder.build().map_err(|e| e.to_string())
}
