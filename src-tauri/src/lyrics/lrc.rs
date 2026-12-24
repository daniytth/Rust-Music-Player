use super::types::{LyricLine, LyricWord, SyncType};

pub struct ParsedLyrics {
    pub sync_type: SyncType,
    pub lines: Vec<LyricLine>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// Parse "mm:ss", "mm:ss.xx", or "mm:ss.xxx" into milliseconds.
pub fn parse_time_ms(s: &str) -> Option<u64> {
    let (mm, rest) = s.split_once(':')?;
    let minutes: u64 = mm.parse().ok()?;
    let (ss, frac) = if let Some((s, f)) = rest.split_once('.') { (s, Some(f)) } else { (rest, None) };
    let seconds: u64 = ss.parse().ok()?;
    let ms = match frac {
        Some(f) => {
            let padded = match f.len() {
                0 => return None,
                1 => format!("{}00", f),
                2 => format!("{}0", f),
                _ => f[..3].to_string(),
            };
            padded.parse::<u64>().ok()?
        }
        None => 0,
    };
    Some(minutes * 60_000 + seconds * 1_000 + ms)
}

pub fn parse_lrc(raw: &str) -> ParsedLyrics {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut title = None;
    let mut artist = None;
    let mut album = None;

    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() { continue; }

        let mut timestamps: Vec<u64> = Vec::new();
        let mut meta_key: Option<String> = None;
        let mut meta_val: Option<String> = None;
        let mut pos = 0usize;

        while let Some(open_rel) = line[pos..].find('[') {
            let start = pos + open_rel;
            let Some(close_rel) = line[start..].find(']') else { break; };
            let close = start + close_rel;
            let inner = &line[start + 1..close];

            if let Some(ts) = parse_time_ms(inner) {
                timestamps.push(ts);
                pos = close + 1;
            } else if let Some((k, v)) = inner.split_once(':') {
                meta_key = Some(k.to_string());
                meta_val = Some(v.to_string());
                pos = close + 1;
            } else {
                break;
            }
        }

        if let (Some(k), Some(v)) = (meta_key, meta_val) {
            match k.as_str() {
                "ti" => title = Some(v),
                "ar" => artist = Some(v),
                "al" => album = Some(v),
                _ => {}
            }
        }

        if timestamps.is_empty() { continue; }

        let text = line[pos..].trim();
        for ts in timestamps {
            let (full, words) = if text.contains('<') {
                parse_line_with_words(text, ts, None)
            } else {
                (text.to_string(), Vec::new())
            };
            lines.push(LyricLine {
                start_ms: Some(ts),
                end_ms: None,
                text: full,
                words,
                translation: None,
            });
        }
    }

    lines.sort_by_key(|l| l.start_ms.unwrap_or(0));

    for i in 0..lines.len() {
        if lines[i].end_ms.is_none() {
            if let Some(next) = lines.get(i + 1) {
                lines[i].end_ms = next.start_ms;
            }
        }
    }

    let has_words = lines.iter().any(|l| !l.words.is_empty());
    let has_timed = lines.iter().any(|l| l.start_ms.is_some());

    let sync_type = if has_words {
        SyncType::Word
    } else if has_timed {
        SyncType::Line
    } else {
        SyncType::None
    };

    ParsedLyrics { sync_type, lines, title, artist, album }
}

pub fn parse_plain(raw: &str) -> ParsedLyrics {
    let lines: Vec<LyricLine> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| LyricLine {
            start_ms: None,
            end_ms: None,
            text: l.trim().to_string(),
            words: Vec::new(),
            translation: None,
        })
        .collect();
    ParsedLyrics {
        sync_type: SyncType::None,
        lines,
        title: None,
        artist: None,
        album: None,
    }
}

/// Prefer LRC if any timing was found; otherwise treat as plain.
pub fn parse_lyrics(raw: &str) -> ParsedLyrics {
    let lrc = parse_lrc(raw);
    if lrc.sync_type != SyncType::None {
        return lrc;
    }
    parse_plain(raw)
}

/// Parse `<mm:ss.xx>` inline tags into word-level timing within a line.
fn parse_line_with_words(
    text: &str,
    line_start_ms: u64,
    line_end_ms: Option<u64>,
) -> (String, Vec<LyricWord>) {
    let mut words: Vec<LyricWord> = Vec::new();
    let mut full = String::new();
    let mut cur_start = line_start_ms;
    let mut cur_text = String::new();
    let mut i = 0usize;

    while i < text.len() {
        if text.as_bytes()[i] == b'<' {
            if let Some(rel_end) = text[i..].find('>') {
                let ts_str = &text[i + 1..i + rel_end];
                if let Some(ts) = parse_time_ms(ts_str) {
                    if !cur_text.is_empty() {
                        words.push(LyricWord {
                            start_ms: cur_start,
                            end_ms: Some(ts),
                            text: cur_text.clone(),
                        });
                        full.push_str(&cur_text);
                        cur_text.clear();
                    }
                    cur_start = ts;
                    i += rel_end + 1;
                    continue;
                }
            }
        }
        let ch = text[i..].chars().next().unwrap();
        cur_text.push(ch);
        i += ch.len_utf8();
    }

    if !cur_text.is_empty() {
        words.push(LyricWord { start_ms: cur_start, end_ms: line_end_ms, text: cur_text.clone() });
        full.push_str(&cur_text);
    }

    (full, words)
}