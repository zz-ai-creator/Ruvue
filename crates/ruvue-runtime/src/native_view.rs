//! Native instances live on the worker. Templates address them by site and row key.
use crate::tasks::TaskPort;
use crate::view::{Each, Expr, LOCAL, ListSource, Plan, Scalar, Slot, Target, Type};
use crate::{Behavior, Error, Patch, Result, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::{cell::Cell, rc::Rc};

/// Work before Mirror eliminates equal outputs. All counts are per worker batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeProfile {
    pub instance_visits: usize,
    pub reads: usize,
    pub getters: usize,
    pub cached_reads: usize,
    pub rows: usize,
    pub reused_rows: usize,
    /// Key changes relative to the preceding projection (including intermediate settlements).
    pub inserted_rows: usize,
    pub removed_rows: usize,
    /// Surviving keys whose ordinal changed within the same parent.
    pub moved_rows: usize,
    pub updates: usize,
    pub skipped_lists: usize,
    pub list_deltas: usize,
    pub list_snapshots: usize,
    pub encoded_bytes: usize,
    pub settlements: usize,
    /// Projection within worker execution, including row encoding and retirement.
    pub projection_ns: u64,
    pub component_events: usize,
    pub component_listeners: usize,
    pub vm_calls: usize,
    /// Inclusive elapsed time in engine.call, including nested Rust callbacks.
    pub vm_elapsed_ns: u64,
    pub vm_jobs_ns: u64,
    pub host_callbacks: usize,
    pub host_elapsed_ns: u64,
    /// Logical scalar payload, excluding function names, tags and engine overhead.
    pub vm_argument_bytes: usize,
    /// Jobs drains, not the number of individual promise reactions.
    pub vm_job_checkpoints: usize,
    pub vm_response_bytes: usize,
    pub vm_packets: usize,
}
impl std::ops::AddAssign for NativeProfile {
    fn add_assign(&mut self, rhs: Self) {
        self.instance_visits += rhs.instance_visits;
        self.reads += rhs.reads;
        self.getters += rhs.getters;
        self.cached_reads += rhs.cached_reads;
        self.rows += rhs.rows;
        self.reused_rows += rhs.reused_rows;
        self.inserted_rows += rhs.inserted_rows;
        self.removed_rows += rhs.removed_rows;
        self.moved_rows += rhs.moved_rows;
        self.updates += rhs.updates;
        self.skipped_lists += rhs.skipped_lists;
        self.list_deltas += rhs.list_deltas;
        self.list_snapshots += rhs.list_snapshots;
        self.encoded_bytes += rhs.encoded_bytes;
        self.settlements += rhs.settlements;
        self.projection_ns += rhs.projection_ns;
        self.component_events += rhs.component_events;
        self.component_listeners += rhs.component_listeners;
        self.vm_calls += rhs.vm_calls;
        self.vm_elapsed_ns += rhs.vm_elapsed_ns;
        self.vm_jobs_ns += rhs.vm_jobs_ns;
        self.host_callbacks += rhs.host_callbacks;
        self.host_elapsed_ns += rhs.host_elapsed_ns;
        self.vm_argument_bytes += rhs.vm_argument_bytes;
        self.vm_job_checkpoints += rhs.vm_job_checkpoints;
        self.vm_response_bytes += rhs.vm_response_bytes;
        self.vm_packets += rhs.vm_packets;
    }
}
#[derive(Default, Clone)]
#[doc(hidden)]
pub struct Profiler(Rc<Cell<Option<NativeProfile>>>);
impl Profiler {
    fn timed<T>(&self, run: impl FnOnce() -> T, record: impl FnOnce(&mut NativeProfile, u64)) -> T {
        if self.0.get().is_none() {
            return run();
        }
        let start = std::time::Instant::now();
        let result = run();
        let nanos = start.elapsed().as_nanos() as u64;
        // Read the counters again after nested callbacks have returned.
        self.record(|p| record(p, nanos));
        result
    }
    pub fn register(
        &self,
        engine: &mut dyn crate::ScriptEngine,
        name: &str,
        f: crate::HostFunction,
    ) -> Result<()> {
        let profile = self.clone();
        engine.register(
            name,
            Box::new(move |args| {
                profile.timed(
                    || f(args),
                    |p, ns| {
                        p.host_callbacks += 1;
                        p.host_elapsed_ns += ns;
                    },
                )
            }),
        )
    }
    fn record(&self, update: impl FnOnce(&mut NativeProfile)) {
        if let Some(mut p) = self.0.get() {
            update(&mut p);
            self.0.set(Some(p));
        }
    }
}

mod dependencies;
mod script;
pub use script::{ScriptEvents, ScriptRoot, ScriptSession};
pub mod lists;
use dependencies::{Changes, Dependency, dependencies};
pub type Emissions = Vec<(String, Vec<Scalar>)>;
pub type BoundEngine = Box<dyn FnOnce(Profiler) -> Result<Box<dyn crate::ScriptEngine>>>;
#[doc(hidden)]
pub type ListenerState<'a> = (&'a mut dyn std::any::Any, &'a mut dyn std::any::Any);
pub trait Component {
    #[doc(hidden)]
    fn listener_state(&mut self, _owner: &Arc<(String, String)>) -> Option<ListenerState<'_>> {
        None
    }
    /// Immutable list projection. Check all keys once, then clone only the requested slice.
    fn window_rows(
        &self,
        _field: usize,
        _key: usize,
        _range: std::ops::Range<usize>,
        _validate: bool,
    ) -> Result<Option<(usize, Scalar)>> {
        Ok(None)
    }

    fn event_suspended(&self) -> bool {
        false
    }
    fn resume_event(&mut self) -> Result<Emissions> {
        Err(Error::Unsupported("No suspended action"))
    }
    fn refresh_script(&mut self) -> Result<()> {
        Ok(())
    }
    fn script_id(&self) -> Option<u64> {
        None
    }
    fn bind_projection(&mut self, _eager: String) -> Result<bool> {
        Ok(false)
    }
    fn bind_listeners(&mut self, _payloads: &BTreeMap<String, Vec<Type>>) -> Result<()> {
        Ok(())
    }
    fn bind_host(&mut self, _host: &crate::app::Host) {}
    fn bind_factory(&mut self, _factory: &crate::view::ScriptFactory, _trial: bool) {}
    fn bind_script(
        &mut self,
        _session: &mut Option<Rc<ScriptSession>>,
        _factory: &mut Option<BoundEngine>,
        _profile: &Profiler,
        _parent: Option<u64>,
        _context: &[String],
        _cancel: Option<&crate::ScriptCancellation>,
    ) -> Result<()> {
        Ok(())
    }
    fn expose(&self) -> Result<Vec<Scalar>> {
        Err(Error::Closed)
    }
    fn set_reference_from(
        &mut self,
        name: &str,
        snapshot: Option<(usize, &[Scalar])>,
    ) -> Result<()> {
        self.set_reference(name, snapshot.map(|(_, values)| values))
    }
    fn set_reference(&mut self, _name: &str, _values: Option<&[Scalar]>) -> Result<()> {
        Err(Error::Closed)
    }
    fn has_hooks(&self) -> bool {
        false
    }
    fn mounted(&mut self) -> Result<()> {
        Ok(())
    }
    fn props_changed(&mut self) -> Result<()> {
        Ok(())
    }
    fn unmounted(&mut self) -> Result<()> {
        Ok(())
    }
    fn take_events(&mut self) -> Emissions {
        vec![]
    }
    fn detach_tasks(&mut self) {}
    fn bind_tasks(&mut self, port: &TaskPort, key: &(String, String)) -> Result<()> {
        self.attach_tasks(port, key);
        Ok(())
    }
    fn handle_web_ready(&mut self, id: usize, _sources: u8) -> Result<bool> {
        Ok(self.deliver_task(id, true))
    }
    fn take_task_action(&mut self, _id: usize) -> Option<&'static str> {
        None
    }
    fn handle_task(&mut self, id: usize, clock: bool) -> Result<bool> {
        Ok(self.deliver_task(id, clock))
    }
    fn attach_tasks(&mut self, _port: &TaskPort, _key: &(String, String)) {}
    fn deliver_task(&mut self, _id: usize, _clock: bool) -> bool {
        false
    }
    /// Only generated direct assignments can guarantee independent state fields.
    fn direct_fields(&self) -> bool {
        false
    }
    fn is_getter(&self, _index: usize) -> bool {
        false
    }
    fn read(&self, index: usize) -> Result<Scalar>;
    fn model_value(&self, index: usize) -> Result<Scalar> {
        self.read(index)
    }
    fn write(&mut self, index: usize, value: Scalar) -> Result<()>;
    fn write_row(&mut self, source: usize, path: &[(usize, usize)], value: Scalar) -> Result<()>;
    fn call(&mut self, name: &str, args: &[Scalar]) -> Result<Emissions>;
    fn update(&mut self, props: &[Scalar]) -> Result<()>;
}
pub type Factory = fn(&[Scalar]) -> Result<Box<dyn Component>>;
fn error(msg: &str) -> Error {
    Error::Type(msg.into())
}
fn input(value: &Value) -> Result<Scalar> {
    Ok(match value {
        Value::Bool(v) => Scalar::Bool(*v),
        Value::Number(n) if (*n as i32) as f64 == *n => Scalar::Int(*n as i32),
        Value::String(x) => Scalar::String(x.clone()),
        _ => return Err(error("Expected string, bool or i32 input")),
    })
}
fn output(v: Scalar) -> Result<Value> {
    Ok(match v {
        Scalar::Bool(x) => Value::Bool(x),
        Scalar::Int(x) => Value::Number(x.into()),
        Scalar::F32(x) => Value::Number(x.into()),
        Scalar::F64(x) => Value::Number(x),
        Scalar::String(x) => Value::String(x),
        Scalar::Absent(Type::String) => Value::String(String::new()),
        Scalar::Rows(_) | Scalar::Strings(_) | Scalar::StringPairs(_) | Scalar::Absent(_) => {
            return Err(error("Select a scalar column"));
        }
    })
}
type Key = (String, String);
enum SelectProposal {
    Model(String),
    Input { baseline: String, value: String },
    Change { bound: String, replaced: bool },
}
struct Instance {
    consumed: std::collections::BTreeSet<String>,
    disclosures: BTreeMap<usize, bool>,
    // Pending commits remain separate from both the model and the visible value.
    proposals: BTreeMap<usize, SelectProposal>,
    reset_choices: BTreeMap<usize, (String, Option<String>)>,
    pending_choice: Option<(usize, String)>,
    committed_inputs: Option<Vec<Scalar>>,
    born: u64,
    profile: Profiler,
    component: Box<dyn Component>,
    props: Vec<Scalar>,
    restore_props: bool,
    cache: Vec<(usize, Scalar)>,
}
impl Instance {
    fn get(&mut self, index: usize) -> Result<Scalar> {
        self.cached_value(index).cloned()
    }
    fn cached_value(&mut self, index: usize) -> Result<&Scalar> {
        let pos = self.cache.binary_search_by_key(&index, |e| e.0);
        if let Ok(i) = pos {
            let v = &self.cache[i].1;
            self.profile.record(|p| p.cached_reads += 1);
            return Ok(v);
        }
        let v = self.component.read(index)?;
        if !v.finite() {
            return Err(error("Non-finite Rust field"));
        }
        self.profile.record(|p| {
            p.reads += 1;
            p.getters += usize::from(self.component.is_getter(index));
        });
        if self.cache.is_empty() {
            self.cache.reserve_exact(2);
        }
        let i = pos.unwrap_err();
        self.cache.insert(i, (index, v));
        Ok(&self.cache[i].1)
    }
    fn eval(&mut self, expr: &Expr, args: &[Scalar]) -> Result<Scalar> {
        if let Expr::Select {
            slot,
            initial,
            field,
            read:
                crate::view::Selection::Label(_)
                | crate::view::Selection::Validity(_)
                | crate::view::Selection::Entry(_),
        } = expr
            && self.reset_choices.contains_key(slot)
        {
            let model = match self.get(*field)? {
                Scalar::String(v) => v,
                Scalar::Absent(Type::String) => initial.clone().unwrap_or_default(),
                _ => return Err(error("Expected selection string")),
            };
            let (baseline, reset) = &self.reset_choices[slot];
            if *baseline == model {
                let Some(value) = reset else {
                    return Ok(Scalar::String(String::new()));
                };
                return expr
                    .evaluate(&mut |_| Ok(Scalar::String(value.clone())))
                    .map_err(error);
            }
            self.reset_choices.remove(slot);
        }
        let mut failure = None;
        expr.evaluate(&mut |i| {
            if i >= crate::view::PROPOSAL {
                Ok(Scalar::String(
                    self.proposals
                        .get(&(i - crate::view::PROPOSAL))
                        .map_or_else(String::new, |s| match s {
                            SelectProposal::Model(v) => format!("+{v}"),
                            SelectProposal::Input { value, .. } => format!(">{value}"),
                            SelectProposal::Change { bound, replaced } => {
                                format!("{}{bound}", if *replaced { "=" } else { "?" })
                            }
                        }),
                ))
            } else if i >= crate::view::DISCLOSURE {
                Ok(self
                    .disclosures
                    .get(&(i - crate::view::DISCLOSURE))
                    .copied()
                    .map_or(Scalar::Absent(Type::Bool), Scalar::Bool))
            } else if i >= crate::view::SELECT {
                Ok(self
                    .pending_choice
                    .as_ref()
                    .filter(|(id, _)| *id == i - crate::view::SELECT)
                    .map_or(Scalar::Absent(Type::String), |(_, v)| {
                        Scalar::String(v.clone())
                    }))
            } else if i >= LOCAL {
                args.get(i - LOCAL)
                    .cloned()
                    .ok_or("Missing row or event operand")
            } else {
                self.get(i).map_err(|cause| {
                    failure = Some(cause);
                    "Component field read failed"
                })
            }
        })
        .map_err(|message| failure.unwrap_or_else(|| error(message)))
    }
}
#[derive(Clone)]
struct Level {
    list: usize,
    id: String,
    key: String,
    end: usize,
}
#[derive(Clone, Default)]
struct Row {
    born: u64,
    recreated: bool,
    levels: Vec<Level>,
    locals: Vec<Scalar>,
    flags: Vec<bool>,
    cells: Arc<BTreeMap<String, String>>,
    bytes: usize,
    mounted: Vec<Key>,
}
impl Row {
    fn level(&self, list: usize) -> Result<&Level> {
        self.levels
            .iter()
            .find(|level| level.list == list)
            .ok_or_else(|| error("Missing enclosing row"))
    }
    fn key(&self, depth: usize) -> Result<&str> {
        if depth == 0 {
            return Ok("");
        }
        self.levels
            .get(depth - 1)
            .map(|level| level.key.as_str())
            .ok_or_else(|| error("Missing component row"))
    }
}
#[derive(Default)]
struct Table {
    page: Option<(usize, usize)>,
    snapshot_bytes: usize,
    revision: u64,
    keyed: BTreeMap<String, Arc<Row>>,
    order: Vec<String>,
    mounted: Vec<Key>,
}
type Rows = BTreeMap<usize, Table>;
// A binary desktop host installs its validated document in a process-wide
// OnceLock. Other hosts may replace their document or pass a temporary plan,
// so the worker and a pending reproject must retain their own snapshot.
#[derive(Clone)]
enum BindingPlan {
    Installed(&'static Plan),
    Snapshot(Rc<Plan>),
}
impl BindingPlan {
    fn snapshot(plan: &Plan) -> Self {
        Self::Snapshot(Rc::new(plan.clone()))
    }
}
impl std::ops::Deref for BindingPlan {
    type Target = Plan;
    fn deref(&self) -> &Plan {
        match self {
            Self::Installed(plan) => plan,
            Self::Snapshot(plan) => plan,
        }
    }
}

struct PreviousView {
    choices: BTreeMap<Key, (usize, String)>,
    disclosures: BTreeMap<Key, BTreeMap<usize, bool>>,
    hooks: BTreeSet<Key>,
    detached: BTreeMap<Key, Instance>,
    plan: BindingPlan,
    rows: Rows,
    active: BTreeSet<Key>,
    version: u64,
}
// Positional siblings have no portable identity across a document edit.
// Retire their whole subtrees only on commit. A static key opts into reuse.
fn ambiguous(plan: &Plan) -> BTreeSet<&str> {
    let group = |s: &crate::view::Site| (s.parent, s.module, s.depth);
    let mut counts = BTreeMap::new();
    for site in plan.sites.iter().skip(1).filter(|s| !s.keyed) {
        *counts.entry(group(site)).or_insert(0usize) += 1;
    }
    let mut uncertain = BTreeSet::new();
    let mut affected = BTreeSet::new();
    for (i, site) in plan.sites.iter().enumerate().skip(1) {
        if uncertain.contains(&site.parent) || (!site.keyed && counts[&group(site)] > 1) {
            uncertain.insert(i);
            affected.insert(site.identity.as_str());
        }
    }
    affected
}
type ReferenceKey = (Key, u64, String);
type Snapshots = BTreeMap<ReferenceKey, (usize, Vec<Scalar>)>;
pub struct NativeView {
    retained_rows: BTreeSet<Key>,
    demand: Option<(usize, std::ops::Range<usize>)>,
    audit_instances: bool,
    cancellation: Option<crate::ScriptCancellation>,
    scripts: Option<Rc<ScriptSession>>,
    script_factory: Option<BoundEngine>,
    projections: script::Projections,
    event_depth: usize,
    remaining_events: usize,
    refs: Snapshots,
    staged_refs: Option<Snapshots>,
    has_refs: bool,
    hooks: BTreeSet<Key>,
    tasks: TaskPort,
    deltas: bool,
    pending: BTreeMap<usize, Option<Table>>,
    full: bool,
    deps: Vec<Dependency>,
    root_reads: Vec<Vec<usize>>,
    dirty: Changes,
    last: Vec<Scalar>,
    serial: u64,
    origin: u64,
    version: u64,
    previous: Option<PreviousView>,
    profile: Profiler,
    plan: BindingPlan,
    factories: &'static [Factory],
    instances: BTreeMap<Key, Instance>,
    rows: Rows,
    active: BTreeSet<Key>,
}
impl NativeView {
    /// Only generated hosts opt into versioned list updates. Existing embedders
    /// continue to receive complete JSON arrays through mount.
    pub fn mount_host(
        plan: &Plan,
        factories: &'static [Factory],
        full: bool,
    ) -> Result<(Self, Patch)> {
        Self::mount_with_tasks(plan, factories, full, TaskPort::default())
    }
    pub fn mount_with_tasks(
        plan: &Plan,
        factories: &'static [Factory],
        full: bool,
        tasks: TaskPort,
    ) -> Result<(Self, Patch)> {
        Self::with_mode(
            BindingPlan::snapshot(plan),
            factories,
            full,
            !full,
            tasks,
            None,
            None,
            false,
        )
    }
    /// For generated desktop hosts with an immutable installed document.
    #[doc(hidden)]
    pub fn mount_installed(
        plan: &'static Plan,
        factories: &'static [Factory],
        full: bool,
        tasks: TaskPort,
        inputs: crate::Inputs,
        factory: Option<BoundEngine>,
        window: bool,
    ) -> Result<(Self, Patch)> {
        Self::with_mode(
            BindingPlan::Installed(plan),
            factories,
            full,
            !full,
            tasks,
            Some(inputs.into_script_cancellation()),
            factory,
            window,
        )
    }
    pub fn mount_window_worker(
        plan: &Plan,
        factories: &'static [Factory],
        full: bool,
        tasks: TaskPort,
        inputs: crate::Inputs,
        window: bool,
    ) -> Result<(Self, Patch)> {
        Self::with_mode(
            BindingPlan::snapshot(plan),
            factories,
            full,
            !full,
            tasks,
            Some(inputs.into_script_cancellation()),
            None,
            window,
        )
    }
    pub fn mount_worker(
        plan: &Plan,
        factories: &'static [Factory],
        full: bool,
        tasks: TaskPort,
        inputs: crate::Inputs,
    ) -> Result<(Self, Patch)> {
        Self::with_mode(
            BindingPlan::snapshot(plan),
            factories,
            full,
            !full,
            tasks,
            Some(inputs.into_script_cancellation()),
            None,
            false,
        )
    }
    /// Keep native bindings on this worker and create its VM only on demand.
    pub fn mount_with_engine(
        plan: &Plan,
        factories: &'static [Factory],
        full: bool,
        tasks: TaskPort,
        inputs: crate::Inputs,
        factory: BoundEngine,
    ) -> Result<(Self, Patch)> {
        Self::with_mode(
            BindingPlan::snapshot(plan),
            factories,
            full,
            !full,
            tasks,
            Some(inputs.into_script_cancellation()),
            Some(factory),
            false,
        )
    }
    pub fn mount(plan: &Plan, factories: &'static [Factory]) -> Result<(Self, Patch)> {
        Self::with_mode(
            BindingPlan::snapshot(plan),
            factories,
            false,
            false,
            TaskPort::default(),
            None,
            None,
            false,
        )
    }
    /// Full mode reevaluates every instance for differential tests.
    #[allow(clippy::too_many_arguments)]
    fn with_mode(
        plan: BindingPlan,
        factories: &'static [Factory],
        full: bool,
        deltas: bool,
        tasks: TaskPort,
        cancellation: Option<crate::ScriptCancellation>,
        script_factory: Option<BoundEngine>,
        window: bool,
    ) -> Result<(Self, Patch)> {
        let mut view = Self {
            retained_rows: Default::default(),
            demand: None,
            cancellation,
            scripts: None,
            audit_instances: std::env::var("RUVUE_INSTANCE_AUDIT").as_deref() == Ok("1"),
            script_factory,
            projections: Default::default(),
            event_depth: 0,
            remaining_events: crate::MAX_EVENTS,
            refs: Snapshots::new(),
            staged_refs: None,
            has_refs: plan.sites.iter().any(|s| s.reference.is_some()),
            hooks: Default::default(),
            tasks,
            deltas,
            pending: Default::default(),
            full,
            deps: dependencies(&plan),
            root_reads: repeated_root_reads(&plan, deltas && !full),
            dirty: Changes::default(),
            last: vec![],
            serial: 0,
            origin: u64::MAX,
            version: 0,
            previous: None,
            profile: Profiler::default(),
            plan,
            factories,
            instances: Default::default(),
            rows: Default::default(),
            active: Default::default(),
        };
        view.ensure(0, &Row::default(), &[])?;
        let plan = &view.plan;
        if window
            && !full
            && !view.audit_instances
            && !view.has_refs
            && plan.sites.len() == 2
            && plan.slots.len() == 1
            && plan.slots[0].guard.is_none()
            && plan
                .events
                .values()
                .all(|e| e.site == 1 && e.list == Some(0) && e.assign.is_none() && e.next.is_none())
            && plan.sites[1].listeners.is_empty()
            && plan.sites[1].context.is_empty()
            && let Some(each) = &plan.slots[0].each
            && each.parent.is_none()
            && matches!(each.source, ListSource::Field(_))
            && each
                .columns
                .iter()
                .all(|c| c.guard.is_none() && c.each.is_none() && c.write.is_none())
        {
            view.demand = Some((0, 0..64));
        }
        let patch = view.settle()?;
        view.audit_sessions("mount");
        Ok((view, patch))
    }
    fn audit_sessions(&self, phase: &str) {
        if std::env::var("RUVUE_VM_AUDIT").as_deref() == Ok("1") {
            // A native view shares at most one lazy session across all its sites.
            eprintln!("ruvue-vm {phase} {}", usize::from(self.scripts.is_some()));
        }
    }
    // Explicit diagnostics only. Query the VM's actual live map, independently
    // of the host owner table. The extra observation must not enter benchmarks.
    fn trace_instances(&self, phase: &str, target: Option<Key>) -> Result<()> {
        let mut owners = Vec::new();
        let mut live = Vec::new();
        if let Some(session) = &self.scripts {
            owners.extend(
                session
                    .owners
                    .borrow()
                    .iter()
                    .map(|(id, (_, key))| (*id, key.clone())),
            );
            live = session.live_ids()?;
        }
        let instances = self
            .instances
            .iter()
            .map(|((site, row), instance)| {
                (site, row, instance.born, instance.component.script_id())
            })
            .collect::<Vec<_>>();
        eprintln!(
            "ruvue-instances {}",
            serde_json::json!({
                "phase": phase, "target": target, "instances": instances, "owners": owners, "live": live
            })
        );
        Ok(())
    }
    fn script_updates(&self) -> bool {
        self.scripts
            .as_ref()
            .is_some_and(|s| !s.dirty.borrow().is_empty())
    }
    fn refresh_scripts(&mut self) -> Result<()> {
        let Some(session) = self.scripts.clone() else {
            return Ok(());
        };
        for id in session.dirty.take() {
            let Some((site, key)) = session.owners.borrow().get(&id).cloned() else {
                continue;
            };
            if let Some(instance) = self.instances.get_mut(&key) {
                if instance.component.script_id() != Some(id) {
                    continue;
                }
                instance.component.refresh_script()?;
                instance.cache.clear();
                let events = instance.component.take_events();
                self.complete_instance(site, key, events)?;
            }
        }
        Ok(())
    }
    fn charge_events(&mut self, events: &Emissions, suspended: bool) -> Result<()> {
        // A generator may suspend without an event. Count that turn as well.
        self.remaining_events = self
            .remaining_events
            .checked_sub(events.len().max(usize::from(suspended)))
            .ok_or_else(|| error("Component action event limit exceeded"))?;
        if events
            .iter()
            .flat_map(|(_, args)| args)
            .any(|v| !v.finite())
        {
            return Err(error("Non-finite Rust event argument"));
        }
        Ok(())
    }
    fn complete_instance(&mut self, site: usize, key: Key, events: Emissions) -> Result<()> {
        self.charge_events(&events, false)?;
        self.dirty.mark(site, key.clone(), None);
        if !events.is_empty() {
            if self.plan.sites[site].depth == 0 {
                self.route_emissions(site, &Row::default(), events)?;
            } else if let Some(row) = self
                .rows
                .values()
                .filter_map(|table| table.keyed.get(&key.1))
                .find(|row| row.mounted.contains(&key))
                .cloned()
            {
                self.route_emissions(site, &row, events)?;
            }
        }
        Ok(())
    }
    fn key(&self, site: usize, row: &Row) -> Result<Key> {
        let s = self
            .plan
            .sites
            .get(site)
            .ok_or_else(|| error("Unknown component site"))?;
        Ok((s.identity.clone(), row.key(s.depth)?.to_owned()))
    }
    fn instance(&mut self, site: usize, row: &Row) -> Result<&mut Instance> {
        let key = self.key(site, row)?;
        self.instances.get_mut(&key).ok_or(Error::Closed)
    }
    fn ensure(&mut self, site: usize, row: &Row, props: &[Scalar]) -> Result<()> {
        let key = self.key(site, row)?;
        self.active.insert(key.clone());
        if let Some(instance) = self.instances.get_mut(&key) {
            // A new view can replace listeners without changing the component
            // or any input. Rebind before the fast path, also during rollback.
            if self.last.is_empty() {
                instance.restore_props |=
                    self.projections
                        .bind(instance.component.as_mut(), &self.plan, site)?;
                instance
                    .component
                    .bind_listeners(&self.plan.sites[site].script_payloads)?;
            }
            if !self.full && !instance.restore_props && instance.props == props {
                return Ok(());
            }
            instance.cache.clear();
            let mut effective = std::borrow::Cow::Borrowed(props);
            for (&field, &port) in &self.plan.sites[site].local_models {
                // Script models track presence independently of their local value.
                if instance.component.script_id().is_some()
                    && matches!(props.get(port), Some(Scalar::Absent(_)))
                {
                    continue;
                }
                if instance.props.get(port) == props.get(port) {
                    *effective
                        .to_mut()
                        .get_mut(port)
                        .ok_or_else(|| error("Invalid model port"))? =
                        instance.component.model_value(field)?;
                }
            }
            instance.component.update(&effective)?;
            if instance.component.has_hooks() && instance.props != props {
                self.hooks.insert(key.clone());
            }
            instance.props = props.to_vec();
            instance.restore_props = false;
            self.dirty.mark(site, key, None);
            self.profile.record(|p| p.updates += 1);
        } else {
            let module = self.plan.sites[site].module;
            let create = self
                .factories
                .get(module)
                .ok_or_else(|| error("Missing component factory"))?;
            self.dirty.mark(site, key.clone(), None);
            let mut component = create(props)?;
            let parent = self.plan.sites[site]
                .script_parent
                .map(|host| {
                    self.instance(host, row)?
                        .component
                        .script_id()
                        .ok_or_else(|| error("Missing script context parent"))
                })
                .transpose()?;
            self.projections
                .bind(component.as_mut(), &self.plan, site)?;
            if let Some(Some(factory)) = self.plan.script_factories.get(module) {
                component.bind_factory(factory, self.previous.is_some());
            }
            component.bind_listeners(&self.plan.sites[site].script_payloads)?;
            component.bind_host(self.tasks.host());
            component.bind_script(
                &mut self.scripts,
                &mut self.script_factory,
                &self.profile,
                parent,
                &self.plan.sites[site].script_context,
                self.cancellation.as_ref(),
            )?;
            component.bind_tasks(&self.tasks, &key)?;
            if let (Some(session), Some(id)) = (&self.scripts, component.script_id()) {
                session.owners.borrow_mut().insert(id, (site, key.clone()));
            }
            if component.has_hooks() {
                self.hooks.insert(key.clone());
            }
            self.instances.insert(
                key,
                Instance {
                    consumed: Default::default(),
                    disclosures: Default::default(),
                    proposals: BTreeMap::new(),
                    reset_choices: BTreeMap::new(),
                    pending_choice: None,
                    committed_inputs: None,
                    born: self.serial,
                    profile: self.profile.clone(),
                    component,
                    props: props.to_vec(),
                    restore_props: false,
                    cache: Default::default(),
                },
            );
        }
        Ok(())
    }
    fn invalidate(&mut self, site: usize, row: &Row, field: Option<usize>) -> Result<()> {
        let key = self.key(site, row)?;
        let inst = self.instances.get_mut(&key).ok_or(Error::Closed)?;
        let exact = field.filter(|_| inst.component.direct_fields());
        if let Some(f) = exact {
            inst.cache.retain(|&(id, _)| {
                if inst.component.is_getter(id) {
                    self.dirty.fields.insert((site, id));
                    false
                } else {
                    id != f
                }
            });
        } else {
            inst.cache.clear();
        }
        self.dirty.mark(site, key, exact);
        Ok(())
    }
    fn assign(
        &mut self,
        mut site: usize,
        row: &Row,
        mut target: Target,
        value: Scalar,
    ) -> Result<()> {
        loop {
            let plan = self.plan.clone();
            let binding = &plan.sites[site];
            match target {
                Target::ToggleDisclosure(..) | Target::Select(..) => {
                    return Err(error("Expected select action"));
                }
                Target::Field(index) => {
                    if self.tasks.tracing_emissions()
                        && let Some((name, _)) =
                            binding.model_events.iter().find(|(_, id)| **id == index)
                    {
                        self.trace_emission(site, row, name, std::slice::from_ref(&value));
                    }
                    if let Some((name, _)) = binding
                        .model_events
                        .iter()
                        .find(|(name, id)| **id == index && binding.observes(name))
                    {
                        // With v-model the listener observes the new parent value.
                        // With a bound prop only the listener decides whether to accept.
                        let parent = binding.models.get(&index);
                        if parent.is_some() || binding.local_models.contains_key(&index) {
                            let instance = self.instance(site, row)?;
                            instance.component.write(index, value.clone())?;
                            instance.restore_props |= parent.is_some();
                            self.invalidate(site, row, Some(index))?;
                        }
                        if let Some(parent) = parent {
                            self.assign(binding.parent, row, *parent, value.clone())?;
                        }
                        return self.notify_component(site, row, name, &[value]);
                    }
                    let instance = self.instance(site, row)?;
                    instance.component.write(index, value.clone())?;
                    instance.restore_props |= binding.models.contains_key(&index);
                    self.invalidate(site, row, Some(index))?;
                    let Some(parent) = binding.models.get(&index) else {
                        return Ok(());
                    };
                    site = binding.parent;
                    target = *parent;
                }
                Target::Column { list, column } => {
                    return self.assign_column(site, row, list, column, value);
                }
            }
        }
    }
    // Follow the data source, which may skip visual nesting levels or start
    // at a different State vector. Resolve keys again after prior mutations.
    fn assign_column(
        &mut self,
        site: usize,
        row: &Row,
        mut list: usize,
        mut column: usize,
        value: Scalar,
    ) -> Result<()> {
        let mut route = Vec::new();
        let field = loop {
            let each = self
                .plan
                .slots
                .get(list)
                .and_then(|s| s.each.as_ref())
                .ok_or_else(|| error("Missing row model"))?;
            route.push((each.key, &row.level(list)?.id, column));
            match each.source {
                ListSource::Field(id) => break id,
                ListSource::Column {
                    list: owner,
                    column: source,
                } => {
                    list = owner;
                    column = source;
                }
                ListSource::Range(_) => return Err(error("Cannot write a numeric range")),
            }
        };
        let instance = self.instance(site, row)?;
        let mut current = instance.get(field)?;
        let mut path = Vec::with_capacity(route.len());
        for (key, id, column) in route.into_iter().rev() {
            let Scalar::Rows(items) = current else {
                return Err(error("Expected Vec"));
            };
            let Some(i) = items
                .iter()
                .position(|r| r.get(key).is_some_and(|v| v.clone().text() == *id))
            else {
                return Ok(());
            };
            path.push((i, column));
            current = items[i]
                .get(column)
                .ok_or_else(|| error("Missing row column"))?
                .clone();
        }
        instance.component.write_row(field, &path, value)?;
        self.invalidate(site, row, Some(field))
    }
    fn invoke(&mut self, handler: &str, key: &str, params: &[Scalar]) -> Result<()> {
        if self.origin < self.version {
            return Ok(());
        }
        let plan = self.plan.clone();
        let event = plan
            .events
            .get(handler)
            .ok_or_else(|| error("Unknown native event"))?;
        if let Some(list) = event.list {
            let Some(row) = self
                .rows
                .get(&list)
                .and_then(|rows| rows.keyed.get(key))
                .cloned()
            else {
                return Ok(());
            };
            self.invoke_with(handler, &row, params)
        } else {
            self.invoke_with(handler, &Row::default(), params)
        }
    }
    fn invoke_with(&mut self, handler: &str, row: &Row, params: &[Scalar]) -> Result<()> {
        if self.event_depth >= 64 {
            return Err(error("Component event nesting exceeds 64"));
        }
        let outer = self
            .scripts
            .as_ref()
            .filter(|_| self.event_depth == 0)
            .cloned();
        if let Some(session) = &outer {
            session.set_action_start(Some(std::time::Instant::now()))?;
        }
        self.event_depth += 1;
        let result = self.invoke_one(handler, row, params);
        // Only an action can mutate a demand-mounted leaf. Preserve its local
        // state across page eviction without retaining untouched siblings.
        if self.demand.is_some()
            && let Ok(key) = self.key(1, row)
        {
            self.retained_rows.insert(key);
        }
        self.event_depth -= 1;
        if let Some(session) = outer {
            session.set_action_start(None)?;
        }
        result
    }
    fn invoke_one(&mut self, handler: &str, row: &Row, params: &[Scalar]) -> Result<()> {
        let plan = self.plan.clone();
        let event = plan
            .events
            .get(handler)
            .ok_or_else(|| error("Unknown native event"))?;
        if !self.current(event.site, row)? {
            return Ok(());
        }
        if event.prevent_default || event.stop_propagation {
            let live = crate::events::dom::Event::current()?;
            if event.prevent_default {
                live.prevent_default();
            }
            if event.stop_propagation {
                live.stop_propagation();
            }
        }
        let count = match event.list {
            Some(list) => row.level(list)?.end,
            None => 0,
        };
        let mut locals = row.locals[..count].to_vec();
        locals.extend_from_slice(params);
        if self.audit_instances {
            self.trace_instances("action", Some(self.key(event.site, row)?))?;
        }
        let instance = self.instance(event.site, row)?;
        let args = if handler.starts_with("rvOnScriptDynamic") {
            if instance.component.script_id().is_none()
                || !event.name.starts_with("__rvDynamicListener")
                || !event.args.is_empty()
                || params.len() < ruvue_view::event_binding::COMMON.len()
            {
                return Err(error("Invalid dynamic script listener"));
            }
            locals.split_off(count)
        } else {
            event
                .args
                .iter()
                .map(|x| instance.eval(x, &locals))
                .collect::<Result<Vec<_>>>()?
        };
        if let Some(Target::ToggleDisclosure(id)) = event.assign {
            let Some(Slot {
                site,
                expr: Expr::Disclosure(slot, initial),
                ..
            }) = plan.slots.get(id)
            else {
                return Err(error("Missing disclosure state"));
            };
            if *site != event.site || *slot != id {
                return Err(error("Invalid disclosure target"));
            }
            let open = instance.disclosures.entry(id).or_insert(*initial);
            *open = !*open;
            self.invalidate(*site, row, None)?;
        } else if let Some(Target::Select(slot, action)) = event.assign {
            let Some(Slot {
                site,
                expr:
                    Expr::Select {
                        field,
                        initial,
                        read: crate::view::Selection::Label(options),
                        ..
                    },
                ..
            }) = plan.slots.get(slot)
            else {
                return Err(error("Invalid selection table"));
            };
            if *site != event.site {
                return Err(error("Invalid selection owner"));
            }
            let current = match instance.get(*field)? {
                Scalar::String(v) => v,
                Scalar::Absent(Type::String) => initial.clone().unwrap_or_default(),
                _ => return Err(error("Expected selection string")),
            };
            let pending = instance
                .pending_choice
                .as_ref()
                .filter(|(id, _)| *id == slot)
                .map(|(_, v)| v.clone());
            use crate::view::SelectAction::*;
            if matches!(action, Restore) {
                if let Some(proposal) = instance.proposals.remove(&slot) {
                    // A controlled input listener can replace the proposed selection.
                    // Resolve the new DOM value before publishing change.
                    if let SelectProposal::Input { baseline, .. } = proposal {
                        let replaced = current != baseline;
                        let bound = if options.iter().any(|o| o.0 == current) {
                            current
                        } else {
                            String::new()
                        };
                        instance
                            .proposals
                            .insert(slot, SelectProposal::Change { bound, replaced });
                        return self.invalidate(*site, row, None);
                    }
                    instance.reset_choices.remove(&slot);
                }
                return self.invalidate(*site, row, None);
            }
            if let Apply(accept) = action {
                let Some(SelectProposal::Model(value)) = instance.proposals.remove(&slot) else {
                    return Ok(());
                };
                if accept {
                    instance.reset_choices.remove(&slot);
                    self.assign(*site, row, Target::Field(*field), Scalar::String(value))?;
                }
                return self.invalidate(*site, row, None);
            }
            if let Reset(index) = action {
                instance.proposals.remove(&slot);
                let reset = index.map(|i| options[i].0.clone());
                if reset.as_ref() == Some(&current) {
                    instance.reset_choices.remove(&slot);
                } else {
                    instance.reset_choices.insert(slot, (current, reset));
                }
                if pending.is_some() {
                    instance.pending_choice = None;
                }
                return self.invalidate(*site, row, None);
            }
            let live = instance
                .reset_choices
                .get(&slot)
                .filter(|(baseline, _)| *baseline == current)
                .map_or(Some(&current), |(_, reset)| reset.as_ref());
            let value = match action {
                Reset(_) | Apply(_) | Restore => unreachable!(),
                Toggle if pending.is_none() => {
                    instance.pending_choice = Some((slot, live.cloned().unwrap_or_default()));
                    return self.invalidate(*site, row, None);
                }
                Toggle | Close => {
                    let Some(value) = pending else { return Ok(()) };
                    value
                }
                Pick(i) => {
                    let Some((value, _, false)) = options.get(i) else {
                        return Ok(());
                    };
                    value.clone()
                }
                Previous | Next | First | Last | PageUp | PageDown => {
                    // Disabled options cannot be destinations, but their
                    // position is still the origin of directional navigation.
                    let current = pending.as_ref().or(live);
                    let origin = options.iter().position(|o| Some(&o.0) == current);
                    let candidate = match action {
                        First => options.iter().find(|o| !o.2),
                        Last => options.iter().rfind(|o| !o.2),
                        _ => {
                            // A page spans three positions including disabled rows.
                            // At the boundary keep the last reachable destination.
                            let forward = matches!(action, Next | PageDown);
                            let distance = if matches!(action, PageUp | PageDown) {
                                3
                            } else {
                                1
                            };
                            let mut cursor = origin;
                            let mut found = None;
                            for step in 1.. {
                                cursor = if forward {
                                    Some(cursor.map_or(0, |i| i + 1))
                                } else {
                                    cursor.and_then(|i| i.checked_sub(1))
                                };
                                let Some(option) = cursor.and_then(|i| options.get(i)) else {
                                    break;
                                };
                                if !option.2 {
                                    found = Some(option);
                                    if step >= distance {
                                        break;
                                    }
                                }
                            }
                            found
                        }
                    };
                    let Some((value, _, _)) = candidate else {
                        return Ok(());
                    };
                    let value = value.clone();
                    if pending.is_some() {
                        instance.pending_choice = Some((slot, value));
                        return self.invalidate(*site, row, None);
                    }
                    value
                }
            };
            let changed = live != Some(&value);
            instance.pending_choice = None;
            if changed && event.next.is_some() {
                let controlled = event
                    .next
                    .as_ref()
                    .and_then(|k| plan.events.get(k))
                    .is_some_and(|e| matches!(e.assign, Some(Target::Select(_, Restore))));
                let proposal = if controlled {
                    SelectProposal::Input {
                        baseline: current.clone(),
                        value: value.clone(),
                    }
                } else {
                    SelectProposal::Model(value.clone())
                };
                instance.proposals.insert(slot, proposal);
                instance.reset_choices.insert(slot, (current, Some(value)));
                return self.invalidate(*site, row, None);
            }
            if changed {
                instance.reset_choices.remove(&slot);
            }
            self.invalidate(*site, row, None)?;
            if changed {
                let value = Scalar::String(value);
                self.assign(*site, row, Target::Field(*field), value)?;
            }
        } else if let Some(index) = event.assign {
            self.assign(event.site, row, index, args[0].clone())?;
            if let Some(next) = &event.next {
                self.invoke_with(next, row, &args)?;
            }
        } else {
            let mut events = instance.component.call(&event.name, &args)?;
            let mut suspended = instance.component.event_suspended();
            loop {
                self.charge_events(&events, suspended)?;
                self.invalidate(event.site, row, None)?;
                self.route_emissions(event.site, row, events)?;
                if !suspended {
                    break;
                }
                let component = &mut self.instance(event.site, row)?.component;
                events = component.resume_event()?;
                suspended = component.event_suspended();
            }
            // A Vue inline sequence shares one dispatch frame. Complete the
            // synchronous component notification before evaluating the next call.
            if let Some(next) = &event.next {
                self.invoke_with(next, row, params)?;
            }
        }
        Ok(())
    }
    fn trace_emission(&self, site: usize, row: &Row, name: &str, args: &[Scalar]) {
        self.tasks.record_emission(|redact| {
            let binding = &self.plan.sites[site];
            crate::tasks::ScenarioEmission {
                module: binding.module,
                site,
                key: row
                    .levels
                    .get(..binding.depth)
                    .filter(|_| !redact)
                    .and_then(|levels| levels.last())
                    .map(|level| level.id.clone())
                    .unwrap_or_default(),
                name: name.to_owned(),
                // Parent handlers can forward a password after the edit has ended.
                // Never copy protected values into the diagnostic queue.
                args: if redact {
                    vec![Scalar::Absent(Type::String); args.len()]
                } else {
                    args.to_vec()
                },
                event_type: crate::events::dom::Event::current()
                    .ok()
                    .map(|event| event.event_type().to_owned()),
            }
        });
    }
    fn notify_component(
        &mut self,
        site: usize,
        row: &Row,
        name: &str,
        args: &[Scalar],
    ) -> Result<()> {
        let plan = self.plan.clone();
        let (regular, once) = plan.sites[site].event_listeners(name);
        if let Some(handler) = regular {
            self.profile.record(|p| p.component_listeners += 1);
            self.invoke_with(handler, row, args)?;
        }
        if let Some(handler) = once
            && self.instance(site, row)?.consumed.insert(name.into())
        {
            self.profile.record(|p| p.component_listeners += 1);
            self.invoke_with(handler, row, args)?;
        }
        Ok(())
    }
    fn route_emissions(&mut self, site: usize, row: &Row, events: Emissions) -> Result<()> {
        self.profile.record(|p| p.component_events += events.len());
        for (name, args) in events {
            let plan = self.plan.clone();
            let binding = &plan.sites[site];
            if let Some(index) = binding.model_events.get(&name) {
                let [value] = args.as_slice() else {
                    return Err(error("Expected one model value"));
                };
                self.assign(site, row, Target::Field(*index), value.clone())?;
            } else {
                self.trace_emission(site, row, &name, &args);
                self.notify_component(site, row, &name, &args)?;
            }
        }
        Ok(())
    }
    fn current(&self, site: usize, row: &Row) -> Result<bool> {
        Ok(self.origin >= self.version
            && row.born <= self.origin
            && self
                .instances
                .get(&self.key(site, row)?)
                .is_some_and(|i| i.born <= self.origin))
    }
    fn evaluate(&mut self, slots: &[Slot], row: &Row, locals: &[Scalar]) -> Result<Vec<Scalar>> {
        let mut result = Vec::with_capacity(slots.len());
        for (i, slot) in slots.iter().enumerate() {
            let top = row.levels.is_empty();
            let cached = top
                && !self.full
                && !self.last.is_empty()
                && slot.guard.is_none_or(|g| self.last[g] == result[g]);
            let v = if slot
                .guard
                .is_some_and(|g| result.get(g) != Some(&Scalar::Bool(true)))
            {
                if slot.each.is_some() {
                    if let Some(previous) = self.rows.remove(&i) {
                        self.dirty.lists.insert(i);
                        self.profile
                            .record(|p| p.removed_rows += previous.order.len());
                        self.pending.entry(i).or_insert(Some(previous));
                    } else if self.last.is_empty() || self.full {
                        self.pending.entry(i).or_default();
                    }
                    Scalar::String("[]".into())
                } else {
                    match slot.ty {
                        Type::Int => Scalar::Int(0),
                        Type::F32 => Scalar::F32(0.0),
                        Type::F64 => Scalar::F64(0.0),
                        Type::Bool => Scalar::Bool(false),
                        _ => Scalar::String(String::new()),
                    }
                }
            } else if let Some(each) = &slot.each {
                let deps = &self.deps[i];
                let changed = deps.columns.affected(&self.dirty);
                if cached
                    && !self.dirty.lists.contains(&i)
                    && !changed
                    && !deps.source.affected(&self.dirty)
                    && each.parent.is_none_or(|p| !self.dirty.lists.contains(&p))
                    && let Some(table) = self.rows.get(&i)
                {
                    self.active.extend(table.mounted.iter().cloned());
                    self.profile.record(|p| p.skipped_lists += 1);
                    // Lists are published separately, after the last settlement.
                    Scalar::String(String::new())
                } else {
                    self.dirty.lists.insert(i);
                    self.project_rows(slot.site, i, each, changed)?;
                    Scalar::String(String::new())
                }
            } else if cached && !self.deps[i].source.affected(&self.dirty) {
                if let Some(child) = slot.mount {
                    self.active.insert(self.key(child, row)?);
                }
                self.last[i].clone()
            } else if let Some(child) = slot.mount {
                let plan = self.plan.clone();
                let site = &plan.sites[child];
                let parent = self.instance(site.parent, row)?;
                let mut inputs = site
                    .props
                    .iter()
                    .map(|x| parent.eval(x, locals))
                    .collect::<Result<Vec<_>>>()?;
                for source in &site.context {
                    use ruvue_view::ContextSource;
                    match *source {
                        ContextSource::SlotProp {
                            port,
                            site: host,
                            field,
                        } => {
                            *inputs
                                .get_mut(port)
                                .ok_or_else(|| error("Invalid scoped prop index"))? =
                                self.instance(host, row)?.get(field)?;
                        }
                        ContextSource::Provider(host, index) => {
                            inputs.push(self.instance(host, row)?.get(index)?)
                        }
                        ContextSource::Absent(ty) => inputs.push(Scalar::Absent(ty)),
                    }
                }
                self.ensure(child, row, &inputs)?;
                Scalar::Bool(true)
            } else {
                self.instance(slot.site, row)?.eval(&slot.expr, locals)?
            };
            if v.ty() != slot.ty {
                return Err(error("Native projection type mismatch"));
            }
            result.push(v);
        }
        Ok(result)
    }
    fn project_rows(
        &mut self,
        site: usize,
        index: usize,
        each: &Each,
        changed: bool,
    ) -> Result<()> {
        let parents: Vec<_> = match each.parent {
            Some(list) => self
                .rows
                .get(&list)
                .into_iter()
                .flat_map(|rows| rows.keyed.values().cloned())
                .collect(),
            None => vec![Arc::new(Row::default())],
        };
        let previous = self.rows.remove(&index);
        let empty = Table::default();
        let old = previous.as_ref().unwrap_or(&empty);
        let mut table = Table::default();
        let mut retained = 0;
        for parent in parents {
            if each
                .parent_guard
                .is_some_and(|i| parent.flags.get(i) != Some(&true))
            {
                continue;
            }
            let source = match &each.source {
                ListSource::Field(id) => {
                    let slice = if let Some((_slot, range)) =
                        self.demand.clone().filter(|(slot, _)| *slot == index)
                    {
                        let validate = previous.is_none();
                        let res = self.instance(site, &parent)?.component.window_rows(
                            *id,
                            each.key,
                            range.clone(),
                            validate,
                        )?;
                        if let Some((total, values)) = res {
                            table.page = Some((range.start.min(total), total));
                            Some(values)
                        } else {
                            self.demand = None;
                            None
                        }
                    } else {
                        None
                    };
                    match slice {
                        Some(v) => v,
                        None => self.instance(site, &parent)?.get(*id)?,
                    }
                }
                ListSource::Column { list, column } => {
                    let owner = self.plan.slots[*list]
                        .each
                        .as_ref()
                        .ok_or_else(|| error("Missing list owner"))?;
                    parent
                        .locals
                        .get(owner.offset + column)
                        .ok_or_else(|| error("Missing local list"))?
                        .clone()
                }
                ListSource::Range(expr) => {
                    let Scalar::Int(count) =
                        self.instance(site, &parent)?.eval(expr, &parent.locals)?
                    else {
                        return Err(error("Expected integer count"));
                    };
                    if count < 0 || table.order.len() + count as usize > 65_536 {
                        return Err(error("Numeric v-for requires 0 to 65536 total rows"));
                    }
                    Scalar::Rows((1..=count).map(|n| vec![Scalar::Int(n)]).collect())
                }
            };
            let Scalar::Rows(rows) = source else {
                return Err(error("Expected Vec field"));
            };
            let prefix = parent.key(parent.levels.len())?;
            for (local, columns) in rows.iter().enumerate() {
                let i = local + table.page.map_or(0, |p| p.0);
                let id = columns
                    .get(each.key)
                    .ok_or_else(|| error("Missing row key"))?
                    .clone()
                    .text();
                // Length-prefix every segment so user strings cannot collide
                // even when they contain the delimiter or another row key.
                let key = format!("{prefix}{}:{id}", id.len());
                if id.is_empty() || table.keyed.contains_key(&key) {
                    return Err(Error::Type(format!("Missing or duplicate key {id}")));
                }
                let previous_row = old.keyed.get(&key);
                let born = previous_row.map_or(self.serial, |prev| prev.born.max(parent.born));
                // Intermediate projections may retire and recreate a key before
                // the scene sees a patch. Ordinary rows need no extra wire field.
                let recreated = previous_row.is_some_and(|r| r.recreated)
                    || self
                        .pending
                        .get(&index)
                        .and_then(Option::as_ref)
                        .and_then(|published| published.keyed.get(&key))
                        .is_some_and(|r| r.born != born);
                let mut row = Row {
                    cells: previous_row.map(|r| r.cells.clone()).unwrap_or_default(),
                    born,
                    recreated,
                    levels: Vec::with_capacity(parent.levels.len() + 1),
                    locals: Vec::with_capacity(parent.locals.len() + columns.len() + 1),
                    flags: Vec::with_capacity(each.columns.len()),
                    ..Row::default()
                };
                row.levels.extend_from_slice(&parent.levels);
                row.locals.extend_from_slice(&parent.locals);
                row.locals.extend_from_slice(columns);
                row.locals
                    .push(Scalar::Int(i32::try_from(i).map_err(|_| Error::Busy)?));
                row.levels.push(Level {
                    list: index,
                    id,
                    key: key.clone(),
                    end: row.locals.len(),
                });
                self.profile.record(|p| {
                    if let Some(prev) = previous_row {
                        retained += 1;
                        if prev.locals.last() != row.locals.last() {
                            p.moved_rows += 1;
                        }
                    } else {
                        p.inserted_rows += 1;
                    }
                });
                table.order.push(key.clone());
                if !self.full
                    && !self.last.is_empty()
                    && (!changed
                        || !self.deps[index]
                            .columns
                            .in_row(&self.dirty, &self.plan, &row))
                    && let Some(prev) = previous_row
                    && prev.born == row.born
                    && self.deps[index]
                        .columns
                        .same_inputs(&prev.locals, &row.locals)
                {
                    self.active.extend(prev.mounted.iter().cloned());
                    table.mounted.extend(prev.mounted.iter().cloned());
                    // Events and nested loops always see current locals, even on a pure move.
                    let reused = if prev.locals == row.locals {
                        prev.clone()
                    } else {
                        row.flags.clone_from(&prev.flags);
                        row.mounted.clone_from(&prev.mounted);
                        row.bytes = prev.bytes;
                        Arc::new(row)
                    };
                    table.keyed.insert(key, reused);
                    self.profile.record(|p| p.reused_rows += 1);
                    continue;
                }
                self.profile.record(|p| p.rows += 1);
                let mut item = BTreeMap::from([("rvKey".to_owned(), key.clone())]);
                // Keep NativeView::mount's existing array contract for embedders.
                if recreated && (self.deltas || self.full) {
                    item.insert("rvEpoch".to_owned(), born.to_string());
                }
                if each.parent.is_some() {
                    item.insert("rvParent".to_owned(), prefix.to_owned());
                }
                for (j, v) in self
                    .evaluate(&each.columns, &row, &row.locals)?
                    .into_iter()
                    .enumerate()
                {
                    if matches!(v, Scalar::Bool(true))
                        && let Some(site) = each.columns[j].mount
                    {
                        row.mounted.reserve_exact(1);
                        row.mounted.push(self.key(site, &row)?);
                    }
                    row.flags.push(matches!(v, Scalar::Bool(true)));
                    item.insert(format!("v{j}"), v.text());
                }
                if self.deltas {
                    row.bytes = lists::row_bytes(&item)?;
                }
                if let Some(cells) = Arc::get_mut(&mut row.cells) {
                    *cells = item;
                } else {
                    row.cells = Arc::new(item);
                }
                table.mounted.extend(row.mounted.iter().cloned());
                table.keyed.insert(key, Arc::new(row));
            }
        }
        self.profile.record(|p| {
            p.removed_rows += old.order.len() - retained;
        });
        table.revision = old.revision;
        self.pending.entry(index).or_insert(previous);
        self.rows.insert(index, table);
        Ok(())
    }
}
impl NativeView {
    pub(crate) fn resume_listener<S: 'static>(
        &mut self,
        owner: &Arc<Key>,
        apply: impl FnOnce(
            &mut crate::tasks::listener::Slot<S>,
            &mut Option<crate::tasks::Tasks<S>>,
        ) -> Result<Emissions>,
    ) -> Result<()> {
        let Some(instance) = self.instances.get_mut(owner.as_ref()) else {
            return Ok(());
        };
        let Some((state, tasks)) = instance.component.listener_state(owner) else {
            return Ok(());
        };
        let mut returned = apply(
            state.downcast_mut().ok_or(Error::Closed)?,
            tasks.downcast_mut().ok_or(Error::Closed)?,
        )?;
        instance.cache.clear();
        let mut events = instance.component.take_events();
        events.append(&mut returned);
        let site = self
            .plan
            .sites
            .iter()
            .position(|spec| spec.identity == owner.0)
            .ok_or(Error::Closed)?;
        self.complete_instance(site, owner.as_ref().clone(), events)
    }
}
impl Behavior for NativeView {
    fn take_listener_dispatch(&mut self) -> Option<crate::ListenerDispatch<Self>> {
        crate::events::dom::Event::current().ok()?.take_dispatch()
    }
    fn pending_commit(&self) -> bool {
        self.staged_refs.is_some() || !self.hooks.is_empty() || self.script_updates()
    }
    fn after_commit(&mut self) -> Result<()> {
        if let Some(next) = self.staged_refs.take() {
            for rk in self
                .refs
                .keys()
                .chain(next.keys().filter(|k| !self.refs.contains_key(k)))
            {
                let (owner, born, name) = rk;
                if self.refs.get(rk) == next.get(rk) {
                    continue;
                }
                let Some(parent) = self.instances.get_mut(owner).filter(|i| i.born == *born) else {
                    continue;
                };
                parent.component.set_reference_from(
                    name,
                    next.get(rk)
                        .map(|(module, values)| (*module, values.as_slice())),
                )?;
                parent.cache.clear();
                let site = self
                    .plan
                    .sites
                    .iter()
                    .position(|s| s.identity == owner.0)
                    .ok_or(Error::Closed)?;
                self.dirty.mark(site, owner.clone(), None);
            }
            self.refs = next;
        }
        for key in std::mem::take(&mut self.hooks).into_iter().rev() {
            let Some(instance) = self.instances.get_mut(&key) else {
                continue;
            };
            if instance.committed_inputs.as_ref() == Some(&instance.props) {
                continue;
            }
            if instance.committed_inputs.is_some() {
                instance.component.props_changed()?;
            } else {
                instance.component.mounted()?;
            }
            instance.committed_inputs = Some(instance.props.clone());
            instance.cache.clear();
            let site = self
                .plan
                .sites
                .iter()
                .position(|site| site.identity == key.0)
                .ok_or(Error::Closed)?;
            self.dirty.mark(site, key, None);
        }
        Ok(())
    }
    fn unmount(&mut self) {
        if let Err(err) = self.close_component() {
            eprintln!("Component unmount failed: {err:?}");
        }
    }
    fn close_component(&mut self) -> Result<()> {
        if let Some(previous) = self.previous.take() {
            self.instances.extend(previous.detached);
            for (key, disclosures) in previous.disclosures {
                if let Some(i) = self.instances.get_mut(&key) {
                    i.disclosures = disclosures;
                }
            }
            for (key, choice) in previous.choices {
                if let Some(i) = self.instances.get_mut(&key) {
                    i.pending_choice = Some(choice);
                }
            }
        }
        self.active.clear();
        let result = self.retire();
        if self.audit_instances
            && let Err(err) = self.trace_instances("unmount", None)
        {
            return result.and(Err(err));
        }
        self.audit_sessions("unmount");
        result
    }
    fn publication(&self) -> u64 {
        self.serial
    }
    fn set_origin(&mut self, origin: u64) {
        self.origin = origin;
    }
    fn begin_profile(&mut self) -> Result<()> {
        self.profile.0.set(Some(NativeProfile::default()));
        Ok(())
    }
    fn end_profile(&mut self) -> Result<(usize, usize)> {
        let p = self.profile.0.get().unwrap_or_default();
        Ok((p.reads, p.cached_reads))
    }
    fn native_profile(&mut self) -> NativeProfile {
        self.profile.0.take().unwrap_or_default()
    }
    fn audit_instances(&self) -> Result<()> {
        self.trace_instances("accepted", None)
    }
    fn reproject(&mut self, plan: &Plan) -> Result<Patch> {
        let _paused = self.tasks.host().suspend_requests();
        if self.previous.is_some() {
            return Err(Error::Busy);
        }
        let mut unstable = ambiguous(&self.plan);
        unstable.extend(ambiguous(plan));
        // A projected child can keep its lexical parent and key while its
        // render ancestor changes. Its setup closure still holds the old refs.
        let old_sites: BTreeMap<_, _> = self
            .plan
            .sites
            .iter()
            .map(|s| (s.identity.as_str(), s))
            .collect();
        for site in &plan.sites {
            let parent = site.script_parent.map(|i| plan.sites[i].identity.as_str());
            if parent.is_some_and(|id| unstable.contains(id))
                || old_sites.get(site.identity.as_str()).is_some_and(|old| {
                    self.plan
                        .script_factories
                        .get(old.module)
                        .and_then(Option::as_ref)
                        .map(|m| &m.revision)
                        != plan
                            .script_factories
                            .get(site.module)
                            .and_then(Option::as_ref)
                            .map(|m| &m.revision)
                        || old.script_context != site.script_context
                        || old
                            .script_parent
                            .map(|i| self.plan.sites[i].identity.as_str())
                            != parent
                })
            {
                unstable.insert(site.identity.as_str());
            }
        }
        let mut detached = BTreeMap::new();
        if !unstable.is_empty() {
            for (key, instance) in std::mem::take(&mut self.instances) {
                if unstable.contains(key.0.as_str()) {
                    detached.insert(key, instance);
                } else {
                    self.instances.insert(key, instance);
                }
            }
        }
        let choices = self
            .instances
            .iter_mut()
            .filter_map(|(k, i)| i.pending_choice.take().map(|p| (k.clone(), p)))
            .collect();
        // Plan slot identifiers are local to this revision.
        let disclosures = self
            .instances
            .iter_mut()
            .filter(|(_, i)| !i.disclosures.is_empty())
            .map(|(k, i)| (k.clone(), std::mem::take(&mut i.disclosures)))
            .collect();
        self.previous = Some(PreviousView {
            disclosures,
            choices,
            hooks: std::mem::take(&mut self.hooks),
            detached,
            plan: std::mem::replace(&mut self.plan, BindingPlan::snapshot(plan)),
            rows: std::mem::take(&mut self.rows),
            active: std::mem::take(&mut self.active),
            version: self.version,
        });
        if let Some(session) = &self.scripts {
            session.revision_budget(true)?;
        }
        let result = self.reset_projection().and_then(|()| {
            self.version = self.serial + 1;
            self.settle()
        });
        if let Some(session) = &self.scripts {
            session.revision_budget(false)?;
        }
        result
    }
    fn finish_reproject(&mut self, commit: bool) -> Result<()> {
        let _paused = self.tasks.host().suspend_requests();
        let Some(previous) = self.previous.take() else {
            return Ok(());
        };
        if !commit {
            for (key, instance) in &mut self.instances {
                instance.disclosures = previous.disclosures.get(key).cloned().unwrap_or_default();
                instance.pending_choice = previous.choices.get(key).cloned();
            }
            self.instances.extend(previous.detached);
            self.plan = previous.plan;
            self.version = previous.version;
            self.rows = previous.rows;
            self.active = previous.active;
            self.reset_projection()?;
            // Restore public inputs in place. Private state was never cloned.
            self.settle()?;
            self.hooks = previous.hooks;
        } else {
            self.hooks.extend(previous.hooks);
            let detached = Self::dispose(previous.detached.into_values().rev());
            detached.and(self.retire())?;
        }
        self.check_release()?;
        if self.audit_instances {
            self.trace_instances(if commit { "accepted" } else { "rejected" }, None)?;
        }
        Ok(())
    }
    fn edit(&mut self, i: usize, v: &Value) -> Result<()> {
        // A model write can synchronously invoke a listener before action().
        self.remaining_events = crate::MAX_EVENTS;
        let slot = &self.plan.slots[i];
        if let Some(field) = slot.write
            && self.current(slot.site, &Row::default())?
        {
            self.assign(slot.site, &Row::default(), field, input(v)?)?;
        }
        Ok(())
    }
    fn action(&mut self, name: &str, args: &[Value]) -> Result<()> {
        // Listener calls, resumptions and settlement all belong to this input.
        self.remaining_events = crate::MAX_EVENTS;
        if name == "__rvDocumentListener" {
            let [Value::String(id)] = args else {
                return Err(Error::Closed);
            };
            let Some(reg) = self
                .tasks
                .host()
                .document_action(id.parse().map_err(|_| Error::Closed)?)
            else {
                return Ok(());
            };
            let key = reg.owner.as_ref();
            let Some(instance) = self.instances.get_mut(key) else {
                return Ok(());
            };
            let events = instance
                .component
                .call(reg.action, &[Scalar::String(String::new())])?;
            instance.cache.clear();
            if let Some(site) = self
                .plan
                .sites
                .iter()
                .position(|spec| spec.identity == key.0)
            {
                self.complete_instance(site, key.clone(), events)?;
            }
            return Ok(());
        }
        if name == "__rvWindow" {
            let [Value::Number(first), Value::Number(end)] = args else {
                return Err(Error::Closed);
            };
            let (slot, range) = self.demand.as_mut().ok_or(Error::Closed)?;
            if !first.is_finite()
                || !end.is_finite()
                || first.fract() != 0.
                || end.fract() != 0.
                || *first < 0.
                || first > end
                || *end > i32::MAX as f64
            {
                return Err(Error::Closed);
            }
            *range = (*first as usize).saturating_sub(16)..(*end as usize + 32);
            self.dirty.lists.insert(*slot);
            return Ok(());
        }
        if name == "__rvStandard" {
            let [Value::String(event), Value::String(key), payload @ ..] = args else {
                return Err(error("Invalid standard event"));
            };
            let values = payload
                .iter()
                .map(|v| match v {
                    Value::Number(n) if n.is_finite() => Ok(Scalar::F64(*n)),
                    Value::Bool(b) => Ok(Scalar::Bool(*b)),
                    Value::String(s) => Ok(Scalar::String(s.clone())),
                    Value::Null if event.starts_with("rvOnScriptDynamic") => {
                        Ok(Scalar::Absent(Type::String))
                    }
                    _ => Err(error("Invalid event field")),
                })
                .collect::<Result<Vec<_>>>()?;
            return self.invoke(event, key, &values);
        }
        if matches!(name, "__rvNativeDeliver" | "__rvWebEvent") {
            self.scripts
                .as_ref()
                .ok_or(Error::Closed)?
                .deliver(name, args)?;
            return self.refresh_scripts();
        }
        if matches!(
            name,
            "__rvClockTick" | "__rvTaskReady" | "__rvFrameReady" | "__rvWebReady"
        ) {
            let frame = name == "__rvFrameReady";
            let clock = name != "__rvTaskReady";
            let (sources, args) = if name == "__rvWebReady" {
                let [Value::Number(mask), ids @ ..] = args else {
                    return Err(error("Invalid Web changes"));
                };
                (Some(*mask as u8), ids)
            } else {
                (None, args)
            };
            if args.is_empty() || (!clock && args.len() != 1) {
                return Err(error("Invalid task batch"));
            }
            for arg in args {
                let Value::Number(raw) = arg else {
                    return Err(error("Invalid native task id"));
                };
                let id = *raw as usize;
                if id == 0 || id as f64 != *raw {
                    return Err(error("Invalid native task id"));
                }
                // Never resolve a late completion by a row's current position. Each
                // mounted scope owns distinct IDs until the view actually commits.
                let owner = if frame {
                    self.tasks.frame_owner(id).map(|owner| (owner, 0))
                } else {
                    self.tasks.owner(id, clock)
                };
                if let Some((key, level)) = owner
                    && let Some(instance) = self.instances.get_mut(key.as_ref())
                {
                    let _timer = (level != 0).then(|| self.tasks.enter_timer(level));
                    let events = if clock
                        && !frame
                        && sources.is_none()
                        && let Some(action) = instance.component.take_task_action(id)
                    {
                        instance.component.call(action, &[])?
                    } else {
                        let delivered = match sources {
                            Some(mask) => instance.component.handle_web_ready(id, mask)?,
                            None => instance.component.handle_task(id, clock)?,
                        };
                        if !delivered {
                            continue;
                        }
                        instance.component.take_events()
                    };
                    instance.cache.clear();
                    if let Some(site) = self
                        .plan
                        .sites
                        .iter()
                        .position(|spec| spec.identity == key.0)
                    {
                        self.complete_instance(site, (*key).clone(), events)?;
                    }
                }
            }
            return Ok(());
        }
        if name == "__rvEdited" {
            return Ok(());
        }
        if name == "__rvEditorInput" {
            if let [Value::String(name), Value::String(key), _, value] = args {
                return self.invoke(name, key, &[input(value)?]);
            }
            return Err(error("Invalid editor payload"));
        }
        let key = match args.first() {
            Some(Value::String(k)) => k.as_str(),
            _ => "",
        };
        self.invoke(name, key, &[])
    }
    fn settle(&mut self) -> Result<Patch> {
        self.project(true)
    }
    fn settle_intermediate(&mut self) -> Result<Patch> {
        self.project(false)
    }
}
impl NativeView {
    fn dispose(instances: impl Iterator<Item = Instance>) -> Result<()> {
        let mut result = Ok(());
        for mut instance in instances {
            instance.component.detach_tasks();
            if instance.committed_inputs.is_some() {
                // Finish every cleanup in child-first order, retaining the first error.
                result = result.and(instance.component.unmounted());
            }
        }
        result
    }
    fn check_release(&self) -> Result<()> {
        self.scripts
            .as_ref()
            .and_then(|s| s.release_failure.take())
            .map_or(Ok(()), Err)
    }
    fn retire(&mut self) -> Result<()> {
        // Child identities extend their parent's path. Reverse order disposes children first.
        let retired = self
            .instances
            .extract_if(.., |key, _| {
                !self.active.contains(key) && !self.retained_rows.contains(key)
            })
            .map(|(_, instance)| instance)
            .collect::<Vec<_>>();
        Self::dispose(retired.into_iter().rev()).and(self.check_release())
    }
    fn reset_projection(&mut self) -> Result<()> {
        self.pending.clear();
        self.projections = Default::default();
        self.deps = dependencies(&self.plan);
        self.root_reads = repeated_root_reads(&self.plan, self.deltas && !self.full);
        self.has_refs = self.plan.sites.iter().any(|s| s.reference.is_some());
        self.last.clear();
        self.dirty = Changes::default();
        for instance in self.instances.values_mut() {
            instance.cache.clear();
        }
        // The root has no mount slot to rebind its projection on view edits.
        if self.scripts.is_some() {
            self.ensure(0, &Row::default(), &[])?;
        }
        Ok(())
    }
    fn stage_references(&mut self) -> Result<()> {
        self.staged_refs = None;
        if self.refs.is_empty() && !self.has_refs {
            return Ok(());
        }
        let mut next = Snapshots::new();
        for site in &self.plan.sites {
            let Some(name) = &site.reference else {
                continue;
            };
            let parent = &self.plan.sites[site.parent];
            for key in self
                .active
                .range((site.identity.clone(), String::new())..)
                .take_while(|key| key.0 == site.identity)
            {
                let owner = (parent.identity.clone(), key.1.clone());
                let born = self.instances.get(&owner).ok_or(Error::Closed)?.born;
                let values = self
                    .instances
                    .get(key)
                    .ok_or(Error::Closed)?
                    .component
                    .expose()?;
                if !values.iter().all(Scalar::finite) {
                    return Err(error("Non-finite exposed value"));
                }
                if next
                    .insert((owner, born, name.clone()), (site.module, values))
                    .is_some()
                {
                    return Err(error("Duplicate component ref"));
                }
            }
        }
        if next != self.refs {
            self.staged_refs = Some(next);
        }
        Ok(())
    }
    fn project(&mut self, publish: bool) -> Result<Patch> {
        self.profile.clone().timed(
            || self.project_inner(publish),
            |p, ns| p.projection_ns += ns,
        )
    }
    // All aliases were validated by the complete first projection. Keep slot
    // order in the patch, including intermediate settlements within a batch.
    fn project_root_reads(&mut self) -> Result<Patch> {
        let mut patch = Patch::default();
        let key = self.key(0, &Row::default())?;
        let instance = self.instances.get_mut(&key).ok_or(Error::Closed)?;
        for aliases in &self.root_reads {
            let first = aliases[0];
            if !self.deps[first].source.affected(&self.dirty) {
                continue;
            }
            let slot = &self.plan.slots[first];
            let value = instance.eval(&slot.expr, &[])?;
            if value.ty() != slot.ty {
                return Err(error("Native projection type mismatch"));
            }
            let same = match (&self.last[first], &value) {
                (Scalar::F32(a), Scalar::F32(b)) => a.to_bits() == b.to_bits(),
                (Scalar::F64(a), Scalar::F64(b)) => a.to_bits() == b.to_bits(),
                (a, b) => a == b,
            };
            if !same {
                let v = output(value.clone())?;
                for &index in aliases {
                    self.last[index].clone_from(&value);
                    patch.entries.push((index, v.clone()));
                }
            }
        }
        patch.entries.sort_unstable_by_key(|(index, _)| *index);
        self.profile
            .record(|p| p.instance_visits += self.dirty.instances.len());
        self.dirty = Changes::default();
        Ok(patch)
    }

    fn project_inner(&mut self, publish: bool) -> Result<Patch> {
        self.profile.record(|p| p.settlements += 1);
        self.serial = self.serial.checked_add(1).ok_or(Error::Busy)?;
        if !self.root_reads.is_empty()
            && !self.last.is_empty()
            && self.previous.is_none()
            && !self.audit_instances
            && self.scripts.is_none()
            && self.hooks.is_empty()
            && self.instances.len() == 1
        {
            return self.project_root_reads();
        }
        // A clean native settlement has neither changed inputs nor a staged list.
        if !self.full
            && self.deltas
            && !self.last.is_empty()
            && self.previous.is_none()
            && !self.has_refs
            && self.refs.is_empty()
            && self.scripts.is_none()
            && !self.audit_instances
            && self.pending.is_empty()
            && self.dirty.instances.is_empty()
            && self.dirty.lists.is_empty()
            && self.dirty.sites.is_empty()
            && self.hooks.is_empty()
            && !self.rows.is_empty()
        {
            return Ok(Patch::default());
        }
        if let Some(patch) = self.stable_row_patch(publish)? {
            return Ok(patch);
        }
        self.active.clear();
        let root = Row::default();
        self.active.insert(self.key(0, &root)?);
        if self.full {
            self.instance(0, &root)?.cache.clear();
        }
        let mut passes = 0;
        let values = loop {
            self.refresh_scripts()?;
            let plan = self.plan.clone();
            let values = self.evaluate(&plan.slots, &root, &[])?;
            if !self.script_updates() {
                break values;
            }
            passes += 1;
            if passes >= 64 {
                return Err(error("Unstable script context"));
            }
            self.active.clear();
            self.active.insert(self.key(0, &root)?);
        };
        if publish {
            self.stage_references()?;
        }
        if self.previous.is_none() {
            self.retire()?;
            if self.audit_instances {
                self.trace_instances("projection", None)?;
            }
        }
        let mut patch = Patch::default();
        for (i, v) in values.iter().enumerate() {
            if self.plan.slots[i].each.is_none() {
                patch.entries.push((i, output(v.clone())?));
            }
        }
        if publish {
            for (index, old) in std::mem::take(&mut self.pending) {
                let flat = self.plan.slots[index]
                    .each
                    .as_ref()
                    .unwrap()
                    .parent
                    .is_none();
                let encoded = match self.rows.get_mut(&index) {
                    None => Some("[]".to_string()),
                    Some(table) => table.encode(
                        old.as_ref(),
                        self.serial,
                        self.deltas && flat && !self.last.is_empty(),
                        self.deltas && flat,
                    )?,
                };
                if let Some(raw) = encoded {
                    self.profile.record(|p| {
                        p.encoded_bytes += raw.len();
                        p.list_deltas += usize::from(raw.starts_with('{'));
                        p.list_snapshots += usize::from(raw.starts_with(['[', '!']));
                    });
                    patch.entries.push((index, Value::String(raw)));
                }
            }
        }
        self.profile.record(|p| {
            p.instance_visits += if self.full {
                self.active.len()
            } else {
                self.dirty.instances.len()
            }
        });
        self.last = values;
        self.dirty = Changes::default();
        Ok(patch)
    }
}

// A read-only root may bind the same field to many independent slots. Do
// not fold edits, guards, special operands or component/lifetime boundaries.
fn repeated_root_reads(plan: &Plan, enabled: bool) -> Vec<Vec<usize>> {
    if !enabled || plan.sites.len() != 1 || plan.sites[0].reference.is_some() {
        return Vec::new();
    }
    let mut positions = BTreeMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, slot) in plan.slots.iter().enumerate() {
        if slot.site != 0
            || slot.guard.is_some()
            || slot.mount.is_some()
            || slot.each.is_some()
            || slot.write.is_some()
        {
            return Vec::new();
        }
        let key = match &slot.expr {
            Expr::Read(field) if *field < LOCAL => (false, *field),
            Expr::Text(parts) => match parts.as_slice() {
                [Expr::Read(field)] if *field < LOCAL => (true, *field),
                _ => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        let group = *positions.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(i);
    }
    if groups.len() < plan.slots.len() {
        groups
    } else {
        Vec::new()
    }
}

#[test]
fn installed_plan_is_borrowed_and_reload_keeps_its_own_snapshot() {
    static DOCUMENT: std::sync::OnceLock<Plan> = std::sync::OnceLock::new();
    let plan = DOCUMENT.get_or_init(Plan::default);
    let installed = BindingPlan::Installed(plan);
    assert!(std::ptr::eq(&*installed.clone(), plan));
    let snapshot = BindingPlan::snapshot(plan);
    assert!(!std::ptr::eq(&*snapshot, plan));
    assert!(std::ptr::eq(&*snapshot, &*snapshot.clone()));
}
