//! Script behavior on the native worker. Only scalar snapshots cross the VM boundary.
use super::*;
use crate::ScriptEngine;

type Timer = (u64, u64, bool);
#[derive(serde::Deserialize)]
struct Packet(Vec<(usize, serde_json::Value)>, Vec<Timer>);

#[derive(Default)]
struct Timers {
    owner: Option<(TaskPort, Arc<(String, String)>)>,
    initial: Vec<Timer>,
    routes: BTreeMap<u64, usize>,
}
impl Timers {
    fn sync(&mut self, timers: Vec<Timer>) -> Result<()> {
        let Some((port, key)) = &self.owner else {
            self.initial = timers;
            return Ok(());
        };
        let live = timers.iter().map(|t| t.0).collect::<BTreeSet<_>>();
        self.routes.retain(|local, id| {
            if live.contains(local) {
                return true;
            }
            port.remove(*id);
            false
        });
        for (local, ms, repeat) in timers {
            if let std::collections::btree_map::Entry::Vacant(entry) = self.routes.entry(local) {
                entry.insert(
                    port.register_clock(key, ms, repeat)
                        .map_err(|_| error("Cannot schedule script timer"))?,
                );
            }
        }
        Ok(())
    }
}
impl Drop for Timers {
    fn drop(&mut self) {
        if let Some((port, _)) = &self.owner {
            for id in self.routes.values() {
                port.remove(*id);
            }
        }
    }
}
pub struct ScriptRoot {
    timers: Timers,
    engine: Box<dyn ScriptEngine>,
    types: &'static [Type],
    values: Vec<Scalar>,
    calls: usize,
    packets: usize,
    bytes: usize,
}

impl ScriptRoot {
    pub fn mount(
        engine: Box<dyn ScriptEngine>,
        script: &str,
        types: &'static [Type],
    ) -> Result<Box<dyn Component>> {
        let mut root = Self {
            timers: Timers::default(),
            engine,
            types,
            values: vec![],
            calls: 0,
            packets: 0,
            bytes: 0,
        };
        let initial = root.engine.eval(script)?;
        root.accept(initial, true)?;
        Ok(Box::new(root))
    }
    fn accept(&mut self, value: Value, initial: bool) -> Result<()> {
        let Value::String(packet) = value else {
            return Err(error("Missing script state packet"));
        };
        let Packet(values, timers) =
            serde_json::from_str(&packet).map_err(|_| error("Invalid script state packet"))?;
        if (initial && values.len() != self.types.len())
            || values.windows(2).any(|w| w[0].0 >= w[1].0)
        {
            return Err(error("Script state arity mismatch"));
        }
        let next = values
            .into_iter()
            .map(|(index, v)| {
                let ty = self
                    .types
                    .get(index)
                    .ok_or_else(|| error("Invalid script field index"))?;
                let value = match ty {
                    Type::Bool => v.as_bool().map(Scalar::Bool),
                    Type::String => v.as_str().map(|s| Scalar::String(s.into())),
                    Type::Int => v.as_i64().and_then(|i| i.try_into().ok()).map(Scalar::Int),
                    Type::F64 => v.as_f64().map(Scalar::F64),
                    _ => None,
                }
                .ok_or_else(|| error("Script state type mismatch"))?;
                Ok((index, value))
            })
            .collect::<Result<Vec<_>>>()?;
        self.timers.sync(timers)?;
        for (index, value) in next {
            if initial {
                self.values.push(value);
            } else {
                self.values[index] = value;
            }
        }
        self.calls += 1;
        self.bytes += packet.len();
        self.packets += 1;
        Ok(())
    }
    fn dispatch(&mut self, args: &[Value]) -> Result<()> {
        let result = self.engine.call("__rvDispatch", args)?;
        let packet = if matches!(result, Value::Null) {
            // A pending promise may have resumed from this timer or action.
            // Keep the synchronous path at one boundary call.
            self.calls += 1;
            self.engine.jobs()?;
            self.engine.call("__rvSnapshot", &[])?
        } else {
            result
        };
        self.accept(packet, false)
    }
}
impl Component for ScriptRoot {
    fn bind_tasks(&mut self, port: &TaskPort, key: &(String, String)) -> Result<()> {
        self.timers.owner = Some((port.clone(), Arc::new(key.clone())));
        let timers = std::mem::take(&mut self.timers.initial);
        self.timers.sync(timers)
    }
    fn detach_tasks(&mut self) {
        self.timers = Timers::default();
    }
    fn handle_task(&mut self, id: usize, clock: bool) -> Result<bool> {
        if clock
            && let Some((&local, _)) = self.timers.routes.iter().find(|(_, route)| **route == id)
        {
            self.dispatch(&[Value::Null, Value::Number(local as f64)])?;
            return Ok(true);
        }
        Ok(false)
    }
    fn take_script_stats(&mut self) -> (usize, usize, usize) {
        (
            std::mem::take(&mut self.calls),
            std::mem::take(&mut self.bytes),
            std::mem::take(&mut self.packets),
        )
    }
    fn read(&self, index: usize) -> Result<Scalar> {
        self.values.get(index).cloned().ok_or(Error::Closed)
    }
    fn update(&mut self, props: &[Scalar]) -> Result<()> {
        if props.is_empty() {
            Ok(())
        } else {
            Err(Error::Closed)
        }
    }
    fn write(&mut self, index: usize, value: Scalar) -> Result<()> {
        if self.types.get(index) != Some(&value.ty()) {
            return Err(error("Invalid script field write"));
        }
        self.dispatch(&[Value::Number(index as f64), output(value)?])
    }
    fn write_row(&mut self, _: usize, _: &[(usize, usize)], _: Scalar) -> Result<()> {
        Err(Error::Unsupported("Script row write"))
    }
    fn call(&mut self, name: &str, args: &[Scalar]) -> Result<Emissions> {
        let mut values = vec![Value::String(name.into())];
        for arg in args {
            values.push(output(arg.clone())?);
        }
        self.dispatch(&values)?;
        Ok(vec![])
    }
}
