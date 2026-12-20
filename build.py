"""Compile the Rust engine and inline all assets into dist/index.html."""
from pathlib import Path
import base64,json,subprocess,os
os.chdir(Path(__file__).parent)
subprocess.run(['cargo','build','--release','--locked','--target','wasm32-unknown-unknown'],check=True)
out=Path('dist');out.mkdir(exist_ok=True)
css=subprocess.run([os.environ.get('TAILWIND','tailwindcss'),'--content','./index.html','--minify','-i','-'],input='@tailwind base;@tailwind components;@tailwind utilities;',text=True,capture_output=True,check=True).stdout
enc=lambda file:base64.b64encode(Path(file).read_bytes()).decode()
html=Path('index.html').read_text().replace('/* TAILWIND */',css).replace('__WASM__',enc('target/wasm32-unknown-unknown/release/polylens.wasm')).replace('__DEMO__',enc('snapshot.gz')).replace('__NEWS__',json.dumps(json.load(open('news.json'))).replace('<',r'\u003c'))
(out/'index.html').write_text(html)
