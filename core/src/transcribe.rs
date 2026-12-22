//! On-device speech-to-text. The `whisper` feature links whisper.cpp; the model
//! file is downloaded on first use (see `models`) so the app itself stays small.

use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub file: &'static str,
    pub approx_mb: u32,
    pub note: &'static str,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo {
        id: "base",
        label: "Standard",
        file: "ggml-base-q5_1.bin",
        approx_mb: 60,
        note: "Fast and small. Good for clear English and French.",
    },
    ModelInfo {
        id: "small",
        label: "Better",
        file: "ggml-small-q5_1.bin",
        approx_mb: 190,
        note: "Slower but noticeably better with Arabic and noisy videos.",
    },
];

pub fn model_by_id(id: &str) -> Option<&'static ModelInfo> {
    MODELS.iter().find(|m| m.id == id)
}

pub fn model_url(m: &ModelInfo) -> String {
    format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}", m.file)
}

pub fn model_path(dir: &Path, m: &ModelInfo) -> PathBuf {
    dir.join(m.file)
}

/// Returns the first installed model, preferring the better one.
pub fn installed_model(dir: &Path) -> Option<(&'static ModelInfo, PathBuf)> {
    MODELS
        .iter()
        .rev()
        .map(|m| (m, model_path(dir, m)))
        .find(|(_, p)| std::fs::metadata(p).map(|md| md.len() > 1_000_000).unwrap_or(false))
}

pub const fn available() -> bool {
    cfg!(feature = "whisper")
}

/// Downloads a model to `dir`, reporting progress 0..1.
pub async fn download_model(
    client: &reqwest::Client,
    dir: &Path,
    m: &ModelInfo,
    on_progress: &(dyn Fn(f32) + Send + Sync),
) -> Result<PathBuf> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    tokio::fs::create_dir_all(dir).await?;
    let dest = model_path(dir, m);
    let tmp = dest.with_extension("part");
    let resp = client
        .get(model_url(m))
        .timeout(std::time::Duration::from_secs(1800))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(Error::Http(format!("model download returned {}", resp.status())));
    }
    let total = resp.content_length();
    let mut file = tokio::fs::File::create(&tmp).await?;
    let mut got: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        got += chunk.len() as u64;
        if let Some(t) = total {
            on_progress((got as f32 / t as f32).min(1.0));
        }
    }
    file.flush().await?;
    drop(file);
    if got < 1_000_000 {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(Error::Http("model download was incomplete".into()));
    }
    tokio::fs::rename(&tmp, &dest).await?;
    Ok(dest)
}

/// Transcribes 16 kHz mono samples. `lang` is an ISO code ("en", "ar", "fr") or None to auto-detect.
#[cfg(feature = "whisper")]
pub fn transcribe(model: &Path, samples: &[f32], lang: Option<&str>) -> Result<String> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

    let model_str = model.to_str().ok_or_else(|| Error::Transcribe("bad model path".into()))?;
    let ctx = WhisperContext::new_with_params(model_str, WhisperContextParameters::default())
        .map_err(|e| Error::Transcribe(format!("couldn't load model: {e}")))?;
    let mut state = ctx.create_state().map_err(|e| Error::Transcribe(e.to_string()))?;

    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 6);
    params.set_n_threads(threads as i32);
    params.set_language(Some(lang.unwrap_or("auto")));
    params.set_translate(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    params.set_suppress_blank(true);

    state.full(params, samples).map_err(|e| Error::Transcribe(e.to_string()))?;

    let mut out = String::new();
    let n = state.full_n_segments().map_err(|e| Error::Transcribe(e.to_string()))?;
    for i in 0..n {
        let text = state
            .full_get_segment_text_lossy(i)
            .map_err(|e| Error::Transcribe(e.to_string()))?;
        let t = text.trim();
        if !t.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(t);
        }
    }
    Ok(out)
}

#[cfg(not(feature = "whisper"))]
pub fn transcribe(_model: &Path, _samples: &[f32], _lang: Option<&str>) -> Result<String> {
    Err(Error::TranscribeUnavailable)
}
