from config import lab, setup, sp

group = setup("A")
group.mkdir()
sp.run(["cargo", "build", "--locked", "-p", "ruvue-cli"], cwd=lab.v, check=True)
from prep import cmd, prepare

prepare()
sp.run(cmd, cwd=lab.f, check=True)
