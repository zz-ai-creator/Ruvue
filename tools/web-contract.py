"""Compare the same P0 contract in a fresh Chromium profile and pure Rust."""
import argparse
from html import unescape
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--browser", default=shutil.which("chromium") or shutil.which("google-chrome")
                    or r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
args = parser.parse_args()
selectors = ["#x", ".hot", "BUTTON.choice", "div > button.hot", ".panel span",
             "span, button, .hot", "div > *", "[id]", "button > .choice", "div.panel > button span.hot"]
page = """<!doctype html><meta charset=utf-8><div id=root class=panel>
<button id=x class="choice hot"><span class=hot></span></button><button id=x class=choice></button>
</div><pre id=result></pre><script>
const root = document.getElementById('root'), child = document.getElementById('x');
const nodes = [root, ...root.querySelectorAll('*')], number = el => nodes.indexOf(el)+1;
const queries = SELECTORS.map(q => [...document.querySelectorAll(q)].filter(n=>nodes.includes(n)).map(number));
const rect = new DOMRect(7.5,4,-3,-2);
let trace = '';
const capture = () => trace += 'C';
root.addEventListener('click',capture,true);
root.addEventListener('click',capture,{capture:true});
child.addEventListener('click',e=>{trace+='T'; e.preventDefault()},{once:true});
root.addEventListener('click',()=>trace+='B');
const dispatch = () => child.dispatchEvent(new Event('click',{bubbles:true,cancelable:true}));
const a=dispatch();
root.removeEventListener('click',capture,true);
const b=dispatch();
performance.mark('first');performance.mark('last');
const m=performance.measure('elapsed','first','last');
document.getElementById('result').textContent = JSON.stringify({queries,first:number(child),
    closest:number(child.closest('.panel')),edges:[rect.left,rect.top,rect.right,rect.bottom],
    timing:[performance.getEntriesByType("mark").length,m.entryType,m.duration>=0],
    media:["(min-width: 1px)","(max-height: 0px)","(min-height: 1px)"].map(q=>matchMedia(q).matches),
    trace,accepted:[a,b]});
</script>""".replace("SELECTORS", json.dumps(selectors))
with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
    path = Path(tmp) / "contract.html"
    path.write_text(page, encoding="utf8")
    browser = subprocess.run([args.browser, "--headless", "--disable-gpu", "--no-first-run",
                              "--user-data-dir=" + str(Path(tmp) / "profile"), "--dump-dom", path.as_uri()],
                             capture_output=True, text=True, encoding="utf8", errors="replace", timeout=60, check=True)
    result = re.search(r'<pre id="result">([^<]+)</pre>', browser.stdout)
    if not result:
        raise RuntimeError(browser.stderr[-1600:])
    expected = json.loads(unescape(result[1]))
actual = json.loads(subprocess.check_output(["cargo", "run", "--quiet", "-p", "ruvue-runtime",
                                             "--example", "web_contract", "--", *selectors], cwd=ROOT))
if expected != actual:
    raise SystemExit(f"Chromium {expected!r}\nRuvue {actual!r}")
print(f"{len(selectors)} selectors, duplicate ID, closest, signed DOMRect, media, user timing, event order and cancellation passed")
