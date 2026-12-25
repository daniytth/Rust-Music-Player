use super::types::{LyricLine, LyricWord, SyncType};

pub struct ParsedLyrics {
    pub sync_type: SyncType,
    pub lines: Vec<LyricLine>,
}

/// Parse a "M:SS.mmm" or "H:MM:SS.mmm" time string into milliseconds.
fn parse_ttml_time(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.split(':').collect();
    match parts.len() {
        2 => {
            let mm: u64 = parts[0].parse().ok()?;
            let (ss_str, frac_str) = parts[1].split_once('.')?;
            let ss: u64 = ss_str.parse().ok()?;
            let ms = parse_fraction(frac_str)?;
            Some(mm * 60_000 + ss * 1_000 + ms)
        }
        3 => {
            let hh: u64 = parts[0].parse().ok()?;
            let mm: u64 = parts[1].parse().ok()?;
            let (ss_str, frac_str) = parts[2].split_once('.')?;
            let ss: u64 = ss_str.parse().ok()?;
            let ms = parse_fraction(frac_str)?;
            Some(hh * 3_600_000 + mm * 60_000 + ss * 1_000 + ms)
        }
        _ => None,
    }
}

/// Parse a fractional seconds string. `140` → 140ms, `14` → 140ms, `1` → 100ms.
fn parse_fraction(frac: &str) -> Option<u64> {
    if frac.is_empty() {
        return Some(0);
    }
    let padded = format!("{:0<3}", frac);
    padded.get(..3)?.parse().ok()
}

fn parse_attr(attrs: &str, key: &str) -> Option<String> {
    let needle = format!("{}=\"", key);
    let start = attrs.find(&needle)? + needle.len();
    let rest = &attrs[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Parse TTML from Unison. Structure:
/// <tt><body><div>
///   <p begin="m:ss.mmm" end="m:ss.mmm">
///     <span begin="..." end="...">word</span>
///     <span begin="..." end="...">word</span>
///   </p>
/// </div></body></tt>
///
/// Space between spans is a word boundary; no space between spans is a
/// syllable boundary within a word (e.g. `No` + `thing` → "Nothing").
pub fn parse_ttml(xml: &str) -> ParsedLyrics {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut pos = 0usize;

    while let Some(p_start_rel) = xml[pos..].find("<p ") {
        let p_start = pos + p_start_rel;
        let Some(p_open_end_rel) = xml[p_start..].find('>') else { break };
        let p_open_end = p_start + p_open_end_rel;
        let p_attrs = &xml[p_start + 3..p_open_end];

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

        while let Some(s_start_rel) = p_content[cursor..].find("<span ") {
            let s_start = cursor + s_start_rel;

            // Text between previous </span> and this <span> — usually "" or " ".
            let prefix = &p_content[prev_span_end..s_start];

            let Some(s_open_end_rel) = p_content[s_start..].find('>') else { break };
            let s_open_end = s_start + s_open_end_rel;
            let s_attrs = &p_content[s_start + 6..s_open_end];

            let word_begin = parse_attr(s_attrs, "begin").and_then(|s| parse_ttml_time(&s));
            let word_end = parse_attr(s_attrs, "end").and_then(|s| parse_ttml_time(&s));

            let word_text_start = s_open_end + 1;
            let (word_text_raw, next_cursor) = match p_content[word_text_start..].find("</span>") {
                Some(rel) => {
                    let close = word_text_start + rel;
                    (&p_content[word_text_start..close], close + 7)
                }
                None => ("", word_text_start),
            };
            let word_text = decode_entities(word_text_raw);
            let full_word_text = format!("{}{}", decode_entities(prefix), word_text);

            if let Some(begin_ms) = word_begin {
                words.push(LyricWord {
                    start_ms: begin_ms,
                    end_ms: word_end,
                    text: full_word_text.clone(),
                });
                full_text.push_str(&full_word_text);
            }

            prev_span_end = next_cursor;
            cursor = next_cursor;
        }

        // Trailing text after last </span>
        if prev_span_end < p_content.len() {
            let trailing = decode_entities(&p_content[prev_span_end..]);
            if !trailing.trim().is_empty() {
                full_text.push_str(&trailing);
            }
        }

        // If no spans, use raw <p> text content
        if words.is_empty() && full_text.trim().is_empty() {
            full_text = decode_entities(p_content).trim().to_string();
        }

        if !full_text.trim().is_empty() || !words.is_empty() {
            lines.push(LyricLine {
                start_ms: line_begin,
                end_ms: line_end,
                text: full_text.trim().to_string(),
                words,
                translation: None,
            });
        }

        pos = p_close + 4; // after "</p>"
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