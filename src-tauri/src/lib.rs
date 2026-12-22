use percent_encoding::percent_decode_str;
use sahtein_core::{fetch, pipeline, transcribe, Options, Outcome, Progress, Recipe};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State};

/// Serialises access to recipes.json.
struct Db(Mutex<()>);

// ------------------------------------------------------------------ storage

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn model_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("models"))
}

fn load(app: &AppHandle) -> Result<Vec<Recipe>, String> {
    let path = data_dir(app)?.join("recipes.json");
    if !path.exists() {
        return Ok(vec![]);
    }
    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    match serde_json::from_str::<Vec<Recipe>>(&raw) {
        Ok(v) => Ok(v),
        Err(_) => {
            // Never lock the user out: keep the damaged file aside and start fresh.
            let _ = std::fs::rename(&path, path.with_extension("corrupt.json"));
            Ok(vec![])
        }
    }
}

fn store(app: &AppHandle, recipes: &[Recipe]) -> Result<(), String> {
    let path = data_dir(app)?.join("recipes.json");
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(recipes).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_recipes(app: AppHandle, db: State<'_, Db>) -> Result<Vec<Recipe>, String> {
    let _g = db.0.lock().map_err(|e| e.to_string())?;
    let mut v = load(&app)?;
    v.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(v)
}

#[tauri::command]
fn save_recipe(app: AppHandle, db: State<'_, Db>, recipe: Recipe) -> Result<Recipe, String> {
    let _g = db.0.lock().map_err(|e| e.to_string())?;
    let mut v = load(&app)?;
    match v.iter_mut().find(|r| r.id == recipe.id) {
        Some(slot) => *slot = recipe.clone(),
        None => v.push(recipe.clone()),
    }
    store(&app, &v)?;
    Ok(recipe)
}

#[tauri::command]
fn delete_recipe(app: AppHandle, db: State<'_, Db>, id: String) -> Result<(), String> {
    let _g = db.0.lock().map_err(|e| e.to_string())?;
    let mut v = load(&app)?;
    v.retain(|r| r.id != id);
    store(&app, &v)
}

// --------------------------------------------------------------- extraction

fn options(app: &AppHandle, language: Option<String>) -> Result<Options, String> {
    let language = language.filter(|l| !l.is_empty() && l != "auto");
    Ok(Options { model_dir: model_dir(app)?, language })
}

fn progress_emitter(app: &AppHandle) -> impl Fn(Progress) + Send + Sync + 'static {
    let app = app.clone();
    move |p: Progress| {
        let _ = app.emit("progress", p);
    }
}

#[tauri::command]
async fn extract_from_link(app: AppHandle, input: String, language: Option<String>) -> Result<Outcome, String> {
    let opts = options(&app, language)?;
    let cb = progress_emitter(&app);
    pipeline::from_url(&input, &opts, &cb).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn extract_from_text(text: String, title: Option<String>, url: Option<String>) -> Outcome {
    pipeline::from_text(&text, title, url)
}

/// A video/audio file picked from the phone. The file bytes arrive as the raw request body;
/// `x-title` (percent-encoded) and `x-lang` travel as headers.
#[tauri::command]
async fn extract_from_file(app: AppHandle, request: Request<'_>) -> Result<Outcome, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("expected the file as raw bytes".into());
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(|s| percent_decode_str(s).decode_utf8_lossy().to_string())
            .filter(|s| !s.is_empty())
    };
    let title = header("x-title");
    let lang = header("x-lang");
    let data = bytes.to_vec();
    let opts = options(&app, lang)?;
    let cb = progress_emitter(&app);
    pipeline::from_media_bytes(data, title, &opts, &cb).await.map_err(|e| e.to_string())
}

// ------------------------------------------------------------ speech models

#[derive(Serialize)]
struct ModelStatus {
    id: &'static str,
    label: &'static str,
    approx_mb: u32,
    note: &'static str,
    installed: bool,
}

#[derive(Serialize)]
struct SpeechStatus {
    /// False when the app was built without on-device speech recognition.
    available: bool,
    models: Vec<ModelStatus>,
}

#[tauri::command]
fn speech_status(app: AppHandle) -> Result<SpeechStatus, String> {
    let dir = model_dir(&app)?;
    let models = transcribe::MODELS
        .iter()
        .map(|m| ModelStatus {
            id: m.id,
            label: m.label,
            approx_mb: m.approx_mb,
            note: m.note,
            installed: std::fs::metadata(transcribe::model_path(&dir, m))
                .map(|md| md.len() > 1_000_000)
                .unwrap_or(false),
        })
        .collect();
    Ok(SpeechStatus { available: transcribe::available(), models })
}

#[tauri::command]
async fn download_model(app: AppHandle, id: String) -> Result<(), String> {
    let info = transcribe::model_by_id(&id).ok_or("unknown model")?;
    let dir = model_dir(&app)?;
    let client = fetch::build_client().map_err(|e| e.to_string())?;
    let handle = app.clone();
    let model_id = id.clone();
    transcribe::download_model(&client, &dir, info, &move |pct| {
        let _ = handle.emit("model-progress", serde_json::json!({ "id": model_id, "pct": pct }));
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn delete_model(app: AppHandle, id: String) -> Result<(), String> {
    let info = transcribe::model_by_id(&id).ok_or("unknown model")?;
    let path = transcribe::model_path(&model_dir(&app)?, info);
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// --------------------------------------------------------------------- app

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(Db(Mutex::new(())))
        .invoke_handler(tauri::generate_handler![
            list_recipes,
            save_recipe,
            delete_recipe,
            extract_from_link,
            extract_from_text,
            extract_from_file,
            speech_status,
            download_model,
            delete_model,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sahtein");
}
