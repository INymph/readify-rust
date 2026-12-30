// 近似分页：按「每页字符数」切分，尽量在空白或标点处断开。

pub fn paginate(text: &str, chars_per_page: usize) -> Vec<String> {
    let cpp = chars_per_page.clamp(60, 5000);
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut pages: Vec<String> = Vec::new();
    let mut i = 0usize;

    while i < chars.len() {
        let mut j = (i + cpp).min(chars.len());
        if j < chars.len() && j > i + cpp / 2 {
            // 向前最多回退 24 个字符，优先在空白/标点后断开
            let mut k = 0usize;
            while k < 24 {
                let idx = j - k;
                if idx <= i {
                    break;
                }
                let c = chars[idx].1;
                let is_break = c.is_whitespace()
                    || c.is_ascii_punctuation()
                    || matches!(
                        c,
                        '，' | '。' | '！' | '？' | '；' | '：' | '、' | '”' | '’' | '」' | '』' | '）'
                    );
                if is_break {
                    j = idx + 1;
                    break;
                }
                k += 1;
            }
        }

        let s = chars[i].0;
        let e = if j < chars.len() { chars[j].0 } else { text.len() };
        let page = text[s..e].trim_start().to_string();
        if !page.is_empty() {
            pages.push(page);
        }
        i = j;
    }

    if pages.is_empty() {
        pages.push(String::new());
    }
    pages
}
