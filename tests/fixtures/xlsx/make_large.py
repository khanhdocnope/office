#!/usr/bin/env python3
"""Sinh tệp XLSX lớn (mặc định 100.000 dòng × 3 cột) để đo hiệu năng trên CI.

Tệp sinh ra KHÔNG lưu trong git. Chạy:
  python3 tests/fixtures/xlsx/make_large.py --rows 100000 --cols 3 --out /tmp/large.xlsx
"""

from __future__ import annotations

import argparse
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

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


def build(path: Path, rows: int, cols: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    content_types = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<Types xmlns="{CT_NS}">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
        '<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>'
        '<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>'
        '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
        "</Types>"
    )
    root_rels = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<Relationships xmlns="{PKG_REL_NS}">'
        f'<Relationship Id="rId1" Type="{REL_TYPE}/officeDocument" Target="xl/workbook.xml"/>'
        "</Relationships>"
    )
    workbook = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<workbook xmlns="{MAIN_NS}" xmlns:r="{REL_NS}">'
        '<sheets><sheet name="Lớn" sheetId="1" r:id="rId1"/></sheets>'
        "</workbook>"
    )
    workbook_rels = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<Relationships xmlns="{PKG_REL_NS}">'
        f'<Relationship Id="rId1" Type="{REL_TYPE}/worksheet" Target="worksheets/sheet1.xml"/>'
        f'<Relationship Id="rId2" Type="{REL_TYPE}/styles" Target="styles.xml"/>'
        f'<Relationship Id="rId3" Type="{REL_TYPE}/sharedStrings" Target="sharedStrings.xml"/>'
        "</Relationships>"
    )
    styles = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<styleSheet xmlns="{MAIN_NS}">'
        '<fonts count="1"><font><sz val="11"/><color rgb="FF000000"/><name val="Calibri"/></font></fonts>'
        '<fills count="2"><fill><patternFill patternType="none"/></fill>'
        '<fill><patternFill patternType="gray125"/></fill></fills>'
        '<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>'
        '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>'
        '<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>'
        "</styleSheet>"
    )
    shared = ["Tên", "Giá trị", "Ghi chú", "Hàng"]
    sst_items = "".join(
        f'<si><t xml:space="preserve">{escape(text)}</t></si>' for text in shared
    )
    shared_xml = (
        '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
        f'<sst xmlns="{MAIN_NS}" count="{len(shared)}" uniqueCount="{len(shared)}">'
        f"{sst_items}</sst>"
    )
    letters = [col_letter(c) for c in range(cols)]
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        zf.writestr("[Content_Types].xml", content_types)
        zf.writestr("_rels/.rels", root_rels)
        zf.writestr("xl/workbook.xml", workbook)
        zf.writestr("xl/_rels/workbook.xml.rels", workbook_rels)
        zf.writestr("xl/styles.xml", styles)
        zf.writestr("xl/sharedStrings.xml", shared_xml)
        with zf.open("xl/worksheets/sheet1.xml", "w") as fh:
            def write(text: str) -> None:
                fh.write(text.encode("utf-8"))

            write(
                '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>'
                f'<worksheet xmlns="{MAIN_NS}"><dimension ref="A1:{letters[-1]}{rows}"/>'
                '<sheetViews><sheetView workbookViewId="0"/></sheetViews>'
                '<sheetFormatPr defaultRowHeight="15" defaultColWidth="8.43"/><sheetData>'
            )
            header = (
                f'<row r="1"><c r="A1" t="s"><v>0</v></c>'
                f'<c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c></row>'
            )
            if cols >= 3:
                write(header)
            else:
                write(
                    "".join(
                        f'<c r="{letters[c]}1" t="s"><v>{c}</v></c>'
                        for c in range(cols)
                    ).join(['<row r="1">', "</row>"])
                )
            for r in range(2, rows + 1):
                cells = [f'<c r="A{r}" t="s"><v>3</v></c>']
                for c in range(1, cols):
                    cells.append(f'<c r="{letters[c]}{r}"><v>{r * c}</v></c>')
                write(f'<row r="{r}">{"".join(cells)}</row>')
            write("</sheetData></worksheet>")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rows", type=int, default=100000)
    parser.add_argument("--cols", type=int, default=3)
    parser.add_argument("--out", default="/tmp/noffice-large.xlsx")
    args = parser.parse_args()
    if args.rows < 2 or args.cols < 1:
        raise SystemExit("rows >= 2 và cols >= 1")
    out = Path(args.out)
    build(out, args.rows, args.cols)
    print(f"Đã sinh {out} ({args.rows} dòng × {args.cols} cột, {out.stat().st_size} byte)")


if __name__ == "__main__":
    main()
