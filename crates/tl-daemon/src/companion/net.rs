use std::net::IpAddr;
use std::process::Command;
use tl_core::companion::{AddressKind, CompanionAddress, TailnetInfo, address_kind};

/// The Mac's private-network addresses a phone can reach, from `ifconfig`.
pub fn addresses() -> Vec<(IpAddr, AddressKind)> {
    let out = Command::new("/sbin/ifconfig").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    parse_ifconfig(&out)
}

fn parse_ifconfig(text: &str) -> Vec<(IpAddr, AddressKind)> {
    let mut found: Vec<(IpAddr, AddressKind)> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if words.next() != Some("inet") {
            continue;
        }
        let Some(ip) = words.next().and_then(|w| w.parse::<IpAddr>().ok()) else { continue };
        if let Some(kind) = address_kind(ip)
            && !found.iter().any(|(seen, _)| *seen == ip)
        {
            found.push((ip, kind));
        }
    }
    found.sort_by_key(|(_, kind)| *kind == AddressKind::Tailscale);
    found
}

pub fn views(found: &[(IpAddr, AddressKind)], local_name: Option<&str>) -> Vec<CompanionAddress> {
    let mut out: Vec<CompanionAddress> = found.iter().map(|(ip, kind)| CompanionAddress { kind: *kind, host: ip.to_string() }).collect();
    if let Some(name) = local_name {
        out.push(CompanionAddress { kind: AddressKind::Lan, host: name.to_string() });
    }
    out
}

/// `name.local`, which keeps working when the Mac's address changes.
pub fn local_name() -> Option<String> {
    let out = Command::new("/usr/sbin/scutil").args(["--get", "LocalHostName"]).output().ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!name.is_empty() && out.status.success()).then(|| format!("{name}.local"))
}

fn tailscale_cli() -> Option<String> {
    ["/opt/homebrew/bin/tailscale", "/usr/local/bin/tailscale", "/Applications/Tailscale.app/Contents/MacOS/Tailscale"]
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
        .map(str::to_string)
}

/// Tailscale's name for this Mac when it is signed in; a phone on the same tailnet reaches it from anywhere.
pub fn tailnet(port: u16) -> Option<TailnetInfo> {
    let cli = tailscale_cli()?;
    let out = Command::new(&cli).args(["status", "--json"]).output().ok()?;
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    if json.get("BackendState").and_then(|v| v.as_str()) != Some("Running") {
        return None;
    }
    let name = json.pointer("/Self/DNSName").and_then(|v| v.as_str())?.trim_end_matches('.').to_string();
    if name.is_empty() {
        return None;
    }
    let bin = if cli.contains(".app/") { "tailscale".to_string() } else { cli };
    Some(TailnetInfo { name, serve: format!("{bin} serve --bg --https=443 https+insecure://localhost:{port}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_private_addresses_lan_first() {
        let text = "lo0: flags\n\tinet 127.0.0.1 netmask 0xff000000\nutun4:\n\tinet 100.119.105.55 --> 100.119.105.55\nen0:\n\tinet 192.168.0.76 netmask 0xffffff00\n\tinet6 fe80::1\nen1:\n\tinet 203.0.113.9 netmask 0xffffff00\n";
        let found = parse_ifconfig(text);
        assert_eq!(found.iter().map(|(ip, _)| ip.to_string()).collect::<Vec<_>>(), vec!["192.168.0.76", "100.119.105.55"]);
        assert_eq!(views(&found, Some("mac.local")).last().map(|a| a.host.as_str()), Some("mac.local"));
    }
}
