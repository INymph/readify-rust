// Kokoro 中英双语离线语音合成（sherpa-onnx Rust crate）。
// 模型文件（model.onnx / voices.bin / tokens.txt / lexicon-*.txt）随 App 资源一起打包，
// 完全离线运行；合成结果编码成 WAV（base64）交给 WebView 播放。

use base64::Engine;
use serde::Serialize;
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsKokoroModelConfig, OfflineTtsModelConfig,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct StoredTts(pub OfflineTts);

// OfflineTts 内部是 sherpa-onnx 的裸指针。它本身可以跨线程移动，
// 只是不能并发访问；我们用 Mutex 保证同一时刻只有一个线程在用它。
unsafe impl Send for StoredTts {}

#[derive(Clone)]
pub struct TtsHandle {
    engine: Arc<Mutex<Option<StoredTts>>>,
    model_dir: Arc<Mutex<Option<PathBuf>>>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TtsInfo {
    pub sample_rate: i32,
    pub num_speakers: i32,
    pub model_dir: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TtsAudio {
    pub wav_base64: String,
    pub sample_rate: i32,
}

impl TtsHandle {
    pub fn new(model_dir: Option<PathBuf>) -> Self {
        Self {
            engine: Arc::new(Mutex::new(None)),
            model_dir: Arc::new(Mutex::new(model_dir)),
        }
    }

    fn dir_string(&self) -> String {
        self.model_dir
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// 懒加载：第一次说话时才把 Kokoro 模型读入内存（约 325MB，需要几秒）。
    pub fn ensure_loaded(&self) -> Result<TtsInfo, String> {
        let mut guard = self.engine.lock().map_err(|_| "TTS 状态异常".to_string())?;
        if let Some(tts) = guard.as_ref() {
            return Ok(TtsInfo {
                sample_rate: tts.0.sample_rate(),
                num_speakers: tts.0.num_speakers(),
                model_dir: self.dir_string(),
            });
        }
        let dir = self
            .model_dir
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .ok_or_else(|| "未找到 Kokoro 模型目录（model.onnx 等文件缺失）".to_string())?;
        let tts = create_engine(&dir)?;
        let info = TtsInfo {
            sample_rate: tts.sample_rate(),
            num_speakers: tts.num_speakers(),
            model_dir: dir.to_string_lossy().into_owned(),
        };
        *guard = Some(StoredTts(tts));
        Ok(info)
    }

    pub fn speak(&self, text: &str, sid: i32, speed: f32) -> Result<TtsAudio, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("没有可朗读的文字".into());
        }
        let guard = self.engine.lock().map_err(|_| "TTS 状态异常".to_string())?;
        let tts = guard
            .as_ref()
            .ok_or_else(|| "语音模型尚未加载，请先点击「加载语音模型」".to_string())?;

        let gen = GenerationConfig {
            sid: sid.max(0),
            speed: speed.clamp(0.5, 2.0),
            ..Default::default()
        };

        let audio = tts
            .0
            .generate_with_config(text, &gen, None::<fn(&[f32], f32) -> bool>)
            .ok_or_else(|| "语音合成失败".to_string())?;

        let samples = audio.samples();
        let sample_rate = audio.sample_rate().max(8000);
        let wav = wav_bytes(samples, sample_rate);
        Ok(TtsAudio {
            wav_base64: base64::engine::general_purpose::STANDARD.encode(wav),
            sample_rate,
        })
    }
}

fn create_engine(dir: &Path) -> Result<OfflineTts, String> {
    let p = |name: &str| dir.join(name).to_string_lossy().into_owned();

    let model = dir.join("model.onnx");
    if !model.is_file() {
        return Err(format!("缺少模型文件: {}", model.display()));
    }

    let mut lexicons: Vec<String> = Vec::new();
    let en = if dir.join("lexicon-us-en.txt").is_file() {
        Some("lexicon-us-en.txt")
    } else if dir.join("lexicon-gb-en.txt").is_file() {
        Some("lexicon-gb-en.txt")
    } else {
        None
    };
    if let Some(en) = en {
        lexicons.push(p(en));
    }
    if dir.join("lexicon-zh.txt").is_file() {
        lexicons.push(p("lexicon-zh.txt"));
    }

    let config = OfflineTtsConfig {
        model: OfflineTtsModelConfig {
            kokoro: OfflineTtsKokoroModelConfig {
                model: Some(p("model.onnx")),
                voices: Some(p("voices.bin")),
                tokens: Some(p("tokens.txt")),
                lexicon: if lexicons.is_empty() {
                    None
                } else {
                    Some(lexicons.join(","))
                },
                length_scale: 1.0,
                ..Default::default()
            },
            num_threads: 2,
            debug: false,
            ..Default::default()
        },
        ..Default::default()
    };

    OfflineTts::create(&config)
        .ok_or_else(|| "创建 Kokoro TTS 引擎失败：模型文件可能损坏或格式不支持".to_string())
}

/// f32 采样 → 16-bit PCM 单声道 WAV。
fn wav_bytes(samples: &[f32], sample_rate: i32) -> Vec<u8> {
    let sr = sample_rate.max(8000) as u32;
    let data_len = (samples.len() as u32).saturating_mul(2);
    let mut out = Vec::with_capacity(44 + data_len as usize);

    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&(sr * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());

    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}
