//! HTTP/1.0, the client's half (RFC 1945): read a URL, write a GET, read the
//! status line and headers of what comes back, and find where the body
//! ends.
//!
//! 1.0 on purpose. It asks the server to close the connection when it has
//! finished, so the end of the body is the end of the connection, and
//! nothing has to be pipelined or kept alive. A server may still answer with
//! a length, or in chunks (some do whatever they are asked), and both are
//! understood.
//!
//! Only `http`. `https` is TLS inside TCP, and TLS is not here: the URL
//! parser says so by name rather than send a plaintext request to a port
//! that wants a handshake.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Url {
    pub host: String,
    pub port: u16,
    /// Path and query, starting with a slash.
    pub path: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlError {
    Empty,
    /// `https`: wants TLS, which this does not speak.
    Https,
    /// Some scheme other than `http`.
    Scheme,
    /// A host that is not a name or an address (IPv6 literals, spaces, and
    /// control characters included).
    Host,
    Port,
}

/// Read `[http://]host[:port][/path]`. A URL is a line of text from a person
/// and goes into a request line, so anything that could end the line, or
/// start another, is refused rather than escaped.
pub fn parse_url(text: &str) -> Result<Url, UrlError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(UrlError::Empty);
    }
    if text.bytes().any(|b| b <= b' ' || b == 0x7f) || !text.is_ascii() {
        return Err(UrlError::Host);
    }
    let rest = match text.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") => rest,
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("https") => return Err(UrlError::Https),
        Some(_) => return Err(UrlError::Scheme),
        None => text,
    };
    // A fragment is for the client, not the server.
    let rest = rest.split('#').next().unwrap_or("");
    let (authority, path) = match rest.find(['/', '?']) {
        Some(at) if rest.as_bytes()[at] == b'/' => (&rest[..at], rest[at..].to_string()),
        Some(at) => (&rest[..at], alloc::format!("/{}", &rest[at..])),
        None => (rest, String::from("/")),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return Err(UrlError::Port);
            }
            match port.parse::<u16>() {
                Ok(0) | Err(_) => return Err(UrlError::Port),
                Ok(port) => (host, port),
            }
        }
        None => (authority, 80),
    };
    if host.is_empty() || host.contains(['@', '[', ']', ':']) {
        return Err(UrlError::Host);
    }
    Ok(Url { host: host.to_string(), port, path })
}

/// The request for `url`.
pub fn request(url: &Url) -> String {
    let host = if url.port == 80 {
        url.host.clone()
    } else {
        alloc::format!("{}:{}", url.host, url.port)
    };
    alloc::format!(
        "GET {} HTTP/1.0\r\nHost: {host}\r\nUser-Agent: CorrodeOS\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        url.path
    )
}

/// What the status line and headers say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    pub status: u16,
    pub reason: String,
    pub content_length: Option<usize>,
    pub chunked: bool,
    pub location: Option<String>,
    pub content_type: Option<String>,
    /// Bytes the head takes, up to and including the blank line.
    pub len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// Not an HTTP status line.
    Status,
    /// Chunks that do not add up.
    Chunks,
}

/// Read the head of a response. `Ok(None)` means more bytes are needed.
pub fn parse_head(raw: &[u8]) -> Result<Option<Head>, Bad> {
    let Some(end) = raw.windows(4).position(|w| w == b"\r\n\r\n") else {
        // A head that is never going to end must not be waited for: a few
        // kilobytes is a head too long to be one.
        return if raw.len() > 16 * 1024 { Err(Bad::Status) } else { Ok(None) };
    };
    let head = core::str::from_utf8(&raw[..end]).map_err(|_| Bad::Status)?;
    let mut lines = head.split("\r\n");
    let status_line = lines.next().ok_or(Bad::Status)?;
    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().ok_or(Bad::Status)?;
    if !version.starts_with("HTTP/1.") {
        return Err(Bad::Status);
    }
    let status: u16 = parts.next().and_then(|s| s.parse().ok()).filter(|s| (100..600).contains(s)).ok_or(Bad::Status)?;
    let mut out = Head {
        status,
        reason: parts.next().unwrap_or("").to_string(),
        len: end + 4,
        ..Head::default()
    };
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        if name.eq_ignore_ascii_case("content-length") {
            out.content_length = value.parse().ok();
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            out.chunked = value.to_ascii_lowercase().contains("chunked");
        } else if name.eq_ignore_ascii_case("location") {
            out.location = Some(value.to_string());
        } else if name.eq_ignore_ascii_case("content-type") {
            out.content_type = Some(value.to_string());
        }
    }
    Ok(Some(out))
}

/// Whether the body is all there, going by what the head says. Without a
/// length or chunks the body ends when the connection does, and this says
/// no.
pub fn is_complete(head: &Head, body: &[u8]) -> bool {
    if head.chunked {
        return dechunk(body).is_ok_and(|(_, done)| done);
    }
    // These have no body, whatever else the headers say.
    if head.status == 204 || head.status == 304 || head.status / 100 == 1 {
        return true;
    }
    head.content_length.is_some_and(|len| body.len() >= len)
}

/// The body of a chunked response, and whether its last chunk has been
/// seen. What is there so far is returned either way.
pub fn dechunk(mut raw: &[u8]) -> Result<(Vec<u8>, bool), Bad> {
    let mut body = Vec::new();
    loop {
        let Some(line_end) = raw.windows(2).position(|w| w == b"\r\n") else {
            return Ok((body, false));
        };
        let size_text = core::str::from_utf8(&raw[..line_end]).map_err(|_| Bad::Chunks)?;
        // Extensions follow a semicolon, and are not wanted.
        let size_text = size_text.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16).map_err(|_| Bad::Chunks)?;
        raw = &raw[line_end + 2..];
        if size == 0 {
            return Ok((body, true));
        }
        if raw.len() < size + 2 {
            // The chunk is only partly here: keep what is.
            body.extend_from_slice(&raw[..raw.len().min(size)]);
            return Ok((body, false));
        }
        if &raw[size..size + 2] != b"\r\n" {
            return Err(Bad::Chunks);
        }
        body.extend_from_slice(&raw[..size]);
        raw = &raw[size + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        parse_url(text).unwrap()
    }

    #[test]
    fn urls_are_read_with_their_defaults() {
        assert_eq!(url("example.com"), Url { host: "example.com".into(), port: 80, path: "/".into() });
        assert_eq!(url("http://example.com/a/b?c=d#top"), Url { host: "example.com".into(), port: 80, path: "/a/b?c=d".into() });
        assert_eq!(url("HTTP://10.0.2.2:8000/x"), Url { host: "10.0.2.2".into(), port: 8000, path: "/x".into() });
        assert_eq!(url("example.com?q=1"), Url { host: "example.com".into(), port: 80, path: "/?q=1".into() });
        assert_eq!(url("  example.com  ").host, "example.com");
    }

    #[test]
    fn https_and_other_schemes_are_named_not_attempted() {
        assert_eq!(parse_url("https://example.com"), Err(UrlError::Https));
        assert_eq!(parse_url("HTTPS://example.com"), Err(UrlError::Https));
        assert_eq!(parse_url("ftp://example.com"), Err(UrlError::Scheme));
    }

    #[test]
    fn urls_that_could_smuggle_a_line_or_name_no_host_are_refused() {
        for bad in ["", "   ", "a b", "example.com/a\r\nX: y", "example.com/\u{e9}", "http://", "http:///x", "user@example.com", "[::1]:80", "a:b:c", "\u{0}"] {
            assert!(parse_url(bad).is_err(), "{bad:?}");
        }
        for bad in ["example.com:", "example.com:0", "example.com:65536", "example.com:8o"] {
            assert_eq!(parse_url(bad), Err(UrlError::Port), "{bad:?}");
        }
    }

    #[test]
    fn a_request_names_the_host_and_asks_for_the_connection_to_close() {
        let text = request(&url("example.com/index.html"));
        assert!(text.starts_with("GET /index.html HTTP/1.0\r\nHost: example.com\r\n"));
        assert!(text.contains("\r\nConnection: close\r\n"));
        assert!(text.ends_with("\r\n\r\n"));
        assert!(request(&url("10.0.2.2:8000")).contains("Host: 10.0.2.2:8000\r\n"));
    }

    #[test]
    fn a_head_is_read_for_status_length_and_where_the_body_starts() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\ncontent-type: text/html; charset=utf-8\r\nLocation: /next\r\n\r\nhello";
        let head = parse_head(raw).unwrap().unwrap();
        assert_eq!((head.status, head.reason.as_str(), head.content_length), (200, "OK", Some(5)));
        assert_eq!(head.content_type.as_deref(), Some("text/html; charset=utf-8"));
        assert_eq!(head.location.as_deref(), Some("/next"));
        assert_eq!(&raw[head.len..], b"hello");
        assert!(!head.chunked);
    }

    #[test]
    fn a_head_that_has_not_all_arrived_is_waited_for_and_a_bad_one_is_refused() {
        assert_eq!(parse_head(b"HTTP/1.0 200 OK\r\nContent-Le"), Ok(None));
        assert_eq!(parse_head(b"SSH-2.0-OpenSSH\r\n\r\n"), Err(Bad::Status));
        assert_eq!(parse_head(b"HTTP/1.0 999 What\r\n\r\n"), Err(Bad::Status));
        assert_eq!(parse_head(b"HTTP/1.0 OK\r\n\r\n"), Err(Bad::Status));
        assert_eq!(parse_head(&alloc::vec![b'a'; 20_000]), Err(Bad::Status));
        // No reason phrase is fine.
        assert_eq!(parse_head(b"HTTP/1.0 204\r\n\r\n").unwrap().unwrap().status, 204);
    }

    #[test]
    fn a_body_is_complete_by_length_by_status_or_by_its_last_chunk() {
        let mut head = parse_head(b"HTTP/1.0 200 OK\r\nContent-Length: 5\r\n\r\n").unwrap().unwrap();
        assert!(!is_complete(&head, b"hell"));
        assert!(is_complete(&head, b"hello"));
        head.content_length = None;
        // Until the connection closes there is no knowing.
        assert!(!is_complete(&head, b"hello"));
        head.status = 304;
        assert!(is_complete(&head, b""));
    }

    #[test]
    fn chunks_are_joined_and_the_end_is_the_zero_chunk() {
        let (body, done) = dechunk(b"5\r\nhello\r\n6;ext=1\r\n world\r\n0\r\n\r\n").unwrap();
        assert_eq!(body, b"hello world");
        assert!(done);
        let (body, done) = dechunk(b"5\r\nhello\r\n6\r\n wo").unwrap();
        assert_eq!((body.as_slice(), done), (&b"hello wo"[..], false));
        assert_eq!(dechunk(b"zz\r\nhello\r\n"), Err(Bad::Chunks));
        assert_eq!(dechunk(b"5\r\nhelloXX"), Err(Bad::Chunks));
        let head = Head { status: 200, chunked: true, ..Head::default() };
        assert!(is_complete(&head, b"1\r\na\r\n0\r\n\r\n"));
        assert!(!is_complete(&head, b"1\r\na\r\n"));
    }
}
