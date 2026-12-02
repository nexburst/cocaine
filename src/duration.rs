//! Parsing of human-friendly durations such as `90`, `45s`, `15m`, `2h` or `1h30m`.

use std::time::Duration;

/// Parse a duration string. A bare number is interpreted as seconds.
pub fn parse(input: &str) -> Result<Duration, String> {
    let s = input.trim();
    if s.is_empty() {
        return Err("empty duration".into());
    }
    if let Ok(secs) = s.parse::<u64>() {
        return Ok(Duration::from_secs(secs));
    }

    let mut total: u64 = 0;
    let mut num = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        let mult = match c {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86_400,
            _ => return Err(format!("invalid unit '{c}' in duration '{input}'")),
        };
        if num.is_empty() {
            return Err(format!("missing number before '{c}' in duration '{input}'"));
        }
        let n: u64 = num.parse().map_err(|e| format!("{e}"))?;
        total = n
            .checked_mul(mult)
            .and_then(|v| total.checked_add(v))
            .ok_or_else(|| format!("duration '{input}' is too large"))?;
        num.clear();
    }
    if !num.is_empty() {
        return Err(format!(
            "trailing number without unit in duration '{input}'"
        ));
    }
    Ok(Duration::from_secs(total))
}

/// Format a remaining duration compactly for the menu bar, e.g. `1:05:09`, `4:12`.
pub fn format_remaining(d: Duration) -> String {
    let secs = d.as_secs();
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// A duration in words for settings, e.g. `30 minutes`, `2 hours`, `1:30:00`.
pub fn human(d: Duration) -> String {
    let secs = d.as_secs();
    let plural = |n: u64, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    match secs {
        0 => "0 seconds".into(),
        s if s % 3600 == 0 => plural(s / 3600, "hour"),
        s if s % 60 == 0 && s < 3600 => plural(s / 60, "minute"),
        s if s < 60 => plural(s, "second"),
        _ => format_remaining(d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_seconds() {
        assert_eq!(parse("90").unwrap(), Duration::from_secs(90));
    }

    #[test]
    fn units() {
        assert_eq!(parse("45s").unwrap(), Duration::from_secs(45));
        assert_eq!(parse("15m").unwrap(), Duration::from_secs(900));
        assert_eq!(parse("2h").unwrap(), Duration::from_secs(7200));
        assert_eq!(parse("1d").unwrap(), Duration::from_secs(86_400));
    }

    #[test]
    fn compound() {
        assert_eq!(parse("1h30m").unwrap(), Duration::from_secs(5400));
        assert_eq!(parse(" 1m30s ").unwrap(), Duration::from_secs(90));
    }

    #[test]
    fn errors() {
        assert!(parse("").is_err());
        assert!(parse("10x").is_err());
        assert!(parse("m").is_err());
        assert!(parse("1h30").is_err());
    }

    #[test]
    fn in_words() {
        assert_eq!(human(Duration::from_secs(1800)), "30 minutes");
        assert_eq!(human(Duration::from_secs(60)), "1 minute");
        assert_eq!(human(Duration::from_secs(7200)), "2 hours");
        assert_eq!(human(Duration::from_secs(45)), "45 seconds");
        assert_eq!(human(Duration::from_secs(5400)), "1:30:00");
    }

    #[test]
    fn formatting() {
        assert_eq!(format_remaining(Duration::from_secs(252)), "4:12");
        assert_eq!(format_remaining(Duration::from_secs(3909)), "1:05:09");
    }
}
