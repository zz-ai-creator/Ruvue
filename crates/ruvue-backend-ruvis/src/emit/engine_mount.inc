        let _bindings=native.port();
        let worker = Worker::spawn(/*ruvue-native-factory*/factory, script, KINDS, Host.snapshot(&slots)?, move || notifier.notify())?;
