#!/usr/bin/env python3
"""下载 Kokoro 中英双语语音模型（Apache-2.0）到 src-tauri/models/kokoro。

这个脚本只在「构建机 / CI」上跑，用来把模型打进 App 包里；
手机端运行时完全离线，不会联网。

默认从 HuggingFace 拉取；国内可设置环境变量 HF_ENDPOINT=https://hf-mirror.com 走镜像。
可用环境变量 KOKORO_REPO 切换到旧版模型 csukuangfj/kokoro-multi-lang-v1_0
（v1_0 的英文词典叫 lexicon-us-en.txt / lexicon-gb-en.txt，v1_1 名字相同或只有 lexicon-us-en.txt，
Rust 侧会自动挑选存在的词典文件并拼上 lexicon-zh.txt）。
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEST = os.path.join(ROOT, "src-tauri", "models", "kokoro")
REPO = os.environ.get("KOKORO_REPO", "csukuangfj/kokoro-multi-lang-v1_1")


def main() -> int:
    try:
        from huggingface_hub import snapshot_download
    except Exception as e:  # noqa
        print("请先安装 huggingface_hub：pip install huggingface_hub", file=sys.stderr)
        print(e, file=sys.stderr)
        return 1

    os.makedirs(DEST, exist_ok=True)
    print(f"downloading {REPO} -> {DEST}")
    snapshot_download(repo_id=REPO, local_dir=DEST)

    needed = ["model.onnx", "voices.bin", "tokens.txt"]
    missing = [n for n in needed if not os.path.exists(os.path.join(DEST, n))]
    if missing:
        print("模型文件不完整，缺少：", missing, file=sys.stderr)
        return 2
    total = 0
    for name in os.listdir(DEST):
        p = os.path.join(DEST, name)
        if os.path.isfile(p):
            total += os.path.getsize(p)
    print(f"done. top-level files {round(total / 1e6, 1)} MB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
