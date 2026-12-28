"""Compare CSS cancellation with effect active time without modifying motion_edges."""
import argparse
import json
from boundary import OUT, VUE, sync_playwright


def probe(browser, vue):
    page = browser.new_page()
    page.set_content("""<style>@keyframes move {from{opacity:0}to{opacity:1}}
        .run, .run::after {content:"";animation:move 1s linear var(--delay) paused}
        </style><main><div></div></main>""")
    if vue:
        page.add_script_tag(path=str(VUE))
    rows = page.evaluate("""async vue => {
        const results = [], events = []
        const record = e => events.push({pseudo:e.pseudoElement, ms:Math.round(e.elapsedTime*1000)})
        const div = document.querySelector('div')
        if (vue) {
            div.setAttribute('v-on:animationcancel.self','record')
            Vue.createApp({methods:{record}}).mount('main')
        } else div.addEventListener('animationcancel', record)
        const el = document.querySelector('div')
        const tick = () => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        for (const delay of [0, 200, -100]) {
            el.style.setProperty('--delay', delay+'ms')
            el.className='run'
            const animations=el.getAnimations({subtree:true})
            if (animations.length !== 2) throw Error('Expected element and pseudo animation')
            await Promise.all(animations.map(a => a.ready))
            for (const animation of animations) animation.currentTime=250
            await tick()
            const effects = animations.map(a => ({
                pseudo:a.effect.pseudoElement || '', clock:a.currentTime,
                active:Math.round(a.effect.getComputedTiming().progress*1000)
            }))
            el.className=''
            await tick()
            results.push({delay,effects,events:events.splice(0)})
        }
        return results
    }""", vue)
    page.close()
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--browser", required=True)
    args = parser.parse_args()
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        version = browser.version
        results = {kind:probe(browser, kind == "vue") for kind in ("html", "vue")}
        browser.close()
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"cancel-delay-{version}.json"
    path.write_text(json.dumps(results, indent=2), encoding="utf-8")
    assert results["html"] == results["vue"]
    differences = []
    for row in results["html"]:
        assert sorted(e["pseudo"] for e in row["events"]) == ["", "::after"]
        assert sorted(e["pseudo"] for e in row["effects"]) == ["", "::after"]
        reported = {e["pseudo"]: e["ms"] for e in row["events"]}
        for effect in row["effects"]:
            assert effect["clock"] == 250
            assert effect["active"] == 250 - row["delay"]
            actual = reported[effect["pseudo"]]
            if actual != effect["active"]:
                differences.append((row["delay"],effect["pseudo"],effect["active"],actual))
    print(version,path)
    assert not differences, differences


if __name__ == "__main__":
    main()
