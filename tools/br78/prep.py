from lab import env, f, sp, t


def prepare():
    for p in ["rufluent", "rufluent-buttons", "rufluent-badges"]:
        out = sp.check_output(
            [t / "debug/ruvue.exe", "prepare", "-p", p, "--json"], cwd=f
        )
        assert b'"ok":true' in out.replace(b" ", b""), out[-300:]


cmd = ["cargo", "build", "--locked", "-p", "rufluent-buttons", "-p", "rufluent-badges"]
if __name__ == "__main__":
    env()
    prepare()
    sp.run(cmd, cwd=f, check=True)
