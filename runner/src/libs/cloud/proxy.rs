// This code is part of qrace
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE.txt file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

//! The HTTP proxy that the environment gives the websocket to the cloud, chosen as Python's
//! websockets does it: `ws_proxy`/`wss_proxy`, `socks_proxy`, `https_proxy`, and for a
//! ws:// address `http_proxy`, in either case, a lowercase name winning; `no_proxy` lists
//! the hosts and domains reached directly. `all_proxy` is not read, as websockets does not.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

/// The most bytes of a proxy's answer to a CONNECT that are read
const MAX_RESPONSE: usize = 64 * 1024;

/// A connection to the websocket server, directly or through a proxy
// a name for anything that can be read and written like a socket, so that the plain and the
// TLS connections can both be one `Box<dyn Stream>`
pub(crate) trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// The proxy settings of the environment
#[derive(Debug, Clone, Default)]
pub struct Proxies(BTreeMap<String, String>);

/// A proxy's address
#[derive(Debug, PartialEq, Eq)]
struct Proxy {
    is_tls: bool,
    host: String,
    port: u16,
    /// `user:password`, as written in the address
    credentials: Option<String>,
}

/// A `*_proxy` variable
struct ProxyVariable {
    /// what its name has before `_proxy`, in lowercase
    scheme: String,
    is_lowercase: bool,
    value: String,
}

impl Proxies {
    /// The settings of these variables, as Python's urllib reads them
    pub fn from_vars(vars: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut variables = Vec::new();
        for (name, value) in vars {
            if let Some(variable) = parse_variable(&name, value) {
                variables.push(variable);
            }
        }
        let mut proxies = BTreeMap::new();
        for variable in &variables {
            if !variable.value.is_empty() {
                proxies.insert(variable.scheme.clone(), variable.value.clone());
            }
        }
        apply_lowercase_variables(&mut proxies, &variables);
        Self(proxies)
    }

    /// The settings of this process's environment
    pub fn from_environment() -> Self {
        Self::from_vars(std::env::vars_os().filter_map(|(name, value)| {
            Some((name.into_string().ok()?, value.into_string().ok()?))
        }))
    }

    /// The proxy of a websocket to `host:port`, if any
    fn get(&self, host: &str, port: u16, is_secure: bool) -> Option<&str> {
        if self.is_bypassed(host, port) {
            return None;
        }
        let schemes: &[&str] = if is_secure {
            &["wss", "socks", "https"]
        } else {
            &["ws", "socks", "https", "http"]
        };
        for scheme in schemes {
            if let Some(address) = self.0.get(*scheme) {
                return Some(address);
            }
        }
        None
    }

    /// Whether `no_proxy` has the host reached directly
    fn is_bypassed(&self, host: &str, port: u16) -> bool {
        let Some(no_proxy) = self.0.get("no") else {
            return false;
        };
        if no_proxy == "*" {
            return true;
        }
        let host = host.to_lowercase();
        let with_port = format!("{host}:{port}");
        no_proxy
            .split(',')
            .any(|name| is_named_by(name, &host, &with_port))
    }
}

/// Opens a connection to the websocket server, through the environment's proxy if it
/// gives one
pub(crate) async fn open_stream(
    proxies: &Proxies,
    host: &str,
    port: u16,
    is_secure: bool,
) -> Result<Box<dyn Stream>, String> {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let Some(address) = proxies.get(host, port, is_secure) else {
        return Ok(Box::new(open_tcp(host, port).await?));
    };
    let proxy = parse(address)?;
    let mut stream = open_proxy_stream(&proxy).await?;
    request_tunnel(&mut stream, &proxy, host, port, is_secure).await?;
    Ok(stream)
}

/// The variable of this name and value, if it is a `*_proxy` one
fn parse_variable(name: &str, value: String) -> Option<ProxyVariable> {
    let start = name.len().checked_sub("_proxy".len())?;
    let suffix = name.get(start..)?;
    if start == 0 || !suffix.eq_ignore_ascii_case("_proxy") {
        return None;
    }
    Some(ProxyVariable {
        scheme: name[..start].to_lowercase(),
        is_lowercase: suffix == "_proxy",
        value,
    })
}

/// Lets the variables named `*_proxy` win over the others, and clear what they set to nothing
fn apply_lowercase_variables(proxies: &mut BTreeMap<String, String>, variables: &[ProxyVariable]) {
    for variable in variables {
        if !variable.is_lowercase {
            continue;
        }
        if variable.value.is_empty() {
            proxies.remove(&variable.scheme);
        } else {
            proxies.insert(variable.scheme.clone(), variable.value.clone());
        }
    }
}

/// Whether an entry of `no_proxy` names the host, or a domain it is in
fn is_named_by(entry: &str, host: &str, host_with_port: &str) -> bool {
    let name = entry.trim().trim_start_matches('.').to_lowercase();
    if name.is_empty() {
        return false;
    }
    let domain = format!(".{name}");
    [host, host_with_port]
        .into_iter()
        .any(|host| host == name || host.ends_with(&domain))
}

/// A TCP connection to `host:port`
async fn open_tcp(host: &str, port: u16) -> Result<TcpStream, String> {
    TcpStream::connect((host, port)).await.map_err(describe)
}

/// The error as the words that say it, for a failure to carry
fn describe(error: impl Display) -> String {
    error.to_string()
}

/// The proxy written as an `http` or `https` address
fn parse(address: &str) -> Result<Proxy, String> {
    let (scheme, rest) = split_scheme(address)?;
    let authority = strip_path(address, rest)?;
    let (user_info, host_port) = match authority.rsplit_once('@') {
        Some((user_info, host_port)) => (Some(user_info), host_port),
        None => (None, authority),
    };
    let (host, port) = match split_port(host_port) {
        Some((host, port)) if !host.is_empty() => (host, port),
        _ => return Err(refuse_proxy(address, "hostname isn't provided")),
    };
    let is_tls = scheme == "https";
    let port = read_port(address, port, is_tls)?;
    if user_info.is_some_and(|user_info| !user_info.contains(':')) {
        return Err(refuse_proxy(address, "username provided without password"));
    }
    Ok(Proxy {
        is_tls,
        host: host.to_lowercase(),
        port,
        credentials: user_info.map(str::to_owned),
    })
}

/// The scheme of a proxy's address, `http` or `https`, and what follows its `://`
fn split_scheme(address: &str) -> Result<(String, &str), String> {
    let Some((scheme, rest)) = address.split_once("://") else {
        let scheme = match address.split_once(':') {
            Some((scheme, _)) => scheme,
            None => "",
        };
        return Err(refuse_scheme(address, scheme));
    };
    let scheme = scheme.to_lowercase();
    if scheme.starts_with("socks") {
        return Err(format!(
            "connecting through a SOCKS proxy is not supported: {address}"
        ));
    }
    if scheme != "http" && scheme != "https" {
        return Err(refuse_scheme(address, &scheme));
    }
    Ok((scheme, rest))
}

/// The error of an address of a scheme no proxy has
fn refuse_scheme(address: &str, scheme: &str) -> String {
    refuse_proxy(address, &format!("scheme {scheme} isn't supported"))
}

/// The error of an address that names no proxy
fn refuse_proxy(address: &str, reason: &str) -> String {
    format!("{address} isn't a valid proxy: {reason}")
}

/// The user and host of an address, which may have no more than a `/` after them
fn strip_path<'a>(address: &str, rest: &'a str) -> Result<&'a str, String> {
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if !matches!(tail, "" | "/") {
        return Err(refuse_proxy(
            address,
            "path, query or fragment is meaningless",
        ));
    }
    Ok(authority)
}

/// The host and the port of `host:port`, an IPv6 host being in brackets; none for a
/// bracket that is not closed
fn split_port(host_port: &str) -> Option<(&str, Option<&str>)> {
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let (host, after) = bracketed.split_once(']')?;
        return Some((host, after.strip_prefix(':')));
    }
    match host_port.split_once(':') {
        Some((host, port)) => Some((host, Some(port))),
        None => Some((host_port, None)),
    }
}

/// The port an address writes, or the one of its scheme
fn read_port(address: &str, port: Option<&str>, is_tls: bool) -> Result<u16, String> {
    match port {
        None | Some("") => Ok(get_default_port(is_tls)),
        Some(port) => port
            .parse()
            .map_err(|_| refuse_proxy(address, &format!("port {port} is not a port"))),
    }
}

/// The port of an address that writes none
fn get_default_port(is_secure: bool) -> u16 {
    if is_secure { 443 } else { 80 }
}

/// A connection to the proxy itself, in TLS if its address is `https`
async fn open_proxy_stream(proxy: &Proxy) -> Result<Box<dyn Stream>, String> {
    let stream = open_tcp(&proxy.host, proxy.port).await?;
    if proxy.is_tls {
        Ok(Box::new(wrap_in_tls(stream, &proxy.host).await?))
    } else {
        Ok(Box::new(stream))
    }
}

// the builder is deprecated for one that names a provider, whose ring provider is
// deprecated too: ring is the one provider this build has
/// The connection in TLS, the server checked against the system's certificates
#[allow(deprecated)]
async fn wrap_in_tls(stream: TcpStream, host: &str) -> Result<impl Stream + use<>, String> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    let config = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(host.to_owned()).map_err(describe)?;
    TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .map_err(describe)
}

/// Asks the proxy to connect the stream to `host:port`
async fn request_tunnel(
    stream: &mut Box<dyn Stream>,
    proxy: &Proxy,
    host: &str,
    port: u16,
    is_secure: bool,
) -> Result<(), String> {
    let request = get_connect_request(proxy, host, port, is_secure);
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(describe)?;
    stream.flush().await.map_err(describe)?;
    read_proxy_response(stream).await
}

/// The request that asks the proxy to connect to `host:port`
fn get_connect_request(proxy: &Proxy, host: &str, port: u16, is_secure: bool) -> String {
    let target = format_authority(host, port);
    let host_header = if port == get_default_port(is_secure) {
        target[..target.rfind(':').unwrap_or(target.len())].to_owned()
    } else {
        target.clone()
    };
    let mut request = format!(
        "CONNECT {target} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: qrace-runner/{}\r\n",
        env!("CARGO_PKG_VERSION")
    );
    if let Some(credentials) = &proxy.credentials {
        request.push_str(&format!(
            "Proxy-Authorization: Basic {}\r\n",
            STANDARD.encode(credentials)
        ));
    }
    request.push_str("\r\n");
    request
}

/// `host:port`, an IPv6 host in brackets
fn format_authority(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// Reads the proxy's answer, a byte at a time so as to take none of what follows it
async fn read_proxy_response(stream: &mut (impl AsyncRead + Unpin)) -> Result<(), String> {
    let invalid = || "did not receive a valid HTTP response from proxy".to_owned();
    let mut response = Vec::new();
    while !response.ends_with(b"\r\n\r\n") {
        if response.len() >= MAX_RESPONSE {
            return Err(invalid());
        }
        response.push(stream.read_u8().await.map_err(|_| invalid())?);
    }
    let status = parse_status_code(&response).ok_or_else(invalid)?;
    if !(200..300).contains(&status) {
        return Err(format!("proxy rejected connection: HTTP {status}"));
    }
    Ok(())
}

/// The status code of an answer of HTTP/1.0 or 1.1
fn parse_status_code(response: &[u8]) -> Option<u16> {
    let rest = match response.strip_prefix(b"HTTP/1.1 ") {
        Some(rest) => rest,
        None => response.strip_prefix(b"HTTP/1.0 ")?,
    };
    std::str::from_utf8(rest.get(..3)?).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The settings of these variables
    fn proxies(vars: &[(&str, &str)]) -> Proxies {
        Proxies::from_vars(
            vars.iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        )
    }

    #[test]
    fn the_variables_of_each_kind_of_address_are_read_in_order() {
        let all = proxies(&[
            ("HTTP_PROXY", "http://http"),
            ("Https_Proxy", "http://https"),
            ("ALL_PROXY", "http://all"),
        ]);
        assert_eq!(all.get("cloud", 80, false), Some("http://https"));
        assert_eq!(all.get("cloud", 443, true), Some("http://https"));
        assert_eq!(
            proxies(&[("http_proxy", "http://http")]).get("cloud", 80, false),
            Some("http://http")
        );
        assert_eq!(
            proxies(&[("http_proxy", "http://http")]).get("cloud", 443, true),
            None
        );
        assert_eq!(
            proxies(&[("all_proxy", "http://all")]).get("cloud", 80, false),
            None
        );
        let ws = proxies(&[("WS_PROXY", "http://ws"), ("https_proxy", "http://https")]);
        assert_eq!(ws.get("cloud", 80, false), Some("http://ws"));
    }

    #[test]
    fn a_lowercase_name_wins_and_clears_when_empty() {
        let both = [
            ("HTTPS_PROXY", "http://upper"),
            ("https_proxy", "http://lower"),
        ];
        assert_eq!(proxies(&both).get("cloud", 80, false), Some("http://lower"));
        let cleared = [("HTTPS_PROXY", "http://upper"), ("https_proxy", "")];
        assert_eq!(proxies(&cleared).get("cloud", 80, false), None);
    }

    #[test]
    fn no_proxy_lists_hosts_and_domains_reached_directly() {
        let settings = proxies(&[
            ("https_proxy", "http://proxy"),
            ("no_proxy", " .example.com, localhost ,cloud:81"),
        ]);
        for (host, port, bypassed) in [
            ("example.com", 80, true),
            ("a.EXAMPLE.com", 80, true),
            ("badexample.com", 80, false),
            ("localhost", 80, true),
            ("cloud", 81, true),
            ("cloud", 80, false),
        ] {
            assert_eq!(
                settings.get(host, port, false).is_none(),
                bypassed,
                "{host}:{port}"
            );
        }
        let everything = proxies(&[("https_proxy", "http://proxy"), ("NO_PROXY", "*")]);
        assert_eq!(everything.get("cloud", 80, false), None);
    }

    #[test]
    fn a_proxys_address_is_read_as_websockets_reads_it() {
        assert_eq!(
            parse("http://User:p%40ss@Proxy.example/"),
            Ok(Proxy {
                is_tls: false,
                host: "proxy.example".to_owned(),
                port: 80,
                credentials: Some("User:p%40ss".to_owned()),
            })
        );
        let tls = parse("https://[::1]").unwrap();
        assert_eq!(
            (tls.host.as_str(), tls.port, tls.is_tls),
            ("::1", 443, true)
        );
        for (address, reason) in [
            ("proxy:3128", "scheme proxy isn't supported"),
            ("ftp://proxy", "scheme ftp isn't supported"),
            ("http://", "hostname isn't provided"),
            ("http://proxy/path", "is meaningless"),
            ("http://user@proxy", "username provided without password"),
            ("socks5h://proxy:1080", "SOCKS"),
        ] {
            let error = parse(address).unwrap_err();
            assert!(error.contains(reason), "{address}: {error}");
        }
    }
}
