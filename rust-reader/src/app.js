// Readify（Rust 版）前端：只负责界面与播音。
// 书库、章节切分、分页、Kokoro 语音合成都在 Rust 侧（invoke 对应命令）。

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const S = {
  books: [],
  book: null,
  chapters: [],
  pages: [],
  ci: 0,
  pi: 0,
  fontSize: 19,
  lineH: 1.9,
  theme: "light",
  speed: 1.0,
  sid: 0,
  ttsReady: false,
  speaking: false,
  audio: null,
  session: 0,
  saveTimer: null,
};

/* ---------------- 偏好设置 ---------------- */
function loadPrefs() {
  try {
    const p = JSON.parse(localStorage.getItem("readify.prefs") || "{}");
    if (p.fontSize) S.fontSize = p.fontSize;
    if (p.lineH) S.lineH = p.lineH;
    if (p.theme) S.theme = p.theme;
    if (p.speed) S.speed = p.speed;
    if (typeof p.sid === "number") S.sid = p.sid;
  } catch (e) {}
  applyPrefs();
}

function savePrefs() {
  localStorage.setItem(
    "readify.prefs",
    JSON.stringify({ fontSize: S.fontSize, lineH: S.lineH, theme: S.theme, speed: S.speed, sid: S.sid })
  );
}

function applyPrefs() {
  document.body.dataset.theme = S.theme;
  $("page").style.fontSize = S.fontSize + "px";
  $("page").style.lineHeight = S.lineH;
  $("set-font").value = S.fontSize;
  $("set-font-v").textContent = S.fontSize + "px";
  $("set-line").value = S.lineH;
  $("set-line-v").textContent = Number(S.lineH).toFixed(1);
  $("set-speed").value = S.speed;
  $("set-speed-v").textContent = Number(S.speed).toFixed(2) + "×";
  $("set-theme").value = S.theme;
  $("set-sid").value = S.sid;
}

/* ---------------- 书架 ---------------- */
function bytesToB64(u8) {
  let s = "";
  const CH = 0x8000;
  for (let i = 0; i < u8.length; i += CH) {
    s += String.fromCharCode.apply(null, u8.subarray(i, i + CH));
  }
  return btoa(s);
}

async function refreshShelf() {
  try {
    S.books = await invoke("list_books");
  } catch (e) {
    S.books = [];
  }
  const ul = $("book-list");
  ul.innerHTML = "";
  $("shelf-empty").classList.toggle("hidden", S.books.length > 0);
  $("shelf-sub").textContent = S.books.length ? `共 ${S.books.length} 本 · 离线可读` : "";

  for (const b of S.books) {
    const li = document.createElement("li");
    li.className = "book-item";

    const info = document.createElement("div");
    info.className = "book-info";
    const t = document.createElement("div");
    t.className = "book-title";
    t.textContent = b.title;
    const sub = document.createElement("div");
    sub.className = "dim small";
    const progressed = (b.last_chapter || 0) > 0 || (b.last_page || 0) > 0;
    sub.textContent = progressed ? `上次读到：第 ${b.last_chapter + 1} 章` : b.file_name;
    info.append(t, sub);

    const del = document.createElement("button");
    del.className = "ghost danger";
    del.textContent = "删除";
    del.onclick = async (ev) => {
      ev.stopPropagation();
      if (!confirm(`删除《${b.title}》？`)) return;
      try {
        await invoke("delete_book", { id: b.id });
      } catch (e) {
        alert("删除失败：" + e);
      }
      await refreshShelf();
    };

    li.append(info, del);
    li.onclick = () => openBook(b);
    ul.appendChild(li);
  }
  if (!S.book || !S.chapters.length) {
    // 保持在书架
  }
}

$("btn-import").onclick = () => $("file-input").click();

$("file-input").onchange = async (ev) => {
  const files = Array.from(ev.target.files || []);
  ev.target.value = "";
  for (const f of files) {
    try {
      $("shelf-sub").textContent = `正在导入 ${f.name} …`;
      const buf = new Uint8Array(await f.arrayBuffer());
      await invoke("import_book", { name: f.name, b64: bytesToB64(buf) });
    } catch (e) {
      alert(`导入失败（${f.name}）：${e}`);
    }
  }
  await refreshShelf();
};

/* ---------------- 阅读 ---------------- */
function showScreen(name) {
  $("shelf").classList.toggle("active", name === "shelf");
  $("reader").classList.toggle("active", name === "reader");
  if (name === "shelf") {
    stopSpeaking();
    closePanels();
  }
}

async function openBook(meta) {
  stopSpeaking();
  showScreen("reader");
  $("reader-title").textContent = meta.title;
  try {
    const chapters = await invoke("get_chapters", { id: meta.id });
    if (!chapters.length) throw new Error("没有内容");
    S.book = meta;
    S.chapters = chapters;
    S.ci = Math.min(meta.last_chapter || 0, chapters.length - 1);
    await layoutChapter(meta.last_page || 0, true);
    renderToc();
  } catch (e) {
    alert("打开失败：" + e);
    showScreen("shelf");
  }
}

function charsPerPage() {
  const page = $("page");
  const w = page.clientWidth || window.innerWidth - 44;
  const h = page.clientHeight || window.innerHeight - 220;
  const perLine = Math.max(8, Math.floor(w / (S.fontSize * 1.02)));
  const lines = Math.max(4, Math.floor(h / (S.fontSize * S.lineH)));
  return Math.max(60, perLine * lines);
}

async function layoutChapter(targetPage, restore) {
  const ch = S.chapters[S.ci];
  let pages;
  try {
    pages = await invoke("paginate_text", { text: ch.content, charsPerPage: charsPerPage() });
  } catch (e) {
    pages = [ch.content];
  }
  S.pages = pages.length ? pages : [""];
  const want = restore ? targetPage : targetPage || 0;
  S.pi = Math.max(0, Math.min(want, S.pages.length - 1));
  renderPage();
}

function renderPage() {
  const ch = S.chapters[S.ci];
  $("page").textContent = S.pages[S.pi] || "";
  $("reader-title").textContent = ch.title || "";
  $("page-info").textContent = `第 ${S.ci + 1}/${S.chapters.length} 章 · 第 ${S.pi + 1}/${S.pages.length} 页`;
  saveProgress();
}

function saveProgress() {
  if (!S.book) return;
  S.book.last_chapter = S.ci;
  S.book.last_page = S.pi;
  clearTimeout(S.saveTimer);
  const id = S.book.id;
  const ci = S.ci;
  const pi = S.pi;
  S.saveTimer = setTimeout(() => {
    invoke("save_progress", { id, chapter: ci, page: pi }).catch(() => {});
  }, 350);
}

async function nextPage() {
  if (S.pi < S.pages.length - 1) {
    S.pi++;
    renderPage();
    return true;
  }
  if (S.ci < S.chapters.length - 1) {
    S.ci++;
    await layoutChapter(0, false);
    return true;
  }
  return false;
}

async function prevPage() {
  if (S.pi > 0) {
    S.pi--;
    renderPage();
    return true;
  }
  if (S.ci > 0) {
    S.ci--;
    await layoutChapter(1e9, false);
    return true;
  }
  return false;
}

$("btn-prev").onclick = async () => {
  stopSpeaking();
  await prevPage();
};
$("btn-next").onclick = async () => {
  stopSpeaking();
  await nextPage();
};
$("btn-prev-ch").onclick = async () => {
  stopSpeaking();
  if (S.ci > 0) {
    S.ci--;
    await layoutChapter(0, false);
  }
};
$("btn-next-ch").onclick = async () => {
  stopSpeaking();
  if (S.ci < S.chapters.length - 1) {
    S.ci++;
    await layoutChapter(0, false);
  }
};
$("btn-back").onclick = () => showScreen("shelf");

// 左右滑动翻页
let touchX = 0;
let touchY = 0;
$("page").addEventListener(
  "touchstart",
  (e) => {
    const t = e.changedTouches[0];
    touchX = t.clientX;
    touchY = t.clientY;
  },
  { passive: true }
);
$("page").addEventListener(
  "touchend",
  async (e) => {
    const t = e.changedTouches[0];
    const dx = t.clientX - touchX;
    const dy = t.clientY - touchY;
    if (Math.abs(dx) < 50 || Math.abs(dy) > Math.abs(dx)) return;
    stopSpeaking();
    if (dx < 0) await nextPage();
    else await prevPage();
  },
  { passive: true }
);

/* ---------------- 目录 / 设置面板 ---------------- */
function renderToc() {
  const ol = $("toc-list");
  ol.innerHTML = "";
  S.chapters.forEach((c, i) => {
    const li = document.createElement("li");
    li.textContent = c.title || `第 ${i + 1} 章`;
    if (i === S.ci) li.classList.add("current");
    li.onclick = async () => {
      stopSpeaking();
      S.ci = i;
      await layoutChapter(0, false);
      renderToc();
      closePanels();
    };
    ol.appendChild(li);
  });
}
function openPanel(id) {
  closePanels();
  $(id).classList.remove("hidden");
}
function closePanels() {
  $("toc-panel").classList.add("hidden");
  $("settings-panel").classList.add("hidden");
}
$("btn-toc").onclick = () => openPanel("toc-panel");
$("btn-toc-close").onclick = closePanels;
$("btn-settings").onclick = () => openPanel("settings-panel");
$("btn-settings-close").onclick = closePanels;

$("set-font").oninput = (e) => {
  S.fontSize = Number(e.target.value);
  applyPrefs();
  savePrefs();
  if (S.chapters.length) layoutChapter(S.pi, true);
};
$("set-line").oninput = (e) => {
  S.lineH = Number(e.target.value);
  applyPrefs();
  savePrefs();
  if (S.chapters.length) layoutChapter(S.pi, true);
};
$("set-theme").onchange = (e) => {
  S.theme = e.target.value;
  applyPrefs();
  savePrefs();
};
$("set-speed").oninput = (e) => {
  S.speed = Number(e.target.value);
  applyPrefs();
  savePrefs();
};
$("set-sid").onchange = (e) => {
  S.sid = Math.max(0, parseInt(e.target.value || "0", 10) || 0);
  applyPrefs();
  savePrefs();
};

/* ---------------- Kokoro 离线朗读 ---------------- */
async function ensureTts() {
  if (S.ttsReady) return true;
  $("tts-status").textContent = "正在加载 Kokoro 模型…";
  $("set-tts-status").textContent = "加载中…";
  try {
    const info = await invoke("tts_init");
    S.ttsReady = true;
    $("tts-status").textContent = `Kokoro 已就绪（${info.num_speakers} 个音色）`;
    $("set-tts-status").textContent = `已就绪：${info.num_speakers} 个音色 @ ${info.sample_rate}Hz`;
    return true;
  } catch (e) {
    $("tts-status").textContent = "语音模型不可用";
    $("set-tts-status").textContent = String(e);
    alert("加载语音模型失败：" + e);
    return false;
  }
}

async function speakCurrent() {
  const session = S.session;
  if (!S.speaking || !S.chapters.length) return;
  const text = S.pages[S.pi] || "";
  if (!text.trim()) {
    if (await nextPage()) speakNext(session, 100);
    else finishSpeak();
    return;
  }

  let payload;
  try {
    payload = await invoke("tts_speak", { text, sid: S.sid | 0, speed: S.speed });
  } catch (e) {
    if (session === S.session) {
      alert("语音合成失败：" + e);
      finishSpeak();
    }
    return;
  }
  if (session !== S.session || !S.speaking) return;

  const audio = new Audio("data:audio/wav;base64," + payload.wav_base64);
  S.audio = audio;
  audio.onended = async () => {
    if (session !== S.session || !S.speaking) return;
    S.audio = null;
    if (await nextPage()) speakNext(session, 250);
    else finishSpeak();
  };
  audio.onerror = () => {
    if (session === S.session) finishSpeak();
  };
  try {
    await audio.play();
  } catch (e) {
    if (session === S.session) {
      finishSpeak();
      alert("播放失败：" + e);
    }
  }
}

function speakNext(session, delay) {
  if (session !== S.session || !S.speaking) return;
  setTimeout(() => {
    if (session === S.session && S.speaking) speakCurrent();
  }, delay);
}

function stopSpeaking() {
  S.speaking = false;
  S.session++;
  if (S.audio) {
    try {
      S.audio.pause();
    } catch (e) {}
    S.audio = null;
  }
  $("btn-speak").textContent = "▶ 朗读";
}

function finishSpeak() {
  S.speaking = false;
  S.session++;
  $("btn-speak").textContent = "▶ 朗读";
}

$("btn-speak").onclick = async () => {
  if (S.speaking) {
    stopSpeaking();
    return;
  }
  if (!(await ensureTts())) return;
  S.speaking = true;
  S.session++;
  const session = S.session;
  $("btn-speak").textContent = "■ 停止";
  speakCurrent();
};

$("btn-tts-load").onclick = async () => {
  await ensureTts();
};

/* ---------------- 启动 ---------------- */
window.addEventListener("resize", () => {
  if (!S.chapters.length || !S.book) return;
  clearTimeout(S._resize);
  S._resize = setTimeout(() => {
    if ($("reader").classList.contains("active")) layoutChapter(S.pi, true);
  }, 300);
});

loadPrefs();
refreshShelf();
