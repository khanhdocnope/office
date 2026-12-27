#!/usr/bin/env python3
"""So sánh JSON viewport bảng tính của office-cli với golden đã chốt.

Cách dùng (trên CI hoặc máy được phép build):
  python3 tests/golden/check_sheet_golden.py \
      --cli target/debug/office-cli \
      --fixtures tests/fixtures \
      --golden tests/golden/sheet \
      --actual tests/golden/actual-sheet

- Luôn ghi JSON thực tế (đã chuẩn hóa thứ tự khóa) vào --actual để CI upload khi lệch.
- NOFFICE_UPDATE_GOLDEN=1: chép JSON thực tế vào --golden (chốt golden trên CI).
- Ngược lại: so sánh từng chữ với golden; báo lỗi nếu thiếu golden hoặc lệch nội dung.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path


def canonical(obj) -> str:
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, indent=2) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cli", default="target/debug/office-cli")
    parser.add_argument("--fixtures", default="tests/fixtures")
    parser.add_argument("--golden", default="tests/golden/sheet")
    parser.add_argument("--actual", default="tests/golden/actual-sheet")
    args = parser.parse_args()

    fixtures = Path(args.fixtures)
    golden_dir = Path(args.golden)
    actual_dir = Path(args.actual)
    update = os.environ.get("NOFFICE_UPDATE_GOLDEN") == "1"

    cases_file = golden_dir / "cases.json"
    cases = json.loads(cases_file.read_text(encoding="utf-8"))["cases"]

    if actual_dir.exists():
        shutil.rmtree(actual_dir)
    actual_dir.mkdir(parents=True, exist_ok=True)
    if update:
        golden_dir.mkdir(parents=True, exist_ok=True)

    failures: list[str] = []
    for case in cases:
        name = case["name"]
        fixture = fixtures / case["fixture"]
        sheet = int(case.get("sheet", 0))
        r0 = int(case.get("r0", 0))
        r1 = int(case.get("r1", 50))
        c0 = int(case.get("c0", 0))
        c1 = int(case.get("c1", 30))
        cmd = [
            args.cli,
            "viewport",
            str(fixture),
            str(sheet),
            str(r0),
            str(r1),
            str(c0),
            str(c1),
        ]
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0:
            failures.append(
                f"{name}: office-cli lỗi (mã {result.returncode}): "
                f"{(result.stderr or result.stdout).strip()[:200]}"
            )
            continue
        try:
            parsed = json.loads(result.stdout)
        except json.JSONDecodeError as exc:
            failures.append(f"{name}: JSON không hợp lệ: {exc}")
            continue
        actual = actual_dir / f"{name}.json"
        actual.write_text(canonical(parsed), encoding="utf-8")
        golden = golden_dir / f"{name}.json"
        if update:
            shutil.copyfile(actual, golden)
            print(f"[cập nhật] {name}.json")
            continue
        if not golden.is_file():
            detail = "thiếu golden"
        else:
            same = actual.read_text(encoding="utf-8") == golden.read_text(encoding="utf-8")
            detail = "khớp" if same else "lệch nội dung"
        ok = detail == "khớp"
        print(f"[{'OK' if ok else 'LỖI'}] {name}: {detail}")
        if not ok:
            failures.append(f"{name}: {detail}")

    if failures:
        print(f"\nGolden viewport bảng tính THẤT BẠI ({len(failures)}/{len(cases)} trường hợp):")
        for f in failures:
            print("  -", f)
        return 1
    if update:
        print(f"\nĐã cập nhật {len(cases)} JSON golden trong {golden_dir}")
    else:
        print(f"\nGolden viewport bảng tính OK: {len(cases)}/{len(cases)} trường hợp.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
