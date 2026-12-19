//! `?url` and `?url_path` (`BuiltInsForStringsEncoding.urlBI`/`urlPathBI`, `StringUtil.URLEnc`): the string with
//! every run of characters outside `[A-Za-z0-9_\-.!~'()*]` (and `/` for `?url_path`) replaced by the `%XX` escapes of
//! its bytes in a charset: the argument's, or the effective URL escaping charset (`url_escaping_charset`, else
//! `output_encoding`), read when the result is first printed. Java charsets: the Unicode ones, ISO-8859-1 and
//! US-ASCII are encoded here, the others through encoding_rs; unmappable characters become `?` as in
//! `String.getBytes(charset)`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::model::*;

/// `output_encoding` and `url_escaping_charset` of an environment, shared with the lazy `?url` results (they hold
/// the `Environment` in FreeMarker).
#[derive(Debug, Clone, Default)]
pub struct Encodings {
    pub output_encoding: Option<String>,
    pub url_escaping_charset: Option<String>,
}

impl Encodings {
    /// `getEffectiveURLEscapingCharset`.
    pub fn effective_url_escaping_charset(&self) -> Option<&str> {
        self.url_escaping_charset.as_deref().or(self.output_encoding.as_deref())
    }
}

pub type SharedEncodings = Rc<RefCell<Encodings>>;

/// `UrlBIResult` / `UrlPathBIResult`: a string (escaped with the effective charset) and a method taking the
/// charset.
pub struct UrlBiResult {
    /// The built-in's name as written (`url`, `url_path`, `urlPath`), for the argument count error.
    key: String,
    target: String,
    keep_slash: bool,
    encodings: SharedEncodings,
    cached: RefCell<Option<String>>,
}

impl UrlBiResult {
    pub fn model(key: &str, target: String, keep_slash: bool, encodings: SharedEncodings) -> Model {
        Rc::new(UrlBiResult { key: key.into(), target, keep_slash, encodings, cached: RefCell::new(None) })
    }

    fn encode(&self, charset: &str) -> ModelResult<String> {
        url_enc(&self.target, charset, self.keep_slash)
            .ok_or_else(|| ModelError::core("Failed to execute URL encoding."))
    }
}

impl TemplateModel for UrlBiResult {
    fn class_name(&self) -> &str {
        if self.keep_slash {
            "freemarker.core.BuiltInsForStringsEncoding$urlPathBI$UrlPathBIResult"
        } else {
            "freemarker.core.BuiltInsForStringsEncoding$urlBI$UrlBIResult"
        }
    }
    fn as_scalar(&self) -> Option<&dyn ScalarModel> {
        Some(self)
    }
    fn as_method(&self) -> Option<&dyn MethodModel> {
        Some(self)
    }
}

impl ScalarModel for UrlBiResult {
    fn get_as_string(&self) -> ModelResult<Option<String>> {
        if let Some(c) = self.cached.borrow().as_ref() {
            return Ok(Some(c.clone()));
        }
        let cs = self.encodings.borrow().effective_url_escaping_charset().map(str::to_string);
        let Some(cs) = cs else {
            return Err(ModelError::core(
                "To do URL encoding, the framework that encloses FreeMarker must specify the \"output_encoding\" \
                 setting or the \"url_escaping_charset\" setting, so ask the programmers to set them. Or, as a last \
                 chance, you can set the url_encoding_charset setting in the template, e.g. <#setting \
                 url_escaping_charset='ISO-8859-1'>, or give the charset explicitly to the built-in, e.g. \
                 foo?url('ISO-8859-1').",
            ));
        };
        let r = self.encode(&cs)?;
        *self.cached.borrow_mut() = Some(r.clone());
        Ok(Some(r))
    }
}

impl MethodModel for UrlBiResult {
    /// A `TemplateMethodModel`: the charset arrives as a string.
    fn wants_strings(&self) -> bool {
        true
    }
    fn exec(&self, args: Args) -> ModelResult<Option<Model>> {
        crate::engine::builtins::arg_count(&format!("?{}", self.key), &args, 1, 1)?;
        let cs = match args[0].as_ref().and_then(|m| m.as_scalar()) {
            Some(s) => s.get_as_string()?.unwrap_or_default(),
            None => String::new(),
        };
        Ok(Some(SimpleScalar::model(self.encode(&cs)?)))
    }
}

/// `StringUtil.URLEnc` / `URLPathEnc`; `None` for an unsupported charset (`UnsupportedEncodingException`).
pub fn url_enc(s: &str, charset: &str, keep_slash: bool) -> Option<String> {
    let safe = |c: char| {
        c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '!' | '~' | '\''..='*') || (keep_slash && c == '/')
    };
    if s.chars().all(safe) {
        return Some(s.to_string());
    }
    let mut out = String::with_capacity(s.len() + s.len() / 3 + 2);
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| -> Option<()> {
        if !run.is_empty() {
            for b in java_get_bytes(run, charset)? {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
            run.clear();
        }
        Some(())
    };
    for c in s.chars() {
        if safe(c) {
            flush(&mut run, &mut out)?;
            out.push(c);
        } else {
            run.push(c);
        }
    }
    flush(&mut run, &mut out)?;
    Some(out)
}

/// `String.getBytes(charsetName)`: `None` for a charset the JDK doesn't know (or this port doesn't carry).
pub fn java_get_bytes(s: &str, charset: &str) -> Option<Vec<u8>> {
    let name = charset.to_ascii_uppercase().replace('_', "-");
    let utf16 = |be: bool, bom: bool| {
        let mut v = Vec::new();
        if bom {
            v.extend_from_slice(&[0xFE, 0xFF]);
        }
        for u in s.encode_utf16() {
            let b = u.to_be_bytes();
            if be {
                v.extend_from_slice(&b);
            } else {
                v.extend_from_slice(&[b[1], b[0]]);
            }
        }
        v
    };
    let utf32 = |be: bool| {
        let mut v = Vec::new();
        for c in s.chars() {
            let b = (c as u32).to_be_bytes();
            if be {
                v.extend_from_slice(&b);
            } else {
                v.extend(b.iter().rev());
            }
        }
        v
    };
    let single = |max: u32| s.chars().map(|c| if (c as u32) <= max { c as u8 } else { b'?' }).collect::<Vec<u8>>();
    Some(match name.as_str() {
        "UTF-8" | "UTF8" | "UNICODE-1-1-UTF-8" => s.as_bytes().to_vec(),
        // Big-endian with a byte-order mark, as Java's UTF-16 encoder writes.
        "UTF-16" | "UTF16" | "UNICODE" => utf16(true, true),
        "UTF-16BE" | "UTF16BE" | "X-UTF-16BE" | "ISO-10646-UCS-2" | "UNICODEBIGUNMARKED" => utf16(true, false),
        "UTF-16LE" | "UTF16LE" | "X-UTF-16LE" | "UNICODELITTLEUNMARKED" => utf16(false, false),
        "X-UTF-16LE-BOM" | "UNICODELITTLE" => {
            let mut v = vec![0xFF, 0xFE];
            v.extend(utf16(false, false));
            v
        }
        "UTF-32" | "UTF32" | "UTF-32BE" | "UTF32BE" | "X-UTF-32BE" => utf32(true),
        "UTF-32LE" | "UTF32LE" | "X-UTF-32LE" => utf32(false),
        // Java's ISO-8859-1 is Latin-1 itself (encoding_rs maps the label to windows-1252).
        "ISO-8859-1" | "ISO8859-1" | "ISO-IR-100" | "LATIN1" | "L1" | "IBM819" | "CP819" | "CSISOLATIN1" | "819"
        | "IBM-819" | "ISO-8859-1:1987" | "8859-1" => single(0xFF),
        "US-ASCII" | "ASCII" | "ISO646-US" | "US" | "IBM367" | "CP367" | "CSASCII" | "DEFAULT" | "646" | "ISO-IR-6"
        | "ANSI-X3.4-1968" | "ANSI-X3.4-1986" | "ISO-646.IRV:1991" | "ISO-646.IRV:1983" | "ASCII7" => single(0x7F),
        _ => {
            // Java's EUC-JP (JIS X 0212 too) and Big5 (no HKSCS), whose WHATWG namesakes encode differently.
            if let Some(cs) = java_compat::charset::Charset::for_name(charset) {
                return Some(cs.encode(s));
            }
            let enc = java_charset_in_encoding_rs(&name)?;
            let mut out = Vec::new();
            let mut encoder = enc.new_encoder();
            let mut buf = [0u8; 16];
            for c in s.chars() {
                let mut tmp = [0u8; 4];
                let (result, _, written) =
                    encoder.encode_from_utf8_without_replacement(c.encode_utf8(&mut tmp), &mut buf, false);
                match result {
                    encoding_rs::EncoderResult::InputEmpty => out.extend_from_slice(&buf[..written]),
                    _ => out.push(b'?'),
                }
            }
            out
        }
    })
}

/// The encoding_rs encoding of a Java charset name (upper-cased, `_` as `-`). encoding_rs knows the WHATWG labels;
/// only those naming the same charset as Java's are used (not EUC-JP, whose Java encoder also writes JIS X 0212, nor
/// Big5, which differs from WHATWG's Big5-HKSCS: `java_get_bytes` takes those two from java-compat-rs; decoding them,
/// `java_new_string`, is not carried).
fn java_charset_in_encoding_rs(name: &str) -> Option<&'static encoding_rs::Encoding> {
    Some(match name {
        "WINDOWS-1250" | "CP1250" => encoding_rs::WINDOWS_1250,
        "WINDOWS-1251" | "CP1251" => encoding_rs::WINDOWS_1251,
        "WINDOWS-1252" | "CP1252" => encoding_rs::WINDOWS_1252,
        "WINDOWS-1253" | "CP1253" => encoding_rs::WINDOWS_1253,
        "WINDOWS-1254" | "CP1254" => encoding_rs::WINDOWS_1254,
        "WINDOWS-1255" | "CP1255" => encoding_rs::WINDOWS_1255,
        "WINDOWS-1256" | "CP1256" => encoding_rs::WINDOWS_1256,
        "WINDOWS-1257" | "CP1257" => encoding_rs::WINDOWS_1257,
        "WINDOWS-1258" | "CP1258" => encoding_rs::WINDOWS_1258,
        "ISO-8859-2" | "ISO8859-2" | "LATIN2" => encoding_rs::ISO_8859_2,
        "ISO-8859-3" | "ISO8859-3" | "LATIN3" => encoding_rs::ISO_8859_3,
        "ISO-8859-4" | "ISO8859-4" | "LATIN4" => encoding_rs::ISO_8859_4,
        "ISO-8859-5" | "ISO8859-5" | "CYRILLIC" => encoding_rs::ISO_8859_5,
        "ISO-8859-6" | "ISO8859-6" | "ARABIC" => encoding_rs::ISO_8859_6,
        "ISO-8859-7" | "ISO8859-7" | "GREEK" => encoding_rs::ISO_8859_7,
        "ISO-8859-8" | "ISO8859-8" | "HEBREW" => encoding_rs::ISO_8859_8,
        "ISO-8859-10" | "ISO8859-10" | "LATIN6" => encoding_rs::ISO_8859_10,
        "ISO-8859-13" | "ISO8859-13" => encoding_rs::ISO_8859_13,
        "ISO-8859-15" | "ISO8859-15" | "LATIN9" => encoding_rs::ISO_8859_15,
        "ISO-8859-16" | "ISO8859-16" => encoding_rs::ISO_8859_16,
        "KOI8-R" => encoding_rs::KOI8_R,
        "KOI8-U" => encoding_rs::KOI8_U,
        "SHIFT-JIS" | "SJIS" | "MS-KANJI" => encoding_rs::SHIFT_JIS,
        "EUC-KR" => encoding_rs::EUC_KR,
        "GB18030" => encoding_rs::GB18030,
        _ => return None,
    })
}

/// `new String(bytes, charsetName)` (also what an `InputStreamReader` in that charset reads): malformed input becomes
/// U+FFFD; `None` for a charset the JDK doesn't know (or this port doesn't carry).
pub fn java_new_string(bytes: &[u8], charset: &str) -> Option<String> {
    let name = charset.to_ascii_uppercase().replace('_', "-");
    let utf16 = |bytes: &[u8], le: bool| {
        let enc = if le { encoding_rs::UTF_16LE } else { encoding_rs::UTF_16BE };
        enc.decode_without_bom_handling(bytes).0.into_owned()
    };
    let utf32 = |bytes: &[u8], le: bool| {
        bytes
            .chunks(4)
            .map(|c| {
                let v = match <[u8; 4]>::try_from(c) {
                    Ok(b) if le => u32::from_le_bytes(b),
                    Ok(b) => u32::from_be_bytes(b),
                    Err(_) => u32::MAX,
                };
                char::from_u32(v).unwrap_or('\u{FFFD}')
            })
            .collect::<String>()
    };
    Some(match name.as_str() {
        "UTF-8" | "UTF8" | "UNICODE-1-1-UTF-8" => String::from_utf8_lossy(bytes).into_owned(),
        // Java's UTF-16 decoder reads a byte-order mark (dropping it), big-endian without one.
        "UTF-16" | "UTF16" | "UNICODE" => match bytes {
            [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
            [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
            _ => utf16(bytes, false),
        },
        "UTF-16BE" | "UTF16BE" | "X-UTF-16BE" | "ISO-10646-UCS-2" | "UNICODEBIGUNMARKED" => utf16(bytes, false),
        "UTF-16LE" | "UTF16LE" | "X-UTF-16LE" | "UNICODELITTLEUNMARKED" => utf16(bytes, true),
        "X-UTF-16LE-BOM" | "UNICODELITTLE" => utf16(bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes), true),
        "UTF-32" | "UTF32" | "UTF-32BE" | "UTF32BE" | "X-UTF-32BE" => utf32(bytes, false),
        "UTF-32LE" | "UTF32LE" | "X-UTF-32LE" => utf32(bytes, true),
        "ISO-8859-1" | "ISO8859-1" | "ISO-IR-100" | "LATIN1" | "L1" | "IBM819" | "CP819" | "CSISOLATIN1" | "819"
        | "IBM-819" | "ISO-8859-1:1987" | "8859-1" => bytes.iter().map(|&b| b as char).collect(),
        "US-ASCII" | "ASCII" | "ISO646-US" | "US" | "IBM367" | "CP367" | "CSASCII" | "DEFAULT" | "646" | "ISO-IR-6"
        | "ANSI-X3.4-1968" | "ANSI-X3.4-1986" | "ISO-646.IRV:1991" | "ISO-646.IRV:1983" | "ASCII7" => {
            bytes.iter().map(|&b| if b < 0x80 { b as char } else { '\u{FFFD}' }).collect()
        }
        _ => java_charset_in_encoding_rs(&name)?.decode_without_bom_handling(bytes).0.into_owned(),
    })
}
