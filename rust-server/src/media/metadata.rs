//! Audio metadata extraction for supported formats (MP3, FLAC, OGG, WAV, M4A, AAC)
//!
//! This module provides format-specific metadata extraction using:
//! - `id3` crate for MP3 ID3v1/ID3v2 tags
//! - `symphonia` crate for container/parsing and duration detection

use std::path::Path;
use symphonia::core::codecs::Decoder;
use symphonia::core::formats::{FormatReader, Track};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::metautils::MetaBuilder;use anyhow::{Context, Result};

use crate::media::models::MediaMetadata;

/// Extract metadata from an audio file based on its format
pub fn extract_metadata(file_path: &Path) -> Result<MediaMetadata> {
    let extension = file_path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();

    let metadata = match extension.as_str() {
        "mp3" => extract_mp3_metadata(file_path),
        "flac" | "ogg" | "wav" | "m4a" | "aac" => extract_container_metadata(file_path),
        _ => MediaMetadata::default(),
    };

    Ok(metadata)
}

/// Extract metadata from MP3 files using id3 crate and symphonia for duration
fn extract_mp3_metadata(file_path: &Path) -> Result<MediaMetadata> {
    let mut metadata = MediaMetadata::default();

    // Try to read ID3 tags first
    if let Ok(tag) = id3::Tag::new_from_file(file_path) {
        metadata.artist = tag.artist().map(|s| s.to_string());
        metadata.album = tag.album().map(|s| s.to_string());
        metadata.title = tag.title().map(|s| s.to_string());
        metadata.genre = tag.genre().map(|s| s.to_string());

        if let Some(track) = tag.track() {
            metadata.track_number = Some(track as i32);
        }

        if let Some(year) = tag.year() {
            metadata.year = Some(year as i32);
        }

        // Check for embedded artwork
        if let Some(image) = tag.picture().and_then(|p| p.data.as_ref()) {
            metadata.has_artwork = image.len() > 0;
        }
    }

    // Get duration and other audio properties from symphonia
    if let Ok(audio_meta) = extract_audio_properties(file_path) {
        metadata.duration_secs = audio_meta.duration_secs;
        metadata.bitrate = audio_meta.bitrate;
        metadata.sample_rate = audio_meta.sample_rate;
        metadata.channels = audio_meta.channels;
    }

    Ok(metadata)
}

/// Extract metadata from other audio formats using symphonia
fn extract_container_metadata(file_path: &Path) -> Result<MediaMetadata> {
    let mut metadata = MediaMetadata::default();

    // Try to read Vorbis comments first (for OGG and FLAC)
    if file_path.extension().and_then(|e| e.to_str()) == Some("ogg") {
        metadata = extract_vorbis_metadata(file_path);
    } else if file_path.extension().and_then(|e| e.to_str()) == Some("flac") {
        metadata = extract_flac_metadata(file_path);
    }

    // Get duration and other audio properties from symphonia
    if let Ok(audio_meta) = extract_audio_properties(file_path) {
        metadata.duration_secs = audio_meta.duration_secs;
        metadata.bitrate = audio_meta.bitrate;
        metadata.sample_rate = audio_meta.sample_rate;
        metadata.channels = audio_meta.channels;
    }

    Ok(metadata)
}

/// Extract Vorbis comments (OGG/FLAC) from file
fn extract_vorbis_metadata(file_path: &Path) -> MediaMetadata {
    let mut metadata = MediaMetadata::default();

    // Try to open and parse the file
    if let Ok(mss) = create_media_source_stream(file_path) {
        if let Ok(mut format) = symphonia::core::formats::FormatOptions::default()
            .open(mss)
        {
            // Get track metadata
            if let Some(meta) = format.metadata().current() {
                for pair in meta.raw() {
                    let key = pair.key.unwrap_or("").to_lowercase();
                    let value = pair.value.unwrap_or("");

                    match key.as_str() {
                        "title" => metadata.title = Some(value.to_string()),
                        "artist" => metadata.artist = Some(value.to_string()),
                        "album" => metadata.album = Some(value.to_string()),
                        "genre" => metadata.genre = Some(value.to_string()),
                        "tracknumber" | "tracktotal" => {
                            if let Ok(num) = value.split('/').next().unwrap_or("0").parse::<i32>()
                            {
                                metadata.track_number = Some(num);
                            }
                        }
                        "date" | "year" => {
                            if let Ok(year) = value[..4].parse::<i32>() {
                                metadata.year = Some(year);
                            }
                        }
                        _ => {}
                    }
                }
            }

            // Get track info for audio properties
            if let Some(track) = format.track(0) {
                metadata.sample_rate = track.codec_params.sample_rate;
                metadata.channels = Some(track.codec_params.n_channels as i32);
                metadata.bitrate = if track.codec_params.bits_per_sample > 0 {
                    Some(
                        (track.codec_params.bits_per_sample as u64
                            * track.codec_params.sample_rate as u64
                            * track.codec_params.n_channels as u64
                            / 1000) as i32,
                    )
                } else {
                    None
                };
            }
        }
    }

    metadata
}

/// Extract FLAC-specific metadata
fn extract_flac_metadata(file_path: &Path) -> MediaMetadata {
    // FLAC files are typically wrapped in OGG or use native FLAC format
    // For simplicity, we try the same Vorbis approach first
    let mut metadata = extract_vorbis_metadata(file_path);

    // If no metadata found via Vorbis comments, try symphonia directly
    if metadata.artist.is_none() && metadata.album.is_none() {
        if let Ok(mss) = create_media_source_stream(file_path) {
            if let Ok(mut format) = symphonia::core::formats::FormatOptions::default().open(mss) {
                if let Some(meta) = format.metadata().current() {
                    for pair in meta.raw() {
                        let key = pair.key.unwrap_or("").to_lowercase();
                        let value = pair.value.unwrap_or("");

                        match key.as_str() {
                            "title" => metadata.title = Some(value.to_string()),
                            "artist" => metadata.artist = Some(value.to_string()),
                            "album" => metadata.album = Some(value.to_string()),
                            "genre" => metadata.genre = Some(value.to_string()),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    metadata
}

/// Extract duration and audio properties using symphonia
fn extract_audio_properties(file_path: &Path) -> Result<AudioProperties> {
    let mss = create_media_source_stream(file_path)?;
    let mut format = symphonia::core::formats::FormatOptions::default()
        .open(mss)
        .context("Failed to open audio format")?;

    let track = format
        .track(0)
        .context("No tracks found in audio file")?;

    let sample_rate = track.codec_params.sample_rate;
    let n_channels = track.codec_params.n_channels;
    let bits_per_sample = track.codec_params.bits_per_sample;
    let bitrate = track.codec_params.bitrate;

    // Calculate duration
    let duration_secs = if let Some(n_frames) = track.codec_params.n_frames {
        let sample_rate_f64 = sample_rate as f64;
        if sample_rate_f64 > 0.0 {
            Some((n_frames as f64 / sample_rate_f64) as i64)
        } else {
            None
        }
    } else {
        // Try to estimate duration from bitrate and file size
        if let Ok(file_metadata) = std::fs::metadata(file_path) {
            let file_size_bits = (file_metadata.len() as u64) * 8;
            if let Some(bitrate) = bitrate {
                if bitrate > 0 {
                    Some((file_size_bits as f64 / bitrate as f64) as i64)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    };

    Ok(AudioProperties {
        duration_secs,
        bitrate: bitrate.map(|v| v as i32),
        sample_rate: Some(sample_rate as i32),
        channels: Some(n_channels as i32),
    })
}

/// Create a MediaSourceStream from file path
fn create_media_source_stream(
    file_path: &Path,
) -> Result<Box<dyn MediaSourceStream>> {
    use symphonia::core::io::MediaSourceStreamBuilder;

    let source = std::fs::File::open(file_path)
        .with_context(|| format!("Failed to open file: {:?}", file_path))?;

    let mss_builder = symphonia::core::io::MediaSourceStreamBuilder::default();
    let mss = mss_builder
        .create_media_source_stream(source)
        .context("Failed to create media source stream")?;

    Ok(mss)
}

/// Audio properties extracted from file
#[derive(Debug, Clone, Default)]
struct AudioProperties {
    duration_secs: Option<i64>,
    bitrate: Option<i32>,
    sample_rate: Option<i32>,
    channels: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_metadata_unsupported_format() {
        let path = Path::new("test.txt");
        let metadata = extract_metadata(path).unwrap();
        assert!(metadata.duration_secs.is_none());
        assert!(metadata.bitrate.is_none());
    }
}
