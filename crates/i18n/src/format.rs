//! Formatting a parsed message with its arguments, into text and tag parts (the tags become
//! Leptos views in `T::rich`, or are dropped for plain text). Semantics follow formatjs /
//! next-intl: `{n}` prints a number as JavaScript's String(n), `{n, number}` and `#` format it for
//! the locale, `=N` beats the plural category, unknown categories fall back to `other`.

use std::borrow::Cow;

use super::icu::{Node, NumberStyle, PluralKey};
use super::locales::Locale;
use super::number::{NumberOptions, format_number, js_number_string};
use super::plural::plural_category;

/// A message argument.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Str(Cow<'static, str>),
    Num(f64),
}

impl Arg {
    fn as_number(&self) -> Option<f64> {
        match self {
            Arg::Num(n) => Some(*n),
            Arg::Str(s) => s.trim().parse().ok(),
        }
    }

    fn as_text(&self) -> Cow<'_, str> {
        match self {
            Arg::Str(s) => Cow::Borrowed(s.as_ref()),
            Arg::Num(n) => Cow::Owned(js_number_string(*n)),
        }
    }
}

impl From<&'static str> for Arg {
    fn from(s: &'static str) -> Self {
        Arg::Str(Cow::Borrowed(s))
    }
}

impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Str(Cow::Owned(s))
    }
}

impl From<&String> for Arg {
    fn from(s: &String) -> Self {
        Arg::Str(Cow::Owned(s.clone()))
    }
}

macro_rules! num_arg {
    ($($t:ty),*) => {$(
        impl From<$t> for Arg {
            fn from(n: $t) -> Self {
                Arg::Num(n as f64)
            }
        }
    )*};
}
num_arg!(i8, i16, i32, i64, u8, u16, u32, u64, usize, isize, f32, f64);

/// A formatted piece: text, or a tag around more parts.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Tag(String, Vec<Part>),
}

impl Part {
    /// Append this part's text (a tag's contents, without the tag).
    pub fn push_text(&self, out: &mut String) {
        match self {
            Part::Text(s) => out.push_str(s),
            Part::Tag(_, children) => {
                for c in children {
                    c.push_text(out);
                }
            }
        }
    }
}

fn find<'a>(args: &'a [(&str, Arg)], name: &str) -> Option<&'a Arg> {
    args.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
}

fn push_text(parts: &mut Vec<Part>, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(Part::Text(last)) = parts.last_mut() {
        last.push_str(text);
    } else {
        parts.push(Part::Text(text.to_string()));
    }
}

/// Format nodes into parts. `pound` is the enclosing plural's number, for `#`.
fn format_into(nodes: &[Node], args: &[(&str, Arg)], locale: Locale, pound: Option<f64>, out: &mut Vec<Part>) {
    for node in nodes {
        match node {
            Node::Text(t) => push_text(out, t),
            Node::Arg(name) => match find(args, name) {
                Some(v) => push_text(out, &v.as_text()),
                None => push_text(out, &format!("{{{name}}}")),
            },
            Node::Number { arg, style } => match find(args, arg) {
                Some(v) => match v.as_number() {
                    Some(n) => {
                        let options = match style {
                            NumberStyle::Decimal => NumberOptions::default(),
                            NumberStyle::Integer => NumberOptions::integer(),
                            NumberStyle::Percent => NumberOptions::percent(),
                        };
                        push_text(out, &format_number(locale, n, options));
                    }
                    None => push_text(out, &v.as_text()),
                },
                None => push_text(out, &format!("{{{arg}}}")),
            },
            Node::Pound => match pound {
                Some(n) => push_text(out, &format_number(locale, n, NumberOptions::default())),
                None => push_text(out, "#"),
            },
            Node::Plural { arg, offset, ordinal: _, options } => {
                let value = find(args, arg).and_then(Arg::as_number).unwrap_or(0.0);
                let exact = options.iter().find(|(k, _)| matches!(k, PluralKey::Exact(e) if *e == value));
                let body = exact.or_else(|| {
                    // selectordinal is not used by the messages; it is read with the cardinal rules.
                    let category = plural_category(locale, value - offset);
                    options.iter().find(|(k, _)| matches!(k, PluralKey::Category(c) if c == category))
                });
                let body = body.or_else(|| options.iter().find(|(k, _)| matches!(k, PluralKey::Category(c) if c == "other")));
                if let Some((_, body)) = body {
                    format_into(body, args, locale, Some(value - offset), out);
                }
            }
            Node::Select { arg, options } => {
                let value = find(args, arg).map(|v| v.as_text().into_owned()).unwrap_or_default();
                let body = options
                    .iter()
                    .find(|(k, _)| *k == value)
                    .or_else(|| options.iter().find(|(k, _)| k == "other"));
                if let Some((_, body)) = body {
                    format_into(body, args, locale, pound, out);
                }
            }
            Node::Tag { name, children } => {
                let mut inner = Vec::new();
                format_into(children, args, locale, pound, &mut inner);
                out.push(Part::Tag(name.clone(), inner));
            }
        }
    }
}

/// Format parsed nodes with `args` for `locale`.
pub fn format_parts(nodes: &[Node], args: &[(&str, Arg)], locale: Locale) -> Vec<Part> {
    let mut out = Vec::new();
    format_into(nodes, args, locale, None, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icu::parse;

    fn fmt(msg: &str, args: &[(&str, Arg)], locale: Locale) -> String {
        let mut s = String::new();
        for p in format_parts(&parse(msg).unwrap(), args, locale) {
            p.push_text(&mut s);
        }
        s
    }

    #[test]
    fn plurals_selects_numbers() {
        let msg = "{count, plural, =0 {none} one {# player} other {# players}}";
        assert_eq!(fmt(msg, &[("count", 0.into())], Locale::En), "none");
        assert_eq!(fmt(msg, &[("count", 1.into())], Locale::En), "1 player");
        assert_eq!(fmt(msg, &[("count", 1234.into())], Locale::En), "1,234 players");
        assert_eq!(fmt(msg, &[("count", 1234.into())], Locale::De), "1.234 players");
        assert_eq!(fmt("{n} / {n, number}", &[("n", 12345.into())], Locale::En), "12345 / 12,345");
        assert_eq!(fmt("{p, number, percent}", &[("p", 0.25.into())], Locale::Fr), "25\u{a0}%");
        assert_eq!(fmt("{x, select, a {A} other {O}}", &[("x", "a".into())], Locale::En), "A");
        assert_eq!(fmt("{x, select, a {A} other {O}}", &[("x", "zz".into())], Locale::En), "O");
        assert_eq!(fmt("{n, plural, offset:1 one {just you} other {you and # others}}", &[("n", 3.into())], Locale::En), "you and 2 others");
        // Unknown category falls back to other.
        assert_eq!(fmt("{n, plural, one {x} other {y}}", &[("n", 3.into())], Locale::Ru), "y");
    }

    #[test]
    fn tags_become_parts() {
        let parts = format_parts(&parse("Press <b>{what}</b> now").unwrap(), &[("what", "Import".into())], Locale::En);
        assert_eq!(
            parts,
            vec![
                Part::Text("Press ".into()),
                Part::Tag("b".into(), vec![Part::Text("Import".into())]),
                Part::Text(" now".into())
            ]
        );
    }
}
