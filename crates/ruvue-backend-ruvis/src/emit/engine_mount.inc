        let _bindings=native.port();
        let app=ruvue_runtime::app::Host::default();
        // @enable_boxes
        // @ix_enable_boxes
        let port=app.clone();
        let create=/*ruvue-native-factory*/factory;
        let worker = Worker::spawn(move || {
            let mut engine=create()?;
            port.install(engine.as_mut())?;
            Ok(engine)
        }, script, KINDS, Host.snapshot(&slots)?, move || notifier.notify())?;
