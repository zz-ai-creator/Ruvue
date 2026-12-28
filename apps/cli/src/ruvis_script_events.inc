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
}
