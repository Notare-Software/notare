//! What a viewer shows around the music.

use notare_model::Score;
use serde::Serialize;

/// What a viewer shows around the music: the title block, the key, and the
/// views and instruments a reader can pick.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreInfo {
    /// Title, composer, bars, length and so on.
    pub meta: notare_model::Meta,
    /// The concert key of the first arrangement entry after `transpose`, as a
    /// major key's tonic such as `"Bb"`.
    pub key: String,
    /// The meter and tempo the song starts with; `None` when no tempo is
    /// written there.
    pub start: Option<SongStart>,
    /// The views, in score order.
    pub views: Vec<NamedItem>,
    /// The instruments, in score order.
    pub instruments: Vec<NamedItem>,
}

/// How the first arrangement entry starts, for example to count the players in.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongStart {
    /// Beats in a bar: the upper number of the time signature.
    pub beats: u32,
    /// The note value of a beat: the lower number of the time signature.
    pub beat_type: u32,
    /// Milliseconds per beat at the written tempo.
    pub beat_ms: f64,
    /// Length of the pick-up bar in beats; 0 without one.
    pub pickup_beats: f64,
}

/// `None` when the song has no tempo of its own at its start.
fn song_start(order: &[notare_engine::PerformedEntry<'_>]) -> Option<SongStart> {
    let section = order.first()?.section;
    let tempo = section
        .tempo_changes
        .iter()
        .find(|c| c.at.is_zero())
        .map(|c| &c.tempo)
        .or(section.tempo.as_ref())
        .filter(|t| t.bpm > 0.0 && t.beat_unit.to_f64() > 0.0)?;
    let time = &section.time;
    let beat = 1.0 / f64::from(time.beat_type);
    Some(SongStart {
        beats: time.beats,
        beat_type: time.beat_type,
        beat_ms: notare_engine::tempo::ms_per_whole(tempo) * beat,
        pickup_beats: section.pickup.map_or(0.0, |p| p.to_f64() / beat),
    })
}

/// An id and its display name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedItem {
    /// Stable id.
    pub id: String,
    /// Display name.
    pub name: String,
}

/// The tonic of the major key with `fifths` sharps (+) or flats (-).
pub fn key_name(fifths: i8) -> &'static str {
    const NAMES: [&str; 15] = [
        "Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#",
    ];
    NAMES[(fifths.clamp(-7, 7) + 7) as usize]
}

/// The [`ScoreInfo`] of a score moved by `transpose` half steps.
pub fn score_info(score: &Score, transpose: i32) -> ScoreInfo {
    let order = notare_engine::performance_order(score);
    let fifths = order.first().map_or(0, |e| e.section.key.fifths);
    let fifths = if transpose == 0 {
        fifths
    } else {
        let interval = notare_engine::transpose::respell_for_key(
            fifths,
            notare_engine::transpose::interval_from_semitones(transpose),
        );
        notare_engine::transpose::transposed_key(fifths, interval)
    };
    ScoreInfo {
        meta: notare_engine::meta(score),
        key: key_name(fifths).to_owned(),
        start: song_start(&order),
        views: score
            .views
            .iter()
            .map(|v| NamedItem {
                id: v.id.clone(),
                name: v.name.clone(),
            })
            .collect(),
        instruments: score
            .instruments
            .iter()
            .map(|i| NamedItem {
                id: i.id.clone(),
                name: i.name.clone(),
            })
            .collect(),
    }
}

/// [`score_info`] over the bytes of a `.notare` package or `score.json` text.
pub fn score_info_json(bytes: &[u8], transpose: i32) -> Result<String, String> {
    let score = notare_model::load_bytes(bytes)
        .map_err(|e| e.to_string())?
        .score;
    Ok(serde_json::to_string(&score_info(&score, transpose)).expect("info always serializes"))
}
