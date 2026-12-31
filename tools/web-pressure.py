"""Exercise generated hosts at and above the worker queue capacity."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile


def check(folder, engine, source, steps):
    entry = folder / "Pressure.rv"
    scenario = folder / "steps.json"
    entry.write_text(source, encoding="utf-8")
    scenario.write_text(json.dumps(steps), encoding="utf-8")
    result = subprocess.run(
        [sys.argv[1], "test", entry, "--engine", engine, "--scenario", scenario, "--json"],
        capture_output=True, encoding="utf-8", timeout=300,
    )
    data = json.loads(result.stdout)
    assert result.returncode == 0 and data["ok"], data.get("diagnostics")
    print(engine, steps[-1], flush=True)


with tempfile.TemporaryDirectory() as temp:
    folder = Path(temp)
    # Matrix vectors run directly in ruvue-runtime/tests/web_geometry.rs.
    check(folder, "native", """
<template><window width="320px" height="240px">
  <button @click="start()">Start</button><text>layouts {{ count }}</text>
  <div v-for="row in rows" :key="row" class="box"/>
</window></template>
<script lang="rust">
#[derive(Default)]
struct State { count:i32, rows:Vec<String> }
fn init() -> State { State { count:0, rows:(0..1025).map(|i|i.to_string()).collect() } }
impl State {
    fn start(&mut self,tasks:&mut Tasks<Self>) {
        let nodes = tasks.host().document().query_selector_all(".box").unwrap();
        assert_eq!(nodes.len(),1025);
        let mut observers:Vec<_> = nodes.iter().map(|n|n.observe(app::ObservationKind::Resize).unwrap()).collect();
        tasks.on_web_ready("sizes",&[],move |s|{
            observers.retain(|o|{
                if o.take_record().is_none() {return true}
                assert!(o.take_record().is_none());
                s.count+=1;
                false
            });
        }).unwrap();
    }
}
</script>
<style>.box { height:1px; flex-shrink:0; }</style>
""", [{"click":"Start"},{"advanceMs":40},{"assertVisible":"layouts 1025"}])
    keys = ",".join(f'"k{i}"' for i in range(1024))
    check(folder, "native", """
<template><window width="320px" height="240px">
  <button @click="start()">Start</button>
  <text>frames {{ count }}</text>
</window></template>
<script lang="rust">
#[derive(Default)]
struct State { count:i32 }
impl State {
    fn start(&mut self,tasks:&mut Tasks<Self>) {
        for key in [KEYS] {
            tasks.after_frame(key,|s|s.count+=1).unwrap();
        }
    }
}
</script>
""".replace("KEYS",keys), [{"click":"Start"},{"advanceMs":40},{"assertVisible":"frames 1024"}])

    # Saturate the native scheduler, reject overflow, then reuse all slots.
    (folder/"Child.rv").write_text("""
<template><div><button @click="run()">Start</button><text>ticks {{ hits }}</text></div></template>
<script lang="rust">
#[derive(Default)]
struct State { hits:i32 }
impl State {
    fn run(&mut self,tasks:&mut Tasks<Self>) {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(std::collections::BTreeSet::new()));
        for key in [KEYS] {
            let seen=seen.clone();
            tasks.after(key,10,move |s|{
                assert!(seen.borrow_mut().insert(key));
                s.hits+=1;
            }).unwrap();
        }
        assert!(tasks.after("overflow",10,|_|panic!()).is_err());
        tasks.cancel("k0");
        tasks.after("replacement",10,|s|s.hits+=1).unwrap();
    }
}
</script>""".replace("KEYS",keys),encoding="utf-8")
    check(folder,"native","""
<template><window width="320px" height="240px"><Child/></window></template>
<script lang="rust">
use crate::views::Child;
#[derive(Default)]
struct State {}
</script>""",[{"click":"Start"},{"advanceMs":40},{"assertVisible":"ticks 1024"},
               {"click":"Start"},{"advanceMs":40},{"assertVisible":"ticks 2048"}])
