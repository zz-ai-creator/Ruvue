impl Preview {
    fn collect_events(&mut self) -> Check<()> {
        let Some(raw) = self.bridge.model.fields.get("__rvTrace") else {
            return Ok(());
        };
        if raw.is_empty() {
            return Ok(());
        }
        let batch: Vec<Json> =
            serde_json::from_str(raw).map_err(|e| format!("Event trace: {e}"))?;
        for event in batch {
            let n = event["sequence"].as_u64().ok_or("Invalid event sequence")?;
            if n <= self.sequence {
                continue;
            }
            if n != self.sequence + 1 {
                return Err(
                    "Event trace overflow: more than 256 emissions between publications".into(),
                );
            }
            self.events.push(event);
            self.sequence = n;
        }
        Ok(())
    }
    fn event_step(&mut self, op: &str, arg: &Json) -> Check<Option<Json>> {
        match op {
            "clearEvents" if arg == true => self.events.clear(),
            "assertEventCount" => {
                let obj = arg.as_object().ok_or("Expected {name,count}")?;
                let name = arg["name"].as_str().ok_or("Expected event name")?;
                let count = arg["count"]
                    .as_u64()
                    .ok_or("Expected integer event count")?;
                if obj.len() != 2 {
                    return Err("Expected only name and count".into());
                }
                let found = self.events.iter().filter(|e| e["name"] == name).count();
                if found as u64 != count {
                    return Err(format!("Expected {count} {name} events, got {found}"));
                }
            }
            "assertEvents" => {
                let expected = arg.as_array().ok_or("Expected ordered event array")?;
                if expected.len() != self.events.len() {
                    return Err(format!(
                        "Expected {} events, got {}",
                        expected.len(),
                        self.events.len()
                    ));
                }
                for (i, (spec, event)) in expected.iter().zip(&self.events).enumerate() {
                    let ok = match spec {
                        Json::String(s) => event["name"] == *s,
                        Json::Object(o) if spec["name"].is_string() => {
                            o.iter().all(|(k, v)| event.get(k) == Some(v))
                        }
                        _ => false,
                    };
                    if !ok {
                        return Err(format!("Event {} expected {spec}, got {event}", i + 1));
                    }
                }
            }
            _ => return Ok(None),
        }
        Ok(Some(json!({"action":op,"ok":true})))
    }
}
