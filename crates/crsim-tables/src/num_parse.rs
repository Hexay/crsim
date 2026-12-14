//! The number parsing and formatting the game tables and the expression builtins assume, exact to
//! the digit, plus the lenient `parse_as_*` readers for numbers stored as text. Pinned by `tests/jnode.rs`.

/// Strips every char at or below U+0020 from both ends.
pub fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// An optional sign and decimal digits, no surrounding whitespace. Gotcha: ASCII digits only.
pub fn parse_int(s: &str) -> Option<i32> {
    s.parse::<i32>().ok()
}

/// As [`parse_int`] for i64.
pub fn parse_long(s: &str) -> Option<i64> {
    s.parse::<i64>().ok()
}

/// Trims, then a decimal with an optional sign, exponent and one trailing `fFdD`, or `NaN` /
/// `Infinity`. Panics on a hex float with a `p` exponent, which is not supported.
pub fn parse_double(s: &str) -> Option<f64> {
    let t = trim(s);
    let b = t.as_bytes();
    let mut i = 0;
    let negative = match b.first() {
        Some(b'-') => {
            i = 1;
            true
        }
        Some(b'+') => {
            i = 1;
            false
        }
        _ => false,
    };
    let rest = &t[i..];
    if rest.starts_with('N') {
        return (rest == "NaN").then_some(f64::NAN);
    }
    if rest.starts_with('I') {
        return (rest == "Infinity").then_some(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if rest.len() > 1 && rest.starts_with('0') && matches!(rest.as_bytes()[1], b'x' | b'X') {
        assert!(
            !rest.contains(['p', 'P']),
            "hex float literal {t:?} is not supported"
        );
        return None;
    }
    let body = match rest.as_bytes().last() {
        Some(b'f' | b'F' | b'd' | b'D') => &rest[..rest.len() - 1],
        _ => rest,
    };
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |x: &str| x.bytes().all(|c| c.is_ascii_digit());
    if !digits(whole) || !digits(fraction) || whole.len() + fraction.len() == 0 {
        return None;
    }
    if let Some(e) = exponent {
        let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
        if unsigned.is_empty() || !digits(unsigned) {
            return None;
        }
    }
    let sign = if negative { "-" } else { "" };
    format!("{sign}{body}").parse::<f64>().ok()
}

/// The canonical text of a double: the shortest decimal that rounds to `d`, or for a one-digit
/// shortest, the closest of one or two digits; plain for 1e-3 <= |d| < 1e7, else computerized
/// scientific.
pub fn double_to_string(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let sign = if d.is_sign_negative() { "-" } else { "" };
    if d == 0.0 {
        return format!("{sign}0.0");
    }
    let a = d.abs();
    let (mut digits, mut exp) = scientific(&format!("{a:e}"));
    if digits.len() == 1 {
        (digits, exp) = scientific(&format!("{a:.1e}"));
        if digits.len() == 2 && digits.ends_with('0') {
            digits.truncate(1);
        }
    } else {
        (digits, exp) = even_on_tie(a, digits, exp);
    }
    if (1e-3..1e7).contains(&a) {
        if exp >= 0 {
            let int_len = usize::try_from(exp).unwrap_or(0) + 1;
            while digits.len() < int_len {
                digits.push('0');
            }
            let (int, frac) = digits.split_at(int_len);
            let frac = if frac.is_empty() { "0" } else { frac };
            format!("{sign}{int}.{frac}")
        } else {
            let zeros = "0".repeat(usize::try_from(-exp - 1).unwrap_or(0));
            format!("{sign}0.{zeros}{digits}")
        }
    } else {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        format!("{sign}{first}.{rest}E{exp}")
    }
}

/// [`double_to_string`] breaks a tie between two shortest decimals toward the even last digit; Rust's shortest
/// formatter rounds such a tie up. A tie means the exact expansion ends one digit later, in 5.
fn even_on_tie(a: f64, digits: String, exp: i32) -> (String, i32) {
    let n = digits.len();
    let (exact, exact_exp) = scientific(&format!("{a:.1100e}"));
    let exact = exact.trim_end_matches('0');
    if exact.len() != n + 1 || !exact.ends_with('5') || exact_exp != exp {
        return (digits, exp);
    }
    let lower = &exact[..n];
    let lower_even = lower.as_bytes()[n - 1].is_multiple_of(2);
    if lower_even {
        (lower.to_owned(), exp)
    } else {
        (digits, exp)
    }
}

/// Splits Rust's `{:e}` output into its significant digits and decimal exponent.
fn scientific(s: &str) -> (String, i32) {
    let (mantissa, exp) = s.split_once('e').expect("{:e} output has an exponent");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    (digits, exp.parse().expect("{:e} exponent is an integer"))
}

/// Round half up: floor(x + 1/2) computed exactly, NaN to 0, saturating.
pub fn round(x: f64) -> i64 {
    if x.is_nan() {
        return 0;
    }
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    r as i64
}

/// Lenient int parse: trimmed digits through [`parse_int`], anything else through
/// [`parse_double`] cast to int (saturating), else `def`.
pub fn parse_as_int(s: &str, def: i32) -> i32 {
    match lenient_digits(s) {
        Lenient::Empty => def,
        Lenient::Digits(t) => parse_int(t).unwrap_or(def),
        Lenient::Other(t) => parse_double(t).map_or(def, |d| d as i32),
    }
}

/// As [`parse_as_int`] for i64.
pub fn parse_as_long(s: &str, def: i64) -> i64 {
    match lenient_digits(s) {
        Lenient::Empty => def,
        Lenient::Digits(t) => parse_long(t).unwrap_or(def),
        Lenient::Other(t) => parse_double(t).map_or(def, |d| d as i64),
    }
}

/// Lenient double parse: trimmed, [`parse_double`], else `def`.
pub fn parse_as_double(s: &str, def: f64) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return def;
    }
    parse_double(t).unwrap_or(def)
}

enum Lenient<'a> {
    Empty,
    Digits(&'a str),
    Other(&'a str),
}

/// The shared front of [`parse_as_int`]/[`parse_as_long`]: a leading `+` is dropped, a leading `-` kept and
/// skipped by the digit scan.
fn lenient_digits(s: &str) -> Lenient<'_> {
    let mut t = trim(s);
    if t.is_empty() {
        return Lenient::Empty;
    }
    let mut start = 0;
    if let Some(stripped) = t.strip_prefix('+') {
        t = stripped;
    } else if t.starts_with('-') {
        start = 1;
    }
    if t.bytes().skip(start).all(|c| c.is_ascii_digit()) {
        Lenient::Digits(t)
    } else {
        Lenient::Other(t)
    }
}
