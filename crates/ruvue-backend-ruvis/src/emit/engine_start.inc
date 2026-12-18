    fn start(script: &'static str, wake: impl Fn() + Send + 'static) -> ScriptResult<Self> {
        Self::with_engine(engine, script, wake)
    }
    fn with_engine(
        factory: impl FnOnce() -> ScriptResult<Box<dyn ScriptEngine>> + Send + 'static,
        script: &'static str,
        wake: impl Fn() + Send + 'static,
    ) -> ScriptResult<Self> {
