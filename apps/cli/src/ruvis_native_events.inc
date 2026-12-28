impl Preview {
    fn collect_events(&mut self) -> Check<()> {
        use ruvue_runtime::view::Scalar;
        fn argument(value: Scalar) -> Json {
            match value {
                Scalar::Absent(_) => Json::Null,
                Scalar::Bool(x) => x.into(),
                Scalar::Int(x) => x.into(),
                Scalar::F32(x) => x.into(),
                Scalar::F64(x) => x.into(),
                Scalar::String(x) => x.into(),
                Scalar::Strings(x) => json!(x),
                Scalar::StringPairs(x) => json!(x),
                Scalar::Rows(rows) => Json::Array(
                    rows.iter()
                        .map(|r| Json::Array(r.iter().cloned().map(argument).collect()))
                        .collect(),
                ),
            }
        }
        let batch = self.bridge.tasks.take_emission_trace();
        if batch.len() > 256 {
            return Err(
                "Event trace overflow: more than 256 emissions between publications".into(),
            );
        }
        for event in batch {
            let mut args: Vec<Json> = event.args.into_iter().map(argument).collect();
            let schema: Option<(usize, &[&str])> = match (event.module, event.name.as_str()) {
                // @forwarded_args
                _ => None,
            };
            if let Some((index, fields)) = schema {
                let kind = event.event_type.ok_or("Missing forwarded event")?;
                *args.get_mut(index).ok_or("Missing event argument")? = json!({"type":kind});
                if !fields.is_empty() {
                    if index != 0 || args.len() != fields.len() + 1 {
                        return Err("Invalid event record".into());
                    }
                    let record = fields
                        .iter()
                        .copied()
                        .map(String::from)
                        .zip(args.drain(1..))
                        .collect();
                    args.push(Json::Object(record));
                }
            }
            let name = match (event.module, event.name.as_str()) {
                // @emitted_name
                (_, original) => original,
            };
            self.sequence += 1;
            self.events.push(json!({"sequence":self.sequence,"name":name,"args":args,"site":event.site,"key":event.key}));
        }
        Ok(())
    }
}
