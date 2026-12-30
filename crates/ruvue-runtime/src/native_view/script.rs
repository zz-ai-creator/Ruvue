//! Script behavior on the native worker. Only scalar snapshots cross the VM boundary.
use super::*;
use crate::ScriptEngine;

// Guarded slots and short-circuit arms must not advance computed(previous)
// until the evaluator actually requests them. Keep unconditional UI reads in
// the ordinary single-packet action path.
#[derive(Default)]
pub(super) struct Projections(std::cell::OnceCell<BTreeMap<usize, BTreeSet<usize>>>);
impl Projections {
    pub(super) fn bind(
        &self,
        component: &mut dyn Component,
        plan: &Plan,
        site: usize,
    ) -> Result<bool> {
        if component.script_id().is_none() {
            return Ok(false);
        }
        let sites = self.0.get_or_init(|| eager_fields(plan));
        let fields = sites.get(&site);
        let eager = match fields {
            Some(fields) => {
                serde_json::to_string(fields).map_err(|_| error("Invalid script projection"))?
            }
            None => "[]".into(),
        };
        component.bind_projection(eager)
    }
}
fn eager_fields(plan: &Plan) -> BTreeMap<usize, BTreeSet<usize>> {
    fn collect(expr: &Expr, fields: &mut BTreeSet<usize>) {
        use crate::view::Op;
        match expr {
            Expr::Read(i) | Expr::Select { field: i, .. } => {
                fields.insert(*i);
            }
            Expr::Text(parts) => parts.iter().for_each(|part| collect(part, fields)),
            Expr::Not(x)
            | Expr::Length(x)
            | Expr::HasClass(x, _)
            | Expr::Choose(x, _, _)
            | Expr::Binary(Op::And | Op::Or, x, _) => collect(x, fields),
            Expr::Binary(_, a, b) | Expr::Index(a, b, ..) => {
                collect(a, fields);
                collect(b, fields);
            }
            Expr::Disclosure(..) | Expr::Local(..) | Expr::Const(_) => {}
        }
    }
    let mut sites = BTreeMap::new();
    for slot in &plan.slots {
        if slot.guard.is_none() && slot.mount.is_none() && slot.each.is_none() {
            collect(&slot.expr, sites.entry(slot.site).or_default());
        }
    }
    sites
}

type Timer = (u64, u64, bool);
type ScriptPlan = (Vec<Timer>, u8);
#[derive(serde::Deserialize)]
struct Packet(
    Vec<(usize, serde_json::Value)>,
    ScriptPlan,
    Vec<(usize, Vec<serde_json::Value>)>,
    #[serde(default)] Vec<u64>,
    #[serde(default)] bool,
);
/// None is a names-only JS declaration. Some(&[]) is a typed zero-argument event.
pub type ScriptEvents = &'static [(&'static str, Option<&'static [Type]>)];

fn prop(v: Scalar) -> Result<Value> {
    match v {
        Scalar::Absent(_) => Ok(Value::Undefined),
        other => output(other),
    }
}
fn scalar(v: serde_json::Value, ty: &Type) -> Result<Scalar> {
    match ty {
        Type::Bool => v.as_bool().map(Scalar::Bool),
        Type::String => v.as_str().map(|s| Scalar::String(s.into())),
        Type::Int => v.as_i64().and_then(|i| i.try_into().ok()).map(Scalar::Int),
        Type::F64 => v.as_f64().map(Scalar::F64),
        Type::F32 => v
            .as_f64()
            .map(|n| n as f32)
            .filter(|n| n.is_finite())
            .map(Scalar::F32),
        _ => None,
    }
    .ok_or_else(|| error("Script scalar type mismatch"))
}

#[derive(Default)]
struct Timers {
    owner: Option<(TaskPort, Arc<(String, String)>)>,
    initial: ScriptPlan,
    web: Option<(usize, u8)>,
    routes: BTreeMap<usize, Vec<u64>>,
}
impl Timers {
    fn sync(&mut self, (timers, sources): ScriptPlan) -> Result<()> {
        let Some((port, key)) = &self.owner else {
            self.initial = (timers, sources);
            return Ok(());
        };
        match self.web {
            Some((id, _)) if sources == 0 => {
                port.remove(id);
                self.web = None;
            }
            Some((id, old)) if sources != old => {
                port.update_web(id, sources);
                self.web = Some((id, sources));
            }
            None if sources != 0 => {
                let id = port
                    .register_web(key, sources)
                    .map_err(|_| error("Cannot subscribe to Web results"))?;
                self.web = Some((id, sources));
            }
            _ => {}
        }
        // Only clocks installed by the same snapshot share an origin.
        let mut fresh: BTreeSet<_> = timers.iter().map(|t| t.0).collect();
        self.routes.retain(|id, locals| {
            locals.retain(|local| fresh.remove(local));
            if locals.is_empty() {
                port.remove(*id);
                false
            } else {
                true
            }
        });
        // A timeout and interval created at the same deadline must interleave
        // in registration order. JS drops one-shots before the next snapshot.
        let repeating: BTreeSet<_> = timers
            .iter()
            .filter_map(|&(id, ms, repeat)| (repeat && fresh.contains(&id)).then_some(ms))
            .collect();
        let mut groups = BTreeMap::new();
        for (local, ms, _) in timers {
            if !fresh.contains(&local) {
                continue;
            }
            let route = match groups.entry(ms) {
                std::collections::btree_map::Entry::Occupied(e) => *e.get(),
                std::collections::btree_map::Entry::Vacant(e) => *e.insert(
                    port.register_clock(key, ms, repeating.contains(&ms))
                        .map_err(|_| error("Cannot schedule script timer"))?,
                ),
            };
            self.routes.entry(route).or_default().push(local);
        }
        Ok(())
    }
}
impl Drop for Timers {
    fn drop(&mut self) {
        if let Some((port, _)) = &self.owner {
            if let Some((id, _)) = self.web {
                port.remove(id);
            }
            for id in self.routes.keys() {
                port.remove(*id);
            }
        }
    }
}
type EngineFactory = fn() -> Result<Box<dyn ScriptEngine>>;
pub struct ScriptSession {
    pub(super) release_failure: Cell<Option<Error>>,
    trial: Rc<Cell<bool>>,
    installed: std::cell::RefCell<std::collections::BTreeMap<usize, String>>,
    worker: Option<crate::InstanceId>,
    engine: std::cell::RefCell<Box<dyn ScriptEngine>>,
    _vm: crate::teardown::Vm,
    serial: Cell<u64>,
    mounting: Cell<Option<u64>>,
    pub(super) owners: std::cell::RefCell<std::collections::BTreeMap<u64, (usize, Key)>>,
    pub(super) dirty: std::cell::RefCell<BTreeSet<u64>>,
    profile: Profiler,
}
impl ScriptSession {
    pub(super) fn live_ids(&self) -> Result<Vec<u64>> {
        let Value::String(ids) = self.call("__rvLiveInstances", &[])? else {
            return Err(error("Missing script instance audit"));
        };
        serde_json::from_str(&ids).map_err(|_| error("Invalid script instance audit"))
    }
    fn cancelled(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(crate::InstanceId::is_closed)
    }
    pub(super) fn revision_budget(&self, active: bool) -> Result<()> {
        let result = self
            .engine
            .try_borrow_mut()
            .map_err(|_| Error::Busy)?
            .revision_budget(active);
        self.trial.set(active && result.is_ok());
        if !active && let Some(id) = self.mounting.take() {
            // The failed mount never acquired a ScriptRoot. Its cleanup must
            // still be checked before acknowledging a successful rollback.
            self.release(id);
        }
        result
    }
    fn release(&self, id: u64) {
        if let Err(error) = self.call("__rvReleaseInstance", &[Value::Number(id as f64)]) {
            self.release_failure.set(Some(error));
        }
    }
    pub(super) fn set_action_start(&self, start: Option<std::time::Instant>) -> Result<()> {
        self.engine
            .try_borrow_mut()
            .map_err(|_| Error::Busy)?
            .set_action_start(start);
        Ok(())
    }
    fn jobs(&self) -> Result<()> {
        let mut engine = self.engine.try_borrow_mut().map_err(|_| Error::Busy)?;
        self.profile.timed(
            || engine.jobs(),
            |p, ns| {
                p.vm_job_checkpoints += 1;
                p.vm_jobs_ns += ns;
            },
        )?;
        Ok(())
    }
    pub(super) fn deliver(&self, name: &str, args: &[Value]) -> Result<()> {
        self.call(name, args)?;
        self.jobs()?;
        let Value::String(packet) = self.call("__rvBridgeDirty", &[])? else {
            return Err(error("Missing native delivery recipients"));
        };
        let ids: Vec<u64> = serde_json::from_str(&packet)
            .map_err(|_| error("Invalid native delivery recipients"))?;
        self.dirty.borrow_mut().extend(ids);
        self.profile.record(|p| {
            p.vm_response_bytes += packet.len();
            p.vm_packets += 1;
        });
        Ok(())
    }
    fn call(&self, name: &str, args: &[Value]) -> Result<Value> {
        if self.cancelled() {
            return Err(Error::Closed);
        }
        self.profile.record(|stats| {
            stats.vm_calls += 1;
            stats.vm_argument_bytes += args
                .iter()
                .map(|arg| match arg {
                    Value::Undefined | Value::Null => 0,
                    Value::Bool(_) => 1,
                    Value::Number(_) => 8,
                    Value::String(s) => s.len(),
                })
                .sum::<usize>();
        });
        let mut engine = self.engine.try_borrow_mut().map_err(|_| Error::Busy)?;
        self.profile
            .timed(|| engine.call(name, args), |p, ns| p.vm_elapsed_ns += ns)
    }
}

pub struct ScriptRoot {
    host: crate::app::Host,
    timers: Timers,
    engine: EngineFactory,
    script: std::sync::Arc<str>,
    module: usize,
    id: u64,
    session: Option<Rc<ScriptSession>>,
    props: Vec<Scalar>,
    events: Vec<(String, Option<Vec<Type>>)>,
    listener_payloads: Option<BTreeMap<String, Vec<Type>>>,
    pending: Emissions,
    suspended: bool,
    types: Vec<Type>,
    exposed: Vec<usize>,
    values: Vec<Option<Scalar>>,
    trial: bool,
    replacement: Option<String>,
    eager: String,
}

impl Drop for ScriptRoot {
    fn drop(&mut self) {
        if let Some(session) = &self.session {
            session.owners.borrow_mut().remove(&self.id);
            session.release(self.id);
        }
    }
}
impl ScriptRoot {
    pub fn create(
        engine: EngineFactory,
        script: impl Into<std::sync::Arc<str>>,
        module: usize,
        types: &'static [Type],
        props: &[Scalar],
        events: ScriptEvents,
    ) -> Result<Box<dyn Component>> {
        Self::create_with_exposed(engine, script, module, types, props, events, &[])
    }
    pub fn create_with_exposed(
        engine: EngineFactory,
        script: impl Into<std::sync::Arc<str>>,
        module: usize,
        types: &'static [Type],
        props: &[Scalar],
        events: ScriptEvents,
        exposed: &'static [usize],
    ) -> Result<Box<dyn Component>> {
        Ok(Box::new(Self {
            host: Default::default(),
            timers: Timers::default(),
            engine,
            script: script.into(),
            module,
            id: 0,
            session: None,
            props: props.to_vec(),
            events: events
                .iter()
                .map(|&(name, tys)| (name.into(), tys.map(<[Type]>::to_vec)))
                .collect(),
            listener_payloads: None,
            pending: vec![],
            suspended: false,
            types: types.to_vec(),
            exposed: exposed.to_vec(),
            values: vec![],
            trial: false,
            replacement: None,
            eager: "[]".into(),
        }))
    }
    fn accept(&mut self, value: Value, initial: bool) -> Result<()> {
        let Value::String(packet) = value else {
            return Err(error("Missing script state packet"));
        };
        let Packet(values, timers, emissions, dirty, suspended) =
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
                // An empty array is reserved for an unprojected scalar.
                let value = if v.as_array().is_some_and(Vec::is_empty) {
                    None
                } else {
                    Some(scalar(v, ty)?)
                };
                Ok((index, value))
            })
            .collect::<Result<Vec<_>>>()?;
        if initial && !emissions.is_empty() {
            return Err(error("Cannot emit during mixed setup"));
        }
        let events = emissions
            .into_iter()
            .map(|(id, args)| {
                let (name, types) = self
                    .events
                    .get(id)
                    .ok_or_else(|| error("Unknown script event"))?;
                let Some(types) = types.as_deref().or_else(|| {
                    self.listener_payloads
                        .as_ref()?
                        .get(name)
                        .map(Vec::as_slice)
                }) else {
                    // A names-only event with no consuming listener needs no
                    // conversion. Still route it for ordering and event limits.
                    return Ok((name.clone(), Vec::new()));
                };
                if types.len() != args.len() {
                    return Err(error("Script event arity mismatch"));
                }
                let values = args
                    .into_iter()
                    .zip(types)
                    .map(|(v, ty)| scalar(v, ty))
                    .collect::<Result<Vec<_>>>()?;
                Ok((name.clone(), values))
            })
            .collect::<Result<Emissions>>()?;
        self.timers.sync(timers)?;
        self.suspended = suspended;
        self.pending.extend(events);
        for (index, value) in next {
            if initial {
                self.values.push(value);
            } else {
                self.values[index] = value;
            }
        }
        let session = self.session.as_ref().ok_or(Error::Closed)?;
        session.dirty.borrow_mut().extend(dirty);
        session.profile.record(|p| {
            p.vm_response_bytes += packet.len();
            p.vm_packets += 1;
        });
        Ok(())
    }
    fn dispatch(&mut self, args: &[Value]) -> Result<()> {
        let session = self.session.as_ref().ok_or(Error::Closed)?;
        let mut input = vec![Value::Number(self.id as f64)];
        input.extend_from_slice(args);
        let result = session.call("__rvDispatch", &input)?;
        let packet = if matches!(result, Value::Null) {
            // A pending promise may have resumed from this timer or action.
            // Keep the synchronous path at one boundary call.
            session.jobs()?;
            session.call("__rvSnapshot", &input[..1])?
        } else {
            result
        };
        self.accept(packet, false)
    }
}
impl Component for ScriptRoot {
    fn set_reference_from(
        &mut self,
        name: &str,
        snapshot: Option<(usize, &[Scalar])>,
    ) -> Result<()> {
        let mut args = vec![
            Value::Bool(true),
            Value::String(name.to_owned()),
            snapshot.map_or(Value::Null, |(module, _)| Value::Number(module as f64)),
        ];
        for value in snapshot.map_or(&[][..], |(_, values)| values) {
            args.push(prop(value.clone())?);
        }
        self.dispatch(&args)
    }
    fn take_events(&mut self) -> Emissions {
        std::mem::take(&mut self.pending)
    }
    fn bind_tasks(&mut self, port: &TaskPort, key: &(String, String)) -> Result<()> {
        self.timers.owner = Some((port.clone(), Arc::new(key.clone())));
        let timers = std::mem::take(&mut self.timers.initial);
        self.timers.sync(timers)
    }
    fn detach_tasks(&mut self) {
        self.timers = Timers::default();
    }
    fn handle_web_ready(&mut self, id: usize, sources: u8) -> Result<bool> {
        if self.timers.web.is_none_or(|(route, _)| id != route) {
            return Ok(false);
        }
        self.dispatch(&[Value::Null, Value::Null, Value::Number(sources.into())])?;
        Ok(true)
    }
    fn handle_task(&mut self, id: usize, clock: bool) -> Result<bool> {
        if clock && let Some(locals) = self.timers.routes.get(&id) {
            // Drain jobs between timers, publish one snapshot per delivery.
            let session = self.session.as_ref().ok_or(Error::Closed)?;
            let instance = Value::Number(self.id as f64);
            for &timer in locals {
                session.call(
                    "__rvClockTick",
                    &[instance.clone(), Value::Number(timer as f64)],
                )?;
                session.jobs()?;
            }
            let packet = session.call("__rvSnapshot", &[instance])?;
            self.accept(packet, false)?;
            return Ok(true);
        }
        Ok(false)
    }
    fn event_suspended(&self) -> bool {
        self.suspended
    }
    fn resume_event(&mut self) -> Result<Emissions> {
        let session = self.session.as_ref().ok_or(Error::Closed)?;
        let packet = session.call("__rvResume", &[Value::Number(self.id as f64)])?;
        self.accept(packet, false)?;
        Ok(self.take_events())
    }
    fn refresh_script(&mut self) -> Result<()> {
        let session = self.session.as_ref().ok_or(Error::Closed)?;
        let packet = session.call("__rvSnapshot", &[Value::Number(self.id as f64)])?;
        self.accept(packet, false)
    }
    fn script_id(&self) -> Option<u64> {
        Some(self.id)
    }
    fn has_hooks(&self) -> bool {
        true
    }
    fn unmounted(&mut self) -> Result<()> {
        if let Some(session) = self.session.take() {
            session.owners.borrow_mut().remove(&self.id);
            if session.cancelled() {
                return Ok(());
            }
            if let Value::String(packet) =
                session.call("__rvUnmount", &[Value::Number(self.id as f64)])?
            {
                let ids: Vec<u64> = serde_json::from_str(&packet)
                    .map_err(|_| error("Invalid unmount notifications"))?;
                session.dirty.borrow_mut().extend(ids);
            }
        }
        Ok(())
    }
    fn bind_projection(&mut self, eager: String) -> Result<bool> {
        if self.eager == eager {
            return Ok(false);
        }
        if let Some(session) = &self.session {
            session.call(
                "__rvProjection",
                &[Value::Number(self.id as f64), Value::String(eager.clone())],
            )?;
        }
        self.eager = eager;
        Ok(true)
    }
    fn bind_listeners(&mut self, payloads: &BTreeMap<String, Vec<Type>>) -> Result<()> {
        for name in payloads.keys() {
            if !self
                .events
                .iter()
                .any(|(event, types)| name == event && types.is_none())
            {
                return Err(error("Invalid script listener override"));
            }
        }
        self.listener_payloads = Some(payloads.clone());
        Ok(())
    }
    fn bind_host(&mut self, host: &crate::app::Host) {
        self.host = host.clone();
    }
    fn bind_factory(&mut self, factory: &crate::view::ScriptFactory, trial: bool) {
        self.trial = trial;
        self.types.clone_from(&factory.types);
        self.exposed.clone_from(&factory.exposed);
        self.events.clone_from(&factory.events);
        self.replacement = Some(factory.source.clone());
    }
    fn bind_script(
        &mut self,
        slot: &mut Option<Rc<ScriptSession>>,
        factory: &mut Option<BoundEngine>,
        profile: &Profiler,
        parent: Option<u64>,
        context: &[String],
        cancel: Option<&crate::ScriptCancellation>,
    ) -> Result<()> {
        if slot.is_none() {
            if std::env::var("RUVUE_VM_AUDIT").as_deref() == Ok("1") {
                eprintln!("ruvue-vm create");
            }
            let mut engine = match factory.take() {
                Some(create) => create(profile.clone())?,
                None => (self.engine)()?,
            };
            if let Some(cancel) = cancel {
                cancel.attach(engine.as_ref())?;
            }
            let trial = Rc::new(Cell::new(self.trial));
            self.host.install_guarded(engine.as_mut(), trial.clone())?;
            crate::session::install_listener_controls(engine.as_mut())?;
            engine.eval(&self.script)?;
            if self.trial {
                engine.revision_budget(true)?;
            }
            *slot = Some(Rc::new(ScriptSession {
                release_failure: Cell::default(),
                trial,
                worker: cancel.map(crate::ScriptCancellation::instance),
                installed: Default::default(),
                engine: std::cell::RefCell::new(engine),
                _vm: crate::teardown::Vm::new(),
                serial: Cell::new(0),
                mounting: Cell::new(None),
                owners: Default::default(),
                dirty: Default::default(),
                profile: profile.clone(),
            }));
        }
        let session = slot.as_ref().ok_or(Error::Closed)?;
        // Existing instances own their closures. Always reconcile the factory
        // before mounting, including lazy mounts following a rejected revision.
        if let Some(source) = self.replacement.take()
            && session.installed.borrow().get(&self.module) != Some(&source)
        {
            session.engine.borrow_mut().eval(&format!(
                "__rvInstall({}, (__rvtrack,__rvReferences,__rvprojectFields,__rvchanged)=>({source}));", self.module
            ))?;
            session.installed.borrow_mut().insert(self.module, source);
        }
        self.id = session.serial.get() + 1;
        if self.id >= 1 << 53 {
            return Err(Error::Busy);
        }
        session.serial.set(self.id);
        let mut args = vec![
            Value::Number(self.id as f64),
            Value::Number(self.module as f64),
            parent.map_or(Value::Null, |id| Value::Number(id as f64)),
            Value::Number(context.len() as f64),
            Value::String(self.eager.clone()),
        ];
        args.extend(context.iter().cloned().map(Value::String));
        for p in self.props.drain(..) {
            args.push(prop(p)?);
        }
        if self.trial {
            session.mounting.set(Some(self.id));
        }
        let initial = session.call("__rvMount", &args)?;
        session.mounting.set(None);
        self.session = Some(session.clone());
        self.accept(initial, true)
    }
    fn expose(&self) -> Result<Vec<Scalar>> {
        self.exposed.iter().map(|&field| self.read(field)).collect()
    }
    fn read(&self, index: usize) -> Result<Scalar> {
        if let Some(value) = self.values.get(index).ok_or(Error::Closed)? {
            return Ok(value.clone());
        }
        let session = self.session.as_ref().ok_or(Error::Closed)?;
        let Value::String(packet) = session.call(
            "__rvRead",
            &[Value::Number(self.id as f64), Value::Number(index as f64)],
        )?
        else {
            return Err(error("Missing deferred script field"));
        };
        session.profile.record(|p| {
            p.vm_response_bytes += packet.len();
            p.vm_packets += 1;
        });
        scalar(
            serde_json::from_str(&packet).map_err(|_| error("Invalid deferred script value"))?,
            &self.types[index],
        )
    }
    fn update(&mut self, props: &[Scalar]) -> Result<()> {
        let mut args = vec![Value::Bool(false)];
        for p in props {
            args.push(prop(p.clone())?);
        }
        self.dispatch(&args)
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
            values.push(
                if matches!(arg, Scalar::Absent(_)) && name.starts_with("__rvDynamicListener") {
                    Value::Null
                } else {
                    output(arg.clone())?
                },
            );
        }
        self.dispatch(&values)?;
        Ok(self.take_events())
    }
}

#[test]
fn failed_budget_and_unowned_trial_release_cannot_leak_across_revisions() {
    struct Broken;
    impl ScriptEngine for Broken {
        fn revision_budget(&mut self, active: bool) -> Result<()> {
            if active { Err(Error::Busy) } else { Ok(()) }
        }
        fn call(&mut self, name: &str, args: &[Value]) -> Result<Value> {
            assert_eq!(name, "__rvReleaseInstance");
            assert_eq!(args, [Value::Number(17.)]);
            Err(Error::Script("release failed".into()))
        }
        fn eval(&mut self, _: &str) -> Result<Value> {
            unreachable!()
        }
        fn get(&mut self, _: &str) -> Result<Value> {
            unreachable!()
        }
        fn set(&mut self, _: &str, _: Value) -> Result<()> {
            unreachable!()
        }
        fn register_canvas(&mut self, _: crate::app::CanvasPort) -> Result<()> {
            unreachable!()
        }
        fn register(&mut self, _: &str, _: crate::HostFunction) -> Result<()> {
            unreachable!()
        }
    }
    let session = ScriptSession {
        trial: Default::default(),
        worker: None,
        engine: std::cell::RefCell::new(Box::new(Broken)),
        _vm: crate::teardown::Vm::new(),
        serial: Cell::new(17),
        mounting: Cell::new(None),
        release_failure: Default::default(),
        installed: Default::default(),
        owners: Default::default(),
        dirty: Default::default(),
        profile: Default::default(),
    };
    assert_eq!(session.revision_budget(true), Err(Error::Busy));
    assert!(!session.trial.get());
    session.mounting.set(Some(17));
    session.revision_budget(false).unwrap();
    assert_eq!(
        session.release_failure.take(),
        Some(Error::Script("release failed".into()))
    );
    assert_eq!(session.mounting.get(), None);
}
