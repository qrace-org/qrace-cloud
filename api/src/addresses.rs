// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! Whom a request is from.

use std::net::{IpAddr, Ipv6Addr};

use axum::http::HeaderMap;

/// Finds the address of the one who sent a request, which a proxy adds to the header `x-forwarded-for`.
///
/// Anyone can write that header. So it is read from its end, where the proxies wrote, up to the first address that is no
/// trusted proxy.
pub fn find_client(peer: IpAddr, headers: &HeaderMap, trusted_proxies: &[IpAddr]) -> IpAddr {
    let mut client = peer.to_canonical();
    let values: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    let mut hops = values.iter().flat_map(|value| value.split(',')).rev();
    while trusted_proxies.contains(&client) {
        match hops.next().map(|hop| hop.trim().parse::<IpAddr>()) {
            Some(Ok(address)) => client = address.to_canonical(),
            _ => break,
        }
    }
    client
}

/// The network that an address is of, as far as one person has all of it: with IPv6, that is every address with the same
/// first half.
pub fn get_network(address: IpAddr) -> IpAddr {
    const HOST: u128 = u64::MAX as u128;
    match address {
        IpAddr::V4(_) => address,
        IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() & !HOST).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROXY: &str = "10.0.0.1";

    fn find(peer: &str, forwarded: &str) -> String {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", forwarded.parse().unwrap());
        find_client(peer.parse().unwrap(), &headers, &[PROXY.parse().unwrap()]).to_string()
    }

    #[test]
    fn a_trusted_proxy_says_whom_a_request_is_from() {
        assert_eq!(find(PROXY, "203.0.113.7"), "203.0.113.7");
    }

    #[test]
    fn nobody_else_does() {
        assert_eq!(find("203.0.113.7", "198.51.100.1"), "203.0.113.7");
        assert_eq!(find(PROXY, "198.51.100.1, 203.0.113.7"), "203.0.113.7");
    }

    #[test]
    fn a_header_without_an_address_leaves_the_proxy() {
        assert_eq!(find(PROXY, "unknown"), PROXY);
    }

    #[test]
    fn whoever_has_many_addresses_is_counted_once() {
        let find = |address: &str| get_network(address.parse().unwrap()).to_string();

        assert_eq!(find("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::");
        assert_eq!(find("203.0.113.7"), "203.0.113.7");
    }
}
