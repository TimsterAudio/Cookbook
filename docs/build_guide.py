"""Make docs/Cookbook-user-guide.pdf from docs/user-guide.md, in the
Cookbook look (Fraunces headings, Inter text, A4).

Needs Python's markdown package (pip install markdown) and Node with
Playwright and Chromium. Run from anywhere: python3 docs/build_guide.py
"""

import base64
import pathlib
import subprocess
import sys

import markdown

DOCS = pathlib.Path(__file__).resolve().parent
FONTS = DOCS.parent / "assets" / "fonts"
SOURCE = DOCS / "user-guide.md"
HTML = DOCS / "user-guide.html"
PDF = DOCS / "Cookbook-user-guide.pdf"


def font(name):
    data = base64.b64encode((FONTS / name).read_bytes()).decode()
    return f"url(data:font/ttf;base64,{data}) format('truetype')"


def main():
    body = markdown.markdown(
        SOURCE.read_text(encoding="utf-8"), extensions=["tables", "fenced_code"]
    )
    # Pictures are put in the page itself, so the HTML stands alone.
    for name in sorted((DOCS / "images").glob("*.png")):
        data = base64.b64encode(name.read_bytes()).decode()
        body = body.replace(f'src="images/{name.name}"', f'src="data:image/png;base64,{data}"')
    css = f"""
@font-face {{ font-family: Fraunces; font-weight: 600; src: {font('Fraunces-SemiBold.ttf')}; }}
@font-face {{ font-family: Inter; font-weight: 400; src: {font('Inter-Regular.ttf')}; }}
@font-face {{ font-family: Inter; font-weight: 600; src: {font('Inter-SemiBold.ttf')}; }}
@page {{ size: A4; margin: 18mm 18mm 20mm; }}
body {{ font-family: Inter, sans-serif; font-size: 10.5pt; line-height: 1.5; color: #2b2118; }}
h1 {{ font-family: Fraunces, serif; font-weight: 600; font-size: 30pt; margin: 0 0 2mm; color: #2b2118; }}
h1 + p {{ color: #6b5d4f; margin-top: 0; }}
h2 {{ font-family: Fraunces, serif; font-weight: 600; font-size: 17pt; color: #9c4223;
      margin: 9mm 0 2mm; padding-top: 3mm; border-top: 1px solid #e3d7c3; break-after: avoid; }}
p, li {{ orphans: 3; widows: 3; }}
strong {{ font-weight: 600; }}
code {{ font-family: Inter, sans-serif; background: #efe2cc; border-radius: 3px; padding: 0 3px; }}
img {{ width: 100%; border: 1px solid #e3d7c3; border-radius: 6px; margin: 2mm 0; break-inside: avoid; }}
table {{ border-collapse: collapse; width: 100%; margin: 2mm 0 3mm; break-inside: avoid; }}
/* A heading or lead-in line stays with what it introduces. */
h2 + p, p:has(+ table), p:has(+ ul), p:has(+ ol), p:has(+ p > img) {{ break-after: avoid; }}
th, td {{ text-align: left; vertical-align: top; padding: 4px 8px; border-bottom: 1px solid #e3d7c3; }}
th {{ font-weight: 600; background: #f7f1e6; }}
tr {{ break-inside: avoid; }}
ul, ol {{ padding-left: 6mm; }}
li {{ margin: 1mm 0; }}
"""
    HTML.write_text(
        f"<!DOCTYPE html><html lang='en-AU'><head><meta charset='utf-8'>"
        f"<title>Cookbook user guide</title><style>{css}</style></head><body>{body}</body></html>",
        encoding="utf-8",
    )
    script = f"""
const {{ chromium }} = require('playwright');
(async () => {{
  const b = await chromium.launch();
  const p = await b.newPage();
  await p.goto('file://{HTML.as_posix()}');
  await p.pdf({{ path: '{PDF.as_posix()}', format: 'A4', printBackground: true,
    displayHeaderFooter: true, headerTemplate: '<span></span>',
    footerTemplate: '<div style="font-size:8px;color:#6b5d4f;width:100%;text-align:center">Cookbook user guide · <span class="pageNumber"></span></div>',
    margin: {{ top: '18mm', bottom: '20mm', left: '18mm', right: '18mm' }} }});
  await b.close();
}})();
"""
    subprocess.run(["node", "-e", script], check=True)
    HTML.unlink()
    print(f"Wrote {PDF}")


if __name__ == "__main__":
    sys.exit(main())
