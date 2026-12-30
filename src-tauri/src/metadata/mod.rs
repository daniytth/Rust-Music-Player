use lofty::config::WriteOptions;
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

#[derive(Debug, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EditMeta {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub year: Option<u32>,
    pub genre: Option<String>,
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

pub fn extract_artwork(path: &Path) -> Option<Vec<u8>> {
    let tagged = Probe::open(path).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let pic = tag.pictures().first()?;
    Some(pic.data().to_vec())
}

/// Write metadata edits back to the file's tags. Does not touch artwork.
pub fn write_metadata(path: &Path, edit: &EditMeta) -> Result<(), String> {
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("open: {}", e))?
        .read()
        .map_err(|e| format!("read: {}", e))?;

    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() && tagged.first_tag().is_none() {
        tagged.insert_tag(lofty::tag::Tag::new(tag_type));
    }

    // Borrow-checker-safe: check immutable first, then take mutable.
    let has_primary = tagged.primary_tag().is_some();
    let tag = if has_primary {
        tagged.primary_tag_mut().unwrap()
    } else {
        tagged
            .first_tag_mut()
            .ok_or_else(|| "no writable tag".to_string())?
    };

    match &edit.title {
        Some(s) if !s.is_empty() => tag.set_title(s.clone()),
        _ => { tag.remove_title(); }
    }
    match &edit.artist {
        Some(s) if !s.is_empty() => tag.set_artist(s.clone()),
        _ => { tag.remove_artist(); }
    }
    match &edit.album {
        Some(s) if !s.is_empty() => tag.set_album(s.clone()),
        _ => { tag.remove_album(); }
    }
    match &edit.album_artist {
        Some(s) if !s.is_empty() => { tag.insert_text(ItemKey::AlbumArtist, s.clone()); }
        _ => { tag.remove_key(&ItemKey::AlbumArtist); }
    }
    match &edit.genre {
        Some(s) if !s.is_empty() => tag.set_genre(s.clone()),
        _ => { tag.remove_genre(); }
    }
    match edit.year {
        Some(y) if y > 0 => { tag.set_year(y); }
        _ => { tag.remove_year(); }
    }

    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| format!("save: {}", e))?;

    Ok(())
}

/// Replace the artwork in a file's tags. `bytes` must be valid JPEG or PNG.
pub fn write_artwork(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tagged = Probe::open(path)
        .map_err(|e| format!("open: {}", e))?
        .read()
        .map_err(|e| format!("read: {}", e))?;

    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag().is_none() && tagged.first_tag().is_none() {
        tagged.insert_tag(lofty::tag::Tag::new(tag_type));
    }

    // Borrow-checker-safe: check immutable first, then take mutable.
    let has_primary = tagged.primary_tag().is_some();
    let tag = if has_primary {
        tagged.primary_tag_mut().unwrap()
    } else {
        tagged
            .first_tag_mut()
            .ok_or_else(|| "no writable tag".to_string())?
    };

    let mime = tag
        .pictures()
        .first()
        .and_then(|p| p.mime_type().cloned())
        .unwrap_or(lofty::picture::MimeType::Jpeg);

    let picture = lofty::picture::Picture::new_unchecked(
        lofty::picture::PictureType::CoverFront,
        Some(mime),
        None,
        bytes.to_vec(),
    );

    tag.remove_picture_type(lofty::picture::PictureType::CoverFront);
    tag.push_picture(picture);

    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|e| format!("save: {}", e))?;

    Ok(())
}