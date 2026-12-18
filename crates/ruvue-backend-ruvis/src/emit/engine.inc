fn engine() -> ScriptResult<Box<dyn ScriptEngine>> {
    #[cfg(feature = "v8")]
    {
        Ok(Box::new(ruvue_v8::V8::new()?))
    }
    #[cfg(not(feature = "v8"))]
    {
        Ok(Box::new(ruvue_quickjs::QuickJs::new()?))
    }
}
