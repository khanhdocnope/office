#!/usr/bin/env python3
"""Kiểm tra tài liệu tối giản cho Noffice (chạy trên CI, không cần dependency ngoài).

- Liên kết tương đối trong các file Markdown phải trỏ tới file có thật.
- Các file bắt buộc phải tồn tại.
- Không còn tên cũ "OfficeViewer".
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

REQUIRED = [
    "AGENTS.md",
    "LICENSE",
    "README.md",
    "doc/README.md",
    "doc/09-goal.md",
    ".github/workflows/ci.yml",
]

LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
SKIP_PREFIXES = ("http://", "https://", "mailto:", "#")


def markdown_files() -> list[Path]:
    files = list(ROOT.glob("*.md")) + list((ROOT / "doc").glob("*.md"))
    return sorted(files)


def main() -> int:
    errors: list[str] = []

    for rel in REQUIRED:
        if not (ROOT / rel).is_file():
            errors.append(f"Thiếu file bắt buộc: {rel}")

    for md in markdown_files():
        text = md.read_text(encoding="utf-8")
        rel_md = md.relative_to(ROOT)
        if "OfficeViewer" in text:
            errors.append(f"{rel_md}: còn tên cũ 'OfficeViewer'")
        for match in LINK_RE.finditer(text):
            target = match.group(1)
            if target.startswith(SKIP_PREFIXES):
                continue
            path_part = target.split("#", 1)[0]
            if not path_part:
                continue
            resolved = (md.parent / path_part).resolve()
            if not resolved.exists():
                errors.append(f"{rel_md}: liên kết hỏng -> {target}")

    if errors:
        print("Kiểm tra tài liệu THẤT BẠI:")
        for e in errors:
            print("  -", e)
        return 1

    print(f"Kiểm tra tài liệu OK ({len(markdown_files())} file Markdown).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
