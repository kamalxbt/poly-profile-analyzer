"""Build the standalone GitHub Pages entry point and an identical dist copy."""
import base64
import json
import os
from pathlib import Path
import subprocess

os.chdir(Path(__file__).resolve().parent)
template = Path("src/index.html")
target = "wasm32-unknown-unknown"
subprocess.run(["cargo", "build", "--release", "--locked", "--target", target], check=True)
binary = Path("target", target, "release", "polylens.wasm").read_bytes()
css = subprocess.run(
    [os.environ.get("TAILWIND", "tailwindcss"), "--content", str(template), "--minify", "-i", "-"],
    input="@tailwind base;@tailwind components;@tailwind utilities;",
    text=True, capture_output=True, check=True,
).stdout
news = json.loads(Path("news.json").read_text(encoding="utf-8"))
html = template.read_text(encoding="utf-8")
for marker, value in {
    "/* TAILWIND */": css,
    "__WASM__": base64.b64encode(binary).decode(),
    "__NEWS__": json.dumps(news).replace("<", r"\u003c"),
}.items():
    if html.count(marker) != 1 or not value.strip():
        raise ValueError(f"Invalid build input for {marker}")
    html = html.replace(marker, value)

for output in (Path("index.html"), Path("dist/index.html")):
    output.parent.mkdir(exist_ok=True)
    output.write_text(html, encoding="utf-8")
