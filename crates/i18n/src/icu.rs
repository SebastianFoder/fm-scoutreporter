//! ICU MessageFormat parser, covering what the messages use (with formatjs' syntax rules, which
//! next-intl used): `{arg}`, `{n, number}` / `{n, number, percent}`, `plural` (with `#`, `=0`
//! exact matches and `offset:`), `selectordinal`, `select`, `date` / `time` (read as plain
//! arguments), rich text tags (`<b>...</b>`), and apostrophe quoting (`''`, `'{...}'`).

/// One piece of a parsed message.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    /// `{name}`; also `{name, date}` / `{name, time}`, shown as given.
    Arg(String),
    /// `{name, number}` / `{name, number, percent}`.
    Number { arg: String, style: NumberStyle },
    /// `{name, plural, ...}` / `{name, selectordinal, ...}`.
    Plural { arg: String, offset: f64, ordinal: bool, options: Vec<(PluralKey, Vec<Node>)> },
    /// `{name, select, ...}`.
    Select { arg: String, options: Vec<(String, Vec<Node>)> },
    /// `#` inside a plural option: the plural's number (minus the offset), formatted.
    Pound,
    /// `<name>...</name>`.
    Tag { name: String, children: Vec<Node> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberStyle {
    Decimal,
    Percent,
    Integer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PluralKey {
    /// `=0`
    Exact(f64),
    /// `zero`, `one`, `two`, `few`, `many`, `other`.
    Category(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub offset: usize,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at {}", self.message, self.offset)
    }
}

/// Which argument type a message body sits in: `#` is only special directly inside a plural.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parent {
    None,
    Plural,
    Select,
}

struct Parser<'a> {
    chars: Vec<char>,
    pos: usize,
    _src: &'a str,
}

/// Parse a message into nodes.
pub fn parse(message: &str) -> Result<Vec<Node>, ParseError> {
    let mut p = Parser { chars: message.chars().collect(), pos: 0, _src: message };
    let nodes = p.message(Parent::None, None, false)?;
    if p.pos < p.chars.len() {
        return Err(p.err("unexpected closing brace"));
    }
    Ok(nodes)
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

impl Parser<'_> {
    fn err(&self, message: &str) -> ParseError {
        ParseError { message: message.to_string(), offset: self.pos }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }

    /// A message body: up to the closing `}` of an option (`in_option`), the closing tag
    /// `</close_tag>`, or the end.
    fn message(&mut self, parent: Parent, close_tag: Option<&str>, in_option: bool) -> Result<Vec<Node>, ParseError> {
        let mut nodes = Vec::new();
        let mut text = String::new();
        let flush = |text: &mut String, nodes: &mut Vec<Node>| {
            if !text.is_empty() {
                nodes.push(Node::Text(std::mem::take(text)));
            }
        };
        while let Some(c) = self.peek() {
            match c {
                '{' => {
                    flush(&mut text, &mut nodes);
                    nodes.push(self.argument()?);
                }
                '}' => {
                    if in_option {
                        break;
                    }
                    return Err(self.err("unmatched closing brace"));
                }
                '#' if parent == Parent::Plural => {
                    flush(&mut text, &mut nodes);
                    nodes.push(Node::Pound);
                    self.pos += 1;
                }
                '<' if self.peek_at(1) == Some('/') => {
                    // A closing tag: ours ends this body; any other is an error.
                    if close_tag.is_some() {
                        break;
                    }
                    return Err(self.err("unexpected closing tag"));
                }
                '<' if self.peek_at(1).is_some_and(|c| c.is_ascii_alphabetic()) => {
                    flush(&mut text, &mut nodes);
                    if let Some(node) = self.tag(parent)? {
                        nodes.push(node);
                    } else {
                        // Not a tag after all (e.g. "<b/>"): literal.
                        text.push('<');
                        self.pos += 1;
                    }
                }
                '\'' => self.apostrophe(parent, &mut text),
                _ => {
                    text.push(c);
                    self.pos += 1;
                }
            }
        }
        flush(&mut text, &mut nodes);
        Ok(nodes)
    }

    /// formatjs' quoting: `''` is one apostrophe; an apostrophe before `{`, `}`, `<`, `>` (or `#`
    /// in a plural) starts a quoted literal up to the next lone apostrophe; any other apostrophe
    /// is a literal.
    fn apostrophe(&mut self, parent: Parent, text: &mut String) {
        let next = self.peek_at(1);
        match next {
            Some('\'') => {
                text.push('\'');
                self.pos += 2;
            }
            Some('{' | '}' | '<' | '>') => self.quoted(text),
            Some('#') if parent == Parent::Plural => self.quoted(text),
            _ => {
                text.push('\'');
                self.pos += 1;
            }
        }
    }

    fn quoted(&mut self, text: &mut String) {
        self.pos += 1; // opening apostrophe
        while let Some(c) = self.peek() {
            if c == '\'' {
                if self.peek_at(1) == Some('\'') {
                    text.push('\'');
                    self.pos += 2;
                    continue;
                }
                self.pos += 1;
                return;
            }
            text.push(c);
            self.pos += 1;
        }
    }

    /// `<name>children</name>`. None when it is not a well-formed opening tag.
    fn tag(&mut self, parent: Parent) -> Result<Option<Node>, ParseError> {
        let start = self.pos;
        self.pos += 1; // <
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if is_tag_char(c) {
                name.push(c);
                self.pos += 1;
            } else {
                break;
            }
        }
        self.skip_ws();
        if self.peek() != Some('>') {
            self.pos = start;
            return Ok(None);
        }
        self.pos += 1;
        let children = self.message(parent, Some(&name), false)?;
        // Expect </name>
        if self.peek() != Some('<') || self.peek_at(1) != Some('/') {
            return Err(self.err(&format!("missing closing tag for <{name}>")));
        }
        self.pos += 2;
        let mut closing = String::new();
        while let Some(c) = self.peek() {
            if is_tag_char(c) {
                closing.push(c);
                self.pos += 1;
            } else {
                break;
            }
        }
        self.skip_ws();
        if closing != name || self.peek() != Some('>') {
            return Err(self.err(&format!("mismatched closing tag </{closing}> for <{name}>")));
        }
        self.pos += 1;
        Ok(Some(Node::Tag { name, children }))
    }

    fn identifier(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if c.is_whitespace() || matches!(c, ',' | '{' | '}' | '#' | '\'' | '<' | '>') {
                break;
            }
            s.push(c);
            self.pos += 1;
        }
        s
    }

    fn expect(&mut self, c: char) -> Result<(), ParseError> {
        if self.peek() == Some(c) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(&format!("expected '{c}'")))
        }
    }

    /// `{name}`, `{name, type}`, `{name, type, style or options}`.
    fn argument(&mut self) -> Result<Node, ParseError> {
        self.expect('{')?;
        self.skip_ws();
        let name = self.identifier();
        if name.is_empty() {
            return Err(self.err("empty argument"));
        }
        self.skip_ws();
        match self.peek() {
            Some('}') => {
                self.pos += 1;
                return Ok(Node::Arg(name));
            }
            Some(',') => self.pos += 1,
            _ => return Err(self.err("malformed argument")),
        }
        self.skip_ws();
        let kind = self.identifier();
        self.skip_ws();
        match kind.as_str() {
            "number" | "date" | "time" => {
                let mut style = String::new();
                if self.peek() == Some(',') {
                    self.pos += 1;
                    let mut depth = 0;
                    while let Some(c) = self.peek() {
                        if c == '}' && depth == 0 {
                            break;
                        }
                        if c == '{' {
                            depth += 1;
                        } else if c == '}' {
                            depth -= 1;
                        }
                        style.push(c);
                        self.pos += 1;
                    }
                }
                self.expect('}')?;
                if kind != "number" {
                    return Ok(Node::Arg(name));
                }
                let style = match style.trim() {
                    "" => NumberStyle::Decimal,
                    "percent" => NumberStyle::Percent,
                    "integer" => NumberStyle::Integer,
                    s if s.starts_with("::") => NumberStyle::Decimal,
                    other => return Err(self.err(&format!("unknown number style '{other}'"))),
                };
                Ok(Node::Number { arg: name, style })
            }
            "plural" | "selectordinal" => {
                self.expect(',')?;
                self.skip_ws();
                let mut offset = 0.0;
                if self.chars[self.pos..].starts_with(&['o', 'f', 'f', 's', 'e', 't', ':']) {
                    self.pos += 7;
                    self.skip_ws();
                    let n = self.identifier();
                    offset = n.parse().map_err(|_| self.err("bad offset"))?;
                    self.skip_ws();
                }
                let mut options = Vec::new();
                loop {
                    self.skip_ws();
                    match self.peek() {
                        Some('}') => {
                            self.pos += 1;
                            break;
                        }
                        None => return Err(self.err("unterminated plural")),
                        _ => {}
                    }
                    let selector = self.identifier();
                    if selector.is_empty() {
                        return Err(self.err("missing plural selector"));
                    }
                    let key = if let Some(n) = selector.strip_prefix('=') {
                        PluralKey::Exact(n.parse().map_err(|_| self.err("bad exact selector"))?)
                    } else if matches!(selector.as_str(), "zero" | "one" | "two" | "few" | "many" | "other") {
                        PluralKey::Category(selector)
                    } else {
                        return Err(self.err(&format!("invalid plural selector '{selector}'")));
                    };
                    self.skip_ws();
                    self.expect('{')?;
                    let body = self.message(Parent::Plural, None, true)?;
                    self.expect('}')?;
                    options.push((key, body));
                }
                if !options.iter().any(|(k, _)| matches!(k, PluralKey::Category(c) if c == "other")) {
                    return Err(self.err("plural without 'other'"));
                }
                Ok(Node::Plural { arg: name, offset, ordinal: kind == "selectordinal", options })
            }
            "select" => {
                self.expect(',')?;
                let mut options = Vec::new();
                loop {
                    self.skip_ws();
                    match self.peek() {
                        Some('}') => {
                            self.pos += 1;
                            break;
                        }
                        None => return Err(self.err("unterminated select")),
                        _ => {}
                    }
                    let selector = self.identifier();
                    if selector.is_empty() {
                        return Err(self.err("missing select selector"));
                    }
                    self.skip_ws();
                    self.expect('{')?;
                    let body = self.message(Parent::Select, None, true)?;
                    self.expect('}')?;
                    options.push((selector, body));
                }
                if !options.iter().any(|(k, _)| k == "other") {
                    return Err(self.err("select without 'other'"));
                }
                Ok(Node::Select { arg: name, options })
            }
            other => Err(self.err(&format!("unknown argument type '{other}'"))),
        }
    }
}

/// The arguments a message uses (`{count}`, `{name}`, `<b>` as "<b>"), so translations can't drop
/// or invent one. Same as argumentsOf in messages.test.ts.
pub fn arguments_of(nodes: &[Node], out: &mut std::collections::BTreeSet<String>) {
    for node in nodes {
        match node {
            Node::Arg(a) | Node::Number { arg: a, .. } => {
                out.insert(a.clone());
            }
            Node::Plural { arg, options, .. } => {
                out.insert(arg.clone());
                for (_, body) in options {
                    arguments_of(body, out);
                }
            }
            Node::Select { arg, options } => {
                out.insert(arg.clone());
                for (_, body) in options {
                    arguments_of(body, out);
                }
            }
            Node::Tag { name, children } => {
                out.insert(format!("<{name}>"));
                arguments_of(children, out);
            }
            Node::Text(_) | Node::Pound => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_and_arguments() {
        assert_eq!(parse("Hello").unwrap(), vec![Node::Text("Hello".into())]);
        assert_eq!(
            parse("Hi {name}!").unwrap(),
            vec![Node::Text("Hi ".into()), Node::Arg("name".into()), Node::Text("!".into())]
        );
    }

    #[test]
    fn plural_with_pound_and_exact() {
        let nodes = parse("{count, plural, =0 {none} one {# player} other {# players}}").unwrap();
        let Node::Plural { options, .. } = &nodes[0] else { panic!() };
        assert_eq!(options.len(), 3);
        assert_eq!(options[0].0, PluralKey::Exact(0.0));
        assert_eq!(options[1].1, vec![Node::Pound, Node::Text(" player".into())]);
    }

    #[test]
    fn nested_select_in_select() {
        let nodes = parse("{hasTotal, select, yes {{shown} of {total}} other {{shown}}} x").unwrap();
        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn tags_and_apostrophes() {
        let nodes = parse("Press <b>Import</b> to start, l'import '{literal}' it''s").unwrap();
        assert_eq!(nodes[1], Node::Tag { name: "b".into(), children: vec![Node::Text("Import".into())] });
        assert_eq!(nodes[2], Node::Text(" to start, l'import {literal} it's".into()));
        assert_eq!(parse("a < b").unwrap(), vec![Node::Text("a < b".into())]);
    }

    #[test]
    fn offset_and_errors() {
        let nodes = parse("{n, plural, offset:1 one {x} other {# others}}").unwrap();
        assert!(matches!(nodes[0], Node::Plural { offset, .. } if offset == 1.0));
        assert!(parse("{n, plural, one {x}}").is_err());
        assert!(parse("{n").is_err());
        assert!(parse("<b>x").is_err());
        assert!(parse("x }").is_err());
    }
}
