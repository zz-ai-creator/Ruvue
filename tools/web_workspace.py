"""The same locked workspace tests run standalone or beside CSS on Actions."""


def check(run):
    import subprocess
    from pathlib import Path
    from api_lite_report import collect
    report = Path("target/lite-behavior.json")
    report.unlink(missing_ok=True)
    report.with_suffix(".log").unlink(missing_ok=True)
    result = run("cargo", "test", "--locked", "-p", "ruvue-runtime",
        "--test", "event_target", "--test", "standard_events",
        "--test", "web_members", "--test", "web_geometry", "--test", "resource_teardown",
        "--lib", "-p", "ruvue-build", "-p", "ruvue-backend-ruvis", "-p", "ruvue-css", "-p", "ruvue-compiler", "-p", "ruvue-view", "-p", "ruvue-web",
        "--", "--format", "pretty", "--color", "never", stdout=subprocess.PIPE)
    print(result.stdout.decode("utf8", errors="replace"))
    run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "signatures")
    run("cargo", "test", "--locked", "-p", "ruvue-cli", "--test", "cli", "mounted_api_is_project_independent")
    collect(result.stdout, report)
