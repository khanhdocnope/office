#!/usr/bin/env python3
"""Sinh bộ fixture XLSX/CSV cho Noffice chỉ bằng thư viện chuẩn Python.

Chạy lại từ gốc repo: `python3 tests/fixtures/xlsx/make_fixtures.py`.
Mọi tệp sinh ra do dự án tự tạo, không chứa dữ liệu cá nhân, phát hành theo MIT.
"""

from __future__ import annotations

import struct
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

HERE = Path(__file__).resolve().parent
CSV_DIR = HERE.parent / "csv"

MAIN_NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
REL_NS = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
PKG_REL_NS = "http://schemas.openxmlformats.org/package/2006/relationships"
CT_NS = "http://schemas.openxmlformats.org/package/2006/content-types"
REL_TYPE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"


def col_letter(col: int) -> str:
    col += 1
    out = ""
    while col:
        col, rem = divmod(col - 1, 26)
        out = chr(65 + rem) + out
    return out


def a1(row: int, col: int) -> str:
    return f"{col_letter(col)}{row + 1}"


def xtext(text: str) -> str:
    return escape(text).replace("\r", "&#13;")


class Err:
    """Giá trị lỗi ô kiểu Excel (#DIV/0!, #N/A, ...)."""

    def __init__(self, code: str) -> None:
        self.code = code


class Sheet:
    def __init__(self, wb: "Workbook", name: str, *, hidden: bool = False) -> None:
        self.wb = wb
        self.name = name
        self.hidden = hidden
        self.cells: dict[tuple[int, int], dict] = {}
        self.rows: dict[int, dict] = {}
        self.cols: list[tuple[int, int, float, bool]] = []
        self.merges: list[str] = []
        self.freeze_rows = 0
        self.freeze_cols = 0
        self.default_row_height = 15.0
        self.default_col_width = 8.43

    def set(self, r: int, c: int, value, style: int = 0, formula: str | None = None) -> None:
        cell = {"style": style, "formula": formula, "kind": None, "value": None}
        if value is None:
            cell["kind"] = "empty"
        elif isinstance(value, Err):
            cell["kind"] = "e"
            cell["value"] = value.code
        elif isinstance(value, bool):
            cell["kind"] = "b"
            cell["value"] = "1" if value else "0"
        elif isinstance(value, (int, float)):
            cell["kind"] = "n"
            cell["value"] = repr(value) if isinstance(value, float) else str(value)
            if cell["value"].endswith(".0"):
                cell["value"] = cell["value"][:-2]
        elif isinstance(value, str):
            cell["kind"] = "str" if formula is not None else "s"
            cell["value"] = value
        else:
            raise TypeError(value)
        self.cells[(r, c)] = cell

    def set_inline(self, r: int, c: int, text: str, style: int = 0) -> None:
        self.cells[(r, c)] = {
            "style": style,
            "formula": None,
            "kind": "inline",
            "value": text,
        }

    def row_height(self, row1: int, points: float, *, hidden: bool = False) -> None:
        self.rows[row1] = {"ht": points, "hidden": hidden}

    def hide_row(self, row1: int) -> None:
        self.rows[row1] = {"ht": None, "hidden": True}

    def col_width(self, min1: int, max1: int, chars: float, *, hidden: bool = False) -> None:
        self.cols.append((min1, max1, chars, hidden))

    def merge(self, ref: str) -> None:
        self.merges.append(ref)

    def freeze(self, rows: int, cols: int) -> None:
        self.freeze_rows = rows
        self.freeze_cols = cols

    def _dimension(self) -> str:
        coords = list(self.cells.keys())
        for ref in self.merges:
            a, b = ref.split(":")
            for part in (a, b):
                letters = "".join(ch for ch in part if ch.isalpha())
                digits = "".join(ch for ch in part if ch.isdigit())
                col = 0
                for ch in letters:
                    col = col * 26 + (ord(ch) - 64)
                coords.append((int(digits) - 1, col - 1))
        if not coords:
            return "A1"
        r0 = min(r for r, _ in coords)
        r1 = max(r for r, _ in coords)
        c0 = min(c for _, c in coords)
        c1 = max(c for _, c in coords)
        return f"{a1(r0, c0)}:{a1(r1, c1)}"

    def to_xml(self) -> str:
        wb = self.wb
        parts = [
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
            f'<worksheet xmlns="{MAIN_NS}" xmlns:r="{REL_NS}">',
            f'<dimension ref="{self._dimension()}"/>',
            '<sheetViews><sheetView workbookViewId="0">',
        ]
        if self.freeze_rows or self.freeze_cols:
            top_left = f"{col_letter(self.freeze_cols)}{self.freeze_rows + 1}"
            pane_attrs = []
            if self.freeze_cols:
                pane_attrs.append(f'xSplit="{self.freeze_cols}"')
            if self.freeze_rows:
                pane_attrs.append(f'ySplit="{self.freeze_rows}"')
            active = "bottomRight"
            if self.freeze_cols and not self.freeze_rows:
                active = "topRight"
            elif self.freeze_rows and not self.freeze_cols:
                active = "bottomLeft"
            pane_attrs += [
                f'topLeftCell="{top_left}"',
                f'activePane="{active}"',
                'state="frozen"',
            ]
            parts.append("<pane " + " ".join(pane_attrs) + "/>")
        parts.append("</sheetView></sheetViews>")
        parts.append(
            f'<sheetFormatPr defaultRowHeight="{self.default_row_height}" '
            f'defaultColWidth="{self.default_col_width}"/>'
        )
        if self.cols:
            parts.append("<cols>")
            for min1, max1, width, hidden in self.cols:
                hidden_attr = ' hidden="1"' if hidden else ""
                parts.append(
                    f'<col min="{min1}" max="{max1}" width="{width}" customWidth="1"{hidden_attr}/>'
                )
            parts.append("</cols>")
        parts.append("<sheetData>")
        row_indices = sorted(set(r for r, _ in self.cells) | {r - 1 for r in self.rows})
        for r in row_indices:
            if r < 0:
                continue
            row_attr = self.rows.get(r + 1, {})
            attrs = f' r="{r + 1}"'
            if row_attr:
                if row_attr.get("ht") is not None:
                    attrs += f' ht="{row_attr["ht"]}" customHeight="1"'
                if row_attr.get("hidden"):
                    attrs += ' hidden="1"'
            parts.append(f"<row{attrs}>")
            row_cells = sorted(
                ((c, cell) for (rr, c), cell in self.cells.items() if rr == r),
                key=lambda item: item[0],
            )
            for c, cell in row_cells:
                ref = a1(r, c)
                style = cell["style"]
                s_attr = f' s="{style}"' if style else ""
                kind = cell["kind"]
                formula = cell["formula"]
                if kind == "empty":
                    parts.append(f'<c r="{ref}"{s_attr}/>')
                    continue
                if kind == "inline":
                    parts.append(
                        f'<c r="{ref}"{s_attr} t="inlineStr">'
                        f'<is><t xml:space="preserve">{xtext(cell["value"])}</t></is></c>'
                    )
                    continue
                if kind == "s":
                    idx = wb.shared_id(cell["value"])
                    parts.append(f'<c r="{ref}"{s_attr} t="s"><v>{idx}</v></c>')
                    continue
                if kind == "str":
                    f_xml = f"<f>{xtext(formula)}</f>" if formula else ""
                    parts.append(
                        f'<c r="{ref}"{s_attr} t="str">{f_xml}'
                        f'<v>{xtext(cell["value"])}</v></c>'
                    )
                    continue
                t_attr = f' t="{kind}"'
                f_xml = f"<f>{xtext(formula)}</f>" if formula else ""
                parts.append(
                    f'<c r="{ref}"{s_attr}{t_attr}>{f_xml}<v>{xtext(cell["value"])}</v></c>'
                )
            parts.append("</row>")
        parts.append("</sheetData>")
        if self.merges:
            parts.append(f'<mergeCells count="{len(self.merges)}">')
            for ref in self.merges:
                parts.append(f'<mergeCell ref="{ref}"/>')
            parts.append("</mergeCells>")
        parts.append("</worksheet>")
        return "".join(parts)


class Workbook:
    def __init__(self, *, date1904: bool = False) -> None:
        self.date1904 = date1904
        self.sheets: list[Sheet] = []
        self.shared: list[str] = []
        self.shared_index: dict[str, int] = {}
        self.numfmts: list[tuple[int, str]] = []
        self.next_numfmt = 164
        self.fonts: list[dict] = [{}]
        self.fills: list[str | None] = [None, None]
        self.borders: list[int] = [0]
        self.xfs: list[dict] = [
            {
                "numFmtId": 0,
                "fontId": 0,
                "fillId": 0,
                "borderId": 0,
                "ha": None,
                "va": None,
                "wrap": False,
            }
        ]

    def shared_id(self, text: str) -> int:
        if text not in self.shared_index:
            self.shared_index[text] = len(self.shared)
            self.shared.append(text)
        return self.shared_index[text]

    def style(
        self,
        *,
        num_fmt_role: int | str | None = None,
        bold: bool = False,
        italic: bool = False,
        underline: bool = False,
        size: float | None = None,
        color: str | None = None,
        fill: str | None = None,
        ha: str | None = None,
        va: str | None = None,
        wrap: bool = False,
        borders: int = 0,
    ) -> int:
        if isinstance(num_fmt_role, str):
            num_fmt_id = self.next_numfmt
            self.next_numfmt += 1
            self.numfmts.append((num_fmt_id, num_fmt_role))
        else:
            num_fmt_id = num_fmt_role or 0
        font_id = len(self.fonts)
        self.fonts.append(
            {
                "bold": bold,
                "italic": italic,
                "underline": underline,
                "size": size,
                "color": color,
            }
        )
        fill_id = len(self.fills)
        self.fills.append(fill)
        border_id = len(self.borders)
        self.borders.append(borders)
        self.xfs.append(
            {
                "numFmtId": num_fmt_id,
                "fontId": font_id,
                "fillId": fill_id,
                "borderId": border_id,
                "ha": ha,
                "va": va,
                "wrap": wrap,
            }
        )
        return len(self.xfs) - 1

    def add_sheet(self, name: str, *, hidden: bool = False) -> Sheet:
        sheet = Sheet(self, name, hidden=hidden)
        self.sheets.append(sheet)
        return sheet

    def styles_xml(self) -> str:
        parts = [
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
            f'<styleSheet xmlns="{MAIN_NS}">',
        ]
        if self.numfmts:
            parts.append(f'<numFmts count="{len(self.numfmts)}">')
            for nid, code in self.numfmts:
                parts.append(f"<numFmt numFmtId=\"{nid}\" formatCode={quoteattr(code)}/>")
            parts.append("</numFmts>")
        parts.append(f'<fonts count="{len(self.fonts)}">')
        for font in self.fonts:
            inner = []
            if font.get("bold"):
                inner.append("<b/>")
            if font.get("italic"):
                inner.append("<i/>")
            if font.get("underline"):
                inner.append("<u/>")
            inner.append(f'<sz val="{font.get("size") or 11}"/>')
            color = font.get("color") or "000000"
            inner.append(f'<color rgb="FF{color}"/>')
            inner.append('<name val="Calibri"/>')
            parts.append("<font>" + "".join(inner) + "</font>")
        parts.append("</fonts>")
        parts.append(f'<fills count="{len(self.fills)}">')
        parts.append('<fill><patternFill patternType="none"/></fill>')
        parts.append('<fill><patternFill patternType="gray125"/></fill>')
        for fill in self.fills[2:]:
            if fill is None:
                parts.append('<fill><patternFill patternType="none"/></fill>')
            else:
                parts.append(
                    '<fill><patternFill patternType="solid">'
                    f'<fgColor rgb="FF{fill}"/><bgColor indexed="64"/>'
                    "</patternFill></fill>"
                )
        parts.append("</fills>")
        parts.append(f'<borders count="{len(self.borders)}">')
        sides = [("left", 1), ("right", 2), ("top", 4), ("bottom", 8)]
        for mask in self.borders:
            inner = []
            for side, bit in sides:
                if mask & bit:
                    inner.append(
                        f'<{side} style="thin"><color rgb="FF000000"/></{side}>'
                    )
                else:
                    inner.append(f"<{side}/>")
            inner.append("<diagonal/>")
            parts.append("<border>" + "".join(inner) + "</border>")
        parts.append("</borders>")
        parts.append('<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>')
        parts.append(f'<cellXfs count="{len(self.xfs)}">')
        for xf in self.xfs:
            attrs = (
                f' numFmtId="{xf["numFmtId"]}" fontId="{xf["fontId"]}" '
                f'fillId="{xf["fillId"]}" borderId="{xf["borderId"]}" xfId="0"'
                ' applyNumberFormat="1" applyFont="1" applyFill="1" applyBorder="1"'
            )
            if xf["ha"] or xf["va"] or xf["wrap"]:
                attrs += ' applyAlignment="1"'
                al = []
                if xf["ha"]:
                    al.append(f'horizontal="{xf["ha"]}"')
                if xf["va"]:
                    al.append(f'vertical="{xf["va"]}"')
                if xf["wrap"]:
                    al.append('wrapText="1"')
                parts.append(f"<xf{attrs}><alignment {' '.join(al)}/></xf>")
            else:
                parts.append(f"<xf{attrs}/>")
        parts.append("</cellXfs>")
        parts.append('<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>')
        parts.append("</styleSheet>")
        return "".join(parts)

    def shared_strings_xml(self) -> str:
        parts = [
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
            f'<sst xmlns="{MAIN_NS}" count="{len(self.shared)}" uniqueCount="{len(self.shared)}">',
        ]
        for text in self.shared:
            parts.append(f'<si><t xml:space="preserve">{xtext(text)}</t></si>')
        parts.append("</sst>")
        return "".join(parts)

    def workbook_xml(self) -> str:
        parts = [
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
            f'<workbook xmlns="{MAIN_NS}" xmlns:r="{REL_NS}">',
        ]
        if self.date1904:
            parts.append('<workbookPr date1904="1"/>')
        parts.append("<sheets>")
        for idx, sheet in enumerate(self.sheets, start=1):
            state = ' state="hidden"' if sheet.hidden else ""
            parts.append(
                f'<sheet name={quoteattr(sheet.name)} sheetId="{idx}"{state} r:id="rId{idx}"/>'
            )
        parts.append("</sheets></workbook>")
        return "".join(parts)

    def content_types_xml(self) -> str:
        parts = [
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
            f'<Types xmlns="{CT_NS}">',
            '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>',
            '<Default Extension="xml" ContentType="application/xml"/>',
            '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>',
            '<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>',
            '<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>',
        ]
        for idx in range(1, len(self.sheets) + 1):
            parts.append(
                f'<Override PartName="/xl/worksheets/sheet{idx}.xml" '
                'ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
            )
        parts.append("</Types>")
        return "".join(parts)

    def root_rels_xml(self) -> str:
        return (
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
            f'<Relationships xmlns="{PKG_REL_NS}">'
            f'<Relationship Id="rId1" Type="{REL_TYPE}/officeDocument" Target="xl/workbook.xml"/>'
            "</Relationships>"
        )

    def workbook_rels_xml(self) -> str:
        parts = [
            '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>',
            f'<Relationships xmlns="{PKG_REL_NS}">',
        ]
        for idx in range(1, len(self.sheets) + 1):
            parts.append(
                f'<Relationship Id="rId{idx}" Type="{REL_TYPE}/worksheet" '
                f'Target="worksheets/sheet{idx}.xml"/>'
            )
        n = len(self.sheets)
        parts.append(
            f'<Relationship Id="rId{n + 1}" Type="{REL_TYPE}/styles" Target="styles.xml"/>'
        )
        parts.append(
            f'<Relationship Id="rId{n + 2}" Type="{REL_TYPE}/sharedStrings" Target="sharedStrings.xml"/>'
        )
        parts.append("</Relationships>")
        return "".join(parts)

    def write(self, path: Path) -> None:
        # Chốt thứ tự shared string theo thứ tự sheet/cell để tệp ổn định.
        for sheet in self.sheets:
            for key in sorted(sheet.cells):
                cell = sheet.cells[key]
                if cell["kind"] == "s":
                    self.shared_id(cell["value"])
        entries = [
            ("[Content_Types].xml", self.content_types_xml()),
            ("_rels/.rels", self.root_rels_xml()),
            ("xl/workbook.xml", self.workbook_xml()),
            ("xl/_rels/workbook.xml.rels", self.workbook_rels_xml()),
            ("xl/styles.xml", self.styles_xml()),
            ("xl/sharedStrings.xml", self.shared_strings_xml()),
        ]
        for idx, sheet in enumerate(self.sheets, start=1):
            entries.append((f"xl/worksheets/sheet{idx}.xml", sheet.to_xml()))
        path.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
            for name, data in entries:
                info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                info.external_attr = 0o644 << 16
                zf.writestr(info, data.encode("utf-8"))


# ---------------------------------------------------------------------------
# Các workbook mẫu
# ---------------------------------------------------------------------------


def make_formatting() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Báo cáo")
    title = wb.style(bold=True, size=14, color="C00000", fill="FFFF00", ha="center", va="center")
    header = wb.style(bold=True, color="FFFFFF", fill="1F4E79", ha="center", borders=15)
    money = wb.style(num_fmt_role='#,##0 "₫"', ha="right", borders=15)
    wrap = wb.style(italic=True, underline=True, wrap=True, va="top", ha="left", borders=15)
    plain = wb.style(ha="left", borders=15)
    total_style = wb.style(bold=True, fill="D9E1F2", ha="right", borders=15)
    sh.set(0, 0, "Báo cáo bán hàng", title)
    sh.merge("A1:C1")
    sh.row_height(1, 30)
    for c, text in enumerate(["Sản phẩm", "Số lượng", "Đơn giá"]):
        sh.set(1, c, text, header)
    rows = [
        ("Bàn làm việc", 120000, 250000),
        ("Ghế văn phòng", 340000, 180000),
        ("Đèn bàn", 25000, 95000),
    ]
    for i, (name, qty, price) in enumerate(rows, start=2):
        sh.set(i, 0, name, plain)
        sh.set(i, 1, qty, money)
        sh.set(i, 2, price, money)
    sh.set(5, 0, "Tổng", total_style)
    sh.set(5, 1, 485000, money, formula="SUM(B3:B5)")
    sh.set(5, 2, 525000, total_style, formula="SUM(C3:C5)")
    sh.set(1, 3, "Ghi chú", wb.style(bold=True, fill="BDD7EE", borders=15))
    sh.set(2, 3, "Ô có xuống dòng và chữ nghiêng gạch chân", wrap)
    sh.col_width(1, 1, 26)
    sh.col_width(2, 2, 12)
    sh.col_width(4, 4, 32)
    wb.write(HERE / "formatting.xlsx")
    return wb


def make_numfmts() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Số & ngày")
    header = wb.style(bold=True, fill="E2EFDA", borders=15)
    rows = [
        ("Mẫu", "Giá trị hiển thị"),
        ("#,##0.00", 1234567.891),
        ('#,##0 "₫"', 15000),
        ("$#,##0.00", -12.5),
        ("0.0%", 0.1234),
        ("dd/mm/yyyy", 45000),
        ("dd/mm/yyyy hh:mm", 45000.5),
        ("hh:mm:ss", 0.75),
        ("General", 3.25),
        ("0", 42.9),
        ("###0", 1234),
    ]
    codes = [
        None,
        "#,##0.00",
        '#,##0 "₫"',
        "$#,##0.00",
        "0.0%",
        "dd/mm/yyyy",
        "dd/mm/yyyy hh:mm",
        "hh:mm:ss",
        None,
        None,
        None,
    ]
    for r, (label, value) in enumerate(rows):
        sh.set(r, 0, label, header if r == 0 else wb.style(borders=15))
        if r == 0:
            sh.set(r, 1, value, header)
        else:
            code = codes[r]
            if code is None and label == "General":
                sty = wb.style()
            elif code is None and label == "0":
                sty = wb.style(num_fmt_role=1)  # builtin "0"
            elif label == "###0":
                sty = wb.style(num_fmt_role="###0")
            else:
                sty = wb.style(num_fmt_role=code)
            sh.set(r, 1, value, sty)
    sh.col_width(1, 1, 22)
    sh.col_width(2, 2, 22)
    wb.write(HERE / "numfmts.xlsx")
    return wb


def make_merges_freeze() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Gộp & đóng băng")
    title = wb.style(bold=True, size=13, fill="DDEBF7", ha="center", va="center")
    head = wb.style(bold=True, fill="F2F2F2", ha="center", borders=15)
    cell = wb.style(borders=15)
    note = wb.style(italic=True, wrap=True, va="top")
    sh.set(0, 0, "Bảng gộp ô và đóng băng", title)
    sh.merge("A1:D1")
    for c, text in enumerate(["Mã", "Tên hàng", "Kho", "Ghi chú"]):
        sh.set(1, c, text, head)
    for r, row in enumerate(
        [
            ("A01", "Bút bi", "Kho Bắc", "Hàng mới"),
            ("A02", "Vở 200 trang", "Kho Nam", ""),
            ("A03", "Thước kẻ", "Kho Bắc", "Sắp hết"),
        ],
        start=2,
    ):
        for c, text in enumerate(row):
            sh.set(r, c, text if text else None, cell)
    sh.merge("B3:C4")
    sh.merge("E5:F6")
    sh.set(4, 4, "Vùng gộp ngoài bảng", note)
    sh.set(5, 5, None, note)
    sh.freeze(1, 1)
    sh.hide_row(7)
    sh.col_width(1, 1, 10)
    sh.col_width(2, 2, 22)
    sh.col_width(4, 4, 24)
    sh.col_width(3, 3, 14, hidden=True)
    hidden = wb.add_sheet("Ẩn", hidden=True)
    hidden.set(0, 0, "Trang tính ẩn vẫn đọc được", cell)
    hidden.set(1, 0, 123, cell)
    wb.write(HERE / "merges_freeze.xlsx")
    return wb


def make_multisheet() -> Workbook:
    wb = Workbook()
    sh1 = wb.add_sheet("Doanh thu")
    h = wb.style(bold=True, fill="C6E0B4", borders=15)
    n = wb.style(num_fmt_role="#,##0")
    for c, text in enumerate(["Tháng", "Doanh thu"]):
        sh1.set(0, c, text, h)
    for r in range(1, 13):
        sh1.set(r, 0, f"Tháng {r}")
        sh1.set(r, 1, r * 1000000, n)
    sh2 = wb.add_sheet("Chi phí")
    for c, text in enumerate(["Mục", "Chi phí"]):
        sh2.set(0, c, text, h)
    for r, (item, value) in enumerate(
        [("Lương", 5000000), ("Thuê", 2000000), ("Điện", 800000)], start=1
    ):
        sh2.set(r, 0, item)
        sh2.set(r, 1, value, n)
    sh3 = wb.add_sheet("Ghi chú", hidden=True)
    sh3.set(0, 0, "Trang ẩn")
    wb.write(HERE / "multisheet.xlsx")
    return wb


def make_wide_cols() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Cột rộng")
    wrap = wb.style(wrap=True, va="top")
    sh.set(0, 0, "STT")
    sh.set(0, 1, "Văn bản dài tràn ô")
    sh.set(0, 2, "Hẹp")
    sh.set(0, 3, "Cột rất rộng")
    sh.set(1, 0, 1)
    sh.set(1, 1, "Đây là một dòng văn bản rất dài để kiểm tra việc tràn ô và độ rộng cột tự chọn.")
    sh.set(1, 2, "x")
    sh.set(1, 3, "Rộng 120 ký tự")
    sh.set(2, 1, "Ô bật xuống dòng với nội dung dài hơn nhiều so với cột\nDòng thứ hai", wrap)
    sh.row_height(2, 48)
    sh.row_height(4, 64)
    sh.set(3, 0, "dòng 3")
    sh.set(4, 0, "dòng 4 cao")
    sh.col_width(1, 1, 4)
    sh.col_width(2, 2, 42)
    sh.col_width(3, 3, 6)
    sh.col_width(4, 4, 120)
    wb.write(HERE / "wide_cols.xlsx")
    return wb


def make_dates_1904() -> Workbook:
    wb = Workbook(date1904=True)
    sh = wb.add_sheet("Ngày 1904")
    date_style = wb.style(num_fmt_role="dd/mm/yyyy")
    dt_style = wb.style(num_fmt_role="dd/mm/yyyy hh:mm")
    for r, (serial, sty) in enumerate(
        [(0, date_style), (1, date_style), (366, date_style), (45000, date_style), (45000.5, dt_style)]
    ):
        sh.set(r, 0, serial, sty)
    wb.write(HERE / "dates_1904.xlsx")
    return wb


def make_datatypes() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Kiểu dữ liệu")
    vn = wb.style(borders=15)
    sh.set(0, 0, "Chuỗi", vn)
    sh.set(0, 1, "Số", vn)
    sh.set(1, 0, True)
    sh.set(1, 1, False)
    sh.set(1, 2, Err("#DIV/0!"))
    sh.set(1, 3, Err("#N/A"))
    sh.set(1, 4, Err("#VALUE!"))
    sh.set(2, 0, 0)
    sh.set(2, 1, -17)
    sh.set(2, 2, 1e15)
    sh.set(2, 3, 1e-7)
    sh.set(2, 4, 1.234567890123)
    sh.set(3, 0, "007")
    sh.set(3, 1, "TRUE")
    sh.set(3, 2, "  khoảng trắng  ")
    sh.set_inline(4, 0, "Chuỗi inline <xml> & \"ngoặc\"")
    sh.set(4, 1, "Tiếng Việt: đ/ơ/ư, ế ộ ữ", wb.style(bold=True))
    sh.set(5, 0, None, wb.style(fill="FFF2CC"))
    wb.write(HERE / "datatypes.xlsx")
    return wb


def make_shared_strings() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Chuỗi đặc biệt")
    samples = [
        "Xin chào Noffice",
        "đ/ơ/ư — ế ộ ữ — Đ/Ơ/Ư",
        "Ký tự XML: < > & \" '",
        "Emoji: 😀📄✅",
        "Nhiều dòng\ntrong một ô",
        "  giữ khoảng trắng đầu cuối  ",
        "x" * 500,
        "Tab\tbên trong",
        "Dấu tiếng Việt: à á â ã è é ê ì í ò ó ô õ ù ú ý",
        "Dấu tiếng Việt: ạ ả ấ ầ ẩ ẫ ậ ắ ằ ẳ ẵ ặ ẹ ẻ ẽ ị ọ ỏ ố ồ ổ ỗ ộ ớ ờ ở ỡ ợ ụ ủ ứ ừ ử ữ ự ỳ ỵ",
    ]
    for r, text in enumerate(samples):
        sh.set(r, 0, text)
    wb.write(HERE / "shared_strings.xlsx")
    return wb


def make_align_wrap() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Căn lề")
    for c, ha in enumerate(["left", "center", "right"]):
        for r, va in enumerate(["top", "center", "bottom"]):
            sty = wb.style(ha=ha, va=va, wrap=(c == 1), borders=15, fill="EAF1FB")
            sh.set(r, c, f"{ha}/{va}", sty)
    sh.row_height(1, 36)
    sh.row_height(2, 36)
    sh.col_width(1, 3, 18)
    wb.write(HERE / "align_wrap.xlsx")
    return wb


def make_formulas() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Công thức")
    n = wb.style(num_fmt_role="#,##0")
    for r, v in enumerate([10, 20, 30], start=1):
        sh.set(r, 0, v, n)
    sh.set(1, 1, 60, n, formula="SUM(A2:A4)")
    sh.set(2, 1, 20, n, formula="AVERAGE(A2:A4)")
    sh.set(3, 1, "Đạt", formula='IF(B2>=50,"Đạt","Chưa")')
    sh.set(4, 0, "Tổng", wb.style(bold=True))
    sh.set(4, 1, 60, wb.style(bold=True, num_fmt_role="#,##0"), formula="SUM(A2:A4)")
    wb.write(HERE / "formulas.xlsx")
    return wb


def make_empty_sheets() -> Workbook:
    wb = Workbook()
    wb.add_sheet("Trống")
    styled = wb.add_sheet("Chỉ có style")
    fill = wb.style(fill="FFD966", borders=15)
    styled.set(0, 0, None, fill)
    styled.set(2, 2, None, fill)
    merged = wb.add_sheet("Chỉ gộp ô")
    merged.merge("A1:B2")
    wb.write(HERE / "empty_sheets.xlsx")
    return wb


def make_single_cell() -> Workbook:
    wb = Workbook()
    sh = wb.add_sheet("Một ô")
    sh.set(0, 0, "Xin chào")
    wb.write(HERE / "single_cell.xlsx")
    return wb


def write_bad_files() -> None:
    (HERE / "corrupted.xlsx").write_bytes(b"day khong phai la zip")
    (HERE / "empty.xlsx").write_bytes(b"")
    # OLE2: mô phỏng tệp Office được mã hóa / .xls cũ.
    ole = bytes([0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) + bytes(504)
    (HERE / "encrypted.xlsx").write_bytes(ole)
    (HERE / "encrypted.xls").write_bytes(ole)
    # Bản cắt cụt của một workbook hợp lệ.
    data = (HERE / "formatting.xlsx").read_bytes()
    (HERE / "truncated.xlsx").write_bytes(data[: len(data) // 3])


def make_csv_fixtures() -> None:
    CSV_DIR.mkdir(parents=True, exist_ok=True)
    files: dict[str, bytes] = {}
    files["simple.csv"] = (
        "Tên,Số lượng,Giá\n"
        "Bàn làm việc,12,250000\n"
        "Ghế văn phòng,8,180000\n"
        "Đèn bàn,25,95000\n"
    ).encode("utf-8")
    files["semicolon.csv"] = (
        "Sản phẩm;Đơn giá;Ghi chú\n"
        "Bàn, gỗ;120000;dòng 1\n"
        "Ghế;0,5;dòng 2\n"
    ).encode("utf-8")
    files["quoted_multiline.csv"] = (
        'Tên,Mô tả\r\n'
        '"Bàn, gỗ","Dòng một\r\ndòng hai\r\ndòng ""trích dẫn"""\r\n'
        '"Ghế ""xoay""",Đơn giản\r\n'
    ).encode("utf-8")
    files["tab.tsv"] = (
        "Cột 1\tCột 2\tCột 3\n"
        "một\thai\tba\n"
        "1\t2\t3\n"
    ).encode("utf-8")
    utf16 = (
        "Tên;Giá;Ghi chú\r\n"
        "Bàn;120000;Tiếng Việt có dấu\r\n"
        "Ghế;180000;\r\n"
    ).encode("utf-16-le")
    files["bom_utf16.csv"] = b"\xff\xfe" + utf16
    files["crlf.csv"] = b"a,b,c\r\n1,2,3\r\n\r\n4,5,6\r\n"
    files["empty_fields.csv"] = (
        "a,,c\n"
        ",,\n"
        "007,TRUE,FALSE\n"
        "0.5,-12,1e6\n"
        ",\"\",cuối\n"
    ).encode("utf-8")
    files["single_col.csv"] = "một\nhai\nba\n".encode("utf-8")
    files["pipe.csv"] = (
        "Tên|Giá trị|x\n"
        "A|10|y\n"
        "B|20|z\n"
    ).encode("utf-8")
    files["empty.csv"] = b""
    files["quote_only.csv"] = b'"abc"\n"def"\n'
    for name, data in files.items():
        (CSV_DIR / name).write_bytes(data)


def main() -> None:
    make_formatting()
    make_numfmts()
    make_merges_freeze()
    make_multisheet()
    make_wide_cols()
    make_dates_1904()
    make_datatypes()
    make_shared_strings()
    make_align_wrap()
    make_formulas()
    make_empty_sheets()
    make_single_cell()
    write_bad_files()
    make_csv_fixtures()
    print("Đã sinh fixture XLSX/CSV vào", HERE, "và", CSV_DIR)


if __name__ == "__main__":
    main()
