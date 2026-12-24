use super::types::LyricsQuery;

/// Normalize a string for comparison: lowercase, strip punctuation/extra space.
pub fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Confidence score for a candidate result. Higher = better.
/// Returns 0-100.
pub fn score_candidate(
    query: &LyricsQuery,
    cand_title: Option<&str>,
    cand_artist: Option<&str>,
    cand_album: Option<&str>,
    cand_duration_s: Option<f64>,
) -> u32 {
    let mut score: i32 = 0;

    if let (Some(q), Some(c)) = (query.title.as_deref(), cand_title) {
        let q = normalize(q);
        let c = normalize(c);
        if !q.is_empty() && !c.is_empty() {
            if q == c { score += 50; }
            else if q.contains(&c) || c.contains(&q) { score += 30; }
            else { score -= 20; }
        }
    }

    if let (Some(q), Some(c)) = (query.artist.as_deref(), cand_artist) {
        let q = normalize(q);
        let c = normalize(c);
        if !q.is_empty() && !c.is_empty() {
            if q == c { score += 40; }
            else if q.contains(&c) || c.contains(&q) { score += 20; }
            else { score -= 15; }
        }
    }

    if let (Some(q), Some(c)) = (query.album.as_deref(), cand_album) {
        let q = normalize(q);
        let c = normalize(c);
        if !q.is_empty() && !c.is_empty() && q == c { score += 10; }
    }

    if let (Some(qms), Some(cs)) = (query.duration_ms, cand_duration_s) {
        let qs = (qms as f64) / 1000.0;
        let diff = (qs - cs).abs();
        if diff < 1.0 { score += 15; }
        else if diff < 3.0 { score += 8; }
        else if diff < 8.0 { score += 3; }
        else if diff > 15.0 { score -= 20; }
    }

    score.clamp(0, 100) as u32
}

pub const MIN_CONFIDENCE: u32 = 30;