use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub plain: Option<String>,
}

/// Parse LRC content. When timestamps are present the result is time-synced;
/// otherwise the raw text is returned as plain lyrics.
pub fn parse_lrc(content: &str) -> Lyrics {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut offset_ms: i64 = 0;
    let mut timed: Vec<LyricLine> = Vec::new();
    let mut plain_lines: Vec<String> = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(value) = parse_metadata(line, "offset") {
            offset_ms = value.parse::<i64>().unwrap_or(0);
            continue;
        }
        if is_metadata_line(line) {
            continue;
        }

        let (timestamps, rest) = parse_timestamps(line);
        let text = strip_enhanced_timestamps(rest).trim().to_string();
        if timestamps.is_empty() {
            if !text.is_empty() {
                plain_lines.push(text);
            }
            continue;
        }
        if text.is_empty() {
            continue;
        }
        for timestamp in timestamps {
            timed.push(LyricLine {
                time: (timestamp + offset_ms as f64 / 1000.0).max(0.0),
                text: text.clone(),
            });
        }
    }

    if timed.is_empty() {
        let plain = if plain_lines.is_empty() {
            None
        } else {
            Some(plain_lines.join("\n"))
        };
        return Lyrics {
            synced: false,
            lines: Vec::new(),
            plain,
        };
    }

    timed.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Bilingual LRC files commonly repeat the same timestamp for the original
    // line and its translation. Merge them into a single multi-line entry.
    let mut merged: Vec<LyricLine> = Vec::with_capacity(timed.len());
    for line in timed {
        if let Some(last) = merged.last_mut() {
            if (last.time - line.time).abs() < 0.001 {
                if !line.text.is_empty() {
                    if !last.text.is_empty() {
                        last.text.push('\n');
                    }
                    last.text.push_str(&line.text);
                }
                continue;
            }
        }
        merged.push(line);
    }

    Lyrics {
        synced: true,
        lines: merged,
        plain: None,
    }
}

fn parse_metadata<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let line = line.trim();
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (name, value) = inner.split_once(':')?;
    name.eq_ignore_ascii_case(key).then(|| value.trim())
}

fn is_metadata_line(line: &str) -> bool {
    let line = line.trim();
    let Some(inner) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) else {
        return false;
    };
    let Some((name, value)) = inner.split_once(':') else {
        return false;
    };
    let value = value.trim();
    // Metadata values are not numeric time codes; numeric pairs are handled by
    // the timestamp parser instead.
    value.parse::<f64>().is_err()
        && matches!(
            name.to_ascii_lowercase().as_str(),
            "ti" | "ar" | "al" | "by" | "au" | "length" | "re" | "ve" | "tool" | "encoding"
        )
}

/// Parse one or more leading `[mm:ss.xx]` timestamps and return the remaining
/// lyric text.
fn parse_timestamps(line: &str) -> (Vec<f64>, &str) {
    let mut timestamps = Vec::new();
    let mut rest = line.trim_start();
    loop {
        let bytes = rest.as_bytes();
        if bytes.first() != Some(&b'[') {
            break;
        }
        let Some(close) = rest.find(']') else {
            break;
        };
        let inner = &rest[1..close];
        match parse_time_code(inner) {
            Some(time) => {
                timestamps.push(time);
                rest = rest[close + 1..].trim_start();
            }
            None => break,
        }
    }
    (timestamps, rest)
}

fn parse_time_code(value: &str) -> Option<f64> {
    let (minutes, remainder) = value.split_once(':')?;
    let minutes: f64 = minutes.trim().parse().ok()?;
    let seconds: f64 = if let Some((secs, fraction)) = remainder.split_once('.') {
        format!("{}.{}", secs.trim(), fraction.trim())
            .parse()
            .ok()?
    } else if let Some((secs, fraction)) = remainder.split_once(':') {
        // Rare mm:ss:xx variant, where xx is centiseconds/milliseconds.
        let fraction = fraction.trim();
        let fraction_value = if fraction.len() == 3 {
            fraction.parse::<f64>().ok()? / 1000.0
        } else {
            fraction.parse::<f64>().ok()? / 100.0
        };
        secs.trim().parse::<f64>().ok()? + fraction_value
    } else {
        remainder.trim().parse().ok()?
    };
    Some(minutes * 60.0 + seconds)
}

/// Strip enhanced-LRC inline word timestamps such as `<00:12.34>`.
fn strip_enhanced_timestamps(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        output.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            output.push_str(&rest[start..]);
            return output;
        };
        let inner = &rest[start + 1..start + end];
        if parse_time_code(inner).is_none() {
            output.push_str(&rest[start..start + end + 1]);
        }
        rest = &rest[start + end + 1..];
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synced_lyrics() {
        let lyrics = parse_lrc(
            "[ti:Demo]\n[ar:Someone]\n[offset:+100]\n[00:01.00]First line\n[00:12.50][00:20.00]Chorus\n",
        );
        assert!(lyrics.synced);
        assert_eq!(lyrics.lines.len(), 3);
        assert!((lyrics.lines[0].time - 1.1).abs() < 0.001);
        assert_eq!(lyrics.lines[0].text, "First line");
        assert_eq!(lyrics.lines[1].text, "Chorus");
        assert!((lyrics.lines[2].time - 20.1).abs() < 0.001);
    }

    #[test]
    fn handles_plain_lyrics() {
        let lyrics = parse_lrc("Just a line\nAnother line\n");
        assert!(!lyrics.synced);
        assert!(lyrics.lines.is_empty());
        assert_eq!(lyrics.plain.as_deref(), Some("Just a line\nAnother line"));
    }

    #[test]
    fn handles_enhanced_lrc() {
        let lyrics = parse_lrc("[00:01.00]<00:01.00>Hello <00:01.50>world\n");
        assert_eq!(lyrics.lines[0].text, "Hello world");
    }

    #[test]
    fn merges_bilingual_lines() {
        let lyrics = parse_lrc("[00:01.00]Hello\n[00:01.00]你好\n[00:03.00]World\n");
        assert_eq!(lyrics.lines.len(), 2);
        assert_eq!(lyrics.lines[0].text, "Hello\n你好");
    }

    #[test]
    fn ignores_metadata_without_timestamps() {
        let lyrics = parse_lrc("[al:Album]\n[by:me]\n\n");
        assert!(!lyrics.synced);
        assert!(lyrics.plain.is_none());
    }
}
