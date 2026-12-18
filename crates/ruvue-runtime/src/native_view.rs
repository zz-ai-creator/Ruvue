//! Native instances live on the worker. Templates address them by site and row key.
use crate::view::{Each, Expr, LOCAL, ListSource, Plan, Scalar, Slot, Target, Type};
use crate::{Behavior, Error, Patch, Result, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub type Emissions = Vec<(&'static str, Vec<Scalar>)>;
pub trait Component {
    fn read(&self, index: usize) -> Result<Scalar>;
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
        Scalar::String(x) => Value::String(x),
        Scalar::Rows(_) => return Err(error("Select a scalar column")),
    })
}
type Key = (String, String);
struct Instance {
    component: Box<dyn Component>,
    cache: BTreeMap<usize, Scalar>,
}
impl Instance {
    fn get(&mut self, index: usize) -> Result<Scalar> {
        if let Some(v) = self.cache.get(&index) {
            return Ok(v.clone());
        }
        let v = self.component.read(index)?;
        self.cache.insert(index, v.clone());
        Ok(v)
    }
    fn eval(&mut self, expr: &Expr, args: &[Scalar]) -> Result<Scalar> {
        expr.evaluate(&mut |i| {
            if i >= LOCAL {
                args.get(i - LOCAL)
                    .cloned()
                    .ok_or("Missing row or event operand")
            } else {
                self.get(i).map_err(|_| "Unregistered Rust field")
            }
        })
        .map_err(error)
    }
}
#[derive(Clone)]
struct Level {
    list: usize,
    id: String,
    key: String,
    end: usize,
}
#[derive(Default)]
struct Row {
    levels: Vec<Level>,
    locals: Vec<Scalar>,
    flags: Vec<bool>,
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
pub struct NativeView {
    plan: &'static Plan,
    factories: &'static [Factory],
    instances: BTreeMap<Key, Instance>,
    rows: BTreeMap<usize, BTreeMap<String, Arc<Row>>>,
    active: BTreeSet<Key>,
}
impl NativeView {
    pub fn mount(plan: &'static Plan, factories: &'static [Factory]) -> Result<(Self, Patch)> {
        let mut view = Self {
            plan,
            factories,
            instances: Default::default(),
            rows: Default::default(),
            active: Default::default(),
        };
        view.ensure(0, &Row::default(), &[])?;
        let patch = view.settle()?;
        Ok((view, patch))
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
            instance.cache.clear();
            instance.component.update(props)?;
        } else {
            let module = self.plan.sites[site].module;
            let create = self
                .factories
                .get(module)
                .ok_or_else(|| error("Missing component factory"))?;
            self.instances.insert(
                key,
                Instance {
                    component: create(props)?,
                    cache: Default::default(),
                },
            );
        }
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
            let binding = &self.plan.sites[site];
            match target {
                Target::Field(index) => {
                    let instance = self.instance(site, row)?;
                    instance.component.write(index, value.clone())?;
                    instance.cache.clear();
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
        instance.cache.clear();
        Ok(())
    }
    fn invoke(&mut self, handler: &str, key: &str, params: &[Scalar]) -> Result<()> {
        let event = self
            .plan
            .events
            .get(handler)
            .ok_or_else(|| error("Unknown native event"))?;
        if let Some(list) = event.list {
            let Some(row) = self.rows.get(&list).and_then(|rows| rows.get(key)).cloned() else {
                return Ok(());
            };
            self.invoke_with(handler, &row, params)
        } else {
            self.invoke_with(handler, &Row::default(), params)
        }
    }
    fn invoke_with(&mut self, handler: &str, row: &Row, params: &[Scalar]) -> Result<()> {
        let event = self
            .plan
            .events
            .get(handler)
            .ok_or_else(|| error("Unknown native event"))?;
        let count = match event.list {
            Some(list) => row.level(list)?.end,
            None => 0,
        };
        let mut locals = row.locals[..count].to_vec();
        locals.extend_from_slice(params);
        let instance = self.instance(event.site, row)?;
        let args = event
            .args
            .iter()
            .map(|x| instance.eval(x, &locals))
            .collect::<Result<Vec<_>>>()?;
        if let Some(index) = event.assign {
            self.assign(event.site, row, index, args[0].clone())?;
            if let Some(next) = &event.next {
                self.invoke_with(next, row, &args)?;
            }
        } else {
            let events = instance.component.call(&event.name, &args)?;
            instance.cache.clear();
            for (name, args) in events {
                if let Some(listener) = self.plan.sites[event.site].listeners.get(name) {
                    self.invoke_with(listener, row, &args)?;
                }
            }
        }
        Ok(())
    }
    fn evaluate(&mut self, slots: &[Slot], row: &Row, locals: &[Scalar]) -> Result<Vec<Scalar>> {
        let mut result = Vec::with_capacity(slots.len());
        for (i, slot) in slots.iter().enumerate() {
            let v = if slot
                .guard
                .is_some_and(|g| result.get(g) != Some(&Scalar::Bool(true)))
            {
                if slot.each.is_some() {
                    Scalar::String("[]".into())
                } else {
                    match slot.ty {
                        Type::Int => Scalar::Int(0),
                        Type::Bool => Scalar::Bool(false),
                        _ => Scalar::String(String::new()),
                    }
                }
            } else if let Some(each) = &slot.each {
                self.project_rows(slot.site, i, each)?
            } else if let Some(child) = slot.mount {
                let site = &self.plan.sites[child];
                let parent = self.instance(site.parent, row)?;
                let inputs = site
                    .props
                    .iter()
                    .map(|x| parent.eval(x, locals))
                    .collect::<Result<Vec<_>>>()?;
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
    fn project_rows(&mut self, site: usize, index: usize, each: &Each) -> Result<Scalar> {
        let parents: Vec<_> = match each.parent {
            Some(list) => self
                .rows
                .get(&list)
                .into_iter()
                .flat_map(|rows| rows.values().cloned())
                .collect(),
            None => vec![Arc::new(Row::default())],
        };
        let mut values = Vec::new();
        let mut projected = BTreeMap::new();
        for parent in parents {
            if each
                .parent_guard
                .is_some_and(|i| parent.flags.get(i) != Some(&true))
            {
                continue;
            }
            let source = match &each.source {
                ListSource::Field(id) => self.instance(site, &parent)?.get(*id)?,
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
                    if count < 0 || values.len() + count as usize > 65_536 {
                        return Err(error("Numeric v-for requires 0 to 65536 total rows"));
                    }
                    Scalar::Rows((1..=count).map(|n| vec![Scalar::Int(n)]).collect())
                }
            };
            let Scalar::Rows(rows) = source else {
                return Err(error("Expected Vec field"));
            };
            let prefix = parent.key(parent.levels.len())?;
            for (i, columns) in rows.iter().enumerate() {
                let id = columns
                    .get(each.key)
                    .ok_or_else(|| error("Missing row key"))?
                    .clone()
                    .text();
                // Length-prefix every segment so user strings cannot collide
                // even when they contain the delimiter or another row key.
                let key = format!("{prefix}{}:{id}", id.len());
                if id.is_empty() || projected.contains_key(&key) {
                    return Err(Error::Type(format!("Missing or duplicate key {id}")));
                }
                let mut row = Row {
                    levels: parent.levels.clone(),
                    locals: parent.locals.clone(),
                    flags: Vec::with_capacity(each.columns.len()),
                };
                row.locals.extend_from_slice(columns);
                row.locals
                    .push(Scalar::Int(i32::try_from(i).map_err(|_| Error::Busy)?));
                row.levels.push(Level {
                    list: index,
                    id,
                    key: key.clone(),
                    end: row.locals.len(),
                });
                let mut item = BTreeMap::from([("rvKey".to_owned(), key.clone())]);
                if each.parent.is_some() {
                    item.insert("rvParent".to_owned(), prefix.to_owned());
                }
                for (j, v) in self
                    .evaluate(&each.columns, &row, &row.locals)?
                    .into_iter()
                    .enumerate()
                {
                    row.flags.push(matches!(v, Scalar::Bool(true)));
                    item.insert(format!("v{j}"), v.text());
                }
                projected.insert(key, Arc::new(row));
                values.push(item);
            }
        }
        self.rows.insert(index, projected);
        Ok(Scalar::String(
            serde_json::to_string(&values).map_err(|e| error(&e.to_string()))?,
        ))
    }
}
impl Behavior for NativeView {
    fn reproject(&mut self, plan: &'static Plan) -> Result<Patch> {
        let previous = std::mem::replace(&mut self.plan, plan);
        match self.settle() {
            Ok(patch) => Ok(patch),
            Err(err) => {
                self.plan = previous;
                self.settle()?;
                Err(err)
            }
        }
    }
    fn edit(&mut self, i: usize, v: &Value) -> Result<()> {
        let slot = &self.plan.slots[i];
        if let Some(field) = slot.write {
            self.assign(slot.site, &Row::default(), field, input(v)?)?;
        }
        Ok(())
    }
    fn action(&mut self, name: &str, args: &[Value]) -> Result<()> {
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
        self.rows.clear();
        self.active.clear();
        let root = Row::default();
        self.active.insert(self.key(0, &root)?);
        self.instance(0, &root)?.cache.clear();
        let values = self.evaluate(&self.plan.slots, &root, &[])?;
        self.instances.retain(|key, _| self.active.contains(key));
        let mut patch = Patch::default();
        for (i, v) in values.into_iter().enumerate() {
            patch.entries.push((i, output(v)?));
        }
        Ok(patch)
    }
}
