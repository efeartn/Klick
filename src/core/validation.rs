pub const MIN_INTERVAL_MS: f64 = 1.0;
pub const MAX_INTERVAL_MS: f64 = 3_600_000.0;
pub const MAX_CPS: f64 = 1000.0 / MIN_INTERVAL_MS;

pub fn allow_float(text: &str) -> bool {
    if text.len() > 12 {
        return false;
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    allow_uint(whole) && fraction.len() <= 4 && fraction.bytes().all(|b| b.is_ascii_digit())
}

pub fn allow_uint(text: &str) -> bool {
    text.len() <= 8 && text.bytes().all(|b| b.is_ascii_digit())
}

pub fn allow_int(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    digits.len() <= 6 && allow_uint(digits)
}

pub fn parse_float(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

pub fn parse_int(text: &str) -> Option<i32> {
    parse_float(text).map(|v| v.round() as i32)
}

pub fn to_interval_ms(value: f64, unit: &str) -> f64 {
    let ms = match unit {
        "cps" => {
            let safe = value.clamp(0.0001, MAX_CPS);
            1000.0 / safe
        }
        "sec" => value * 1000.0,
        "min" => value * 60_000.0,
        _ => value,
    };
    ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS)
}

pub fn from_interval_ms(ms: f64, unit: &str) -> f64 {
    let clamped = ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS);
    match unit {
        "cps" => 1000.0 / clamped,
        "sec" => clamped / 1000.0,
        "min" => clamped / 60_000.0,
        _ => clamped,
    }
}

pub fn sanitize_speed(text: &str, unit: &str) -> Option<f64> {
    let v = parse_float(text)?;
    if v <= 0.0 {
        return None;
    }
    Some(display_speed(to_interval_ms(v, unit), unit))
}

// The editor accepts four decimal places, so always return a positive representable value.
pub fn display_speed(ms: f64, unit: &str) -> f64 {
    let value = from_interval_ms(ms, unit);
    (value * 10_000.0).round().max(1.0) / 10_000.0
}

pub fn fmt_number(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        return format!("{}", v.round() as i64);
    }
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn fmt_with_commas(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

pub fn effective_rate_hint(value: f64, unit: &str, double_click: bool) -> String {
    let ms = to_interval_ms(value, unit);
    let cps = (if double_click { 2000.0 } else { 1000.0 }) / ms;
    let (rate, label) = if cps >= 1.0 {
        (cps, "s")
    } else if cps >= 1.0 / 60.0 {
        (cps * 60.0, "min")
    } else {
        (cps * 3600.0, "hr")
    };
    let rate = if rate >= 1000.0 {
        fmt_with_commas(rate.round() as u64)
    } else {
        fmt_number((rate * 100.0).round() / 100.0)
    };
    let interval = fmt_number((ms * 100.0).round() / 100.0);
    let action = if double_click { "pair" } else { "click" };
    let clicks = if rate == "1" { "click" } else { "clicks" };
    format!("~{rate} {clicks}/{label}  ·  {interval} ms per {action}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_conversions_and_clamp() {
        assert!((to_interval_ms(10.0, "ms") - 10.0).abs() < 1e-6);
        assert!((to_interval_ms(0.5, "sec") - 500.0).abs() < 1e-6);
        assert!((to_interval_ms(1.0, "min") - 60_000.0).abs() < 1e-6);
        assert!((to_interval_ms(500.0, "cps") - 2.0).abs() < 1e-6);
        assert!((to_interval_ms(5000.0, "cps") - MIN_INTERVAL_MS).abs() < 1e-6);
        assert!((to_interval_ms(0.1, "ms") - MIN_INTERVAL_MS).abs() < 1e-6);
    }

    #[test]
    fn sanitize_and_format() {
        assert_eq!(sanitize_speed("10", "ms"), Some(10.0));
        assert_eq!(sanitize_speed("0.0002", "min"), Some(0.0002));
        assert_eq!(sanitize_speed("0", "ms"), None);
        assert_eq!(sanitize_speed("-5", "cps"), None);
        assert_eq!(sanitize_speed("abc", "ms"), None);
        assert_eq!(fmt_number(10.0), "10");
        assert_eq!(fmt_number(12.5), "12.5");
        assert_eq!(fmt_number(0.0002), "0.0002");
    }

    #[test]
    fn rates_include_both_clicks_and_use_readable_units() {
        assert_eq!(
            effective_rate_hint(10.0, "ms", true),
            "~200 clicks/s  ·  10 ms per pair"
        );
        assert!(effective_rate_hint(2.0, "sec", false).starts_with("~30 clicks/min"));
        assert!(effective_rate_hint(60.0, "min", false).starts_with("~1 click/hr"));
        assert!(effective_rate_hint(1.5, "cps", false).starts_with("~1.5 clicks/s"));
    }

    #[test]
    fn input_filters() {
        assert!(allow_float("."));
        assert!(allow_int("-"));
        assert!(!allow_float("1.."));
        assert!(!allow_int("--1"));
        assert!(!allow_float("123456789"));
        assert!(allow_float("12.3456"));
        assert!(!allow_float("12.34567"));
        assert!(!allow_float("-1"));
        assert!(allow_uint("123456"));
        assert!(!allow_uint("-5"));
        assert!(allow_int("-1920"));
        assert!(!allow_int("12-3"));
    }
}
