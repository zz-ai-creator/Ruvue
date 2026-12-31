"""The same locked workspace tests run standalone or beside CSS on Actions."""


def check(run):
    run("cargo", "test", "--locked", "-p", "ruvue-runtime", "--features", "network-images",
        "--test", "event_target", "--test", "standard_events",
        "--test", "web_members", "--test", "web_geometry", "--test", "resource_teardown",
        "--lib", "-p", "ruvue-build", "-p", "ruvue-backend-ruvis", "-p", "ruvue-css", "-p", "ruvue-compiler", "-p", "ruvue-view", "-p", "ruvue-web")
    run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "signatures")
    run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "cli", "mounted_api_is_project_independent")
