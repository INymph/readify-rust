// 书库：TXT 编码识别、导入、删除、进度保存。全部数据落在应用私有目录，不联网。

use encoding_rs::{GB18030, UTF_16BE, UTF_16LE};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BookMeta {
    pub id: String,
    pub title: String,
    pub file_name: String,
    pub added_at: u64,
    pub last_chapter: usize,
    pub last_page: usize,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    books: Vec<BookMeta>,
}

pub struct Library {
    root: PathBuf,
}

fn safe_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 64 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("非法的书籍 ID".into());
    }
    Ok(())
}

/// 把 TXT 原始字节解码成 UTF-8 字符串：BOM → 合法 UTF-8 → GB18030。
pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let (s, _, _) = UTF_16LE.decode(&bytes[2..]);
        return s.into_owned();
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let (s, _, _) = UTF_16BE.decode(&bytes[2..]);
        return s.into_owned();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    // 中文 Windows 上最常见的 TXT 编码
    let (s, _, _) = GB18030.decode(bytes);
    s.into_owned()
}

fn title_from_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let lower = base.to_lowercase();
    let stem = if lower.ends_with(".txt") { &base[..base.len() - 4] } else { base };
    let t = stem.trim();
    if t.is_empty() {
        "未命名".to_string()
    } else {
        t.to_string()
    }
}

impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn books_dir(&self) -> PathBuf {
        self.root.join("books")
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("index.json")
    }

    pub fn list(&self) -> Vec<BookMeta> {
        self.read_index().books
    }

    fn read_index(&self) -> Index {
        fs::read(self.index_path())
            .ok()
            .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
            .unwrap_or_default()
    }

    fn write_index(&self, idx: &Index) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|e| format!("创建数据目录失败: {e}"))?;
        let data = serde_json::to_vec_pretty(idx).map_err(|e| e.to_string())?;
        fs::write(self.index_path(), data).map_err(|e| format!("写入索引失败: {e}"))
    }

    pub fn import(&self, name: &str, bytes: &[u8]) -> Result<BookMeta, String> {
        if bytes.is_empty() {
            return Err("文件是空的".into());
        }
        if bytes.len() > 300 * 1024 * 1024 {
            return Err("文件太大（超过 300MB）".into());
        }
        let text = decode_text(bytes);
        if text.trim().is_empty() {
            return Err("文件内容为空，或编码无法识别".into());
        }
        fs::create_dir_all(self.books_dir()).map_err(|e| format!("创建书籍目录失败: {e}"))?;

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let id = format!("{:x}{:04x}", now, (bytes.len() ^ (now as usize)) & 0xffff);

        fs::write(self.books_dir().join(format!("{id}.txt")), text.as_bytes())
            .map_err(|e| format!("保存书籍失败: {e}"))?;

        let meta = BookMeta {
            id,
            title: title_from_name(name),
            file_name: name.to_string(),
            added_at: now,
            last_chapter: 0,
            last_page: 0,
        };
        let mut idx = self.read_index();
        idx.books.insert(0, meta.clone());
        self.write_index(&idx)?;
        Ok(meta)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        safe_id(id)?;
        let path = self.books_dir().join(format!("{id}.txt"));
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
        let mut idx = self.read_index();
        idx.books.retain(|b| b.id != id);
        self.write_index(&idx)
    }

    pub fn full_text(&self, id: &str) -> Result<String, String> {
        safe_id(id)?;
        let path = self.books_dir().join(format!("{id}.txt"));
        fs::read_to_string(&path).map_err(|e| format!("读取失败: {e}"))
    }

    pub fn save_progress(&self, id: &str, chapter: usize, page: usize) -> Result<(), String> {
        safe_id(id)?;
        let mut idx = self.read_index();
        if let Some(b) = idx.books.iter_mut().find(|b| b.id == id) {
            b.last_chapter = chapter;
            b.last_page = page;
        }
        self.write_index(&idx)
    }
}
