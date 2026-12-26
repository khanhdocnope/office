#!/usr/bin/env python3
"""So sánh ảnh render PDF của office-cli với ảnh golden đã chốt.

Cách dùng (trên CI hoặc máy được phép build):
  python3 tests/golden/check_golden.py \
      --cli target/debug/office-cli \
      --fixtures tests/fixtures/pdf \
      --golden tests/golden/pdf \
      --actual tests/golden/actual

- Luôn ghi ảnh render thực tế vào thư mục --actual để CI upload khi lệch/thiếu.
- Nếu đặt biến môi trường NOFFICE_UPDATE_GOLDEN=1: chép ảnh thực tế vào --golden
  (dùng để chốt golden mới trên CI rồi tải artifact về commit).
- Ngược lại: so sánh từng ảnh với golden; cho phép lệch tối đa 0.1% pixel
  (kênh lệch > 8/255) để tránh nhiễu nhỏ giữa các lần build, nhưng báo lỗi nếu
  kích thước khác hoặc vượt ngưỡng.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import struct
import subprocess
import sys
import zlib
from pathlib import Path


def decode_png(path: Path) -> tuple[int, int, bytes]:
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: không phải PNG")
    pos = 8
    idat = bytearray()
    width = height = 0
    bit_depth = color_type = interlace = None
    while pos + 8 <= len(data):
        length = struct.unpack(">I", data[pos : pos + 4])[0]
        ctype = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            width, height, bit_depth, color_type, _comp, _filt, interlace = struct.unpack(
                ">IIBBBBB", chunk
            )
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break
    if bit_depth != 8 or color_type != 6 or interlace != 0:
        raise ValueError(
            f"{path}: chỉ hỗ trợ PNG RGBA8 không interlace "
            f"(bit_depth={bit_depth}, color_type={color_type}, interlace={interlace})"
        )
    raw = zlib.decompress(bytes(idat))
    bpp = 4
    stride = width * bpp
    if len(raw) != height * (stride + 1):
        raise ValueError(f"{path}: kích thước dữ liệu PNG không khớp")
    out = bytearray(height * stride)
    prev = bytearray(stride)
    p = 0
    for y in range(height):
        ftype = raw[p]
        p += 1
        row = bytearray(raw[p : p + stride])
        p += stride
        if ftype == 1:
            for i in range(bpp, stride):
                row[i] = (row[i] + row[i - bpp]) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                row[i] = (row[i] + prev[i]) & 0xFF
        elif ftype == 3:
            for i in range(stride):
                left = row[i - bpp] if i >= bpp else 0
                row[i] = (row[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif ftype == 4:
            for i in range(stride):
                a = row[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                pa = abs(b - c)
                pb = abs(a - c)
                pc = abs(a + b - 2 * c)
                if pa <= pb and pa <= pc:
                    pr = a
                elif pb <= pc:
                    pr = b
                else:
                    pr = c
                row[i] = (row[i] + pr) & 0xFF
        elif ftype != 0:
            raise ValueError(f"{path}: kiểu lọc PNG không hợp lệ {ftype}")
        out[y * stride : (y + 1) * stride] = row
        prev = row
    return width, height, bytes(out)


def compare(actual: Path, golden: Path) -> tuple[bool, str]:
    if not golden.is_file():
        return False, "thiếu ảnh golden"
    if actual.read_bytes() == golden.read_bytes():
        return True, "khớp byte"
    aw, ah, apx = decode_png(actual)
    gw, gh, gpx = decode_png(golden)
    if (aw, ah) != (gw, gh):
        return False, f"kích thước khác: {aw}x{ah} vs golden {gw}x{gh}"
    total = aw * ah
    diff = 0
    max_delta = 0
    for i in range(0, len(apx), 4):
        d = max(
            abs(apx[i] - gpx[i]),
            abs(apx[i + 1] - gpx[i + 1]),
            abs(apx[i + 2] - gpx[i + 2]),
            abs(apx[i + 3] - gpx[i + 3]),
        )
        if d > 8:
            diff += 1
            if d > max_delta:
                max_delta = d
    allowed = max(1, total // 1000)
    if diff <= allowed:
        return True, f"khớp pixel (lệch {diff}/{total} pixel, tối đa Δ={max_delta})"
    pct = 100.0 * diff / total if total else 0.0
    return (
        False,
        f"lệch {diff}/{total} pixel ({pct:.2f}% > 0.10%), tối đa Δ={max_delta}",
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cli", default="target/debug/office-cli")
    parser.add_argument("--fixtures", default="tests/fixtures/pdf")
    parser.add_argument("--golden", default="tests/golden/pdf")
    parser.add_argument("--actual", default="tests/golden/actual")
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
        fixture = case["fixture"]
        page = int(case["page"])
        width = int(case["width"])
        height = int(case.get("height", 0))
        name = case["name"]
        actual = actual_dir / f"{name}.png"
        cmd = [
            args.cli,
            "render",
            str(fixtures / fixture),
            str(page),
            str(width),
            str(height),
            str(actual),
        ]
        result = subprocess.run(cmd, capture_output=True, text=True)
        if result.returncode != 0 or not actual.is_file():
            failures.append(
                f"{name}: office-cli lỗi (mã {result.returncode}): "
                f"{(result.stderr or result.stdout).strip()[:200]}"
            )
            continue
        golden = golden_dir / f"{name}.png"
        if update:
            shutil.copyfile(actual, golden)
            print(f"[cập nhật] {name}.png")
            continue
        ok, detail = compare(actual, golden)
        print(f"[{'OK' if ok else 'LỖI'}] {name}: {detail}")
        if not ok:
            failures.append(f"{name}: {detail}")

    if failures:
        print(f"\nGolden PDF THẤT BẠI ({len(failures)}/{len(cases)} trường hợp):")
        for f in failures:
            print("  -", f)
        return 1
    if update:
        print(f"\nĐã cập nhật {len(cases)} ảnh golden trong {golden_dir}")
    else:
        print(f"\nGolden PDF OK: {len(cases)}/{len(cases)} trường hợp.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
