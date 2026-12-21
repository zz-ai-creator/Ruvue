    #[cfg(feature = "script")]
    {
        #[cfg(feature = "v8")]
        let result = ruvue_v8::check(&document().script);
        #[cfg(not(feature = "v8"))]
        let result = ruvue_quickjs::check(&document().script);
        if let Err(e) = result {
            eprintln!("Script: {e}");
            std::process::exit(1);
        }
    }
