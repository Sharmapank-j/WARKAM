//! Pure-Rust multimodal ingestion: PDF text extraction (`lopdf`) plus WAV/FLAC/MP3/OGG/MP4/WebM/PNG/JPEG/WebP container metadata.
//! Zero C dependencies, zero ffmpeg/OCR/ASR bundling; honestly reports missing decoders or transcription engines.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use warkam_core::{ModalityKind, MultimodalArtifact, Result, WarkamError};

pub const MAX_INGEST_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_EXTRACTED_TEXT_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultimodalIngestionResult {
    pub artifact: MultimodalArtifact,
    pub extracted_text: Option<String>,
    pub truncated: bool,
    pub notes: Vec<String>,
    pub capabilities_missing: Vec<String>,
}

fn truncate_utf8(input: &str, max_bytes: usize) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    (input[..end].to_string(), true)
}

fn detect_image_meta(bytes: &[u8]) -> Option<(&'static str, Value)> {
    if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") && &bytes[12..16] == b"IHDR" {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        let bit_depth = bytes[24];
        let color_type = bytes[25];
        return Some((
            "image/png",
            json!({ "format": "png", "width": width, "height": height, "bit_depth": bit_depth, "color_type": color_type }),
        ));
    }
    if bytes.len() >= 4 && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        let mut i = 2usize;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            if marker == 0xD8 || marker == 0xD9 {
                i += 2;
                continue;
            }
            let seg_len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
            if matches!(marker, 0xC0..=0xC2) && i + 9 <= bytes.len() {
                let height = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]);
                let width = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]);
                return Some((
                    "image/jpeg",
                    json!({ "format": "jpeg", "width": width, "height": height }),
                ));
            }
            if seg_len < 2 {
                break;
            }
            i = i.saturating_add(2 + seg_len);
        }
        return Some(("image/jpeg", json!({ "format": "jpeg" })));
    }
    if bytes.len() >= 30 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        let chunk = &bytes[12..16];
        if chunk == b"VP8X" && bytes.len() >= 30 {
            let width = 1 + u32::from_le_bytes([bytes[24], bytes[25], bytes[26], 0]);
            let height = 1 + u32::from_le_bytes([bytes[27], bytes[28], bytes[29], 0]);
            return Some((
                "image/webp",
                json!({ "format": "webp", "width": width, "height": height }),
            ));
        }
        return Some(("image/webp", json!({ "format": "webp" })));
    }
    None
}

fn detect_wav_meta(bytes: &[u8]) -> Option<Value> {
    if bytes.len() < 44 || !bytes.starts_with(b"RIFF") || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut i = 12usize;
    let mut channels = None;
    let mut sample_rate = None;
    let mut byte_rate = None;
    let mut bits = None;
    let mut data_len = None;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let size =
            u32::from_le_bytes([bytes[i + 4], bytes[i + 5], bytes[i + 6], bytes[i + 7]]) as usize;
        let payload = i + 8;
        if payload + size > bytes.len() {
            break;
        }
        if id == b"fmt " && size >= 16 {
            channels = Some(u16::from_le_bytes([bytes[payload + 2], bytes[payload + 3]]));
            sample_rate = Some(u32::from_le_bytes([
                bytes[payload + 4],
                bytes[payload + 5],
                bytes[payload + 6],
                bytes[payload + 7],
            ]));
            byte_rate = Some(u32::from_le_bytes([
                bytes[payload + 8],
                bytes[payload + 9],
                bytes[payload + 10],
                bytes[payload + 11],
            ]));
            bits = Some(u16::from_le_bytes([
                bytes[payload + 14],
                bytes[payload + 15],
            ]));
        } else if id == b"data" {
            data_len = Some(size);
        }
        i = payload.saturating_add(size + (size % 2));
    }
    let duration_s = match (data_len, byte_rate) {
        (Some(len), Some(rate)) if rate > 0 => Some((len as f64) / (rate as f64)),
        _ => None,
    };
    Some(json!({
        "format": "wav",
        "channels": channels,
        "sample_rate_hz": sample_rate,
        "bits_per_sample": bits,
        "duration_s": duration_s,
    }))
}

fn detect_flac_meta(bytes: &[u8]) -> Option<Value> {
    if bytes.len() < 42 || !bytes.starts_with(b"fLaC") {
        return None;
    }
    let block_type = bytes[4] & 0x7F;
    if block_type != 0 {
        return Some(json!({ "format": "flac" }));
    }
    let s = &bytes[8..42];
    let sample_rate = ((s[10] as u32) << 12) | ((s[11] as u32) << 4) | ((s[12] as u32) >> 4);
    let channels = ((s[12] >> 1) & 0x07) + 1;
    let bits_per_sample = (((s[12] & 0x01) << 4) | (s[13] >> 4)) + 1;
    let total_samples = (((s[13] & 0x0F) as u64) << 32)
        | ((s[14] as u64) << 24)
        | ((s[15] as u64) << 16)
        | ((s[16] as u64) << 8)
        | (s[17] as u64);
    let duration_s = (sample_rate > 0).then_some((total_samples as f64) / (sample_rate as f64));
    Some(json!({
        "format": "flac",
        "channels": channels,
        "sample_rate_hz": sample_rate,
        "bits_per_sample": bits_per_sample,
        "total_samples": total_samples,
        "duration_s": duration_s,
    }))
}

fn ingest_pdf(bytes: &[u8]) -> (Value, Option<String>, bool, Vec<String>, Vec<String>) {
    let mut notes = Vec::new();
    let mut missing = Vec::new();
    match lopdf::Document::load_mem(bytes) {
        Ok(doc) => {
            let pages = doc.get_pages();
            let mut page_nums: Vec<u32> = pages.keys().copied().collect();
            page_nums.sort_unstable();
            let page_count = page_nums.len();
            let encrypted = doc.is_encrypted();
            let mut title = None;
            let mut author = None;
            if let Ok(info_ref) = doc.trailer.get(b"Info") {
                if let Ok(id) = info_ref.as_reference() {
                    if let Ok(lopdf::Object::Dictionary(dict)) = doc.get_object(id) {
                        title = dict
                            .get(b"Title")
                            .ok()
                            .and_then(|o| o.as_str().ok())
                            .map(|b| String::from_utf8_lossy(b).into_owned());
                        author = dict
                            .get(b"Author")
                            .ok()
                            .and_then(|o| o.as_str().ok())
                            .map(|b| String::from_utf8_lossy(b).into_owned());
                    }
                }
            }
            let meta = json!({
                "format": "pdf",
                "version": doc.version,
                "pages": page_count,
                "encrypted": encrypted,
                "title": title,
                "author": author,
            });
            if encrypted {
                notes.push("PDF is encrypted; text could not be extracted.".into());
                return (meta, None, false, notes, missing);
            }
            // Stop parsing additional pages as soon as the context budget is full.
            let mut text = String::new();
            let mut truncated = page_count > 128;
            let mut failed = 0;
            for page in page_nums.into_iter().take(128) {
                let Ok(raw) = doc.extract_text(&[page]) else {
                    failed += 1;
                    continue;
                };
                let left = MAX_EXTRACTED_TEXT_BYTES.saturating_sub(text.len());
                let (chunk, clipped) = truncate_utf8(&raw, left);
                text.push_str(&chunk);
                if clipped {
                    truncated = true;
                    break;
                }
            }
            if failed > 0 {
                notes.push(format!("Could not read {failed} PDF page(s)."));
            }
            if truncated {
                notes.push("PDF text limited to the first 128 pages and 32 KiB.".into());
            }
            let text = text.trim();
            if text.is_empty() {
                notes.push("No text found in processed pages. Scans may need OCR.".into());
                missing.push("ocr".into());
                (meta, None, truncated, notes, missing)
            } else {
                (meta, Some(text.to_owned()), truncated, notes, missing)
            }
        }
        Err(err) => {
            notes.push(format!("PDF parse error: {err}"));
            (
                json!({ "format": "pdf", "parsed": false }),
                None,
                false,
                notes,
                missing,
            )
        }
    }
}

/// Inspects bytes into a typed `MultimodalArtifact` with bounded PDF text extraction and container headers.
pub fn ingest_bytes(
    bytes: &[u8],
    filename: &str,
    hint_mime: Option<&str>,
) -> Result<MultimodalIngestionResult> {
    if bytes.is_empty() {
        return Err(WarkamError::Validation("Empty payload.".into()));
    }
    if bytes.len() > MAX_INGEST_BYTES {
        return Err(WarkamError::Validation(format!(
            "Attachment exceeds {MAX_INGEST_BYTES} byte ingestion limit."
        )));
    }

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha256_digest = hex::encode(hasher.finalize());
    let lower_name = filename.to_ascii_lowercase();
    let lower_mime = hint_mime.unwrap_or("").to_ascii_lowercase();

    let (modality, mime_type, metadata, extracted_text, truncated, notes, missing) = if bytes
        .starts_with(b"%PDF-")
        || lower_name.ends_with(".pdf")
        || lower_mime == "application/pdf"
    {
        let (meta, text, trunc, notes, missing) = ingest_pdf(bytes);
        (
            ModalityKind::Document,
            "application/pdf".to_string(),
            meta,
            text,
            trunc,
            notes,
            missing,
        )
    } else if let Some((img_mime, meta)) = detect_image_meta(bytes) {
        (
                ModalityKind::Image,
                img_mime.to_string(),
                meta,
                None,
                false,
                vec!["Image header parsed. Vision understanding requires Ollama vision or llama.cpp + mmproj.".into()],
                Vec::new(),
            )
    } else if let Some(wav) = detect_wav_meta(bytes) {
        (
            ModalityKind::Audio,
            "audio/wav".to_string(),
            wav,
            None,
            false,
            vec![
                "WAV container metadata extracted; no ASR/transcription backend is configured."
                    .into(),
            ],
            vec!["audio_transcription".into()],
        )
    } else if let Some(flac) = detect_flac_meta(bytes) {
        (
            ModalityKind::Audio,
            "audio/flac".to_string(),
            flac,
            None,
            false,
            vec![
                "FLAC container metadata extracted; no ASR/transcription backend is configured."
                    .into(),
            ],
            vec!["audio_transcription".into()],
        )
    } else if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
    {
        (
            ModalityKind::Audio,
            "audio/mpeg".to_string(),
            json!({ "format": "mp3", "has_id3": bytes.starts_with(b"ID3") }),
            None,
            false,
            vec!["MP3 header detected; no ASR/transcription backend is configured.".into()],
            vec!["audio_transcription".into()],
        )
    } else if bytes.starts_with(b"OggS") {
        (
            ModalityKind::Audio,
            "audio/ogg".to_string(),
            json!({ "format": "ogg" }),
            None,
            false,
            vec!["OGG container detected; no ASR/transcription backend is configured.".into()],
            vec!["audio_transcription".into()],
        )
    } else if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = String::from_utf8_lossy(&bytes[8..12]).trim().to_string();
        (
                ModalityKind::Video,
                "video/mp4".to_string(),
                json!({ "format": "mp4", "brand": brand }),
                None,
                false,
                vec!["MP4 container metadata extracted; video frame/audio decoding requires an external decoder (not bundled).".into()],
                vec!["video_decoding".into(), "audio_transcription".into()],
            )
    } else if bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        (
                ModalityKind::Video,
                if lower_name.ends_with(".mkv") {
                    "video/x-matroska"
                } else {
                    "video/webm"
                }
                .to_string(),
                json!({ "format": if lower_name.ends_with(".mkv") { "mkv" } else { "webm" } }),
                None,
                false,
                vec!["EBML container metadata extracted; video frame/audio decoding requires an external decoder (not bundled).".into()],
                vec!["video_decoding".into(), "audio_transcription".into()],
            )
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        let (bounded, trunc) = truncate_utf8(text, MAX_EXTRACTED_TEXT_BYTES);
        let mime = if lower_name.ends_with(".json") {
            "application/json"
        } else if lower_name.ends_with(".md") {
            "text/markdown"
        } else {
            "text/plain"
        };
        let notes = if trunc {
            vec!["Text content truncated to 32 KiB.".into()]
        } else {
            Vec::new()
        };
        (
            ModalityKind::Text,
            mime.to_string(),
            json!({ "chars": text.len(), "lines": text.lines().count() }),
            Some(bounded),
            trunc,
            notes,
            Vec::new(),
        )
    } else {
        return Err(WarkamError::Validation(
                "Unsupported binary format. Expected PDF, PNG, JPEG, WebP, WAV, FLAC, MP3, OGG, MP4, WebM, or UTF-8 text.".into(),
            ));
    };

    let preview_text = extracted_text
        .as_deref()
        .map(|s| s.chars().take(240).collect::<String>());

    let artifact = MultimodalArtifact {
        id: format!("mm_{}", uuid::Uuid::new_v4()),
        modality,
        mime_type,
        source_ref: filename.to_string(),
        sha256_digest,
        byte_len: bytes.len(),
        metadata,
        preview_text,
    };

    Ok(MultimodalIngestionResult {
        artifact,
        extracted_text,
        truncated,
        notes,
        capabilities_missing: missing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Document, Object, Stream};

    fn make_test_pdf(text: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("Tj", vec![Object::string_literal(text)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn extracts_pdf_text_and_wav_metadata_honestly() {
        let pdf = make_test_pdf("Hello WARKAM PDF");
        let res = ingest_bytes(&pdf, "spec.pdf", None).expect("ingest pdf");
        assert_eq!(res.artifact.modality, ModalityKind::Document);
        assert_eq!(res.artifact.metadata["pages"], 1);
        assert!(res
            .extracted_text
            .as_deref()
            .is_some_and(|t| t.contains("Hello WARKAM PDF")));

        // Construct valid 1-second mono 16kHz 16-bit WAV header.
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + 32_000).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&16_000u32.to_le_bytes()); // sample rate
        wav.extend_from_slice(&32_000u32.to_le_bytes()); // byte rate
        wav.extend_from_slice(&2u16.to_le_bytes()); // block align
        wav.extend_from_slice(&16u16.to_le_bytes()); // bits
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&32_000u32.to_le_bytes());
        wav.resize(44 + 32_000, 0);
        let wres = ingest_bytes(&wav, "clip.wav", None).expect("ingest wav");
        assert_eq!(wres.artifact.modality, ModalityKind::Audio);
        assert_eq!(wres.artifact.metadata["sample_rate_hz"], 16_000);
        assert_eq!(wres.artifact.metadata["duration_s"], 1.0);
        assert!(wres
            .capabilities_missing
            .contains(&"audio_transcription".to_string()));
    }
}
