//! The terminal's network commands: `ifconfig`, `ping`, `nslookup` and
//! `fetch`.
//!
//! None of them does any networking. Each makes calls to the network
//! service through the one capability `grant net` puts in this terminal's
//! slots ([`app::GRANTED_NET`]), and says what comes back. Without that
//! capability there is nothing to call, and the command says how to get it.
//!
//! The calls are short because messages are: text goes over thirty-two bytes
//! at a time, and so does a page coming back. The terminal waits for each
//! call, which for a name or a page can be seconds, so it does not redraw
//! while one is out.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use corrode_netstack::{dotted, parse_ip, Ip};
use corrode_rt::abi::{app, net};
use corrode_rt::{abi, println, Message};
use corrode_shell::Output;

/// Echo requests `ping` sends.
const PINGS: usize = 4;

/// What the status in an answer means, for a person.
fn why(status: u64) -> &'static str {
    match status {
        net::NO_ADDRESS => "no network: the card got no address (is QEMU's NAT up?)",
        net::TIMEOUT => "timed out",
        net::NOT_FOUND => "no such name",
        net::REFUSED => "the other end refused the connection",
        net::BAD_URL => "that is not a name or an address, or not a URL it can read",
        net::HTTPS => "https needs TLS, which Corrode does not have yet; only http works",
        net::BAD_RESPONSE => "the other end did not answer in HTTP",
        _ => "the network service failed",
    }
}

/// An error line: on the screen, and on the log where a test can read it.
fn fail(out: &mut Output, text: &str) {
    println!("{text}");
    out.error(text);
}

/// One call to the service. `Err` carries what to say.
fn call(label: u64, words: [u64; 4]) -> Result<[u64; 4], String> {
    match corrode_rt::call(app::GRANTED_NET, Message::new(label, words), None) {
        Ok(answer) if answer.message.label == abi::STATUS_OK => Ok(answer.message.words),
        Ok(answer) => Err(format!("the network service answered {}", answer.message.label)),
        Err(error) => Err(format!("no network service ({error:?})")),
    }
}

/// A call whose answer's first word is a status, which must be OK.
fn ask(label: u64, words: [u64; 4]) -> Result<[u64; 4], u64> {
    match call(label, words) {
        Ok(answer) if answer[0] == net::OK => Ok(answer),
        Ok(answer) => Err(answer[0]),
        Err(_) => Err(net::FAILED),
    }
}

/// Leave `text` in the service's buffer.
fn put(text: &str) -> Result<(), u64> {
    let bytes = text.as_bytes();
    if bytes.len() > net::TEXT_MAX {
        return Err(net::BAD_URL);
    }
    let mut offset = 0;
    // An empty text is one call that says so.
    loop {
        let mut words = [0u64; 4];
        words[0] = offset as u64 | (bytes.len() as u64) << 32;
        for (i, chunk) in bytes[offset..].chunks(8).take(3).enumerate() {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            words[1 + i] = u64::from_le_bytes(word);
        }
        ask(net::PUT, words)?;
        offset += 24;
        if offset >= bytes.len() {
            return Ok(());
        }
    }
}

fn address(word: u64) -> Ip {
    (word as u32).to_le_bytes()
}

/// Make `host` an address: itself if it is one, else by asking the name
/// server.
fn resolve(host: &str) -> Result<Ip, u64> {
    if let Some(ip) = parse_ip(host) {
        return Ok(ip);
    }
    put(host)?;
    Ok(address(ask(net::RESOLVE, [0; 4])?[1]))
}

/// Run one of the network commands. `None` if `command` is not one.
pub fn run(command: &str, args: &[String], out: &mut Output) -> Option<i32> {
    if !matches!(command, "ifconfig" | "ping" | "nslookup" | "fetch") {
        return None;
    }
    if corrode_rt::identify(app::GRANTED_NET).is_err() {
        fail(out, &format!("{command}: needs permission. Run: grant net"));
        return Some(1);
    }
    println!("{command}: asking the network service");
    Some(match command {
        "ifconfig" => ifconfig(args, out),
        "ping" => ping(args, out),
        "nslookup" => nslookup(args, out),
        _ => fetch(args, out),
    })
}

fn ifconfig(args: &[String], out: &mut Output) -> i32 {
    if !args.is_empty() {
        fail(out, "ifconfig: takes no arguments");
        return 2;
    }
    let words = match call(net::INFO, [0; 4]) {
        Ok(words) => words,
        Err(error) => {
            fail(out, &format!("ifconfig: {error}"));
            return 1;
        }
    };
    let mac = words[2].to_le_bytes();
    out.line(&format!(
        "hardware  {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    ));
    if words[3] >> 32 == 0 {
        out.line("address   none: the network gave this machine no address");
        return 1;
    }
    out.line(&format!("address   {}", dotted(address(words[0]))));
    out.line(&format!("netmask   {}", dotted(address(words[0] >> 32))));
    out.line(&format!("gateway   {}", dotted(address(words[1]))));
    out.line(&format!("dns       {}", dotted(address(words[1] >> 32))));
    out.line(&format!("lease     {} seconds", words[3] as u32));
    0
}

fn ping(args: &[String], out: &mut Output) -> i32 {
    let [host] = args else {
        fail(out, "ping: ping HOST, a name or an address like 10.0.2.2");
        return 2;
    };
    let ip = match resolve(host) {
        Ok(ip) => ip,
        Err(status) => {
            fail(out, &format!("ping: {host}: {}", why(status)));
            return 1;
        }
    };
    out.line(&format!("PING {host} ({})", dotted(ip)));
    let mut got = 0;
    for n in 1..=PINGS {
        match ask(net::PING, [u32::from_le_bytes(ip) as u64, 0, 0, 0]) {
            Ok(answer) => {
                got += 1;
                out.line(&format!("reply from {}: seq {n} time {} ms", dotted(ip), answer[1]));
            }
            Err(status) => out.line(&format!("seq {n}: {}", why(status))),
        }
        if n < PINGS {
            corrode_rt::sleep_ns(500_000_000);
        }
    }
    out.line(&format!("{PINGS} sent, {got} received"));
    // As ping does: fail if nothing came back.
    i32::from(got == 0)
}

fn nslookup(args: &[String], out: &mut Output) -> i32 {
    let [name] = args else {
        fail(out, "nslookup: nslookup NAME");
        return 2;
    };
    match put(name).and_then(|()| ask(net::RESOLVE, [0; 4])) {
        Ok(answer) => {
            out.line(&format!("{name} has address {}", dotted(address(answer[1]))));
            0
        }
        Err(status) => {
            fail(out, &format!("nslookup: {name}: {}", why(status)));
            1
        }
    }
}

fn fetch(args: &[String], out: &mut Output) -> i32 {
    let (head, url) = match args {
        [flag, url] if flag == "-i" => (true, url),
        [url] if url != "-i" => (false, url),
        _ => {
            fail(out, "fetch: fetch [-i] URL, like fetch http://example.com/ (-i keeps the headers)");
            return 2;
        }
    };
    if let Err(status) = put(url) {
        fail(out, &format!("fetch: {}", why(status)));
        return 1;
    }
    let answer = match ask(net::FETCH, [0; 4]) {
        Ok(answer) => answer,
        Err(status) => {
            fail(out, &format!("fetch: {url}: {}", why(status)));
            return 1;
        }
    };
    let (http, head_len, total) = (answer[1], answer[2] as usize, answer[3] as usize);

    // The page, thirty-two bytes a call.
    let mut page: Vec<u8> = Vec::with_capacity(total);
    while page.len() < total {
        let Ok(words) = call(net::READ, [page.len() as u64, 0, 0, 0]) else {
            fail(out, "fetch: the network service stopped answering");
            return 1;
        };
        for word in words {
            page.extend_from_slice(&word.to_le_bytes());
        }
    }
    page.truncate(total);
    let head_len = head_len.min(page.len());
    println!("fetch: HTTP {http}, {total} bytes");

    // A page is somebody else's text: nothing in it may move the cursor or
    // change the colour.
    let clean = |bytes: &[u8]| -> String {
        String::from_utf8_lossy(bytes)
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect()
    };
    let (headers, body) = page.split_at(head_len);
    let headers = clean(headers);
    if head {
        out.text.push_str(&headers);
    }
    let mut body = clean(body);
    if !body.is_empty() && !body.ends_with('\n') {
        body.push('\n');
    }
    out.text.push_str(&body);

    if (200..300).contains(&http) {
        return 0;
    }
    let status = headers.lines().next().unwrap_or("");
    let location = headers
        .lines()
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("location")))
        .map(|(_, value)| value.trim());
    match location {
        Some(location) if location.starts_with("https://") => fail(
            out,
            &format!("fetch: {status}: it moved to {location}, and https needs TLS, which Corrode does not have yet"),
        ),
        Some(location) => fail(out, &format!("fetch: {status}: it moved to {location}")),
        None => fail(out, &format!("fetch: {status}")),
    }
    1
}
