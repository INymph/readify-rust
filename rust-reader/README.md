# Readify（Rust 版）

一个用 **Rust** 写的 iOS 离线 TXT 阅读器：Tauri 2 的 WebView 只当画布，**书库、编码识别、章节切分、分页、Kokoro 中英双语语音合成全部在 Rust 里完成**；语音引擎用 sherpa-onnx 官方 Rust crate，模型随 App 打包，运行时不联网。

> 这是之前 SwiftUI 版 `ios-reader/` 的 Rust 重写，行为对齐：导入 TXT → 自动分章 → 翻页 → 离线朗读 → 记住进度。

---

## 为什么能是 Rust？

| 层 | 选型 | 说明 |
|---|---|---|
| 壳 / UI | Tauri 2（`tauri = "2"`，移动端支持 iOS 14+） | UI 用 HTML/CSS/JS，打包进 WebView；`window.__TAURI__.core.invoke` 调 Rust |
| 书库 / 解析 / 分页 | 纯 Rust：`encoding_rs`、`regex`、`serde_json` | 无任何系统依赖；GB18030 / UTF-16 / UTF-8 自动识别 |
| 语音合成 | **`sherpa-onnx = "2.0.4"`**（k2-fsa 官方 Safe Rust wrapper，`features = ["shared"]`） | iOS 端由 `sherpa-onnx-sys` 的 `build.rs` 下载官方预编译 `sherpa-onnx.xcframework`（内含 `SherpaOnnxC.framework` 动态库，onnxruntime 已静态打进） |
| 打包 | `@tauri-apps/cli` v2 / GitHub Actions macOS 14 | `setup-ios.sh` → `tauri ios init` → `tauri ios build --target aarch64 --no-sign` |

依据：sherpa-onnx 仓库的 `tauri-examples/README-iOS.md` 就是「Tauri 2 + sherpa-onnx Rust crate 打 iOS」的官方示例；Kokoro 的 Rust 调用与官方 `rust-api-examples/examples/kokoro_tts_zh_en_lexicon.rs` 的 API 完全一致（`OfflineTts::create` / `generate_with_config` / `GeneratedAudio::samples`）。

---

## 目录结构

```
rust-reader/
├── .github/workflows/build-ipa.yml     # macOS 云构建 → 未签名 IPA（artifact）
├── package.json                        # 仅声明 @tauri-apps/cli（可选，CI 里直接 npx tauri）
├── scripts/download_model.py           # 构建期下载 Kokoro 模型到 src-tauri/models/kokoro
├── .gitignore
├── src/                                # 前端（会被 Tauri 嵌入，不联网）
│   ├── index.html                      # 书架 / 阅读 / 目录 / 设置 四个视图
│   ├── style.css                       # 浅色 / 羊皮纸 / 夜间 三主题
│   └── app.js                          # 只做 UI 与播放，所有逻辑 invoke Rust
└── src-tauri/
    ├── Cargo.toml                      # tauri 2 + sherpa-onnx 2.0.4(shared)
    ├── build.rs                        # tauri_build::build()
    ├── tauri.conf.json                 # bundle.iOS.frameworks = ["sherpa-onnx.xcframework"]
    ├── capabilities/default.json
    ├── setup-ios.sh                    # 下载 sherpa-onnx iOS xcframework（幂等）
    ├── icons/icon.png, icon.ico, ...
    ├── models/kokoro/                  # 占位；构建时由 download_model.py 填充
    └── src/
        ├── main.rs                     # 桌面入口
        ├── lib.rs                      # Tauri 命令注册 + 状态
        ├── library.rs                  # TXT 解码 / 书库索引 / 进度
        ├── chapters.rs                 # 章节识别（第X章 / Chapter N / 卷X / N. 标题）
        ├── paginate.rs                 # 按 WebView 实际尺寸估算的字符分页
        └── tts.rs                      # Kokoro 引擎；f32 采样 → WAV(base64)
```

## Rust 侧暴露给前端的 8 个命令

| 命令 | 作用 |
|---|---|
| `list_books()` | 读取 `Readify/index.json`，返回书架 |
| `import_book(name, b64)` | 前端把 `.txt` 读成 base64 传进来；Rust 解码（UTF-8/UTF-16/GB18030）后落到私有目录 `books/<id>.txt` |
| `delete_book(id)` | 删除书与索引项 |
| `get_chapters(id)` | 读取全文并切分成 `[{index,title,content}]` |
| `paginate_text(text, charsPerPage)` | 按「每页字数」切页（前端按 `#page` 实际宽高算出来） |
| `save_progress(id, chapter, page)` | 写入上次阅读位置（前端 350ms 防抖） |
| `tts_init()` | 懒加载 Kokoro 模型（约 325MB 权重，首次几秒）；返回 `sample_rate / num_speakers` |
| `tts_speak(text, sid, speed)` | 合成一段 WAV，返回 `{ wav_base64, sample_rate }`，前端用 `<audio src="data:audio/wav;base64,...">` 播放；播完自动翻页续读 |

模型查找顺序：`<resource_dir>/models/kokoro` → `<resource_dir>/kokoro` → `<resource_dir>/Resources/models/kokoro` → `<app_data>/Readify/Models/kokoro`，找到 `model.onnx` 即可。词典自动挑存在的 `lexicon-us-en.txt`（或 `lexicon-gb-en.txt`）+ `lexicon-zh.txt`，逗号拼接传给 Kokoro 的 `lexicon`。

## 模型（Apache-2.0）

- 仓库：`csukuangfj/kokoro-multi-lang-v1_1`（可用环境变量 `KOKORO_REPO` 换成 `csukuangfj/kokoro-multi-lang-v1_0`）
- 需要的文件：`model.onnx`、`voices.bin`、`tokens.txt`、`lexicon-us-en.txt` / `lexicon-gb-en.txt`、`lexicon-zh.txt`
- 只用 sherpa-onnx 官方提供的预编译包，不自己编 onnxruntime。

## 出 IPA（推荐：GitHub Actions）

1. 把 `rust-reader/` 推到 GitHub 仓库（`.github/workflows/build-ipa.yml` 在仓库根的 `.github` 下；如果只推 `rust-reader/` 当仓库根，把 `rust-reader/.github` 移到根即可，并相应删掉 workflow 里的 `working-directory` 与 `paths`）。
2. Actions 里手动运行 **build-readify-rust-ipa**（或 push 到 main 自动触发）。
3. 流程：checkout → Rust stable + `aarch64-apple-ios` → Python + `huggingface_hub` → `download_model.py` → `npm install @tauri-apps/cli@^2` → `src-tauri/setup-ios.sh`（下 `sherpa-onnx-v2.0.4-ios-shared-onnxruntime-static.xcframework.zip`）→ `tauri ios init --ci` → `tauri ios build --target aarch64 --no-sign` → 收集 `.ipa`（没有 `.ipa` 就用 `Payload/*.app` 现打 zip）→ 上传 artifact `Readify-rust-unsigned-ipa`。
4. 下载 artifact 的 IPA，用你原来的自签方式（如 AltStore / Sideloadly / 轻松签 / 企业证书）装到 iPhone。

macOS 本地（需要 Xcode + Rust + Node 20+）：

```bash
cd rust-reader
python3 scripts/download_model.py
npm install
VERSION=2.0.4 bash src-tauri/setup-ios.sh
npx tauri ios init
npx tauri ios build --target aarch64 --no-sign
# 产物在 src-tauri/gen/apple/build/... 或直接用 CI 的 Collect IPA 步骤打包
```

桌面调试（Windows/macOS/Linux）：`cd src-tauri && cargo run`（需要本机有 Rust 工具链与 Kokoro 模型；Windows 上同样可以读 TXT + 朗读，验证核心逻辑）。

## 与 SwiftUI 版（ios-reader）的差别

| | SwiftUI 版 | Rust 版（本工程） |
|---|---|---|
| 语言 | Swift + 少量 C 头文件 | **Rust** 后端 + 极薄 JS 前端 |
| 语音 | Swift 直调 `sherpa-onnx-c-api` | `sherpa-onnx` 官方 Rust crate |
| UI | 原生 SwiftUI | Tauri 2 WebView（HTML/CSS） |
| 包体 | 更小、启动更快 | WebView 运行时让包体略大，但跨平台可复用同一套代码 |
| 构建 | xcodegen + xcodebuild | `cargo tauri ios build`（仍需 macOS runner） |
| 能力对齐 | TXT 导入/分章/翻页/三主题/进度/Kokoro 朗读 | ✅ 全部对齐（设置项多了音色 ID 输入） |

## 已知限制与未验证项（如实说明）

- **本机（你的 Windows 电脑）没有 Rust 工具链，也没有 macOS / Xcode**，所以这份工程**没有在本机编译过**。Rust 代码里用到的 sherpa-onnx API（`OfflineTts::create`、`generate_with_config`、`GenerationConfig { sid: i32, speed: f32 }`、`OfflineTtsKokoroModelConfig { model, voices, tokens, lexicon, length_scale, .. }`、`GeneratedAudio::samples()/sample_rate()`）已对照 crates.io 上 `sherpa-onnx 2.0.4` 的源码逐个核对；Tauri 2 配置字段（`bundle.iOS.frameworks`、`bundle.resources`、`withGlobalTauri`）也对照过官方 schema 和官方 iOS 示例。
- 真正编译时可能遇到的小问题：`tauri ios init` 的 `--ci` 参数在个别 CLI 小版本里名字不同、或 `tauri.conf.json` 的 `bundle.resources` 在 iOS 上的落盘路径差异（`find_model_dir` 已兼容 4 种常见路径）。如果 CI 报错，把报错贴给我即可对症改。
- WebView 分页是字符估算：字号/行距/主题/窗口尺寸变化都会重新算页；极大的图片或特殊排版 TXT 不支持（纯文本阅读器）。
- 朗读按「页」合成：每页最多约 400–600 字，一次合成 1–3 秒的延迟可接受；长对话/生僻字读音由 Kokoro 模型决定。

## 许可

- 本工程代码：随你的项目。
- sherpa-onnx：Apache-2.0（<https://github.com/k2-fsa/sherpa-onnx>）。
- Kokoro 模型：Apache-2.0（见模型仓库）。
