//! A JSON data model as reference/Reference.java hands it to FreeMarker: Jackson's types (objects in document order,
//! integers as Integer, Long or BigInteger, other numbers as Double) wrapped by the `DefaultObjectWrapper` of
//! `new Configuration()` (incompatible_improvements 2.3.0), and `{"$method": {...}}` stubs.
//!
//! The JSON is parsed here rather than with serde_json, whose `preserve_order`/`arbitrary_precision` features would be
//! unified into the superproject's own serde_json.

use std::rc::Rc;

use freemarker::model::*;
use freemarker::number::Number;
use num_bigint::BigInt;

/// A JSON value with object members in document order and numbers as written.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn members(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }
}

pub fn parse_json(s: &str) -> Json {
    let mut p = P { s: s.as_bytes(), i: 0, src: s };
    let v = p.value();
    p.ws();
    assert_eq!(p.i, p.s.len(), "trailing JSON");
    v
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
    src: &'a str,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn value(&mut self) -> Json {
        self.ws();
        match self.s[self.i] {
            b'n' => {
                self.i += 4;
                Json::Null
            }
            b't' => {
                self.i += 4;
                Json::Bool(true)
            }
            b'f' => {
                self.i += 5;
                Json::Bool(false)
            }
            b'"' => Json::Str(self.string()),
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if self.s[self.i] == b']' {
                        self.i += 1;
                        break;
                    }
                    v.push(self.value());
                    self.ws();
                    if self.s[self.i] == b',' {
                        self.i += 1;
                    }
                }
                Json::Arr(v)
            }
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                loop {
                    self.ws();
                    if self.s[self.i] == b'}' {
                        self.i += 1;
                        break;
                    }
                    let k = self.string();
                    self.ws();
                    assert_eq!(self.s[self.i], b':');
                    self.i += 1;
                    let val = self.value();
                    v.push((k, val));
                    self.ws();
                    if self.s[self.i] == b',' {
                        self.i += 1;
                    }
                }
                Json::Obj(v)
            }
            _ => {
                let start = self.i;
                while self.i < self.s.len() && matches!(self.s[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')
                {
                    self.i += 1;
                }
                Json::Num(self.src[start..self.i].to_string())
            }
        }
    }
    fn string(&mut self) -> String {
        assert_eq!(self.s[self.i], b'"');
        self.i += 1;
        let mut out: Vec<u16> = Vec::new();
        loop {
            let c = self.s[self.i];
            if c == b'"' {
                self.i += 1;
                break;
            }
            if c == b'\\' {
                let e = self.s[self.i + 1];
                self.i += 2;
                match e {
                    b'n' => out.push(10),
                    b'r' => out.push(13),
                    b't' => out.push(9),
                    b'b' => out.push(8),
                    b'f' => out.push(12),
                    b'u' => {
                        let h = &self.src[self.i..self.i + 4];
                        out.push(u16::from_str_radix(h, 16).unwrap());
                        self.i += 4;
                    }
                    other => out.push(other as u16),
                }
            } else {
                let rest = &self.src[self.i..];
                let ch = rest.chars().next().unwrap();
                let mut buf = [0u16; 2];
                out.extend_from_slice(ch.encode_utf16(&mut buf));
                self.i += ch.len_utf8();
            }
        }
        String::from_utf16_lossy(&out)
    }
}

/// `Reference.StubMethod`.
pub struct StubMethod(pub Vec<(String, Json)>);

impl TemplateModel for StubMethod {
    fn class_name(&self) -> &str {
        "Reference$StubMethod"
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl MethodModel for StubMethod {
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        let mut key = String::new();
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                key.push(',');
            }
            match a {
                None => key.push_str("null"),
                Some(m) => {
                    if let Some(s) = m.as_scalar() {
                        key.push_str(&s.get_as_string()?.unwrap_or_else(|| "null".into()));
                    } else if let Some(n) = m.as_number() {
                        key.push_str(&n.get_as_number()?.to_java_string());
                    } else if let Some(b) = m.as_boolean() {
                        key.push_str(if b.get_as_boolean()? { "true" } else { "false" });
                    } else {
                        key.push_str(m.class_name());
                    }
                }
            }
        }
        let find = |k: &str| self.0.iter().find(|(x, _)| x == k).map(|(_, v)| v);
        match find(&key).or_else(|| find("*")) {
            Some(v) => Ok(convert(v)),
            None if find("$echo") == Some(&Json::Bool(true)) => Ok(Some(SimpleScalar::model(format!("[{key}]")))),
            None => Ok(None),
        }
    }
}

/// Converts a JSON value; `None` for null.
pub fn convert(v: &Json) -> Option<Model> {
    Some(match v {
        Json::Null => return None,
        Json::Bool(b) => BooleanValue::model(*b),
        Json::Str(s) => SimpleScalar::model(s.clone()),
        Json::Num(n) => {
            let num = if n.contains(['.', 'e', 'E']) {
                Number::Double(n.parse().unwrap())
            } else if let Ok(i) = n.parse::<i32>() {
                Number::Int(i)
            } else if let Ok(i) = n.parse::<i64>() {
                Number::Long(i)
            } else {
                Number::BigInteger(n.parse::<BigInt>().unwrap())
            };
            SimpleNumber::model(num)
        }
        Json::Arr(items) => SimpleSequence::model(items.iter().map(convert).collect()),
        Json::Obj(map) => {
            if map.len() == 1 && map[0].0 == "$method" {
                if let Json::Obj(answers) = &map[0].1 {
                    return Some(Rc::new(StubMethod(answers.clone())));
                }
            }
            let h = SimpleHash::new();
            for (k, v) in map {
                if let Some(m) = convert(v) {
                    h.put(k, m);
                } else {
                    h.put_null(k);
                }
            }
            Rc::new(h)
        }
    })
}
