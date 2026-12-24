use lofty::prelude::*;
use lofty::probe::Probe;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize, Clone)]
pub struct TrackMeta {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub duration_ms: Option<i64>,
}

pub fn read(path: &Path) -> Option<TrackMeta> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let props = tagged.properties();
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    Some(TrackMeta {
        title:        tag.and_then(|t| t.title().map(|s| s.to_string())),
        artist:       tag.and_then(|t| t.artist().map(|s| s.to_string())),
        album:        tag.and_then(|t| t.album().map(|s| s.to_string())),
        album_artist: tag.and_then(|t| t.get_string(&ItemKey::AlbumArtist).map(str::to_string)),
        track_no:     tag.and_then(|t| t.track()),
        disc_no:      tag.and_then(|t| t.disk()),
        year:         tag.and_then(|t| t.year()),
        genre:        tag.and_then(|t| t.genre().map(|s| s.to_string())),
        duration_ms:  Some(props.duration().as_millis() as i64),
    })
}

/// Extract the first embedded picture from a file's primary tag.
/// Returns raw image bytes (JPEG/PNG) with no re-encoding.
pub fn extract_artwork(path: &Path) -> Option<Vec<u8>> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    Some(pic.data().to_vec())
}