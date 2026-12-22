//! The whole job in one place: link in, recipe out.
//!
//! 1. Read the post's description / structured data (fast and the most reliable).
//! 2. If that has no recipe, download the video, pull the audio, transcribe it
//!    on-device with Whisper and structure the transcript.

use crate::audio;
use crate::error::{Error, Result};
use crate::fetch;
use crate::model::{new_id, now_secs, Recipe, SourceKind};
use crate::parse::{self, Parsed};
use crate::transcribe;
use serde::Serialize;
use std::path::PathBuf;

/// Largest video we'll pull into memory.
const MAX_MEDIA_BYTES: u64 = 120 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Options {
    /// Where speech models live (app data dir).
    pub model_dir: PathBuf,
    /// "en", "ar", "fr" or None for auto-detect.
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum Progress {
    Fetching,
    ReadingCaption,
    Downloading { pct: f32 },
    Decoding,
    Transcribing,
    Structuring,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Recipe {
        recipe: Recipe,
    },
    /// The caption has no recipe and we need the speech model to listen to the video.
    NeedsModel {
        title: Option<String>,
    },
    /// Nothing usable was found. The UI offers paste-text / pick-video as next steps.
    NoRecipe {
        title: Option<String>,
        reason: String,
        /// Whatever description we did find, so the user can edit it into a recipe.
        caption: Option<String>,
    },
}

pub type ProgressFn<'a> = &'a (dyn Fn(Progress) + Send + Sync);

fn generic_title(t: &str) -> bool {
    let l = t.to_lowercase();
    l.contains("tiktok") || l.contains("instagram") || l.contains("facebook") || l.contains("log in") || l.contains("sign in")
}

fn pick_title(page_title: Option<&str>, text: Option<&str>) -> String {
    let from_caption = text.map(parse::clean_title).filter(|t| (2..=14).contains(&t.split_whitespace().count()));
    let from_page = page_title.filter(|t| !generic_title(t)).map(parse::clean_title).filter(|t| !t.is_empty());
    from_page
        .or(from_caption)
        .or_else(|| text.map(parse::clean_title).filter(|t| !t.is_empty()))
        .unwrap_or_else(|| "Untitled recipe".to_string())
}

fn recipe_from(
    title: String,
    url: Option<String>,
    author: Option<String>,
    source: SourceKind,
    p: Parsed,
    transcript: Option<String>,
    needs_review: bool,
) -> Recipe {
    Recipe {
        id: new_id(),
        title,
        source_url: url,
        author,
        source,
        ingredients: p.ingredients,
        steps: p.steps,
        transcript,
        needs_review,
        created_at: now_secs(),
    }
}

/// Main entry: a link from the share sheet or clipboard.
pub async fn from_url(input: &str, opts: &Options, progress: ProgressFn<'_>) -> Result<Outcome> {
    let url = fetch::extract_url(input).ok_or_else(|| Error::BadUrl(input.chars().take(60).collect()))?;
    progress(Progress::Fetching);
    let client = fetch::build_client()?;
    let page = fetch::fetch_page(&client, &url).await?;

    progress(Progress::ReadingCaption);

    // Structured schema.org recipe (food blogs and some video sites).
    if let Some((name, ing, steps)) = page.structured.clone() {
        let title = if name.is_empty() { pick_title(page.title.as_deref(), None) } else { name };
        let p = Parsed { ingredients: ing, steps };
        return Ok(Outcome::Recipe {
            recipe: recipe_from(title, Some(url), page.author.clone(), SourceKind::Caption, p, None, false),
        });
    }

    // Try every candidate text and keep the one with the most recipe structure.
    let mut best: Option<(Parsed, &String)> = None;
    for t in &page.texts {
        let p = parse::parse_text(t);
        if best.as_ref().map_or(true, |(b, _)| p.score() > b.score()) {
            best = Some((p, t));
        }
    }
    if let Some((p, text)) = &best {
        if p.is_recipe() {
            let title = pick_title(page.title.as_deref(), Some(text));
            return Ok(Outcome::Recipe {
                recipe: recipe_from(title, Some(url), page.author.clone(), SourceKind::Caption, p.clone(), None, false),
            });
        }
    }

    // --- Fall back to listening to the video ---------------------------------
    let caption = page.texts.first().cloned();
    let title_hint = Some(pick_title(page.title.as_deref(), caption.as_deref())).filter(|t| t != "Untitled recipe");

    if !transcribe::available() {
        return Ok(Outcome::NoRecipe {
            title: title_hint,
            reason: "The description has no recipe, and speech recognition isn't included in this build.".into(),
            caption,
        });
    }
    let Some((_model, model_path)) = transcribe::installed_model(&opts.model_dir) else {
        return Ok(Outcome::NeedsModel { title: title_hint });
    };
    if page.media_urls.is_empty() {
        return Ok(Outcome::NoRecipe {
            title: title_hint,
            reason: "The description has no recipe, and this site doesn't let the app reach the video directly. \
                     Save the video to your phone and pick it, or paste the recipe text."
                .into(),
            caption,
        });
    }

    let mut last_err: Option<Error> = None;
    for media in page.media_urls.iter().take(3) {
        let dl = fetch::download_media(&client, media, &url, MAX_MEDIA_BYTES, &|pct| progress(Progress::Downloading { pct })).await;
        let bytes = match dl {
            Ok(b) => b,
            Err(e) => {
                last_err = Some(e);
                continue;
            }
        };
        match transcribe_bytes(bytes, &model_path, opts.language.as_deref(), progress).await {
            Ok(transcript) => {
                let recipe = recipe_from_transcript(title_hint.clone(), Some(url), page.author.clone(), transcript);
                return Ok(Outcome::Recipe { recipe });
            }
            Err(e) => last_err = Some(e),
        }
    }
    Ok(Outcome::NoRecipe {
        title: title_hint,
        reason: format!(
            "Couldn't get the audio ({}). Save the video to your phone and pick it instead.",
            last_err.map(|e| e.to_string()).unwrap_or_else(|| "unknown error".into())
        ),
        caption,
    })
}

/// A video/audio file the user picked from their phone.
pub async fn from_media_bytes(bytes: Vec<u8>, title_hint: Option<String>, opts: &Options, progress: ProgressFn<'_>) -> Result<Outcome> {
    if !transcribe::available() {
        return Err(Error::TranscribeUnavailable);
    }
    let Some((_m, model_path)) = transcribe::installed_model(&opts.model_dir) else {
        return Ok(Outcome::NeedsModel { title: title_hint });
    };
    let transcript = transcribe_bytes(bytes, &model_path, opts.language.as_deref(), progress).await?;
    Ok(Outcome::Recipe { recipe: recipe_from_transcript(title_hint, None, None, transcript) })
}

/// Pasted text. Accepts either a written recipe or a rough transcript.
pub fn from_text(text: &str, title_hint: Option<String>, url: Option<String>) -> Outcome {
    let structured = parse::parse_text(text);
    let spoken = parse::parse_spoken(text);
    let (p, reviewed) = if structured.is_recipe() || structured.score() >= spoken.score() {
        (structured, false)
    } else {
        (spoken, true)
    };
    if p.ingredients.is_empty() && p.steps.is_empty() {
        return Outcome::NoRecipe {
            title: title_hint,
            reason: "I couldn't find ingredients or steps in that text.".into(),
            caption: Some(text.to_string()),
        };
    }
    let title = title_hint
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| pick_title(None, Some(text)));
    let review = reviewed || !p.is_recipe();
    Outcome::Recipe { recipe: recipe_from(title, url, None, SourceKind::Text, p, None, review) }
}

fn recipe_from_transcript(title: Option<String>, url: Option<String>, author: Option<String>, transcript: String) -> Recipe {
    let mut p = parse::parse_spoken(&transcript);
    if p.steps.is_empty() {
        p.steps = parse::sentences(&transcript);
    }
    let confident = p.ingredients.len() >= 3 && p.steps.len() >= 2;
    let title = title
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| pick_title(None, Some(&transcript)));
    recipe_from(title, url, author, SourceKind::Audio, p, Some(transcript), !confident)
}

async fn transcribe_bytes(
    bytes: Vec<u8>,
    model_path: &std::path::Path,
    lang: Option<&str>,
    progress: ProgressFn<'_>,
) -> Result<String> {
    progress(Progress::Decoding);
    let samples = tokio::task::spawn_blocking(move || audio::decode_to_16k_mono(bytes))
        .await
        .map_err(|e| Error::Other(e.to_string()))??;
    progress(Progress::Transcribing);
    let model_path = model_path.to_path_buf();
    let lang = lang.map(str::to_string);
    let text = tokio::task::spawn_blocking(move || transcribe::transcribe(&model_path, &samples, lang.as_deref()))
        .await
        .map_err(|e| Error::Other(e.to_string()))??;
    progress(Progress::Structuring);
    if text.trim().is_empty() {
        return Err(Error::Transcribe("no speech was detected in the video".into()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_written_recipe() {
        let t = "Lemon cake\nIngredients:\n2 cups flour\n3 eggs\n1 cup sugar\nMethod:\nMix everything together in a bowl.\nBake for forty minutes at 180C.";
        match from_text(t, None, None) {
            Outcome::Recipe { recipe } => {
                assert_eq!(recipe.title, "Lemon cake");
                assert_eq!(recipe.ingredients.len(), 3);
                assert_eq!(recipe.steps.len(), 2);
                assert!(!recipe.needs_review);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn pasted_nonsense() {
        assert!(matches!(from_text("so happy today", None, None), Outcome::NoRecipe { .. }));
    }

    #[test]
    fn titles_prefer_caption_when_page_title_is_generic() {
        let t = pick_title(Some("chef_sara on TikTok"), Some("Creamy garlic pasta in 10 minutes\n#pasta"));
        assert_eq!(t, "Creamy garlic pasta in 10 minutes");
    }
}

#[cfg(test)]
mod send_checks {
    use super::*;

    // Tauri runs async commands on a multi-threaded runtime, so these futures must be Send.
    // This only has to compile; it is never executed.
    #[allow(dead_code)]
    fn futures_are_send() {
        fn assert_send<T: Send>(_: T) {}
        let opts = Options { model_dir: PathBuf::new(), language: None };
        let cb = |_p: Progress| {};
        assert_send(from_url("https://example.com", &opts, &cb));
        assert_send(from_media_bytes(vec![], None, &opts, &cb));
    }
}
