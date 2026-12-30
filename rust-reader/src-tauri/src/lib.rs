// Readify（Rust 版）—— Tauri 2 + sherpa-onnx。
// 书库读写、章节切分、分页、离线语音合成全部在 Rust 里完成，WebView 只负责显示和播音。

mod chapters;
mod library;
mod paginate;
mod tts;

use base64::Engine;
use chapters::Chapter;
use library::{BookMeta, Library};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;

pub struct AppState {
    pub library: Mutex<Library>,
    pub tts: tts::TtsHandle,
}

#[tauri::command]
fn list_books(state: tauri::State<'_, AppState>) -> Vec<BookMeta> {
    state.library.lock().map(|l| l.list()).unwrap_or_default()
}

#[tauri::command]
fn import_book(
    state: tauri::State<'_, AppState>,
    name: String,
    b64: String,
) -> Result<BookMeta, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.as_bytes())
        .map_err(|e| format!("文件内容解码失败: {e}"))?;
    let lib = state.library.lock().map_err(|_| "书库状态异常".to_string())?;
    lib.import(&name, &bytes)
}

#[tauri::command]
fn delete_book(state: tauri::State<'_, AppState>, id: String) -> Result<(), String> {
    let lib = state.library.lock().map_err(|_| "书库状态异常".to_string())?;
    lib.delete(&id)
}

#[tauri::command]
fn get_chapters(state: tauri::State<'_, AppState>, id: String) -> Result<Vec<Chapter>, String> {
    let text = {
        let lib = state.library.lock().map_err(|_| "书库状态异常".to_string())?;
        lib.full_text(&id)?
    };
    Ok(chapters::parse_chapters(&text))
}

#[tauri::command]
fn paginate_text(text: String, chars_per_page: usize) -> Vec<String> {
    paginate::paginate(&text, chars_per_page)
}

#[tauri::command]
fn save_progress(
    state: tauri::State<'_, AppState>,
    id: String,
    chapter: usize,
    page: usize,
) -> Result<(), String> {
    let lib = state.library.lock().map_err(|_| "书库状态异常".to_string())?;
    lib.save_progress(&id, chapter, page)
}

#[tauri::command]
async fn tts_init(tts: tauri::State<'_, tts::TtsHandle>) -> Result<tts::TtsInfo, String> {
    let handle = tts.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.ensure_loaded())
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn tts_speak(
    tts: tauri::State<'_, tts::TtsHandle>,
    text: String,
    sid: i32,
    speed: f32,
) -> Result<tts::TtsAudio, String> {
    let handle = tts.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.speak(&text, sid, speed))
        .await
        .map_err(|e| e.to_string())?
}

/// 在几个可能的位置找 Kokoro 模型：打包进 bundle 的资源、App 私有目录。
fn find_model_dir(resource: Option<&Path>, data_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(res) = resource {
        candidates.push(res.join("models").join("kokoro"));
        candidates.push(res.join("kokoro"));
        candidates.push(res.join("Resources").join("models").join("kokoro"));
    }
    if let Some(d) = data_dir {
        candidates.push(d.join("Readify").join("Models").join("kokoro"));
    }
    candidates.into_iter().find(|p| p.join("model.onnx").is_file())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir().ok();
            let lib_root = data_dir
                .clone()
                .map(|d| d.join("Readify"))
                .unwrap_or_else(|| PathBuf::from("ReadifyData"));
            let resource_dir = app.path().resource_dir().ok();
            let model_dir = find_model_dir(resource_dir.as_deref(), data_dir.as_deref());

            app.manage(AppState {
                library: Mutex::new(Library::new(lib_root)),
                tts: tts::TtsHandle::new(model_dir),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_books,
            import_book,
            delete_book,
            get_chapters,
            paginate_text,
            save_progress,
            tts_init,
            tts_speak
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
