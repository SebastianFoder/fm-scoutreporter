//! Small, fast streaming JSON writer with no dependencies. Adapted from FMSuperScout (MIT). Writes
//! into a byte buffer; the caller moves the bytes on (to a file, stdout or a string).

use crate::date::fmt;

pub struct JsonWriter {
    buf: Vec<u8>,
    need_comma: bool,
}

impl Default for JsonWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl JsonWriter {
    pub fn new() -> JsonWriter {
        JsonWriter { buf: Vec::with_capacity(1 << 10), need_comma: false }
    }

    pub fn with_capacity(n: usize) -> JsonWriter {
        JsonWriter { buf: Vec::with_capacity(n), need_comma: false }
    }

    /// The bytes written so far.
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Forget the bytes written (after the caller has moved them on); the comma state stays.
    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn into_string(self) -> String {
        // Only valid UTF-8 is ever appended.
        String::from_utf8(self.buf).unwrap_or_default()
    }

    #[inline]
    fn sep(&mut self) {
        if self.need_comma {
            self.buf.push(b',');
        }
        self.need_comma = false;
    }

    pub fn begin_obj(&mut self) {
        self.sep();
        self.buf.push(b'{');
    }
    pub fn end_obj(&mut self) {
        self.buf.push(b'}');
        self.need_comma = true;
    }
    pub fn begin_arr(&mut self) {
        self.sep();
        self.buf.push(b'[');
    }
    pub fn end_arr(&mut self) {
        self.buf.push(b']');
        self.need_comma = true;
    }

    /// End a line of a lines file (one JSON value per line): the next value starts fresh.
    pub fn new_line(&mut self) {
        self.buf.push(b'\n');
        self.need_comma = false;
    }

    #[inline]
    pub fn key(&mut self, name: &str) {
        self.sep();
        self.append_string(name);
        self.buf.push(b':');
    }

    fn append_string(&mut self, s: &str) {
        let b = &mut self.buf;
        b.push(b'"');
        let bytes = s.as_bytes();
        let mut start = 0;
        for (i, &c) in bytes.iter().enumerate() {
            let esc: &[u8] = match c {
                b'"' => b"\\\"",
                b'\\' => b"\\\\",
                b'\n' => b"\\n",
                b'\r' => b"\\r",
                b'\t' => b"\\t",
                0..=0x1F => b"",
                _ => continue,
            };
            b.extend_from_slice(&bytes[start..i]);
            if esc.is_empty() {
                const HEX: &[u8; 16] = b"0123456789abcdef";
                b.extend_from_slice(b"\\u00");
                b.push(HEX[(c >> 4) as usize]);
                b.push(HEX[(c & 0xF) as usize]);
            } else {
                b.extend_from_slice(esc);
            }
            start = i + 1;
        }
        b.extend_from_slice(&bytes[start..]);
        b.push(b'"');
    }

    /// A string, or null.
    pub fn val_str(&mut self, s: Option<&str>) {
        self.sep();
        match s {
            None => self.buf.extend_from_slice(b"null"),
            Some(s) => self.append_string(s),
        }
        self.need_comma = true;
    }

    #[inline]
    pub fn val_i64(&mut self, v: i64) {
        self.sep();
        let mut b = itoa::Buffer::new();
        self.buf.extend_from_slice(b.format(v).as_bytes());
        self.need_comma = true;
    }

    pub fn val_f64(&mut self, v: f64) {
        self.sep();
        if v.is_finite() {
            self.buf.extend_from_slice(fmt::double(v).as_bytes());
        } else {
            self.buf.extend_from_slice(b"null");
        }
        self.need_comma = true;
    }

    pub fn val_bool(&mut self, v: bool) {
        self.sep();
        self.buf.extend_from_slice(if v { b"true" } else { b"false" });
        self.need_comma = true;
    }

    pub fn null(&mut self) {
        self.sep();
        self.buf.extend_from_slice(b"null");
        self.need_comma = true;
    }

    /// v == None writes null.
    pub fn prop_str(&mut self, k: &str, v: Option<&str>) {
        self.key(k);
        self.val_str(v);
    }
    #[inline]
    pub fn prop_i64(&mut self, k: &str, v: i64) {
        self.key(k);
        self.val_i64(v);
    }
    pub fn prop_f64(&mut self, k: &str, v: f64) {
        self.key(k);
        self.val_f64(v);
    }
    pub fn prop_bool(&mut self, k: &str, v: bool) {
        self.key(k);
        self.val_bool(v);
    }
    pub fn prop_null(&mut self, k: &str) {
        self.key(k);
        self.null();
    }
    /// A number, or null when it is negative or zero (unknown).
    pub fn prop_positive(&mut self, k: &str, v: i64) {
        if v > 0 { self.prop_i64(k, v) } else { self.prop_null(k) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_strings_and_writes_invariant_numbers() {
        let mut j = JsonWriter::new();
        j.begin_obj();
        j.prop_str("s", Some("a\"b\\c\n\u{1}"));
        j.prop_f64("d", 0.5);
        j.prop_f64("nan", f64::NAN);
        j.prop_positive("unknown", -1);
        j.key("arr");
        j.begin_arr();
        j.val_i64(1);
        j.val_i64(2);
        j.end_arr();
        j.end_obj();
        let text = j.into_string();
        assert_eq!(text, r#"{"s":"a\"b\\c\n\u0001","d":0.5,"nan":null,"unknown":null,"arr":[1,2]}"#);
        let root: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(root["s"], "a\"b\\c\n\u{1}");
        assert_eq!(root["d"], 0.5);
        assert!(root["nan"].is_null());
        assert!(root["unknown"].is_null());
        assert_eq!(root["arr"].as_array().unwrap().len(), 2);
    }
}
