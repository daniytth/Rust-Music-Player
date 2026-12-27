use super::types::{LyricLine, LyricWord, SyncType};

pub struct ParsedLyrics {
    pub sync_type: SyncType,
    pub lines: Vec<LyricLine>,
}

/// Parse a TTML time string into milliseconds.
/// Supports:
/// - Numeric seconds: "3.411", "3.411s", "3s", "411ms"
/// - Clock time: "M:SS.mmm", "MM:SS.mmm", "H:MM:SS.mmm"
pub fn parse_ttml_time(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }

    if let Some(ms_str) = s.strip_suffix("ms") {
        let v: f64 = ms_str.trim().parse().ok()?;
        if v < 0.0 { return None; }
        return Some(v.round() as u64);
    }

    if let Some(sec_str) = s.strip_suffix('s') {
        if !sec_str.contains(':') {
            let v: f64 = sec_str.trim().parse().ok()?;
            if v < 0.0 { return None; }
            return Some((v * 1000.0).round() as u64);
        }
    }

    if !s.contains(':') {
        let secs: f64 = s.parse().ok()?;
        if secs < 0.0 { return None; }
        return Some((secs * 1000.0).round() as u64);
    }

    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        2 => {
            let mm: u64 = parts[0].parse().ok()?;
            let (ss_str, frac_str) = match parts[1].split_once('.') {
                Some((a, b)) => (a, Some(b)),
                None => (parts[1], None),
            };
            let ss: u64 = ss_str.parse().ok()?;
            let ms = match frac_str {
                Some(f) => parse_fraction(f)?,
                None => 0,
            };
            Some(mm * 60_000 + ss * 1_000 + ms)
        }
        3 => {
            let hh: u64 = parts[0].parse().ok()?;
            let mm: u64 = parts[1].parse().ok()?;
            let (ss_str, frac_str) = match parts[2].split_once('.') {
                Some((a, b)) => (a, Some(b)),
                None => (parts[2], None),
            };
            let ss: u64 = ss_str.parse().ok()?;
            let ms = match frac_str {
                Some(f) => parse_fraction(f)?,
                None => 0,
            };
            Some(hh * 3_600_000 + mm * 60_000 + ss * 1_000 + ms)
        }
        _ => None,
    }
}

fn parse_fraction(frac: &str) -> Option<u64> {
    if frac.is_empty() {
        return Some(0);
    }
    let digits: String = frac
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take(3)
        .collect();
    if digits.is_empty() {
        return Some(0);
    }
    let padded = format!("{:0<3}", digits);
    padded.parse().ok()
}

fn parse_attr(attrs: &str, key: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{}={}", key, quote);
        if let Some(start) = attrs.find(&needle) {
            let rest = &attrs[start + needle.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_string());
            }
        }
        let needle_spaced = format!("{} = {}", key, quote);
        if let Some(start) = attrs.find(&needle_spaced) {
            let rest = &attrs[start + needle_spaced.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Strip XML/HTML tags while preserving literal `<` in text (e.g. `<3`).
fn strip_xml_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(&next) = bytes.get(i + 1) {
                let looks_like_tag = next == b'/'
                    || next == b'?'
                    || next == b'!'
                    || next.is_ascii_alphabetic();
                if looks_like_tag {
                    if let Some(rel_end) = s[i..].find('>') {
                        i += rel_end + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    decode_entities(&out)
}

/// Find the start of `<tag ` or `<tag>` at or after `from`.
fn find_open_tag(s: &str, from: usize, tag: &str) -> Option<usize> {
    let mut pos = from;
    while pos < s.len() {
        let rel = s[pos..].find('<')?;
        let idx = pos + rel;
        let after = &s[idx + 1..];
        if after.starts_with(tag) {
            let next_char = after[tag.len()..].chars().next();
            if matches!(
                next_char,
                Some(' ') | Some('\t') | Some('\n') | Some('\r') | Some('>') | Some('/')
            ) {
                return Some(idx);
            }
        }
        pos = idx + 1;
    }
    None
}

/// Parse TTML from Unison.
/// Structure:
/// <tt><body><div>
///   <p begin="m:ss.mmm" end="m:ss.mmm">
///     <span begin="..." end="...">word</span>
///     <span begin="..." end="...">word</span>
///   </p>
/// </div></body></tt>
///
/// Space between spans is a word boundary; no space between spans is a
/// syllable boundary within a word (`No` + `thing` → "Nothing").
pub fn parse_ttml(xml: &str) -> ParsedLyrics {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut pos = 0usize;

    while let Some(p_start) = find_open_tag(xml, pos, "p") {
        let Some(p_open_end_rel) = xml[p_start..].find('>') else { break };
        let p_open_end = p_start + p_open_end_rel;
        let p_attrs = &xml[p_start + 2..p_open_end];

        let line_begin = parse_attr(p_attrs, "begin").and_then(|s| parse_ttml_time(&s));
        let line_end = parse_attr(p_attrs, "end").and_then(|s| parse_ttml_time(&s));

        let p_content_start = p_open_end + 1;
        let Some(p_close_rel) = xml[p_content_start..].find("</p>") else { break };
        let p_close = p_content_start + p_close_rel;
        let p_content = &xml[p_content_start..p_close];

        let mut words: Vec<LyricWord> = Vec::new();
        let mut full_text = String::new();
        let mut cursor = 0usize;
        let mut prev_span_end = 0usize;

        while let Some(s_start) = find_open_tag(p_content, cursor, "span") {
            let prefix = &p_content[prev_span_end..s_start];
            let Some(s_open_end_rel) = p_content[s_start..].find('>') else { break };
            let s_open_end = s_start + s_open_end_rel;
            let s_attrs = &p_content[s_start + 5..s_open_end];
            let self_closing = s_attrs.trim_end().ends_with('/');

            let word_begin = parse_attr(s_attrs, "begin").and_then(|s| parse_ttml_time(&s));
            let word_end = parse_attr(s_attrs, "end").and_then(|s| parse_ttml_time(&s));

            let word_text_start = s_open_end + 1;
            let (word_text_raw, next_cursor) = if self_closing {
                ("", word_text_start)
            } else if let Some(rel) = p_content[word_text_start..].find("</span>") {
                let close = word_text_start + rel;
                (&p_content[word_text_start..close], close + 7)
            } else {
                (&p_content[word_text_start..], p_content.len())
            };

            let prefix_text = decode_entities(prefix);
            let word_text = strip_xml_tags(word_text_raw);
            let full_word_text = format!("{}{}", prefix_text, word_text);

            if let Some(begin_ms) = word_begin {
                words.push(LyricWord {
                    start_ms: begin_ms,
                    end_ms: word_end,
                    text: full_word_text.clone(),
                });
            }
            full_text.push_str(&full_word_text);

            prev_span_end = next_cursor;
            cursor = next_cursor;
        }

        if prev_span_end < p_content.len() {
            let trailing = strip_xml_tags(&p_content[prev_span_end..]);
            if !trailing.trim().is_empty() {
                full_text.push_str(&trailing);
            }
        }

        if words.is_empty() && full_text.trim().is_empty() {
            full_text = strip_xml_tags(p_content).trim().to_string();
        }

        let final_line_begin = line_begin.or_else(|| words.first().map(|w| w.start_ms));
        let final_line_end = line_end.or_else(|| words.last().and_then(|w| w.end_ms));

        if !full_text.trim().is_empty() || !words.is_empty() {
            lines.push(LyricLine {
                start_ms: final_line_begin,
                end_ms: final_line_end,
                text: full_text.trim().to_string(),
                words,
                translation: None,
            });
        }

        pos = p_close + 4;
    }

    let has_words = lines.iter().any(|l| !l.words.is_empty());
    let has_timestamps = lines.iter().any(|l| l.start_ms.is_some());
    let sync_type = if has_words {
        SyncType::Syllable
    } else if has_timestamps {
        SyncType::Line
    } else {
        SyncType::None
    };

    ParsedLyrics { sync_type, lines }
}