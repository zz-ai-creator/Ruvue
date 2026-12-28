"""Measure CSS cancellation clocks independently of the motion conformance gate."""
import argparse
import json

from boundary import OUT, sync_playwright

CASES = [(0, 50), (100, 50), (200, 50), (200, 70), (-20, 50)]


def observe(page, pseudo, delay, active):
    return page.evaluate("""async ([pseudo, delay, active]) => {
        const style = document.createElement('style');
        const el = document.createElement('div');
        const frames = () => new Promise(resolve =>
            requestAnimationFrame(() => requestAnimationFrame(resolve)));
        style.textContent = '@keyframes fade{from{opacity:0}to{opacity:1}}' +
            '.sample' + pseudo + '{content:"";animation:fade 100ms linear ' +
            delay + 'ms paused}';
        const trace = [];
        for (const type of ['animationstart', 'animationcancel', 'animationend']) {
            el.addEventListener(type, e => trace.push({
                type, pseudo: e.pseudoElement, ms: e.elapsedTime * 1000
            }));
        }
        document.head.append(style);
        document.body.append(el);
        try {
            el.className = 'sample';
            const [animation] = el.getAnimations({subtree:true});
            await animation.ready;
            animation.currentTime = delay + active;
            await frames();
            const clock = animation.currentTime;
            const {progress} = animation.effect.getComputedTiming();
            el.className = '';
            await frames();
            return {pseudo, delay, active, clock, progress, trace};
        } finally {
            el.remove();
            style.remove();
        }
    }""", [pseudo, delay, active])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--browser', required=True)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=args.browser)
        page = browser.new_page(offline=True)
        data = [observe(page, pseudo, delay, active)
                for pseudo in ('', '::after') for delay, active in CASES]
        path = OUT / f'cancel-clocks-{browser.version}.json'
        path.write_text(json.dumps(data, indent=2), encoding='utf8')
        browser.close()
    for row in data:
        assert abs(row['progress'] * 100 - row['active']) < 0.01, row
        assert [e['type'] for e in row['trace']] == ['animationstart', 'animationcancel'], row
        assert all(e['pseudo'] == row['pseudo'] for e in row['trace']), row
        print(row['pseudo'] or 'element', row['delay'], row['active'],
              row['clock'], row['trace'][-1]['ms'])


if __name__ == '__main__':
    main()
