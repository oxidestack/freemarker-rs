//! Java's numbers as FreeMarker sees them: the boxed `java.lang.Number` classes a data model hands over, `BigDecimal`
//! (what number literals and every `ArithmeticEngine.BIGDECIMAL_ENGINE` result are), their `toString()`, the
//! arithmetic of the BigDecimal engine, and the two `DecimalFormat` patterns the engine formats with under Keycloak's
//! configuration: `NumberFormat.getNumberInstance(Locale.US)` (`#,##0.###`, the `number` format) and
//! `LegacyCFormat`'s `0.################` (`?c`).

use std::cmp::Ordering;

use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// `java.math.BigDecimal`: `unscaled × 10^-scale`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigDecimal {
    pub unscaled: BigInt,
    pub scale: i32,
}

/// `java.math.RoundingMode`, the ones FreeMarker uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    HalfUp,
    HalfEven,
    Down,
    Floor,
    Ceiling,
}

fn pow10(n: u32) -> BigInt {
    num_traits::pow(BigInt::from(10), n as usize)
}

impl BigDecimal {
    pub fn new(unscaled: BigInt, scale: i32) -> BigDecimal {
        BigDecimal { unscaled, scale }
    }

    pub fn from_i64(v: i64) -> BigDecimal {
        BigDecimal::new(BigInt::from(v), 0)
    }

    /// `new BigDecimal(String)`.
    pub fn parse(s: &str) -> Option<BigDecimal> {
        let (neg, rest) = match s.as_bytes().first()? {
            b'-' => (true, &s[1..]),
            b'+' => (false, &s[1..]),
            _ => (false, s),
        };
        let (mantissa, exp) = match rest.find(['e', 'E']) {
            Some(i) => (&rest[..i], rest[i + 1..].parse::<i64>().ok()?),
            None => (rest, 0),
        };
        let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if (int.is_empty() && frac.is_empty()) || !int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        let digits = format!("{int}{frac}");
        let mut unscaled: BigInt = digits.parse().ok()?;
        if neg {
            unscaled = -unscaled;
        }
        let scale = frac.len() as i64 - exp;
        Some(BigDecimal::new(unscaled, i32::try_from(scale).ok()?))
    }

    pub fn signum(&self) -> i32 {
        match self.unscaled.sign() {
            Sign::Minus => -1,
            Sign::NoSign => 0,
            Sign::Plus => 1,
        }
    }

    fn with_scale_exact(&self, scale: i32) -> BigInt {
        // Only for scale >= self.scale.
        &self.unscaled * pow10((scale - self.scale) as u32)
    }

    fn aligned(&self, other: &BigDecimal) -> (BigInt, BigInt, i32) {
        let scale = self.scale.max(other.scale);
        (self.with_scale_exact(scale), other.with_scale_exact(scale), scale)
    }

    pub fn add(&self, other: &BigDecimal) -> BigDecimal {
        let (a, b, scale) = self.aligned(other);
        BigDecimal::new(a + b, scale)
    }

    pub fn sub(&self, other: &BigDecimal) -> BigDecimal {
        let (a, b, scale) = self.aligned(other);
        BigDecimal::new(a - b, scale)
    }

    pub fn mul(&self, other: &BigDecimal) -> BigDecimal {
        BigDecimal::new(&self.unscaled * &other.unscaled, self.scale + other.scale)
    }

    pub fn negate(&self) -> BigDecimal {
        BigDecimal::new(-&self.unscaled, self.scale)
    }

    pub fn cmp(&self, other: &BigDecimal) -> Ordering {
        let (a, b, _) = self.aligned(other);
        a.cmp(&b)
    }

    /// Divides `num` by `den` (both integers) and rounds the quotient to an integer.
    fn round_div(num: &BigInt, den: &BigInt, mode: Rounding) -> BigInt {
        let (q, r) = num.div_rem(den);
        if r.is_zero() {
            return q;
        }
        let negative = (num.sign() == Sign::Minus) != (den.sign() == Sign::Minus);
        let twice = (r.abs() * 2u32).cmp(&den.abs());
        let away = match mode {
            Rounding::Down => false,
            Rounding::HalfUp => twice != Ordering::Less,
            Rounding::HalfEven => match twice {
                Ordering::Greater => true,
                Ordering::Less => false,
                Ordering::Equal => q.is_odd(),
            },
            Rounding::Floor => negative,
            Rounding::Ceiling => !negative,
        };
        if away { if negative { q - 1 } else { q + 1 } } else { q }
    }

    /// `setScale(scale, mode)`.
    pub fn set_scale(&self, scale: i32, mode: Rounding) -> BigDecimal {
        if scale >= self.scale {
            BigDecimal::new(self.with_scale_exact(scale), scale)
        } else {
            let den = pow10((self.scale - scale) as u32);
            BigDecimal::new(BigDecimal::round_div(&self.unscaled, &den, mode), scale)
        }
    }

    /// `divide(divisor, scale, mode)`; `None` on division by zero.
    pub fn divide(&self, other: &BigDecimal, scale: i32, mode: Rounding) -> Option<BigDecimal> {
        if other.unscaled.is_zero() {
            return None;
        }
        // self / other = (u1 / u2) * 10^(s2 - s1); wanted: q * 10^-scale.
        let shift = scale as i64 + other.scale as i64 - self.scale as i64;
        let (num, den) = if shift >= 0 {
            (&self.unscaled * pow10(shift as u32), other.unscaled.clone())
        } else {
            (self.unscaled.clone(), &other.unscaled * pow10((-shift) as u32))
        };
        Some(BigDecimal::new(BigDecimal::round_div(&num, &den, mode), scale))
    }

    fn unscaled_digits(&self) -> String {
        self.unscaled.abs().to_string()
    }

    /// `toString()`.
    pub fn to_java_string(&self) -> String {
        let digits = self.unscaled_digits();
        let sign = if self.signum() < 0 { "-" } else { "" };
        let scale = self.scale as i64;
        let adjusted = -scale + (digits.len() as i64 - 1);
        let body = if scale == 0 {
            digits
        } else if scale > 0 && adjusted >= -6 {
            let scale = scale as usize;
            if digits.len() > scale {
                format!("{}.{}", &digits[..digits.len() - scale], &digits[digits.len() - scale..])
            } else {
                format!("0.{}{digits}", "0".repeat(scale - digits.len()))
            }
        } else {
            let exp = if adjusted >= 0 { format!("+{adjusted}") } else { adjusted.to_string() };
            if digits.len() > 1 {
                format!("{}.{}E{exp}", &digits[..1], &digits[1..])
            } else {
                format!("{digits}E{exp}")
            }
        };
        format!("{sign}{body}")
    }

    /// `toPlainString()`.
    pub fn to_plain_string(&self) -> String {
        let digits = self.unscaled_digits();
        let sign = if self.signum() < 0 { "-" } else { "" };
        if self.scale <= 0 {
            let zeros = if self.unscaled.is_zero() { String::new() } else { "0".repeat((-self.scale) as usize) };
            return format!("{sign}{digits}{zeros}");
        }
        let scale = self.scale as usize;
        if digits.len() > scale {
            format!("{sign}{}.{}", &digits[..digits.len() - scale], &digits[digits.len() - scale..])
        } else {
            format!("{sign}0.{}{digits}", "0".repeat(scale - digits.len()))
        }
    }

    pub fn to_f64(&self) -> f64 {
        self.to_java_string().parse().unwrap_or(f64::NAN)
    }

    /// The integer part (`toBigInteger()`).
    pub fn to_big_integer(&self) -> BigInt {
        if self.scale <= 0 { self.with_scale_exact(0) } else { &self.unscaled / pow10(self.scale as u32) }
    }

    /// `longValue()`: the integer part, its low 64 bits.
    pub fn to_i64_wrapping(&self) -> i64 {
        big_to_i64_wrapping(&self.to_big_integer())
    }

    /// `stripTrailingZeros()`.
    pub fn strip_trailing_zeros(&self) -> BigDecimal {
        if self.unscaled.is_zero() {
            return BigDecimal::new(BigInt::zero(), 0);
        }
        let mut u = self.unscaled.clone();
        let mut scale = self.scale;
        let ten = BigInt::from(10);
        loop {
            let (q, r) = u.div_rem(&ten);
            if !r.is_zero() {
                break;
            }
            u = q;
            scale -= 1;
        }
        BigDecimal::new(u, scale)
    }
}

fn big_to_i64_wrapping(b: &BigInt) -> i64 {
    let (sign, digits) = b.to_u64_digits();
    let low = digits.first().copied().unwrap_or(0);
    let v = low as i64;
    if sign == Sign::Minus { v.wrapping_neg() } else { v }
}

/// A `java.lang.Number`, by class.
#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    BigInteger(BigInt),
    BigDecimal(BigDecimal),
}

impl From<i32> for Number {
    fn from(v: i32) -> Number {
        Number::Int(v)
    }
}

impl From<i64> for Number {
    fn from(v: i64) -> Number {
        Number::Long(v)
    }
}

impl From<f64> for Number {
    fn from(v: f64) -> Number {
        Number::Double(v)
    }
}

impl Number {
    /// The Java class name (`java.lang.Integer`, ...).
    pub fn class_name(&self) -> &'static str {
        match self {
            Number::Byte(_) => "java.lang.Byte",
            Number::Short(_) => "java.lang.Short",
            Number::Int(_) => "java.lang.Integer",
            Number::Long(_) => "java.lang.Long",
            Number::Float(_) => "java.lang.Float",
            Number::Double(_) => "java.lang.Double",
            Number::BigInteger(_) => "java.math.BigInteger",
            Number::BigDecimal(_) => "java.math.BigDecimal",
        }
    }

    /// `toString()`.
    pub fn to_java_string(&self) -> String {
        match self {
            Number::Byte(v) => v.to_string(),
            Number::Short(v) => v.to_string(),
            Number::Int(v) => v.to_string(),
            Number::Long(v) => v.to_string(),
            Number::Float(v) => float_to_string(*v),
            Number::Double(v) => double_to_string(*v),
            Number::BigInteger(v) => v.to_string(),
            Number::BigDecimal(v) => v.to_java_string(),
        }
    }

    pub fn signum(&self) -> i32 {
        fn s<T: PartialOrd + Default>(v: T) -> i32 {
            if v > T::default() {
                1
            } else if v < T::default() {
                -1
            } else {
                0
            }
        }
        match self {
            Number::Byte(v) => s(*v),
            Number::Short(v) => s(*v),
            Number::Int(v) => s(*v),
            Number::Long(v) => s(*v),
            Number::Float(v) => s(*v),
            Number::Double(v) => s(*v),
            Number::BigInteger(v) => match v.sign() {
                Sign::Minus => -1,
                Sign::NoSign => 0,
                Sign::Plus => 1,
            },
            Number::BigDecimal(v) => v.signum(),
        }
    }

    pub fn is_integral_class(&self) -> bool {
        matches!(self, Number::Byte(_) | Number::Short(_) | Number::Int(_) | Number::Long(_) | Number::BigInteger(_))
    }

    /// `ArithmeticEngine.toBigDecimal`; `None` for infinities and NaN.
    pub fn to_big_decimal(&self) -> Option<BigDecimal> {
        Some(match self {
            Number::Byte(v) => BigDecimal::from_i64(*v as i64),
            Number::Short(v) => BigDecimal::from_i64(*v as i64),
            Number::Int(v) => BigDecimal::from_i64(*v as i64),
            Number::Long(v) => BigDecimal::from_i64(*v),
            Number::BigInteger(v) => BigDecimal::new(v.clone(), 0),
            Number::BigDecimal(v) => v.clone(),
            Number::Float(_) | Number::Double(_) => BigDecimal::parse(&self.to_java_string())?,
        })
    }

    /// `doubleValue()`.
    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Byte(v) => *v as f64,
            Number::Short(v) => *v as f64,
            Number::Int(v) => *v as f64,
            Number::Long(v) => *v as f64,
            Number::Float(v) => *v as f64,
            Number::Double(v) => *v,
            Number::BigInteger(v) => v.to_f64().unwrap_or(f64::NAN),
            Number::BigDecimal(v) => v.to_f64(),
        }
    }

    /// `longValue()`.
    pub fn to_i64(&self) -> i64 {
        match self {
            Number::Byte(v) => *v as i64,
            Number::Short(v) => *v as i64,
            Number::Int(v) => *v as i64,
            Number::Long(v) => *v,
            Number::Float(v) => java_d2l(*v as f64),
            Number::Double(v) => java_d2l(*v),
            Number::BigInteger(v) => big_to_i64_wrapping(v),
            Number::BigDecimal(v) => v.to_i64_wrapping(),
        }
    }

    /// `intValue()`.
    pub fn to_i32(&self) -> i32 {
        match self {
            Number::Float(v) => java_d2i(*v as f64),
            Number::Double(v) => java_d2i(*v),
            _ => self.to_i64() as i32,
        }
    }

    pub fn is_nan(&self) -> bool {
        match self {
            Number::Float(v) => v.is_nan(),
            Number::Double(v) => v.is_nan(),
            _ => false,
        }
    }

    pub fn is_infinite(&self) -> bool {
        match self {
            Number::Float(v) => v.is_infinite(),
            Number::Double(v) => v.is_infinite(),
            _ => false,
        }
    }

    /// `ArithmeticEngine.BigDecimalEngine.compareNumbers`.
    pub fn compare(&self, other: &Number) -> Result<Ordering, String> {
        let (s1, s2) = (self.signum(), other.signum());
        if s1 != s2 {
            return Ok(s1.cmp(&s2));
        }
        if s1 == 0 && !self.is_nan() && !other.is_nan() {
            return Ok(Ordering::Equal);
        }
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => return Ok(a.cmp(b)),
            (Number::Long(a), Number::Long(b)) => return Ok(a.cmp(b)),
            (Number::Byte(a), Number::Byte(b)) => return Ok(a.cmp(b)),
            (Number::Short(a), Number::Short(b)) => return Ok(a.cmp(b)),
            (Number::Double(a), Number::Double(b)) => return Ok(java_double_compare(*a, *b)),
            (Number::Float(a), Number::Float(b)) => return Ok(java_double_compare(*a as f64, *b as f64)),
            (Number::BigDecimal(a), Number::BigDecimal(b)) => return Ok(a.cmp(b)),
            _ => {}
        }
        let finite_only = |n: &Number| !matches!(n, Number::Float(_) | Number::Double(_));
        for (first, second, flip) in [(self, other, false), (other, self, true)] {
            if first.is_infinite() {
                let f = first.to_f64();
                if finite_only(second) {
                    let o = if f < 0.0 { Ordering::Less } else { Ordering::Greater };
                    return Ok(if flip { o.reverse() } else { o });
                }
                let o = java_double_compare(f, second.to_f64());
                return Ok(if flip { o.reverse() } else { o });
            }
        }
        let a = self.to_big_decimal().ok_or_else(|| cant_convert(self))?;
        let b = other.to_big_decimal().ok_or_else(|| cant_convert(other))?;
        Ok(a.cmp(&b))
    }
}

fn cant_convert(n: &Number) -> String {
    format!("Can't parse this as BigDecimal number: {}", crate::lexer::jquote(&n.to_java_string()))
}

pub(crate) fn java_d2l(d: f64) -> i64 {
    if d.is_nan() { 0 } else { d as i64 }
}

pub(crate) fn java_d2i(d: f64) -> i32 {
    if d.is_nan() { 0 } else { d as i32 }
}

/// `Double.compare`.
pub fn java_double_compare(a: f64, b: f64) -> Ordering {
    match a.partial_cmp(&b) {
        Some(Ordering::Equal) => {
            // 0.0 vs -0.0
            let (sa, sb) = (a.is_sign_negative(), b.is_sign_negative());
            sb.cmp(&sa)
        }
        Some(o) => o,
        None => a.is_nan().cmp(&b.is_nan()),
    }
}

/// The BigDecimal engine's operations (`ArithmeticEngine.BigDecimalEngine`).
pub mod engine {
    use super::*;

    /// `BigDecimalEngine.toNumber` (`toBigDecimalOrDouble`): `INF`/`Infinity`, `-INF`/`-Infinity` and `NaN` as
    /// doubles, anything else as `new BigDecimal(s)`; `None` where that throws `NumberFormatException`.
    pub fn to_number(s: &str) -> Option<Number> {
        Some(match s {
            "INF" | "Infinity" => Number::Double(f64::INFINITY),
            "-INF" | "-Infinity" => Number::Double(f64::NEG_INFINITY),
            "NaN" => Number::Double(f64::NAN),
            _ => Number::BigDecimal(BigDecimal::parse(s)?),
        })
    }

    const MIN_SCALE: i32 = 12;
    const MAX_SCALE: i32 = 12;

    fn bd(n: &Number) -> Result<BigDecimal, String> {
        n.to_big_decimal().ok_or_else(|| {
            if n.is_infinite() {
                let simple = n.class_name().rsplit('.').next().unwrap();
                format!("It's impossible to convert an infinite value ({simple} {}) to BigDecimal.", n.to_java_string())
            } else {
                cant_convert(n)
            }
        })
    }

    pub fn add(a: &Number, b: &Number) -> Result<Number, String> {
        Ok(Number::BigDecimal(bd(a)?.add(&bd(b)?)))
    }

    pub fn subtract(a: &Number, b: &Number) -> Result<Number, String> {
        Ok(Number::BigDecimal(bd(a)?.sub(&bd(b)?)))
    }

    pub fn multiply(a: &Number, b: &Number) -> Result<Number, String> {
        let r = bd(a)?.mul(&bd(b)?);
        Ok(Number::BigDecimal(if r.scale > MAX_SCALE { r.set_scale(MAX_SCALE, Rounding::HalfUp) } else { r }))
    }

    pub fn divide(a: &Number, b: &Number) -> Result<Number, String> {
        let (l, r) = (bd(a)?, bd(b)?);
        let scale = l.scale.max(r.scale).max(MIN_SCALE);
        l.divide(&r, scale, Rounding::HalfUp).map(Number::BigDecimal).ok_or_else(|| "/ by zero".to_string())
    }

    pub fn modulus(a: &Number, b: &Number) -> Result<Number, String> {
        let (l, r) = (a.to_i64(), b.to_i64());
        if r == 0 {
            return Err("/ by zero".into());
        }
        Ok(Number::Long(l.wrapping_rem(r)))
    }

    /// `toNumber(String)` for a number literal: `new BigDecimal(s)` (INF/NaN never reach here from the parser).
    pub fn literal(s: &str) -> Number {
        match BigDecimal::parse(s) {
            Some(b) => Number::BigDecimal(b),
            None => Number::Double(s.parse().unwrap_or(f64::NAN)),
        }
    }
}

/// The shortest decimal digits that round-trip to `d` (finite, non-zero), and the decimal exponent of the first
/// digit: `d = 0.d1d2... × 10^(exp + 1)`.
fn shortest_digits(d: f64) -> (Vec<u8>, i32) {
    let s = format!("{:e}", d.abs());
    let (mantissa, exp) = s.split_once('e').unwrap();
    let digits: Vec<u8> = mantissa.bytes().filter(|b| b.is_ascii_digit()).collect();
    (digits, exp.parse().unwrap())
}

fn shortest_digits_f32(f: f32) -> (Vec<u8>, i32) {
    let s = format!("{:e}", f.abs());
    let (mantissa, exp) = s.split_once('e').unwrap();
    let digits: Vec<u8> = mantissa.bytes().filter(|b| b.is_ascii_digit()).collect();
    (digits, exp.parse().unwrap())
}

fn java_fp_to_string((digits, exponent): (Vec<u8>, i32), negative: bool, abs: f64) -> String {
    let digits = String::from_utf8(digits).unwrap();
    let digits = match digits.trim_end_matches('0') {
        "" => "0".to_string(),
        t => t.to_string(),
    };
    let sign = if negative { "-" } else { "" };
    if (1e-3..1e7).contains(&abs) {
        let point = exponent + 1;
        let (int, frac) = if point <= 0 {
            ("0".to_string(), format!("{}{digits}", "0".repeat((-point) as usize)))
        } else if point as usize >= digits.len() {
            (format!("{digits}{}", "0".repeat(point as usize - digits.len())), "0".to_string())
        } else {
            (digits[..point as usize].to_string(), digits[point as usize..].to_string())
        };
        format!("{sign}{int}.{frac}")
    } else {
        let frac = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{sign}{}.{frac}E{exponent}", &digits[..1])
    }
}

/// `Double.toString(d)` (JDK 19+: the shortest decimal that rounds to `d`).
pub fn double_to_string(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    java_fp_to_string(shortest_digits(d), d < 0.0, d.abs())
}

/// `Float.toString(f)`.
pub fn float_to_string(f: f32) -> String {
    if f.is_nan() || f.is_infinite() || f == 0.0 {
        return double_to_string(f as f64);
    }
    java_fp_to_string(shortest_digits_f32(f), f < 0.0, f.abs() as f64)
}

/// A `DecimalFormat` restricted to the patterns `#,##0.###`-like (`grouping`) and `0.####...`: at least one integer
/// digit, `min_frac..=max_frac` fraction digits, HALF_EVEN rounding, en_US symbols.
#[derive(Debug, Clone)]
pub struct SimpleDecimalFormat {
    pub grouping: bool,
    pub min_frac: usize,
    pub max_frac: usize,
    pub infinity: &'static str,
    pub nan: &'static str,
}

impl SimpleDecimalFormat {
    /// `NumberFormat.getNumberInstance(Locale.US)`: `#,##0.###`.
    pub const NUMBER_EN_US: SimpleDecimalFormat =
        SimpleDecimalFormat { grouping: true, min_frac: 0, max_frac: 3, infinity: "∞", nan: "NaN" };
    /// `LegacyCFormat`'s prototype at incompatible_improvements < 2.3.21: `0.################`.
    pub const LEGACY_C_2_3_0: SimpleDecimalFormat =
        SimpleDecimalFormat { grouping: false, min_frac: 0, max_frac: 16, infinity: "∞", nan: "NaN" };
    /// `LegacyCFormat`'s prototype from incompatible_improvements 2.3.21: the 2.3.0 one with the `INF` and `NaN`
    /// symbols.
    pub const LEGACY_C_2_3_21: SimpleDecimalFormat =
        SimpleDecimalFormat { grouping: false, min_frac: 0, max_frac: 16, infinity: "INF", nan: "NaN" };

    /// `NumericalOutput`'s format (`#{...}`): the locale's number format without grouping.
    pub fn numerical(min: i32, max: i32) -> SimpleDecimalFormat {
        SimpleDecimalFormat {
            grouping: false,
            min_frac: min.max(0) as usize,
            max_frac: max.max(0) as usize,
            infinity: "∞",
            nan: "NaN",
        }
    }

    pub fn format(&self, n: &Number) -> String {
        let (negative, digits, point) = match n {
            Number::Double(_) | Number::Float(_) => {
                let d = n.to_f64();
                if d.is_nan() {
                    return self.nan.to_string();
                }
                if d.is_infinite() {
                    return format!("{}{}", if d < 0.0 { "-" } else { "" }, self.infinity);
                }
                let negative = d.is_sign_negative();
                if d == 0.0 {
                    (negative, vec![], 0)
                } else {
                    // `DecimalFormat.format(Object)` formats a Float as its `doubleValue()`.
                    let (digits, exp) = shortest_digits(d);
                    let exact = match n {
                        Number::Float(f) => exact_decimal(*f as f64),
                        _ => exact_decimal(d),
                    };
                    return self.finish(negative, digits, exp + 1, Some(exact));
                }
            }
            _ => {
                let b = n.to_big_decimal().unwrap();
                let s = b.unscaled.abs().to_string();
                let point = s.len() as i32 - b.scale;
                (b.signum() < 0, s.into_bytes(), point)
            }
        };
        self.finish(negative, digits, point, None)
    }

    /// `digits` (ASCII) with the decimal point after `point` of them; `exact` is the exact value of a binary
    /// floating point number, for breaking ties as the JDK does.
    fn finish(&self, negative: bool, mut digits: Vec<u8>, mut point: i32, exact: Option<BigDecimal>) -> String {
        // Strip leading zeros (BigDecimal digits have none except for zero itself).
        while digits.first() == Some(&b'0') {
            digits.remove(0);
            point -= 1;
        }
        // Round to max_frac fraction digits.
        let keep = point + self.max_frac as i32;
        if (digits.len() as i32) > keep {
            let cut = keep.max(0) as usize;
            let round_up = if keep < 0 {
                false
            } else {
                let first = digits[cut];
                let rest_nonzero = digits[cut + 1..].iter().any(|&d| d != b'0');
                if first > b'5' || (first == b'5' && rest_nonzero) {
                    true
                } else if first < b'5' {
                    false
                } else {
                    // A tie in the decimal digits.
                    match &exact {
                        Some(exact) => {
                            let shown = BigDecimal::new(
                                String::from_utf8(digits.clone()).unwrap().parse().unwrap(),
                                digits.len() as i32 - point,
                            );
                            match exact.abs_cmp(&shown) {
                                Ordering::Greater => true,
                                Ordering::Less => false,
                                Ordering::Equal => cut > 0 && (digits[cut - 1] - b'0') % 2 == 1,
                            }
                        }
                        None => cut > 0 && (digits[cut - 1] - b'0') % 2 == 1,
                    }
                }
            };
            digits.truncate(cut);
            if round_up {
                let mut i = digits.len();
                loop {
                    if i == 0 {
                        digits.insert(0, b'1');
                        point += 1;
                        break;
                    }
                    i -= 1;
                    if digits[i] == b'9' {
                        digits[i] = b'0';
                    } else {
                        digits[i] += 1;
                        break;
                    }
                }
            }
        }
        // Integer and fraction parts.
        let mut int = String::new();
        let mut frac = String::new();
        for i in 0..point.max(0) {
            int.push(digits.get(i as usize).map(|&d| d as char).unwrap_or('0'));
        }
        if point < 0 {
            frac.push_str(&"0".repeat((-point) as usize));
        }
        for &d in digits.iter().skip(point.max(0) as usize) {
            frac.push(d as char);
        }
        while frac.len() > self.min_frac && frac.ends_with('0') {
            frac.pop();
        }
        while frac.len() < self.min_frac {
            frac.push('0');
        }
        if frac.len() > self.max_frac {
            frac.truncate(self.max_frac);
        }
        if int.is_empty() {
            int.push('0');
        }
        let int = if self.grouping { group(&int) } else { int };
        let sign = if negative { "-" } else { "" };
        if frac.is_empty() { format!("{sign}{int}") } else { format!("{sign}{int}.{frac}") }
    }
}

fn group(int: &str) -> String {
    let mut out = String::new();
    let n = int.len();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl BigDecimal {
    fn abs_cmp(&self, other: &BigDecimal) -> Ordering {
        BigDecimal::new(self.unscaled.abs(), self.scale).cmp(&BigDecimal::new(other.unscaled.abs(), other.scale))
    }
}

/// `new BigDecimal(d)`: the exact value of a finite double.
pub fn exact_decimal(d: f64) -> BigDecimal {
    let bits = d.to_bits();
    let negative = bits >> 63 == 1;
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (mantissa, e) = if exp == 0 { (frac, -1074) } else { (frac | (1u64 << 52), exp - 1075) };
    let m = BigInt::from(mantissa);
    let v = if e >= 0 {
        BigDecimal::new(m << (e as usize), 0)
    } else {
        // m / 2^-e = m * 5^-e / 10^-e
        let five = num_traits::pow(BigInt::from(5), (-e) as usize);
        BigDecimal::new(m * five, -e)
    };
    if negative { v.negate() } else { v }
}

/// `true` if the number is integral (`NumberUtil.isIntegerBigDecimal`-like, used by `?is_*` and formats).
pub fn is_whole(n: &Number) -> bool {
    match n {
        Number::Double(d) => d.fract() == 0.0,
        Number::Float(f) => f.fract() == 0.0,
        Number::BigDecimal(b) => b.scale <= 0 || b.strip_trailing_zeros().scale <= 0,
        _ => true,
    }
}

#[allow(dead_code)]
fn one() -> BigInt {
    BigInt::one()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let f = SimpleDecimalFormat::NUMBER_EN_US;
        assert_eq!(f.format(&Number::Int(1234567)), "1,234,567");
        assert_eq!(f.format(&Number::Double(1234.56789)), "1,234.568");
        assert_eq!(f.format(&engine::literal("12345.6785")), "12,345.678");
        assert_eq!(f.format(&engine::literal("-0.0001")), "-0");
        let c = SimpleDecimalFormat::LEGACY_C_2_3_0;
        assert_eq!(c.format(&Number::Double(0.1)), "0.1");
        assert_eq!(c.format(&engine::divide(&Number::Int(1), &Number::Int(3)).unwrap()), "0.333333333333");
        assert_eq!(double_to_string(1e7), "1.0E7");
        assert_eq!(double_to_string(0.001), "0.001");
        assert_eq!(BigDecimal::parse("1E+3").unwrap().to_java_string(), "1E+3");
    }
}
