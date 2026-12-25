use std::env;
use std::fs;
use std::io::{self, Read};

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

#[derive(Debug, Clone)]
pub struct JsonError {
    pub message: String,
    pub line: usize,
    pub col: usize,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Error JSON di baris {} kolom {}: {}", self.line, self.col, self.message)
    }
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
    line: usize,
    col: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self { src: input.as_bytes(), pos: 0, line: 1, col: 1 }
    }

    fn err(&self, msg: impl Into<String>) -> JsonError {
        JsonError { message: msg.into(), line: self.line, col: self.col }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn parse(&mut self) -> Result<JsonValue, JsonError> {
        self.skip_ws();
        let val = self.parse_value()?;
        self.skip_ws();
        if self.peek().is_some() {
            return Err(self.err("karakter ekstra setelah nilai JSON"));
        }
        Ok(val)
    }

    fn parse_value(&mut self) -> Result<JsonValue, JsonError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => self.expect_kw(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.expect_kw(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.expect_kw(b"null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(c) => Err(self.err(format!("karakter tak terduga '{}'", c as char))),
            None => Err(self.err("akhir input tak terduga")),
        }
    }

    fn expect_kw(&mut self, kw: &[u8], val: JsonValue) -> Result<JsonValue, JsonError> {
        for &b in kw {
            if self.bump() != Some(b) {
                return Err(self.err(format!("diharapkan '{}'", String::from_utf8_lossy(kw))));
            }
        }
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        let start = self.pos;
        if self.bump() != Some(b'"') {
            return Err(self.err("diharapkan '\"'"));
        }
        while let Some(b) = self.bump() {
            match b {
                b'\\' => {
                    if self.bump().is_none() {
                        return Err(self.err("escape string terpotong"));
                    }
                }
                b'"' => {
                    let raw = &self.src[start..self.pos];
                    return String::from_utf8(raw.to_vec())
                        .map_err(|_| self.err("UTF-8 string tidak valid"));
                }
                0..=0x1f => return Err(self.err("karakter kontrol tidak valid di dalam string")),
                _ => {}
            }
        }
        Err(self.err("string tidak ditutup"))
    }

    fn parse_number(&mut self) -> Result<JsonValue, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.bump();
        }
        let mut digits = 0;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.bump();
            digits += 1;
        }
        if digits == 0 {
            return Err(self.err("angka tidak valid"));
        }
        if self.peek() == Some(b'.') {
            self.bump();
            let mut fdigits = 0;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.bump();
                fdigits += 1;
            }
            if fdigits == 0 {
                return Err(self.err("pecahan angka tidak valid"));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.bump();
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.bump();
            }
            let mut edigits = 0;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.bump();
                edigits += 1;
            }
            if edigits == 0 {
                return Err(self.err("eksponen angka tidak valid"));
            }
        }
        let num = String::from_utf8_lossy(&self.src[start..self.pos]).to_string();
        Ok(JsonValue::Number(num))
    }

    fn parse_array(&mut self) -> Result<JsonValue, JsonError> {
        self.bump(); // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.bump();
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(self.err("diharapkan ',' atau ']' pada array")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, JsonError> {
        self.bump(); // '{'
        let mut fields = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.bump();
            return Ok(JsonValue::Object(fields));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("key objek harus berupa string"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.bump() != Some(b':') {
                return Err(self.err("diharapkan ':' setelah key objek"));
            }
            let val = self.parse_value()?;
            fields.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    return Ok(JsonValue::Object(fields));
                }
                _ => return Err(self.err("diharapkan ',' atau '}' pada objek")),
            }
        }
    }
}

pub fn parse_json(input: &str) -> Result<JsonValue, JsonError> {
    Parser::new(input).parse()
}

pub fn format_json(val: &JsonValue, minify: bool, indent: usize) -> String {
    let mut out = String::new();
    write_fmt(val, minify, indent, 0, &mut out);
    out
}

fn write_fmt(val: &JsonValue, minify: bool, indent: usize, depth: usize, out: &mut String) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => out.push_str(n),
        JsonValue::Str(s) => out.push_str(s),
        JsonValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if !minify {
                    out.push('\n');
                    out.push_str(&" ".repeat((depth + 1) * indent));
                }
                write_fmt(item, minify, indent, depth + 1, out);
                if i + 1 < items.len() {
                    out.push(',');
                }
            }
            if !minify {
                out.push('\n');
                out.push_str(&" ".repeat(depth * indent));
            }
            out.push(']');
        }
        JsonValue::Object(fields) => {
            if fields.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, v)) in fields.iter().enumerate() {
                if !minify {
                    out.push('\n');
                    out.push_str(&" ".repeat((depth + 1) * indent));
                }
                out.push_str(k);
                out.push_str(if minify { ":" } else { ": " });
                write_fmt(v, minify, indent, depth + 1, out);
                if i + 1 < fields.len() {
                    out.push(',');
                }
            }
            if !minify {
                out.push('\n');
                out.push_str(&" ".repeat(depth * indent));
            }
            out.push('}');
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut minify = false;
    let mut file_arg: Option<String> = None;

    for a in args {
        match a.as_str() {
            "--minify" | "-m" => minify = true,
            "-h" | "--help" => {
                println!("Penggunaan: jsonfmt-rs [--minify] [file.json]");
                println!("Jika file tidak diberikan, input dibaca dari stdin.");
                return;
            }
            _ => file_arg = Some(a),
        }
    }

    let input = match file_arg {
        Some(path) => fs::read_to_string(&path).unwrap_or_else(|e| {
            eprintln!("Gagal membaca '{}': {}", path, e);
            std::process::exit(1);
        }),
        None => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf).unwrap();
            buf
        }
    };

    match parse_json(&input) {
        Ok(val) => println!("{}", format_json(&val, minify, 2)),
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_and_minifies_valid_json() {
        let val = parse_json(r#"{ "a": 1, "b": [true, null, "hi"] }"#).unwrap();
        assert_eq!(format_json(&val, true, 2), r#"{"a":1,"b":[true,null,"hi"]}"#);
        let pretty = format_json(&val, false, 2);
        assert!(pretty.contains("\n  \"a\": 1,"));
    }

    #[test]
    fn reports_line_and_col_on_error() {
        let err = parse_json("{\n  \"a\": [1, ]\n}").unwrap_err();
        assert_eq!(err.line, 2);
        assert!(err.col >= 10);
    }
}
