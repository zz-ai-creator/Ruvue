"""Control with explicit 8-bit alpha, preserving the 50% diagnostic separately."""
from background_stack import compare, markup, css

compare("target/css-background-stack-bytes",markup,
        css.replace("rgb(255 0 0 / 50%)", "#ff000080"))
