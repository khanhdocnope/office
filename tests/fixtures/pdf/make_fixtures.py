#!/usr/bin/env python3
"""Sinh bộ fixture PDF cho Noffice (không cần thư viện ngoài).

Mọi tệp do script này sinh đều là của dự án Noffice, phát hành theo giấy phép MIT.
Chạy: python3 tests/fixtures/pdf/make_fixtures.py

Bộ gồm 24 PDF hợp lệ (văn bản, tiếng Việt WinAnsi, bảng, ảnh, nhiều trang, trang lớn,
xoay, trong suốt, clip, đường cong, …) và 6 tệp lỗi (hỏng, cắt cụt, rỗng, header rác,
header+EOF, mã hóa bằng mật khẩu). Tổng 30 tệp.
"""

from __future__ import annotations

import hashlib
import struct
from pathlib import Path

HERE = Path(__file__).resolve().parent

# ---------------------------------------------------------------------------
# Tiện ích nội dung PDF
# ---------------------------------------------------------------------------


def winansi(s: str) -> bytes:
    """Mã hóa chuỗi sang byte WinAnsi (Latin-1 + vài ký tự dấu câu 0x80–0x9F)."""
    special = {
        "€": 0x80,
        "•": 0x95,
        "–": 0x96,
        "—": 0x97,
        "‘": 0x91,
        "’": 0x92,
        "“": 0x93,
        "”": 0x94,
        "…": 0x85,
    }
    out = bytearray()
    for ch in s:
        if ch in special:
            out.append(special[ch])
        else:
            try:
                out.extend(ch.encode("latin-1"))
            except UnicodeEncodeError:
                out.append(ord("?"))
    return bytes(out)


def pdf_string(data: bytes) -> bytes:
    out = bytearray(b"(")
    for b in data:
        if b in (0x28, 0x29, 0x5C):
            out.append(0x5C)
            out.append(b)
        elif b < 0x20 or b > 0x7E:
            out.extend(f"\\{b:03o}".encode("ascii"))
        else:
            out.append(b)
    out.append(0x29)
    return bytes(out)


def text_ops(
    lines: list[tuple[float, float, float, str]],
    font: str = "F1",
    rgb: tuple[float, float, float] | None = None,
) -> bytes:
    """Mỗi dòng: (size, x, y, text)."""
    parts = []
    for size, x, y, text in lines:
        ops = [b"BT"]
        if rgb is not None:
            ops.append(f"{rgb[0]} {rgb[1]} {rgb[2]} rg".encode("ascii"))
        ops.append(f"/{font} {size} Tf 1 0 0 1 {x} {y} Tm".encode("ascii"))
        ops.append(pdf_string(winansi(text)) + b" Tj ET")
        parts.append(b" ".join(ops))
    return b"\n".join(parts) + (b"\n" if parts else b"")


def rect(x: float, y: float, w: float, h: float, fill=None, stroke=None, lw=1) -> bytes:
    parts = [b"q"]
    if fill is not None:
        parts.append(f"{fill[0]} {fill[1]} {fill[2]} rg".encode("ascii"))
    if stroke is not None:
        parts.append(f"{stroke[0]} {stroke[1]} {stroke[2]} RG {lw} w".encode("ascii"))
    parts.append(f"{x} {y} {w} {h} re".encode("ascii"))
    if fill is not None and stroke is not None:
        parts.append(b"B")
    elif fill is not None:
        parts.append(b"f")
    elif stroke is not None:
        parts.append(b"S")
    else:
        parts.append(b"n")
    parts.append(b"Q")
    return b" ".join(parts)


def circle(cx: float, cy: float, r: float, fill=None, stroke=None, lw=1) -> bytes:
    k = 0.5522847498 * r
    path = (
        f"{cx + r} {cy} m "
        f"{cx + r} {cy + k} {cx + k} {cy + r} {cx} {cy + r} c "
        f"{cx - k} {cy + r} {cx - r} {cy + k} {cx - r} {cy} c "
        f"{cx - r} {cy - k} {cx - k} {cy - r} {cx} {cy - r} c "
        f"{cx + k} {cy - r} {cx + r} {cy - k} {cx + r} {cy} c"
    ).encode("ascii")
    parts = [b"q"]
    if fill is not None:
        parts.append(f"{fill[0]} {fill[1]} {fill[2]} rg".encode("ascii"))
    if stroke is not None:
        parts.append(f"{stroke[0]} {stroke[1]} {stroke[2]} RG {lw} w".encode("ascii"))
    parts.append(path)
    if fill is not None and stroke is not None:
        parts.append(b"B")
    elif fill is not None:
        parts.append(b"f")
    else:
        parts.append(b"S")
    parts.append(b"Q")
    return b" ".join(parts)


def line(x1: float, y1: float, x2: float, y2: float, rgb=(0, 0, 0), lw=1) -> bytes:
    return (
        f"q {rgb[0]} {rgb[1]} {rgb[2]} RG {lw} w {x1} {y1} m {x2} {y2} l S Q"
    ).encode("ascii")


def cubic_curve() -> bytes:
    pts = [
        (60, 200, 120, 340, 240, 340, 300, 200, (0.1, 0.4, 0.8), 3),
        (60, 160, 140, 60, 260, 260, 340, 160, (0.8, 0.2, 0.2), 2),
    ]
    out = []
    for x0, y0, x1, y1, x2, y2, x3, y3, rgb, lw in pts:
        out.append(
            f"q {rgb[0]} {rgb[1]} {rgb[2]} RG {lw} w {x0} {y0} m "
            f"{x1} {y1} {x2} {y2} {x3} {y3} c S Q".encode("ascii")
        )
    return b" ".join(out)


def image_bytes() -> bytes:
    """Ảnh RGB 64x40: dải màu ngang + ô vuông xanh/đỏ."""
    w, h = 64, 40
    data = bytearray()
    for y in range(h):
        for x in range(w):
            if 20 <= x < 44 and 10 <= y < 30:
                data += bytes((220, 40, 40))
            else:
                data += bytes((int(255 * x / (w - 1)), int(180 * y / (h - 1)), 200))
    return bytes(data)


# ---------------------------------------------------------------------------
# Bộ dựng PDF kèm mã hóa RC4 40-bit (Standard Security Handler R2)
# ---------------------------------------------------------------------------

PAD = bytes(
    [
        0x28,
        0xBF,
        0x4E,
        0x5E,
        0x4E,
        0x75,
        0x8A,
        0x41,
        0x64,
        0x00,
        0x4E,
        0x56,
        0xFF,
        0xFA,
        0x01,
        0x08,
        0x2E,
        0x2E,
        0x00,
        0xB6,
        0xD0,
        0x68,
        0x3E,
        0x80,
        0x2F,
        0x0C,
        0xA9,
        0xFE,
        0x64,
        0x53,
        0x69,
        0x7A,
    ]
)


def pad_password(pw: bytes) -> bytes:
    return (pw + PAD)[:32]


def rc4(key: bytes, data: bytes) -> bytes:
    s = list(range(256))
    j = 0
    for i in range(256):
        j = (j + s[i] + key[i % len(key)]) & 0xFF
        s[i], s[j] = s[j], s[i]
    out = bytearray()
    i = j = 0
    for b in data:
        i = (i + 1) & 0xFF
        j = (j + s[i]) & 0xFF
        s[i], s[j] = s[j], s[i]
        out.append(b ^ s[(s[i] + s[j]) & 0xFF])
    return bytes(out)


def encryption_values(user_pw: bytes, owner_pw: bytes, file_id: bytes, p: int):
    owner = pad_password(owner_pw if owner_pw else user_pw)
    h = hashlib.md5(owner).digest()
    owner_key = h[:5]
    o = rc4(owner_key, pad_password(user_pw))
    h = hashlib.md5()
    h.update(pad_password(user_pw))
    h.update(o)
    h.update(struct.pack("<i", p))
    h.update(file_id)
    file_key = h.digest()[:5]
    u = rc4(file_key, pad_password(user_pw))
    return o, u, file_key


def object_key(file_key: bytes, obj_num: int) -> bytes:
    h = hashlib.md5()
    h.update(file_key)
    h.update(struct.pack("<I", obj_num)[:3])
    h.update(b"\x00\x00")
    return h.digest()[: min(len(file_key) + 5, 16)]


def build_pdf(
    pages: list[dict],
    extras: list[bytes] | None = None,
    encrypt: dict | None = None,
    extra_fonts: dict[str, str] | None = None,
) -> bytes:
    """pages: [{w, h, content, resources?, rotate?}], extras: object bytes sau font."""
    n = len(pages)
    font_id = 3 + 2 * n
    font_ids = {"F1": font_id, "F2": font_id + 1, "F3": font_id + 2}
    extras = extras or []
    next_id = font_id + 3
    extra_ids = list(range(next_id, next_id + len(extras)))
    enc_id = extra_ids[-1] + 1 if extras else next_id
    objects: dict[int, bytes] = {}

    objects[1] = b"<< /Type /Catalog /Pages 2 0 R >>"
    kids = " ".join(f"{3 + 2 * i} 0 R" for i in range(n))
    objects[2] = f"<< /Type /Pages /Kids [{kids}] /Count {n} >>".encode("ascii")

    fonts = {"F1": "Helvetica", "F2": "Times-Roman", "F3": "Courier"}
    if extra_fonts:
        fonts.update(extra_fonts)
    # Mỗi font là object Type1 chuẩn 14 với bảng mã WinAnsi để render được dấu tiếng Việt Latin-1.
    for key, obj_id in font_ids.items():
        base = fonts.get(key, "Helvetica")
        objects[obj_id] = (
            f"<< /Type /Font /Subtype /Type1 /BaseFont /{base} "
            f"/Encoding /WinAnsiEncoding >>"
        ).encode("ascii")
    font_res = " ".join(f"/{k} {v} 0 R" for k, v in font_ids.items())

    enc_file_key = None
    if encrypt is not None:
        file_id = encrypt["file_id"]
        p = encrypt.get("p", -4)
        o, u, enc_file_key = encryption_values(
            encrypt["user"].encode("latin-1"),
            encrypt["owner"].encode("latin-1"),
            file_id,
            p,
        )
        objects[enc_id] = (
            f"<< /Filter /Standard /V 1 /R 2 /Length 40 /O <{o.hex()}> "
            f"/U <{u.hex()}> /P {p} >>"
        ).encode("ascii")

    for i, page in enumerate(pages):
        page_id = 3 + 2 * i
        content_id = page_id + 1
        content = page["content"]
        length = len(content)
        if enc_file_key is not None:
            content = rc4(object_key(enc_file_key, content_id), content)
        resources = page.get("resources", "")
        res_body = f"/Font << {font_res} >>"
        if resources:
            res_body += " " + resources
        rotate = f" /Rotate {page['rotate']}" if page.get("rotate") is not None else ""
        objects[page_id] = (
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page['w']} {page['h']}]"
            f"{rotate} /Resources << {res_body} >> /Contents {content_id} 0 R >>"
        ).encode("ascii")
        objects[content_id] = (
            b"<< /Length "
            + str(length).encode("ascii")
            + b" >>\nstream\n"
            + content
            + b"\nendstream"
        )

    for obj_id, body in zip(extra_ids, extras):
        objects[obj_id] = body

    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets: dict[int, int] = {}
    max_id = max(objects)
    for obj_id in range(1, max_id + 1):
        if obj_id not in objects:
            continue
        offsets[obj_id] = len(out)
        out += f"{obj_id} 0 obj\n".encode("ascii")
        out += objects[obj_id]
        out += b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {max_id + 1}\n".encode("ascii")
    out += b"0000000000 65535 f \n"
    for obj_id in range(1, max_id + 1):
        if obj_id in offsets:
            out += f"{offsets[obj_id]:010d} 00000 n \n".encode("ascii")
        else:
            out += b"0000000000 65535 f \n"
    trailer = f"trailer\n<< /Size {max_id + 1} /Root 1 0 R"
    if enc_file_key is not None:
        file_id = encrypt["file_id"]
        trailer += f" /Encrypt {enc_id} 0 R /ID [<{file_id.hex()}><{file_id.hex()}>]"
    trailer += f" >>\nstartxref\n{xref}\n%%EOF\n"
    out += trailer.encode("ascii")
    return bytes(out)


# ---------------------------------------------------------------------------
# Sinh từng fixture
# ---------------------------------------------------------------------------


def main() -> None:
    generated: list[str] = []

    def save(name: str, data: bytes) -> None:
        (HERE / name).write_bytes(data)
        generated.append(name)

    # 1) Tối giản (A4 thư, chữ ASCII + tiếng Việt WinAnsi)
    save(
        "minimal.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": text_ops(
                        [(26, 72, 700, "Noffice PDF"), (18, 72, 660, "Xin chào Viêt Nam!")]
                    ),
                }
            ]
        ),
    )

    # 2) Nhiều trang, khổ khác nhau (dọc, ngang, nhỏ)
    save(
        "multipage.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": text_ops([(22, 72, 720, "Trang mot - doc")]),
                },
                {
                    "w": 792,
                    "h": 612,
                    "content": text_ops([(22, 72, 520, "Trang hai - ngang")]),
                },
                {
                    "w": 300,
                    "h": 400,
                    "content": text_ops([(14, 20, 340, "Trang ba - nho")]),
                },
            ]
        ),
    )

    # 3) 12 trang để thử nhảy trang
    twelve = [
        {
            "w": 612,
            "h": 792,
            "content": text_ops(
                [
                    (24, 72, 720, f"Noffice - trang {i + 1}/12"),
                    (12, 72, 690, "Mau thu nghiem nhay trang"),
                ]
            ),
        }
        for i in range(12)
    ]
    save("many_pages.pdf", build_pdf(twelve))

    # 4) Trang lớn 2000x3000 pt
    save(
        "large_page.pdf",
        build_pdf(
            [
                {
                    "w": 2000,
                    "h": 3000,
                    "content": b"\n".join(
                        [
                            rect(100, 100, 1800, 2800, fill=(0.95, 0.97, 1.0)),
                            rect(150, 150, 1700, 200, fill=(0.2, 0.4, 0.8)),
                            text_ops(
                                [
                                    (90, 240, 2650, "Trang lon 2000x3000"),
                                    (40, 240, 2400, "Noffice render theo ti le"),
                                ]
                            ),
                        ]
                    ),
                }
            ]
        ),
    )

    # 5) Bảng kẻ khung
    table_ops = [rect(60, 500, 480, 180, fill=(1, 1, 1), stroke=(0, 0, 0), lw=1.5)]
    rows = 6
    cols = 4
    x0, y0, cw, ch = 60, 500, 120, 30
    for r in range(1, rows):
        table_ops.append(line(x0, y0 + r * ch, x0 + cols * cw, y0 + r * ch))
    for c in range(1, cols):
        table_ops.append(line(x0 + c * cw, y0, x0 + c * cw, y0 + rows * ch))
    headers = ["STT", "Ten hang", "So luong", "Don gia"]
    for c, label in enumerate(headers):
        table_ops.append(text_ops([(11, x0 + c * cw + 6, y0 + (rows - 1) * ch + 9, label)]))
    for r in range(rows - 1):
        data = [str(r + 1), f"San pham {r + 1}", str((r + 1) * 3), f"{(r + 1) * 15000} d"]
        for c, cell in enumerate(data):
            table_ops.append(
                text_ops([(10, x0 + c * cw + 6, y0 + (r) * ch + 9, cell)])
            )
    save(
        "table.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(table_ops)
                    + b"\n"
                    + text_ops([(18, 60, 720, "Bang bao gia Noffice")]),
                }
            ]
        ),
    )

    # 6) Bảng có nền màu
    ops = []
    palette = [
        (0.18, 0.42, 0.75),
        (0.90, 0.95, 1.0),
        (1.0, 0.98, 0.85),
        (0.88, 0.97, 0.88),
    ]
    for r in range(4):
        for c in range(3):
            fx = 70 + c * 150
            fy = 560 - r * 44
            fill = palette[r % len(palette)]
            ops.append(rect(fx, fy, 150, 44, fill=fill, stroke=(0.2, 0.2, 0.2), lw=1))
            text_color = (1, 1, 1) if r == 0 else (0.05, 0.05, 0.05)
            ops.append(
                text_ops(
                    [(12, fx + 10, fy + 16, f"O {r + 1}-{c + 1}")],
                    rgb=text_color,
                )
            )
    save(
        "table_colors.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(ops),
                }
            ]
        ),
    )

    # 7) Ảnh nhúng RGB 64x40 (object 10 = 3+2*1+? -> font_id=5, extras bắt đầu id 6)
    img = image_bytes()
    img_obj = (
        b"<< /Type /XObject /Subtype /Image /Width 64 /Height 40 "
        b"/ColorSpace /DeviceRGB /BitsPerComponent 8 /Length "
        + str(len(img)).encode("ascii")
        + b" >>\nstream\n"
        + img
        + b"\nendstream"
    )
    # 1 trang: font_id = 5; extras[0] = id 6. Nhưng ta cần ảnh ở id 6 (Im1).
    # Ghi chú: resources tham chiếu /Im1 6 0 R.
    save(
        "image.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(
                        [
                            rect(60, 540, 492, 220, fill=(0.97, 0.97, 0.97)),
                            b"q 480 0 0 200 66 550 cm /Im1 Do Q",
                            text_ops([(16, 66, 500, "Anh nhung 64x40 phong to")]),
                        ]
                    ),
                    "resources": "/XObject << /Im1 6 0 R >>",
                }
            ],
            extras=[img_obj],
        ),
    )

    # 8) Trang xoay 90 độ
    save(
        "rotated.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "rotate": 90,
                    "content": text_ops(
                        [
                            (28, 72, 600, "Trang xoay 90 do"),
                            (16, 72, 560, "Noffice /Rotate 90"),
                        ]
                    ),
                }
            ]
        ),
    )

    # 9) Hình khối
    save(
        "shapes.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(
                        [
                            rect(60, 600, 180, 100, fill=(0.9, 0.3, 0.2)),
                            rect(120, 550, 180, 100, fill=(0.2, 0.6, 0.8), stroke=(0, 0, 0), lw=3),
                            circle(420, 640, 70, fill=(0.95, 0.75, 0.1), stroke=(0.2, 0.2, 0.2), lw=2),
                            line(60, 480, 550, 480, rgb=(0.1, 0.1, 0.1), lw=2),
                            line(60, 450, 550, 420, rgb=(0.6, 0.1, 0.6), lw=5),
                            text_ops([(18, 60, 720, "Hinh chu nhat, tron, duong thang")]),
                        ]
                    ),
                }
            ]
        ),
    )

    # 10) Trong suốt (ExtGState ca/CA)
    save(
        "transparency.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(
                        [
                            rect(80, 520, 260, 180, fill=(0.1, 0.3, 0.9)),
                            b"q /GS1 gs",
                            rect(220, 450, 260, 180, fill=(0.95, 0.2, 0.2)),
                            b"Q",
                            text_ops([(18, 80, 720, "Hinh chu nhat trong suot 50%")]),
                        ]
                    ),
                    "resources": (
                        "/ExtGState << /GS1 << /Type /ExtGState /ca 0.5 /CA 0.5 >> >>"
                    ),
                }
            ]
        ),
    )

    # 11) Nhiều font, nhiều cỡ chữ
    ops = [text_ops([(18, 60, 730, "Font va co chu")])]
    y = 690
    for font, label in (("F1", "Helvetica"), ("F2", "Times"), ("F3", "Courier")):
        for size in (9, 12, 16, 24):
            ops.append(
                text_ops(
                    [(size, 60, y, f"{label} {size}pt — Noffice 0123")],
                    font=font,
                )
            )
            y -= size + 10
    save("fonts_sizes.pdf", build_pdf([{"w": 612, "h": 792, "content": b"\n".join(ops)}]))

    # 12) Màu chữ
    colors = [
        ((0.85, 0.1, 0.1), "Do"),
        ((0.1, 0.55, 0.15), "Xanh la"),
        ((0.1, 0.25, 0.8), "Xanh duong"),
        ((0.55, 0.1, 0.65), "Tim"),
        ((0.65, 0.4, 0.05), "Nau"),
        ((0.0, 0.0, 0.0), "Den"),
    ]
    ops = [text_ops([(20, 60, 720, "Mau chu RGB")])]
    y = 660
    for rgb, label in colors:
        ops.append(text_ops([(24, 80, y, f"{label} — Noffice")], rgb=rgb))
        y -= 60
    save("colors.pdf", build_pdf([{"w": 612, "h": 792, "content": b"\n".join(ops)}]))

    # 13) Văn bản dài
    ops = [text_ops([(16, 60, 730, "Van ban dai nhieu dong")])]
    y = 700
    for i in range(1, 46):
        ops.append(
            text_ops(
                [
                    (
                        10,
                        60,
                        y,
                        f"{i:02d}. Noffice la trinh xem tai lieu ngoai tuyen, chi doc, "
                        "khong xin quyen Internet.",
                    )
                ]
            )
        )
        y -= 13
    save("long_text.pdf", build_pdf([{"w": 612, "h": 792, "content": b"\n".join(ops)}]))

    # 14) Tiếng Việt WinAnsi (không nhúng font; chỉ gồm ký tự WinAnsi hỗ trợ)
    save(
        "vn_winansi.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": text_ops(
                        [
                            (26, 60, 710, "Xin chào! Hà Nôi, Huê, Cân Tho"),
                            (18, 60, 660, "Tiêng Viêt có dâu: a á à ã â è é ê ì í"),
                            (18, 60, 620, "ò ó ô õ ù ú ý — bảng giá, nhiệt độ"),
                        ]
                    ),
                }
            ]
        ),
    )

    # 15) Danh sách gạch đầu dòng
    save(
        "bullet_list.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": text_ops(
                        [
                            (20, 60, 720, "Danh sach"),
                            (14, 70, 680, "• Mục một: mở tệp PDF"),
                            (14, 70, 650, "• Mục hai: cuộn và zoom"),
                            (14, 70, 620, "– Mục con: nhảy trang"),
                            (14, 70, 590, "— Ghi chú cuối"),
                        ]
                    ),
                }
            ]
        ),
    )

    # 16) Trang ngang
    save(
        "landscape.pdf",
        build_pdf(
            [
                {
                    "w": 792,
                    "h": 612,
                    "content": b"\n".join(
                        [
                            rect(40, 40, 712, 532, fill=(0.98, 0.99, 1.0)),
                            text_ops([(30, 80, 500, "Trang ngang 792x612")]),
                            text_ops([(14, 80, 460, "Noffice PDF landscape")]),
                        ]
                    ),
                }
            ]
        ),
    )

    # 17) Trang rất nhỏ
    save(
        "tiny_page.pdf",
        build_pdf([{"w": 72, "h": 72, "content": text_ops([(24, 20, 30, "A")])}]),
    )

    # 18) Trang trắng (content rỗng)
    save("blank_page.pdf", build_pdf([{"w": 612, "h": 792, "content": b""}]))

    # 19) Clip path
    save(
        "clip_path.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(
                        [
                            b"q 100 500 200 150 re W n",
                            circle(180, 560, 110, fill=(0.9, 0.2, 0.2)),
                            circle(300, 620, 90, fill=(0.2, 0.4, 0.9)),
                            b"Q",
                            text_ops([(18, 60, 720, "Vung cat clip path")]),
                        ]
                    ),
                }
            ]
        ),
    )

    # 20) Đường cong Bezier
    save(
        "curves.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(
                        [
                            cubic_curve(),
                            text_ops([(18, 60, 720, "Duong cong Bezier")]),
                        ]
                    ),
                }
            ]
        ),
    )

    # 21) Poster chữ lớn
    save(
        "poster.pdf",
        build_pdf(
            [
                {
                    "w": 400,
                    "h": 600,
                    "content": b"\n".join(
                        [
                            rect(0, 0, 400, 600, fill=(0.08, 0.15, 0.3)),
                            text_ops(
                                [(54, 40, 420, "Noffice")], rgb=(1, 1, 1)
                            ),
                            text_ops(
                                [(20, 40, 370, "Xem tai lieu offline")],
                                rgb=(0.8, 0.9, 1.0),
                            ),
                        ]
                    ),
                }
            ]
        ),
    )

    # 22) Bố cục hai cột
    left = [text_ops([(12, 50, 720 - 16 * i, f"Cot trai dong {i + 1}")]) for i in range(18)]
    right = [
        text_ops([(12, 320, 720 - 16 * i, f"Cot phai dong {i + 1}")]) for i in range(18)
    ]
    save(
        "two_columns.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(left + right + [line(300, 80, 300, 740, rgb=(0.6, 0.6, 0.6))]),
                }
            ]
        ),
    )

    # 23) Số, ký hiệu
    save(
        "numbers.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": text_ops(
                        [
                            (16, 60, 720, "So va ky hieu"),
                            (18, 60, 670, "0123456789 1,234.56 -99.9 50%"),
                            (18, 60, 630, "$100 €250 £75 ¥1000"),
                            (18, 60, 590, "(a+b) = c^2; x <= y >= z"),
                        ]
                    ),
                }
            ]
        ),
    )

    # 24) Nền màu toàn trang + hình chìm
    save(
        "colored_background.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": b"\n".join(
                        [
                            rect(0, 0, 612, 792, fill=(0.96, 0.93, 0.82)),
                            rect(36, 36, 540, 720, stroke=(0.4, 0.3, 0.1), lw=2),
                            text_ops(
                                [(24, 70, 690, "Trang co nen mau")],
                                rgb=(0.25, 0.15, 0.05),
                            ),
                            circle(306, 380, 130, stroke=(0.7, 0.5, 0.2), lw=4),
                        ]
                    ),
                }
            ]
        ),
    )

    # --- Fixture lỗi ---
    # 25) Không phải PDF
    save("corrupted.pdf", b"this is not a pdf file\n")

    # 26) Cắt cụt (60% của multipage)
    multipage = (HERE / "multipage.pdf").read_bytes()
    save("truncated.pdf", multipage[: int(len(multipage) * 0.6)])

    # 27) Tệp rỗng
    save("empty.pdf", b"")

    # 28) Có magic nhưng cấu trúc rác
    save("bad_magic.pdf", b"%PDF-1.4\nnot a real xref or objects\n%%EOF\n")

    # 29) Chỉ header và EOF
    save("header_only.pdf", b"%PDF-1.4\n%%EOF\n")

    # 30) Mã hóa bằng mật khẩu (user: "noffice", owner: "owner")
    save(
        "encrypted.pdf",
        build_pdf(
            [
                {
                    "w": 612,
                    "h": 792,
                    "content": text_ops([(20, 72, 700, "Noi dung bi ma hoa")]),
                }
            ],
            encrypt={
                "user": "noffice",
                "owner": "owner",
                "file_id": bytes.fromhex("4e6f66666963654669787475726531"),
                "p": -4,
            },
        ),
    )

    print(f"Đã sinh {len(generated)} fixture PDF trong {HERE}")


if __name__ == "__main__":
    main()
