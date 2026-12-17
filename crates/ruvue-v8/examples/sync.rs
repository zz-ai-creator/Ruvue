//! Engine-only scalar synchronization experiment. No Slint or rendering.
use ruvue_runtime::{Scalar, ScriptEngine, Value};
use std::time::Instant;

const INIT: &str = r#"
const dirty = new Set();
const state = Array.from({length:N},(_,i)=>{
 if(!delta)return {value:0};
 let x=0;
 return {get value(){return x},set value(v){if(v!==x){x=v;dirty.add(i)}}}
});
function sync(...args){
 if(delta){state[0].value=args[0];dirty.clear()}
 else for(let i=0;i<N;i++) state[i].value=args[i];
}
function update(){
 for(let i=0;i<W;i++) state[i].value++;
}
function read(i){return state[i].value}
function changed(){const ids=Array.from(dirty);dirty.clear();globalThis.ids=ids;return ids.length}
function key(i){return ids[i]}
"#;
fn measure(mut e: Box<dyn ScriptEngine>, n: usize, w: usize, delta: bool) -> u128 {
    let script = format!("const N={n}, W={w}, delta={delta};{INIT}");
    e.eval(&script).unwrap();
    let mut host = vec![Value::Number(0.); n];
    let mut samples = vec![];
    for pass in 0..12 {
        let t = Instant::now();
        for i in 0..128 {
            host[0] = Value::Number((pass * 128 + i) as f64);
            e.call("sync", if delta { &host[..1] } else { &host })
                .unwrap();
            e.call("update", &[]).unwrap();
            e.jobs().unwrap();
            if delta {
                let count = i32::decode(e.call("changed", &[]).unwrap()).unwrap();
                for k in 0..count {
                    let id = e.call("key", &[k.encode()]).unwrap();
                    let j = i32::decode(id.clone()).unwrap() as usize;
                    host[j] = e.call("read", &[id]).unwrap();
                }
            } else {
                for (i, v) in host.iter_mut().enumerate() {
                    *v = e.call("read", &[Value::Number(i as f64)]).unwrap()
                }
            }
        }
        if pass >= 3 {
            samples.push(t.elapsed().as_nanos());
        }
        for (i, v) in host.iter().enumerate() {
            assert_eq!(
                v,
                &Value::Number(if i < w { ((pass + 1) * 128) as f64 } else { 0. })
            );
        }
    }
    samples.sort_unstable();
    samples[4]
}
fn main() {
    println!("engine,fields,writes,full_us,dirty_us");
    for (n, w) in [(4, 1), (64, 1), (256, 1), (256, 16), (256, 256)] {
        for engine in ["quickjs", "v8"] {
            let mut full = vec![];
            let mut dirty = vec![];
            for round in 0..5 {
                for delta in [round % 2 != 0, round % 2 == 0] {
                    let e: Box<dyn ScriptEngine> = if engine == "v8" {
                        Box::new(ruvue_v8::V8::new().unwrap())
                    } else {
                        Box::new(ruvue_quickjs::QuickJs::new().unwrap())
                    };
                    let time = measure(e, n, w, delta);
                    if delta {
                        dirty.push(time)
                    } else {
                        full.push(time)
                    }
                }
            }
            full.sort_unstable();
            dirty.sort_unstable();
            println!(
                "{engine},{n},{w},{:.3},{:.3}",
                full[2] as f64 / 1000.,
                dirty[2] as f64 / 1000.
            );
        }
    }
}
