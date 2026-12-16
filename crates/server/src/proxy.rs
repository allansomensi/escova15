//! The client's address behind reverse proxies (for the per-IP caps).
//!
//! Every proxy appends the address it received the connection from to
//! `X-Forwarded-For`, so the entries on the left are whatever the client sent and can be
//! forged, while the right-most entries were written by our own proxies. On Render a
//! request crosses Cloudflare's edge and then Render's load balancer: the header reads
//! `<anything the client sent>, <client>, <Cloudflare edge>` and the TCP peer is
//! Render's internal proxy. Taking the right-most entry blindly would therefore give a
//! Cloudflare address shared by everybody behind that edge.
//!
//! [`client_ip`] starts from the TCP peer and, while the current hop is a proxy of ours,
//! steps one entry to the left. Proxies are: loopback, private, link-local and
//! carrier-grade NAT addresses (internal load balancers, Docker networks), one hop of
//! Cloudflare's published ranges (the edge that connected to Render; a second Cloudflare
//! hop would be a client using Cloudflare's network, e.g. a Worker, and counts as that
//! client) and the ranges in `TRUSTED_PROXIES`. The first other address is the client;
//! it cannot be forged because a proxy of ours wrote it. Without a usable header the
//! peer address is used.

use std::net::{IpAddr, SocketAddr};

use axum::http::HeaderMap;

/// Cloudflare's published edge ranges (<https://www.cloudflare.com/ips/>).
pub const CLOUDFLARE: &[&str] = &[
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

/// An address range such as `10.0.0.0/8` (a bare address is a single-address range).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IpNet {
    addr: IpAddr,
    prefix: u8,
}

impl IpNet {
    pub fn parse(s: &str) -> Option<IpNet> {
        let s = s.trim();
        let (addr, prefix) = match s.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (s, None),
        };
        let addr = addr.parse::<IpAddr>().ok()?.to_canonical();
        let bits = if addr.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) => p.parse::<u8>().ok().filter(|&p| p <= bits)?,
            None => bits,
        };
        Some(IpNet { addr, prefix })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        let same = |net: u128, ip: u128, bits: u32| {
            let host = bits - u32::from(self.prefix);
            host >= bits || net >> host == ip >> host
        };
        match (self.addr, ip.to_canonical()) {
            (IpAddr::V4(n), IpAddr::V4(a)) => same(u32::from(n).into(), u32::from(a).into(), 32),
            (IpAddr::V6(n), IpAddr::V6(a)) => same(n.into(), a.into(), 128),
            _ => false,
        }
    }
}

/// Addresses that never belong to a client on the Internet: our own network.
fn is_internal(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [o0, o1, ..] = a.octets();
            a.is_loopback()
                || a.is_private()
                || a.is_link_local()
                || a.is_unspecified()
                || (o0 == 100 && o1 & 0xc0 == 64) // 100.64.0.0/10, carrier-grade NAT
        }
        IpAddr::V6(a) => {
            a.is_loopback()
                || a.is_unspecified()
                || a.is_unique_local()
                || a.is_unicast_link_local()
        }
    }
}

fn cloudflare() -> &'static [IpNet] {
    static NETS: std::sync::LazyLock<Vec<IpNet>> =
        std::sync::LazyLock::new(|| CLOUDFLARE.iter().filter_map(|s| IpNet::parse(s)).collect());
    &NETS
}

/// One `X-Forwarded-For` entry: an address, possibly with a port.
fn parse_hop(raw: &[u8]) -> Option<IpAddr> {
    let s = std::str::from_utf8(raw).ok()?.trim();
    s.parse::<IpAddr>()
        .or_else(|_| s.parse::<SocketAddr>().map(|a| a.ip()))
        .ok()
        .map(|ip| ip.to_canonical())
}

/// The client's address: the right-most `X-Forwarded-For` entry not added by one of our
/// proxies (see the module documentation), else the TCP peer.
pub fn client_ip(headers: &HeaderMap, peer: SocketAddr, trusted: &[IpNet]) -> IpAddr {
    let mut ip = peer.ip().to_canonical();
    let mut cloudflare_hop = false;
    let hops = headers
        .get_all("x-forwarded-for")
        .iter()
        .rev()
        .flat_map(|v| v.as_bytes().rsplit(|&b| b == b','));
    for hop in hops {
        let proxy = if is_internal(ip) || trusted.iter().any(|n| n.contains(ip)) {
            true
        } else if !cloudflare_hop && cloudflare().iter().any(|n| n.contains(ip)) {
            cloudflare_hop = true;
            true
        } else {
            false
        };
        if !proxy {
            break;
        }
        match parse_hop(hop) {
            Some(h) => ip = h,
            None => break,
        }
    }
    ip
}

/// The key the per-IP limits count by: the address itself for IPv4, its /64 network for
/// IPv6, since one subscriber is usually given a whole /64 and could otherwise rotate
/// through endless addresses to dodge the limits.
pub fn ip_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(std::net::Ipv6Addr::from(u128::from(v6) & !((1u128 << 64) - 1))),
        v4 => v4,
    }
}

/// The wider network an address belongs to, for the limits that must also hold against a
/// whole site: the /48 of an IPv6 address (a site is usually given one, which holds 65 536
/// networks of /64), the address itself for IPv4.
pub fn site_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(std::net::Ipv6Addr::from(u128::from(v6) & !((1u128 << 80) - 1))),
        v4 => v4,
    }
}

/// Whether a peer may sit at a table on the local network served at `local`: an address of
/// a private network (loopback, private, link-local, carrier-grade NAT such as a VPN's, an
/// IPv6 unique local address), or one in the same network as the table's own address (a /24,
/// or an IPv6 /64) for local networks that use public addresses. Anything else is a stranger
/// on the internet who reached the host's open port.
pub fn is_local_peer(peer: IpAddr, local: Option<IpAddr>) -> bool {
    let peer = peer.to_canonical();
    if is_internal(peer) {
        return true;
    }
    let same_net = |a: IpAddr, b: IpAddr| match (a, b) {
        (IpAddr::V4(a), IpAddr::V4(b)) => a.octets()[..3] == b.octets()[..3],
        (IpAddr::V6(a), IpAddr::V6(b)) => u128::from(a) >> 64 == u128::from(b) >> 64,
        _ => false,
    };
    local.map(|l| l.to_canonical()).is_some_and(|l| !l.is_unspecified() && same_net(peer, l))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn sites_and_local_peers() {
        assert_eq!(site_key(ip("2001:db8:1:2:aaaa::1")), ip("2001:db8:1::"));
        assert_eq!(site_key(ip("2001:db8:1:ffff::1")), site_key(ip("2001:db8:1:2::1")));
        assert_eq!(site_key(ip("198.51.100.7")), ip("198.51.100.7"));
        let host = Some(ip("192.168.1.10"));
        for p in ["192.168.1.20", "10.0.0.3", "127.0.0.1", "169.254.3.4", "100.100.1.1", "fd00::5", "fe80::1", "::ffff:192.168.0.9"] {
            assert!(is_local_peer(ip(p), host), "{p}");
        }
        for p in ["8.8.8.8", "2001:db8::1", "198.51.100.7"] {
            assert!(!is_local_peer(ip(p), host), "{p}");
        }
        // a network with public addresses: the host's own /24 or /64 only
        assert!(is_local_peer(ip("198.51.100.7"), Some(ip("198.51.100.200"))));
        assert!(!is_local_peer(ip("198.51.101.7"), Some(ip("198.51.100.200"))));
        assert!(is_local_peer(ip("2001:db8:0:1::99"), Some(ip("2001:db8:0:1::5"))));
        assert!(!is_local_peer(ip("2001:db8:0:2::99"), Some(ip("2001:db8:0:1::5"))));
        assert!(!is_local_peer(ip("198.51.100.7"), Some(ip("0.0.0.0"))));
    }

    #[test]
    fn limits_count_ipv6_by_network() {
        assert_eq!(ip_key(ip("2001:db8:1:2:aaaa:bbbb:cccc:dddd")), ip("2001:db8:1:2::"));
        assert_eq!(ip_key(ip("2001:db8:1:2::1")), ip_key(ip("2001:db8:1:2:ffff::9")));
        assert_ne!(ip_key(ip("2001:db8:1:2::1")), ip_key(ip("2001:db8:1:3::1")));
        assert_eq!(ip_key(ip("198.51.100.7")), ip("198.51.100.7"));
        assert_eq!(ip_key(ip("::ffff:192.0.2.7")), ip("192.0.2.7"));
    }

    fn with(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append("x-forwarded-for", v.parse().unwrap());
        }
        h
    }

    #[test]
    fn ranges() {
        let n = IpNet::parse("104.16.0.0/13").unwrap();
        assert!(n.contains(ip("104.22.17.40")));
        assert!(!n.contains(ip("104.24.0.1")));
        assert!(n.contains(ip("::ffff:104.16.0.1")));
        let v6 = IpNet::parse("2a06:98c0::/29").unwrap();
        assert!(v6.contains(ip("2a06:98c7::1")));
        assert!(!v6.contains(ip("2a06:98c8::1")));
        assert!(IpNet::parse("0.0.0.0/0").unwrap().contains(ip("8.8.8.8")));
        assert!(IpNet::parse("1.2.3.4").unwrap().contains(ip("1.2.3.4")));
        assert!(!IpNet::parse("1.2.3.4").unwrap().contains(ip("1.2.3.5")));
        assert_eq!(IpNet::parse("1.2.3.4/33"), None);
        assert_eq!(IpNet::parse("nope"), None);
        assert_eq!(cloudflare().len(), CLOUDFLARE.len());
    }

    #[test]
    fn forwarded_ip() {
        let render: SocketAddr = "10.21.157.68:5000".parse().unwrap();
        let none: &[IpNet] = &[];
        // no header: the peer
        assert_eq!(
            client_ip(&HeaderMap::new(), render, none),
            ip("10.21.157.68")
        );
        let mapped: SocketAddr = "[::ffff:192.0.2.7]:1".parse().unwrap();
        assert_eq!(client_ip(&HeaderMap::new(), mapped, none), ip("192.0.2.7"));
        // Render behind Cloudflare: client, then the Cloudflare edge
        let h = with(&["99.61.165.29, 104.22.17.40"]);
        assert_eq!(client_ip(&h, render, none), ip("99.61.165.29"));
        // forged entries on the left are ignored
        let h = with(&["6.6.6.6, 99.61.165.29, 104.22.17.40"]);
        assert_eq!(client_ip(&h, render, none), ip("99.61.165.29"));
        let h = with(&["6.6.6.6", "99.61.165.29, 104.22.17.40"]);
        assert_eq!(client_ip(&h, render, none), ip("99.61.165.29"));
        // a second Cloudflare hop is a client using Cloudflare's network
        let h = with(&["6.6.6.6, 2a06:98c0:3600::103, 104.22.17.40"]);
        assert_eq!(client_ip(&h, render, none), ip("2a06:98c0:3600::103"));
        // a single proxy that appends the client
        let h = with(&["203.0.113.9, 198.51.100.7"]);
        assert_eq!(client_ip(&h, render, none), ip("198.51.100.7"));
        // ports and IPv6
        let h = with(&["[2001:db8::5]:4433"]);
        assert_eq!(client_ip(&h, render, none), ip("2001:db8::5"));
        // garbage written by a client is never reached; garbage at the end stops the walk
        let mut h = HeaderMap::new();
        h.append(
            "x-forwarded-for",
            axum::http::HeaderValue::from_bytes(b"\xffgarbage, 198.51.100.7").unwrap(),
        );
        assert_eq!(client_ip(&h, render, none), ip("198.51.100.7"));
        let h = with(&["garbage"]);
        assert_eq!(client_ip(&h, render, none), ip("10.21.157.68"));
        let h = with(&["198.51.100.7, garbage, 104.22.17.40"]);
        assert_eq!(client_ip(&h, render, none), ip("104.22.17.40"));
        // a public peer is a client talking to us directly: the header is ignored
        let public: SocketAddr = "198.51.100.20:1234".parse().unwrap();
        let h = with(&["203.0.113.9"]);
        assert_eq!(client_ip(&h, public, none), ip("198.51.100.20"));
        // unless the operator trusts it
        let trusted = [IpNet::parse("198.51.100.0/24").unwrap()];
        assert_eq!(client_ip(&h, public, &trusted), ip("203.0.113.9"));
    }
}
