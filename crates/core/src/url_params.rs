//! A small `URLSearchParams`: an ordered list of query parameters, form-encoded like the browser's.

/// Query parameters in order (`a=1&b=2`), with the browser's `get`/`set`/`delete` semantics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UrlParams(pub Vec<(String, String)>);

impl UrlParams {
    pub fn new() -> Self {
        UrlParams(Vec::new())
    }

    /// Parse a query string (a leading "?" is ignored; "+" is a space; %XX escapes are decoded).
    pub fn parse(query: &str) -> Self {
        let q = query.strip_prefix('?').unwrap_or(query);
        let mut out = Vec::new();
        for part in q.split('&') {
            if part.is_empty() {
                continue;
            }
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            out.push((decode(k), decode(v)));
        }
        UrlParams(out)
    }

    /// The first value for `name`.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// Replace the first `name` (removing any others), or append it.
    pub fn set(&mut self, name: &str, value: &str) {
        match self.0.iter().position(|(k, _)| k == name) {
            Some(i) => {
                self.0[i].1 = value.to_string();
                let mut seen = false;
                self.0.retain(|(k, _)| {
                    if k != name {
                        return true;
                    }
                    let keep = !seen;
                    seen = true;
                    keep
                });
            }
            None => self.0.push((name.to_string(), value.to_string())),
        }
    }

    pub fn append(&mut self, name: &str, value: &str) {
        self.0.push((name.to_string(), value.to_string()));
    }

    /// Remove every `name`.
    pub fn delete(&mut self, name: &str) {
        self.0.retain(|(k, _)| k != name);
    }
}

impl std::fmt::Display for UrlParams {
    /// `URLSearchParams.toString()`: application/x-www-form-urlencoded.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, (k, v)) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("&")?;
            }
            f.write_str(&encode(k))?;
            f.write_str("=")?;
            f.write_str(&encode(v))?;
        }
        Ok(())
    }
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn behaves_like_url_search_params() {
        let mut p = UrlParams::parse("sort=age&q=smith+jones&pos=GK&pos=DR&x=%C3%A9");
        assert_eq!(p.get("q"), Some("smith jones"));
        assert_eq!(p.get("x"), Some("é"));
        p.set("pos", "ST");
        assert_eq!(p.to_string(), "sort=age&q=smith+jones&pos=ST&x=%C3%A9");
        p.delete("sort");
        p.set("fee", "1,5");
        assert_eq!(p.to_string(), "q=smith+jones&pos=ST&x=%C3%A9&fee=1%2C5");
    }
}
