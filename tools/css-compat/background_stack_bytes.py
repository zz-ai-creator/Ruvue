"""Control with explicit 8-bit alpha, preserving the 50% diagnostic separately."""
from paint_triplet import Triplet
from background_stack import markup, css

fixture = Triplet('target/css-background-stack-bytes', markup, css.replace('rgb(255 0 0 / 50%)', '#ff000080'))

if __name__ == "__main__":
    fixture.run()
