// 章节识别：按行扫描「第X章 / Chapter N / 卷X / N. 标题」等标题行切分；找不到标题时按字数兜底。

use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize)]
pub struct Chapter {
    pub index: usize,
    pub title: String,
    pub content: String,
}

fn regexes() -> &'static (Regex, Regex, Regex, Regex) {
    static R: OnceLock<(Regex, Regex, Regex, Regex)> = OnceLock::new();
    R.get_or_init(|| {
        (
            Regex::new(r"^第[0-9零一二三四五六七八九十百千万两〇壹贰叁肆伍陆柒捌玖拾佰仟]{1,12}[章节回卷集部篇]")
                .unwrap(),
            Regex::new(r"^[Cc][Hh][Aa][Pp][Tt][Ee][Rr][ \t]+[0-9IVXLCivxlc]+").unwrap(),
            Regex::new(r"^卷[0-9零一二三四五六七八九十百千万两〇]{1,6}([ \t:：、.．]|$)").unwrap(),
            Regex::new(r"^[0-9]{1,4}[.．、][ \t]*\S").unwrap(),
        )
    })
}

fn is_heading(line: &str) -> bool {
    let t = line.trim();
    let n = t.chars().count();
    if n == 0 || n > 32 {
        return false;
    }
    // 正文句子通常带这些标点；标题行一般没有
    if t.contains('。') || t.contains('，') || t.contains('；') {
        return false;
    }
    let (r1, r2, r3, r4) = regexes();
    r1.is_match(t) || r2.is_match(t) || r3.is_match(t) || r4.is_match(t)
}

const FALLBACK_CHUNK: usize = 3000;

pub fn parse_chapters(text: &str) -> Vec<Chapter> {
    let mut marks: Vec<(usize, String)> = Vec::new();
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        if is_heading(line) {
            marks.push((offset, line.trim().to_string()));
        }
        offset += line.len();
    }

    if marks.len() < 2 {
        return fallback(text, FALLBACK_CHUNK);
    }

    let mut out: Vec<Chapter> = Vec::new();

    // 第一个标题之前的内容作为「前言」
    if marks[0].0 > 0 {
        let pre = text[..marks[0].0].trim();
        if !pre.is_empty() {
            out.push(Chapter {
                index: 0,
                title: "前言".to_string(),
                content: pre.to_string(),
            });
        }
    }

    for i in 0..marks.len() {
        let start = marks[i].0;
        let end = if i + 1 < marks.len() { marks[i + 1].0 } else { text.len() };
        let content = text[start..end].trim().to_string();
        if content.is_empty() {
            continue;
        }
        out.push(Chapter {
            index: out.len(),
            title: marks[i].1.clone(),
            content,
        });
    }

    if out.is_empty() {
        out.push(Chapter {
            index: 0,
            title: "正文".to_string(),
            content: text.to_string(),
        });
    }
    out
}

fn fallback(text: &str, chunk: usize) -> Vec<Chapter> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out: Vec<Chapter> = Vec::new();
    let mut i = 0usize;
    let mut n = 0usize;
    while i < chars.len() {
        let j = (i + chunk).min(chars.len());
        let s = chars[i].0;
        let e = if j < chars.len() { chars[j].0 } else { text.len() };
        let content = text[s..e].trim().to_string();
        if !content.is_empty() {
            n += 1;
            out.push(Chapter {
                index: out.len(),
                title: format!("第{n}节"),
                content,
            });
        }
        i = j;
    }
    if out.is_empty() {
        out.push(Chapter {
            index: 0,
            title: "正文".to_string(),
            content: text.to_string(),
        });
    }
    out
}
