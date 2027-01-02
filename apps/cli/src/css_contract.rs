//! Frozen declaration probes. An observation is scoped to a single tag and value.
//! Rendering and interaction evidence live in the CSS gates, never inferred here.
use serde_json::{Value, json};

#[derive(Clone, Copy)]
enum ResultKind {
    Accepted(&'static [&'static str]),
    Rejected,
}

use ResultKind::*;

const WIDE: &[&str] = &["initial", "inherit", "unset", "revert", "revert-layer"];
const RESET: &[&str] = &["initial", "unset", "revert", "revert-layer"];
const INITIAL: &[&str] = &["initial", "revert", "revert-layer"];
const ROLLBACK: &[&str] = &["revert", "revert-layer"];

#[rustfmt::skip]
const PROBES: &[(&str, &str, &str, ResultKind)] = &[
    ("accent-color", "input", "red", Rejected),
    ("align-content", "div", "center", Accepted(WIDE)),
    ("align-items", "div", "center", Accepted(WIDE)),
    ("align-self", "div", "stretch", Accepted(WIDE)),
    ("alignment-baseline", "div", "middle", Rejected),
    ("all", "div", "unset", Rejected),
    ("animation", "div", "fade 1s", Accepted(WIDE)),
    ("animation-composition", "div", "add", Rejected),
    ("animation-delay", "div", "1s", Accepted(WIDE)),
    ("animation-direction", "div", "reverse", Accepted(WIDE)),
    ("animation-duration", "div", "1s", Accepted(WIDE)),
    ("animation-fill-mode", "div", "both", Accepted(WIDE)),
    ("animation-iteration-count", "div", "2", Accepted(WIDE)),
    ("animation-name", "div", "fade", Accepted(WIDE)),
    ("animation-play-state", "div", "paused", Accepted(WIDE)),
    ("animation-timing-function", "div", "ease", Accepted(WIDE)),
    ("animation-trigger", "div", "--trigger", Rejected),
    ("appearance", "button", "none", Accepted(ROLLBACK)),
    ("aspect-ratio", "div", "2 / 1", Accepted(WIDE)),
    ("backdrop-filter", "div", "blur(3px)", Accepted(RESET)),
    ("backface-visibility", "div", "hidden", Rejected),
    ("background", "div", "#123456", Accepted(RESET)),
    ("background-attachment", "div", "fixed", Rejected),
    ("background-blend-mode", "div", "multiply", Rejected),
    ("background-clip", "div", "content-box", Accepted(RESET)),
    ("background-color", "div", "rgba(0,0,0,0.5)", Accepted(WIDE)),
    ("background-image", "div", "linear-gradient(to right, red, transparent, blue)", Accepted(RESET)),
    ("background-origin", "div", "border-box", Rejected),
    ("background-position", "div", "center", Rejected),
    ("background-position-x", "div", "50%", Rejected),
    ("background-position-y", "div", "50%", Rejected),
    ("background-repeat", "div", "no-repeat", Accepted(ROLLBACK)),
    ("background-size", "div", "50% 50%", Rejected),
    ("baseline-shift", "div", "2px", Rejected),
    ("baseline-source", "div", "first", Rejected),
    ("block-size", "div", "4px", Accepted(WIDE)),
    ("border", "div", "1px solid #000", Accepted(RESET)),
    ("border-block", "div", "2px solid red", Accepted(RESET)),
    ("border-block-color", "div", "red", Accepted(RESET)),
    ("border-block-end", "div", "2px solid red", Accepted(RESET)),
    ("border-block-end-color", "div", "red", Accepted(RESET)),
    ("border-block-end-style", "div", "solid", Accepted(RESET)),
    ("border-block-end-width", "div", "3px", Accepted(RESET)),
    ("border-block-start", "div", "2px solid red", Accepted(RESET)),
    ("border-block-start-color", "div", "red", Accepted(RESET)),
    ("border-block-start-style", "div", "solid", Accepted(RESET)),
    ("border-block-start-width", "div", "3px", Accepted(RESET)),
    ("border-block-style", "div", "solid", Accepted(RESET)),
    ("border-block-width", "div", "3px", Accepted(RESET)),
    ("border-bottom", "div", "1px solid #000", Accepted(RESET)),
    ("border-bottom-color", "div", "red", Accepted(RESET)),
    ("border-bottom-left-radius", "div", "4px", Accepted(RESET)),
    ("border-bottom-right-radius", "div", "4px", Accepted(RESET)),
    ("border-bottom-style", "div", "solid", Accepted(RESET)),
    ("border-bottom-width", "div", "3px", Accepted(RESET)),
    ("border-collapse", "div", "collapse", Rejected),
    ("border-color", "div", "#123456", Accepted(RESET)),
    ("border-end-end-radius", "div", "4px", Accepted(RESET)),
    ("border-end-start-radius", "div", "4px", Accepted(RESET)),
    ("border-image", "div", "linear-gradient(red,blue) 10", Rejected),
    ("border-image-outset", "div", "2px", Rejected),
    ("border-image-repeat", "div", "round", Rejected),
    ("border-image-slice", "div", "30%", Rejected),
    ("border-image-source", "div", "none", Rejected),
    ("border-image-width", "div", "2px", Rejected),
    ("border-inline", "div", "2px solid red", Accepted(RESET)),
    ("border-inline-color", "div", "red", Accepted(RESET)),
    ("border-inline-end", "div", "2px solid red", Accepted(RESET)),
    ("border-inline-end-color", "div", "red", Accepted(RESET)),
    ("border-inline-end-style", "div", "solid", Accepted(RESET)),
    ("border-inline-end-width", "div", "3px", Accepted(RESET)),
    ("border-inline-start", "div", "2px solid red", Accepted(RESET)),
    ("border-inline-start-color", "div", "red", Accepted(RESET)),
    ("border-inline-start-style", "div", "solid", Accepted(RESET)),
    ("border-inline-start-width", "div", "3px", Accepted(RESET)),
    ("border-inline-style", "div", "solid", Accepted(RESET)),
    ("border-inline-width", "div", "3px", Accepted(RESET)),
    ("border-left", "div", "1px solid #000", Accepted(RESET)),
    ("border-left-color", "div", "red", Accepted(RESET)),
    ("border-left-style", "div", "solid", Accepted(RESET)),
    ("border-left-width", "div", "3px", Accepted(RESET)),
    ("border-radius", "div", "6px", Accepted(RESET)),
    ("border-right", "div", "1px solid #000", Accepted(RESET)),
    ("border-right-color", "div", "red", Accepted(RESET)),
    ("border-right-style", "div", "solid", Accepted(RESET)),
    ("border-right-width", "div", "3px", Accepted(RESET)),
    ("border-shape", "div", "initial", Rejected),
    ("border-spacing", "div", "10px", Rejected),
    ("border-start-end-radius", "div", "4px", Accepted(RESET)),
    ("border-start-start-radius", "div", "4px", Accepted(RESET)),
    ("border-style", "div", "solid", Accepted(RESET)),
    ("border-top", "div", "1px solid #000", Accepted(RESET)),
    ("border-top-color", "div", "red", Accepted(RESET)),
    ("border-top-left-radius", "div", "4px", Accepted(RESET)),
    ("border-top-right-radius", "div", "4px", Accepted(RESET)),
    ("border-top-style", "div", "solid", Accepted(RESET)),
    ("border-top-width", "div", "3px", Accepted(RESET)),
    ("border-width", "div", "1px", Accepted(RESET)),
    ("bottom", "div", "0", Accepted(WIDE)),
    ("box-decoration-break", "div", "clone", Rejected),
    ("box-shadow", "div", "0 2px 4px #000", Accepted(RESET)),
    ("box-sizing", "div", "border-box", Accepted(WIDE)),
    ("break-after", "div", "avoid", Rejected),
    ("break-before", "div", "avoid", Rejected),
    ("break-inside", "div", "avoid", Rejected),
    ("caption-side", "div", "bottom", Rejected),
    ("caret", "div", "red", Rejected),
    ("caret-animation", "text", "manual", Rejected),
    ("caret-color", "textarea", "red", Rejected),
    ("caret-shape", "text", "block", Rejected),
    ("clear", "div", "both", Accepted(ROLLBACK)),
    ("clip-path", "div", "inset(2px)", Accepted(RESET)),
    ("clip-rule", "div", "evenodd", Rejected),
    ("color", "text", "#123456", Accepted(WIDE)),
    ("color-interpolation", "div", "sRGB", Rejected),
    ("color-interpolation-filters", "div", "sRGB", Rejected),
    ("color-scheme", "div", "dark", Accepted(ROLLBACK)),
    ("column-count", "div", "2", Rejected),
    ("column-fill", "div", "balance", Rejected),
    ("column-gap", "div", "4px", Accepted(WIDE)),
    ("column-height", "div", "10px", Rejected),
    ("column-rule", "div", "1px solid red", Rejected),
    ("column-rule-color", "div", "red", Rejected),
    ("column-rule-style", "div", "solid", Rejected),
    ("column-rule-width", "div", "10px", Rejected),
    ("column-span", "div", "all", Rejected),
    ("column-width", "div", "10px", Rejected),
    ("column-wrap", "div", "nowrap", Rejected),
    ("columns", "div", "2", Rejected),
    ("contain", "div", "paint", Accepted(WIDE)),
    ("contain-intrinsic-block-size", "div", "4px", Rejected),
    ("contain-intrinsic-height", "div", "10px", Rejected),
    ("contain-intrinsic-inline-size", "div", "4px", Rejected),
    ("contain-intrinsic-size", "div", "4px", Rejected),
    ("contain-intrinsic-width", "div", "10px", Rejected),
    ("container", "div", "sample / inline-size", Rejected),
    ("container-name", "div", "sample", Rejected),
    ("container-type", "div", "size", Rejected),
    ("content", "div", "\"sample\"", Rejected),
    ("content-visibility", "div", "hidden", Rejected),
    ("corner-block-end-shape", "div", "bevel", Rejected),
    ("corner-block-start-shape", "div", "bevel", Rejected),
    ("corner-bottom-left-shape", "div", "bevel", Rejected),
    ("corner-bottom-right-shape", "div", "bevel", Rejected),
    ("corner-bottom-shape", "div", "bevel", Rejected),
    ("corner-end-end-shape", "div", "bevel", Rejected),
    ("corner-end-start-shape", "div", "bevel", Rejected),
    ("corner-inline-end-shape", "div", "bevel", Rejected),
    ("corner-inline-start-shape", "div", "bevel", Rejected),
    ("corner-left-shape", "div", "bevel", Rejected),
    ("corner-right-shape", "div", "bevel", Rejected),
    ("corner-shape", "div", "bevel", Rejected),
    ("corner-start-end-shape", "div", "bevel", Rejected),
    ("corner-start-start-shape", "div", "bevel", Rejected),
    ("corner-top-left-shape", "div", "bevel", Rejected),
    ("corner-top-right-shape", "div", "bevel", Rejected),
    ("corner-top-shape", "div", "bevel", Rejected),
    ("counter-increment", "div", "sample", Rejected),
    ("counter-reset", "div", "sample", Rejected),
    ("counter-set", "div", "sample", Rejected),
    ("cursor", "div", "crosshair", Accepted(WIDE)),
    ("cx", "div", "10px", Rejected),
    ("cy", "div", "10px", Rejected),
    ("d", "div", "path(\"M0 0 L10 10\")", Accepted(ROLLBACK)),
    ("direction", "div", "rtl", Accepted(ROLLBACK)),
    ("display", "div", "none", Accepted(ROLLBACK)),
    ("dominant-baseline", "div", "middle", Rejected),
    ("dynamic-range-limit", "div", "standard", Rejected),
    ("empty-cells", "div", "hidden", Rejected),
    ("fill", "div", "red", Rejected),
    ("fill-opacity", "div", "0.5", Rejected),
    ("fill-rule", "div", "evenodd", Rejected),
    ("filter", "div", "invert(100%)", Accepted(RESET)),
    ("flex", "div", "1", Accepted(WIDE)),
    ("flex-basis", "div", "12px", Accepted(WIDE)),
    ("flex-direction", "div", "column", Accepted(WIDE)),
    ("flex-flow", "div", "column wrap", Accepted(WIDE)),
    ("flex-grow", "div", "1", Accepted(WIDE)),
    ("flex-line-count", "div", "2", Accepted(ROLLBACK)),
    ("flex-shrink", "div", "0", Accepted(WIDE)),
    ("flex-wrap", "div", "wrap", Accepted(WIDE)),
    ("float", "div", "left", Accepted(ROLLBACK)),
    ("flood-color", "div", "red", Rejected),
    ("flood-opacity", "div", "0.5", Rejected),
    ("font", "text", "bold 16px Arial", Accepted(WIDE)),
    ("font-family", "text", "Arial", Accepted(WIDE)),
    ("font-feature-settings", "text", "\"kern\" 1", Accepted(WIDE)),
    ("font-kerning", "text", "none", Accepted(WIDE)),
    ("font-language-override", "text", "\"TRK\"", Rejected),
    ("font-optical-sizing", "text", "auto", Rejected),
    ("font-palette", "text", "dark", Rejected),
    ("font-size", "text", "16px", Accepted(WIDE)),
    ("font-size-adjust", "text", "0.5", Rejected),
    ("font-style", "text", "italic", Accepted(WIDE)),
    ("font-synthesis", "text", "none", Rejected),
    ("font-synthesis-small-caps", "text", "none", Rejected),
    ("font-synthesis-style", "text", "none", Rejected),
    ("font-synthesis-weight", "text", "none", Rejected),
    ("font-variant", "text", "small-caps", Accepted(WIDE)),
    ("font-variant-alternates", "text", "historical-forms", Accepted(WIDE)),
    ("font-variant-caps", "text", "small-caps", Accepted(WIDE)),
    ("font-variant-east-asian", "text", "ruby", Accepted(WIDE)),
    ("font-variant-emoji", "text", "emoji", Rejected),
    ("font-variant-ligatures", "text", "none", Accepted(WIDE)),
    ("font-variant-numeric", "text", "tabular-nums", Accepted(WIDE)),
    ("font-variant-position", "text", "super", Rejected),
    ("font-variation-settings", "text", "\"wght\" 550", Accepted(WIDE)),
    ("font-weight", "text", "600", Accepted(WIDE)),
    ("forced-color-adjust", "div", "none", Rejected),
    ("frame-sizing", "div", "initial", Rejected),
    ("gap", "div", "normal", Accepted(WIDE)),
    ("grid", "div", "10px / 20px", Accepted(WIDE)),
    ("grid-area", "div", "1 / 1 / 2 / 2", Accepted(WIDE)),
    ("grid-auto-columns", "div", "20px", Accepted(WIDE)),
    ("grid-auto-flow", "div", "row", Accepted(WIDE)),
    ("grid-auto-rows", "div", "20px", Accepted(WIDE)),
    ("grid-column", "div", "1 / 2", Accepted(WIDE)),
    ("grid-column-end", "div", "2", Accepted(WIDE)),
    ("grid-column-start", "div", "2", Accepted(WIDE)),
    ("grid-row", "div", "1", Accepted(WIDE)),
    ("grid-row-end", "div", "2", Accepted(WIDE)),
    ("grid-row-start", "div", "2", Accepted(WIDE)),
    ("grid-template", "div", "10px / 20px", Accepted(WIDE)),
    ("grid-template-areas", "div", "\"a b\"", Accepted(WIDE)),
    ("grid-template-columns", "div", "1fr 1fr", Accepted(WIDE)),
    ("grid-template-rows", "div", "20px 30px", Accepted(WIDE)),
    ("hanging-punctuation", "div", "first", Rejected),
    ("height", "div", "20px", Accepted(WIDE)),
    ("hyphenate-character", "div", "\"-\"", Rejected),
    ("hyphenate-limit-chars", "div", "6", Rejected),
    ("hyphens", "div", "auto", Rejected),
    ("image-orientation", "div", "none", Rejected),
    ("image-rendering", "div", "pixelated", Rejected),
    ("initial-letter", "div", "2", Rejected),
    ("inline-size", "div", "4px", Accepted(WIDE)),
    ("inset", "div", "2px", Accepted(WIDE)),
    ("inset-block", "div", "4px", Accepted(WIDE)),
    ("inset-block-end", "div", "4px", Accepted(WIDE)),
    ("inset-block-start", "div", "4px", Accepted(WIDE)),
    ("inset-inline", "div", "4px", Accepted(WIDE)),
    ("inset-inline-end", "div", "4px", Accepted(WIDE)),
    ("inset-inline-start", "div", "4px", Accepted(WIDE)),
    ("interactivity", "div", "inert", Rejected),
    ("interest-delay", "div", "1s", Rejected),
    ("interest-delay-end", "div", "1s", Rejected),
    ("interest-delay-start", "div", "1s", Rejected),
    ("isolation", "div", "isolate", Rejected),
    ("justify-content", "div", "space-between", Accepted(WIDE)),
    ("justify-items", "div", "center", Accepted(WIDE)),
    ("justify-self", "div", "center", Accepted(WIDE)),
    ("left", "div", "0", Accepted(WIDE)),
    ("letter-spacing", "text", "1px", Accepted(WIDE)),
    ("lighting-color", "div", "red", Rejected),
    ("line-break", "div", "strict", Accepted(WIDE)),
    ("line-clamp", "div", "2", Rejected),
    ("line-height", "text", "20px", Accepted(WIDE)),
    ("list-style", "div", "square", Rejected),
    ("list-style-image", "div", "none", Rejected),
    ("list-style-position", "div", "inside", Rejected),
    ("list-style-type", "li", "square", Rejected),
    ("margin", "div", "max(1q,min(2pc,4px))", Accepted(WIDE)),
    ("margin-block", "div", "4px", Accepted(WIDE)),
    ("margin-block-end", "div", "4px", Accepted(WIDE)),
    ("margin-block-start", "div", "4px", Accepted(WIDE)),
    ("margin-bottom", "div", "2px", Accepted(WIDE)),
    ("margin-inline", "div", "4px", Accepted(WIDE)),
    ("margin-inline-end", "div", "4px", Accepted(WIDE)),
    ("margin-inline-start", "div", "4px", Accepted(WIDE)),
    ("margin-left", "div", "2px", Accepted(WIDE)),
    ("margin-right", "div", "2px", Accepted(WIDE)),
    ("margin-top", "div", "2px", Accepted(WIDE)),
    ("marker", "div", "none", Rejected),
    ("marker-end", "div", "none", Rejected),
    ("marker-mid", "div", "none", Rejected),
    ("marker-start", "div", "none", Rejected),
    ("mask", "div", "radial-gradient(ellipse 50% 50%,black,transparent)", Accepted(RESET)),
    ("mask-border", "div", "linear-gradient(red,blue) 10", Rejected),
    ("mask-border-mode", "div", "luminance", Rejected),
    ("mask-border-outset", "div", "2px", Rejected),
    ("mask-border-repeat", "div", "round", Rejected),
    ("mask-border-slice", "div", "30%", Rejected),
    ("mask-border-source", "div", "none", Rejected),
    ("mask-border-width", "div", "2px", Rejected),
    ("mask-clip", "div", "padding-box", Rejected),
    ("mask-composite", "div", "intersect", Rejected),
    ("mask-image", "div", "radial-gradient(circle at bottom 6px right 6px, transparent 6.75px, white 7.25px)", Accepted(RESET)),
    ("mask-mode", "div", "alpha", Rejected),
    ("mask-origin", "div", "padding-box", Rejected),
    ("mask-position", "div", "50%", Rejected),
    ("mask-repeat", "div", "no-repeat", Rejected),
    ("mask-size", "div", "4px", Rejected),
    ("mask-type", "div", "alpha", Rejected),
    ("math-depth", "div", "2", Rejected),
    ("math-style", "div", "compact", Rejected),
    ("max-block-size", "div", "4px", Accepted(WIDE)),
    ("max-height", "div", "100%", Accepted(WIDE)),
    ("max-inline-size", "div", "4px", Accepted(WIDE)),
    ("max-width", "div", "90vw", Accepted(WIDE)),
    ("min-block-size", "div", "4px", Accepted(WIDE)),
    ("min-height", "div", "10vh", Accepted(WIDE)),
    ("min-inline-size", "div", "4px", Accepted(WIDE)),
    ("min-width", "div", "2rem", Accepted(WIDE)),
    ("mix-blend-mode", "div", "multiply", Accepted(RESET)),
    ("object-fit", "img", "contain", Accepted(ROLLBACK)),
    ("object-position", "img", "left top", Accepted(ROLLBACK)),
    ("offset", "div", "path(\"M0 0 L10 10\")", Rejected),
    ("offset-anchor", "div", "center", Rejected),
    ("offset-distance", "div", "20%", Rejected),
    ("offset-path", "div", "none", Accepted(ROLLBACK)),
    ("offset-position", "div", "50%", Rejected),
    ("offset-rotate", "div", "20deg", Accepted(WIDE)),
    ("opacity", "div", "0.5", Accepted(RESET)),
    ("order", "div", "2", Rejected),
    ("orphans", "div", "2", Rejected),
    ("outline", "div", "0", Accepted(WIDE)),
    ("outline-color", "div", "red", Accepted(WIDE)),
    ("outline-offset", "button", "0px", Accepted(WIDE)),
    ("outline-style", "div", "solid", Accepted(WIDE)),
    ("outline-width", "div", "2px", Accepted(WIDE)),
    ("overflow", "div", "hidden", Accepted(ROLLBACK)),
    ("overflow-anchor", "div", "none", Rejected),
    ("overflow-block", "div", "auto", Accepted(ROLLBACK)),
    ("overflow-clip-margin", "div", "10px", Rejected),
    ("overflow-inline", "div", "hidden", Accepted(ROLLBACK)),
    ("overflow-wrap", "text", "anywhere", Accepted(WIDE)),
    ("overflow-x", "div", "scroll", Accepted(ROLLBACK)),
    ("overflow-y", "div", "auto", Accepted(ROLLBACK)),
    ("overscroll-behavior", "div", "contain", Accepted(WIDE)),
    ("overscroll-behavior-block", "div", "contain", Rejected),
    ("overscroll-behavior-inline", "div", "contain", Rejected),
    ("overscroll-behavior-x", "div", "contain", Accepted(WIDE)),
    ("overscroll-behavior-y", "div", "contain", Accepted(WIDE)),
    ("padding", "div", "clamp(2px,1cm,3in)", Accepted(WIDE)),
    ("padding-block", "div", "4px", Accepted(WIDE)),
    ("padding-block-end", "div", "4px", Accepted(WIDE)),
    ("padding-block-start", "div", "4px", Accepted(WIDE)),
    ("padding-bottom", "div", "2px", Accepted(WIDE)),
    ("padding-inline", "div", "4px", Accepted(WIDE)),
    ("padding-inline-end", "div", "4px", Accepted(WIDE)),
    ("padding-inline-start", "div", "4px", Accepted(WIDE)),
    ("padding-left", "div", "2px", Accepted(WIDE)),
    ("padding-right", "div", "2px", Accepted(WIDE)),
    ("padding-top", "div", "2px", Accepted(WIDE)),
    ("page", "div", "sample", Rejected),
    ("paint-order", "div", "stroke fill", Rejected),
    ("path-length", "div", "2", Rejected),
    ("perspective", "div", "400px", Rejected),
    ("perspective-origin", "div", "50%", Rejected),
    ("place-content", "div", "space-between center", Accepted(WIDE)),
    ("place-items", "div", "center end", Accepted(WIDE)),
    ("place-self", "div", "auto", Accepted(WIDE)),
    ("pointer-events", "div", "none", Accepted(WIDE)),
    ("position", "div", "relative", Accepted(ROLLBACK)),
    ("print-color-adjust", "div", "exact", Rejected),
    ("quotes", "div", "\"[\" \"]\"", Rejected),
    ("r", "div", "10px", Rejected),
    ("reading-flow", "div", "initial", Rejected),
    ("reading-order", "div", "2", Rejected),
    ("resize", "textarea", "none", Accepted(ROLLBACK)),
    ("right", "div", "0", Accepted(WIDE)),
    ("rotate", "div", ".25turn", Accepted(ROLLBACK)),
    ("row-gap", "div", "4px", Accepted(WIDE)),
    ("ruby-align", "div", "center", Rejected),
    ("ruby-overhang", "div", "none", Rejected),
    ("ruby-position", "div", "under", Rejected),
    ("rx", "div", "10px", Rejected),
    ("ry", "div", "10px", Rejected),
    ("scale", "div", "125%", Accepted(ROLLBACK)),
    ("scroll-axis-lock", "div", "initial", Rejected),
    ("scroll-behavior", "div", "smooth", Rejected),
    ("scroll-margin", "div", "6px", Rejected),
    ("scroll-margin-block", "div", "6px", Rejected),
    ("scroll-margin-block-end", "div", "6px", Rejected),
    ("scroll-margin-block-start", "div", "6px", Rejected),
    ("scroll-margin-bottom", "div", "6px", Rejected),
    ("scroll-margin-inline", "div", "6px", Rejected),
    ("scroll-margin-inline-end", "div", "6px", Rejected),
    ("scroll-margin-inline-start", "div", "6px", Rejected),
    ("scroll-margin-left", "div", "6px", Rejected),
    ("scroll-margin-right", "div", "6px", Rejected),
    ("scroll-margin-top", "div", "6px", Rejected),
    ("scroll-marker-group", "div", "after", Rejected),
    ("scroll-padding", "div", "6px", Rejected),
    ("scroll-padding-block", "div", "6px", Rejected),
    ("scroll-padding-block-end", "div", "6px", Rejected),
    ("scroll-padding-block-start", "div", "6px", Rejected),
    ("scroll-padding-bottom", "div", "6px", Rejected),
    ("scroll-padding-inline", "div", "6px", Rejected),
    ("scroll-padding-inline-end", "div", "6px", Rejected),
    ("scroll-padding-inline-start", "div", "6px", Rejected),
    ("scroll-padding-left", "div", "6px", Rejected),
    ("scroll-padding-right", "div", "6px", Rejected),
    ("scroll-padding-top", "div", "6px", Rejected),
    ("scroll-snap-align", "div", "center", Rejected),
    ("scroll-snap-stop", "div", "always", Rejected),
    ("scroll-snap-type", "div", "x mandatory", Rejected),
    ("scroll-target-group", "div", "none", Rejected),
    ("scrollbar-color", "div", "red blue", Rejected),
    ("scrollbar-gutter", "div", "stable", Rejected),
    ("scrollbar-width", "div", "thin", Accepted(ROLLBACK)),
    ("shape-image-threshold", "div", "0.5", Rejected),
    ("shape-margin", "div", "10px", Rejected),
    ("shape-outside", "div", "circle(50%)", Rejected),
    ("shape-rendering", "div", "crispEdges", Rejected),
    ("stop-color", "div", "red", Rejected),
    ("stop-opacity", "div", "0.5", Rejected),
    ("stroke", "div", "red", Rejected),
    ("stroke-dasharray", "div", "4 2", Rejected),
    ("stroke-dashoffset", "div", "10px", Rejected),
    ("stroke-linecap", "div", "round", Rejected),
    ("stroke-linejoin", "div", "round", Rejected),
    ("stroke-miterlimit", "div", "6", Rejected),
    ("stroke-opacity", "div", "0.5", Rejected),
    ("stroke-width", "div", "10px", Rejected),
    ("tab-size", "div", "4px", Rejected),
    ("table-layout", "div", "fixed", Rejected),
    ("text-align", "text", "center", Accepted(WIDE)),
    ("text-align-last", "text", "center", Rejected),
    ("text-anchor", "text", "middle", Rejected),
    ("text-autospace", "text", "none", Rejected),
    ("text-autospace-size", "text", "4px", Rejected),
    ("text-box", "text", "trim-both", Rejected),
    ("text-box-edge", "text", "cap alphabetic", Rejected),
    ("text-box-trim", "text", "trim-both", Rejected),
    ("text-combine-upright", "text", "all", Rejected),
    ("text-decoration", "text", "underline", Accepted(ROLLBACK)),
    ("text-decoration-color", "text", "red", Accepted(ROLLBACK)),
    ("text-decoration-inset", "text", "10px", Rejected),
    ("text-decoration-line", "text", "underline", Accepted(ROLLBACK)),
    ("text-decoration-skip-ink", "text", "none", Rejected),
    ("text-decoration-skip-spaces", "text", "initial", Rejected),
    ("text-decoration-style", "text", "wavy", Rejected),
    ("text-decoration-thickness", "text", "10px", Rejected),
    ("text-emphasis", "text", "filled circle", Rejected),
    ("text-emphasis-color", "text", "red", Rejected),
    ("text-emphasis-position", "text", "under", Rejected),
    ("text-emphasis-style", "text", "filled circle", Rejected),
    ("text-fit", "text", "initial", Rejected),
    ("text-indent", "text", "4px", Rejected),
    ("text-justify", "text", "inter-word", Rejected),
    ("text-orientation", "text", "upright", Rejected),
    ("text-overflow", "text", "ellipsis", Accepted(ROLLBACK)),
    ("text-rendering", "text", "geometricPrecision", Rejected),
    ("text-shadow", "text", "1px 2px 3px red", Rejected),
    ("text-transform", "text", "uppercase", Accepted(WIDE)),
    ("text-underline-offset", "text", "3px", Rejected),
    ("text-underline-position", "text", "under", Rejected),
    ("text-wrap", "text", "wrap", Accepted(INITIAL)),
    ("text-wrap-mode", "text", "nowrap", Accepted(INITIAL)),
    ("text-wrap-style", "text", "balance", Rejected),
    ("timeline-trigger", "div", "initial", Rejected),
    ("timeline-trigger-activation-range", "div", "initial", Rejected),
    ("timeline-trigger-activation-range-end", "div", "initial", Rejected),
    ("timeline-trigger-activation-range-start", "div", "initial", Rejected),
    ("timeline-trigger-active-range", "div", "initial", Rejected),
    ("timeline-trigger-active-range-end", "div", "initial", Rejected),
    ("timeline-trigger-active-range-start", "div", "initial", Rejected),
    ("timeline-trigger-name", "div", "--trigger", Rejected),
    ("timeline-trigger-source", "div", "view()", Rejected),
    ("top", "div", "2px", Accepted(WIDE)),
    ("touch-action", "div", "none", Rejected),
    ("transform", "div", "rotate(100grad)", Accepted(ROLLBACK)),
    ("transform-box", "div", "fill-box", Rejected),
    ("transform-origin", "div", "top left", Accepted(ROLLBACK)),
    ("transform-style", "div", "preserve-3d", Rejected),
    ("transition", "div", "opacity 200ms", Accepted(RESET)),
    ("transition-behavior", "div", "allow-discrete", Rejected),
    ("transition-delay", "div", "1s", Accepted(RESET)),
    ("transition-duration", "div", "1s", Accepted(RESET)),
    ("transition-property", "div", "opacity", Accepted(RESET)),
    ("transition-timing-function", "div", "linear", Accepted(RESET)),
    ("translate", "div", "0 0.5px", Accepted(ROLLBACK)),
    ("trigger-scope", "div", "--trigger", Rejected),
    ("unicode-bidi", "div", "isolate", Rejected),
    ("user-select", "text", "text", Accepted(WIDE)),
    ("vector-effect", "div", "non-scaling-stroke", Rejected),
    ("vertical-align", "text", "middle", Accepted(WIDE)),
    ("view-transition-class", "div", "sample", Rejected),
    ("view-transition-group", "div", "nearest", Rejected),
    ("view-transition-name", "div", "sample", Rejected),
    ("view-transition-scope", "div", "initial", Rejected),
    ("visibility", "div", "hidden", Accepted(WIDE)),
    ("white-space", "text", "nowrap", Accepted(ROLLBACK)),
    ("white-space-collapse", "div", "preserve", Rejected),
    ("widows", "div", "2", Rejected),
    ("width", "div", "2em", Accepted(WIDE)),
    ("will-change", "div", "opacity", Accepted(RESET)),
    ("window-drag", "div", "none", Rejected),
    ("word-break", "text", "break-all", Accepted(WIDE)),
    ("word-spacing", "text", "3px", Accepted(WIDE)),
    ("word-wrap", "text", "break-word", Accepted(WIDE)),
    ("writing-mode", "div", "vertical-rl", Rejected),
    ("x", "div", "10px", Rejected),
    ("y", "div", "10px", Rejected),
    ("z-index", "div", "2", Accepted(ROLLBACK)),
    ("zoom", "div", "1.5", Rejected),
];

pub(crate) fn index() -> Value {
    json!({
        "scope":"single-declaration",
        "count":PROBES.len(),
        "lookup":"ruvue capabilities --json",
        "evidence":["parse","cascade","layout","paint","interaction","visual"],
        "states":["standard","partial","native","unsupported"]
    })
}

pub(crate) fn tag_ref(tag: &str) -> Value {
    json!({"lookup":"cssContract.probes","sampleTag":tag,
        "samples":PROBES.iter().filter(|r| r.1==tag).count()})
}

// A gate names a separate, scoped fixture. Even a passing family-level
// fixture cannot certify every value of a property or an untested stage.
fn stages(property: &str, accepted: bool) -> Value {
    let mut evidence = json!({"parse":"tools/css-compat/properties.py","cascade":null,
        "layout":null,"paint":null,"interaction":null,"visual":null});
    if accepted {
        let fixture = match property {
            "padding" | "padding-left" | "gap" => Some("tools/css-compat/spacing_keywords.py"),
            "width" | "height" => Some("tools/css-compat/dimension_inherit.py"),
            "border-top" | "border-bottom" | "border-inline" | "border-block" => {
                Some("tools/css-compat/edges.py")
            }
            "pointer-events" => {
                evidence["interaction"] = json!("tools/css-compat/pointer_events.py");
                evidence["cascade"] = evidence["interaction"].clone();
                None
            }
            _ => None,
        };
        if let Some(path) = fixture {
            for stage in ["cascade", "layout", "visual"] {
                evidence[stage] = json!(path);
            }
            if property.starts_with("border-") {
                evidence["paint"] = json!(path);
            }
        }
    }
    evidence
}

/// One row per spelling. A probe is evidence about a single fixture, never a general grant.
pub(crate) fn registry(cap: &Value) -> Value {
    use ruvue_compiler::properties::*;
    let mut rows = serde_json::Map::new();
    for (index, (name, ..)) in PROBES.iter().enumerate() {
        assert!(
            rows.insert((*name).into(), json!({"probe":index}))
                .is_none()
        );
    }
    for &(name, canonical) in DECLARATION_ALIASES.iter().chain(LOGICAL_SIZES) {
        rows.entry(name).or_insert_with(|| json!({}))["declarationKey"] = canonical.into();
    }
    for (name, spec) in INLINE_PROPERTIES.iter().map(|p| (p.name, p)).chain(
        INLINE_ALIASES
            .iter()
            .map(|&(name, slot)| (name, inline_property(slot).unwrap())),
    ) {
        let row = rows.entry(name).or_insert_with(|| json!({}));
        row["inlineSlot"] = spec.name.into();
        row["boundString"] = spec.string.into();
        row["valueKind"] = format!("{:?}", spec.kind).into();
        row["impact"] = format!("{:?}", spec.impact).into();
    }
    for (field, list) in [
        ("animation", &cap["cssLite"]["animations"]),
        ("transition", &cap["cssLite"]["transitions"]),
        (
            "scalar",
            &cap["rustView"]["customPropertyBindings"]["targets"],
        ),
    ] {
        for name in list.as_array().unwrap() {
            rows.entry(name.as_str().unwrap())
                .or_insert_with(|| json!({}))[field] = true.into();
        }
    }
    rows.insert("--*".into(), json!({"customFamily":true}));
    json!({"grantsAccess":false,"probeSource":"cssContract.probes","properties":rows})
}

pub(crate) fn contract() -> Value {
    let mut contract = index();
    contract["probes"] = Value::Array(
        PROBES
            .iter()
            .map(|&(property, tag, value, kind)| {
                let accepted = matches!(kind, Accepted(_));
                let mut probe = json!({
                    "property": property,
                    "tag": tag,
                    "value": value,
                    "state": if accepted { "partial" } else { "unsupported" },
                    "stageGates": stages(property, accepted)
                });
                match kind {
                    Accepted(words) => {
                        probe["outcome"] = json!("accepted");
                        probe["wideAccepted"] = json!(words);
                    }
                    Rejected => {
                        probe["outcome"] = json!(if matches!(value, "initial" | "unset") {
                            "reset-rejected"
                        } else {
                            "rejected"
                        });
                        probe["diagnostic"] = json!("RV9001");
                    }
                }
                probe
            })
            .collect(),
    );
    contract
}

/// High-level feature summary. Probe outcomes are maintained separately.
pub(crate) fn summary() -> Value {
    let mut css = json!({
        "parser": "cssparser",
        "selectorLists": true,
        "selectors": [
            "element",
            "class",
            "compound",
            "descendant",
            ":root"
        ],
        "stylesheets": {
            "blocks": [
                "global",
                "scoped"
            ],
            "multiple": true,
            "src": true,
            "imports": [
                "relative",
                "package"
            ],
            "exports": "package.metadata.ruvue.styles",
            "priority": [
                "specificity",
                "source-order",
                "inline"
            ],
            "important": true,
            "layers": true,
            "scopeEscapes": [
                ":deep()",
                ":global()"
            ]
        },
        "bindings": {
            "class": [
                "string",
                "object",
                "array"
            ],
            "style": [
                "literal",
                "string",
                "object",
                "array",
                "null"
            ]
        },
        "pseudoClasses": [
            "hover",
            "active",
            "focus",
            "focus-visible",
            "focus-within",
            "disabled"
        ],
        "media": [
            "min-width",
            "max-width",
            "prefers-reduced-motion"
        ],
        "units": [
            "px",
            "%",
            "rem",
            "vw",
            "vh"
        ]
    });
    css["documentCascade"] = json!({
        "order":["html", "body"], "remRoot":"html", "independentLayout":true
    });
    css["fixedLengths"] = json!(["px", "in", "cm", "mm", "q", "pt", "pc"]);
    css["angles"] = json!(["deg", "grad", "rad", "turn"]);
    css["staticMath"] = json!(ruvue_backend_ruvis::STATIC_MATH_FUNCTIONS);
    css["layoutShorthands"] = json!([
        "place-items",
        "place-content",
        "place-self",
        "flex-flow",
        "gap"
    ]);
    css["gridGapAliases"] = json!(["grid-gap", "grid-row-gap", "grid-column-gap"]);
    css["individualTransforms"] =
        json!({"order":["translate","rotate","scale","transform"],"dimensions":2,"shear":false});
    css["interaction"] = json!({
        "cursor":["auto","default","pointer","text","grab","grabbing","crosshair","move","col-resize","row-resize","ew-resize","ns-resize","not-allowed","no-drop","none"],
        "userSelect":{"target":"scene-text","values":["auto","text","none"]},
        "overscrollBehavior":{"scope":"wheel-chain-both-axes","independentAxesRequires":"scroll-chain-axes=1","boundaryFeedbackRequires":"scroll-chain-axes=1","boundaryFeedback":"logical deltas, no platform drawing","values":["auto","contain","none"]},
        "appearance":["button","checkbox","radio","progress","select-indicator"]
    });
    css["fontRelativeLengths"] = json!(["em", "rem"]);
    css["displayContents"] = json!({
        "scope":"fixed display on non-root containers",
        "verified":["nested flex children","grid children","inheritance","source selectors","v-show"],
        "limitations":["no dynamic switching between contents and a box","no replaced controls","no inline formatting context"]
    });
    css["detailsContent"] = json!({
        "selector":"details::details-content",
        "layout":"generated box for body children after summary",
        "selectors":"source tree",
        "verifiedInheritance":["font-size","color","custom properties"],
        "limitations":["no discrete collapse transition","no dynamic display:contents switching","inactive rules can retain an unstyled box"]
    });
    css["startingStyle"] = json!({
        "syntax":["top-level","nested"],"entry":["mount","own or ancestor display:none to visible"],
        "registry":["opacity","scale","rotate","translate","transform"],
        "legacy":["opacity","independent scale, rotate and absolute translate with common timing"],
        "tracks":["opacity","scale","rotate","translate","transform"],
        "limitations":["hosts without motion-tracks 1 require zero delay and no combined transform list","no discrete display transitions"]
    });
    css["fontShorthand"] = json!({
        "prefix":["normal","italic","small-caps","bold","integer weight 1-1000"],
        "size":"positive supported length or percentage",
        "lineHeight":"normal, positive number, length or percentage",
        "family":"quoted names or identifier lists",
        "limitations":["system font keywords","relative weights","font stretch"]
    });
    css["fontPercentages"] = json!(["font-size", "line-height"]);
    css["logicalSelectorAtoms"] = json!([
        "type",
        "class",
        "static-attribute",
        ":root",
        "universal",
        "compound"
    ]);
    css["staticAttributes"] = json!({"operators":["=","~=","|=","^=","$=","*="],"flags":["i","s"],"values":"ASCII word, hyphen, underscore or empty"});
    css["selectorFunctions"] = json!({"compound":[":is",":where",":not"],"depth":16});
    css["liveRelations"] = json!({
        "operators":[":checked",":has(compound)",":has(> compound)","+", "~"],
        "sources":["type","class","static-attribute","input:checked"],
        "maxPredicates":10,"projectedRows":true
    });
    css["elementPredicates"] = json!({
        "editors":[":read-only",":read-write","[readonly]"],
        "dialogs":[":modal",":open",":popover-open"],
        "controls":[":enabled"],"links":[":any-link"],"language":"inherited literal :lang with subtag prefix"
    });
    css["popover"] = json!({
        "status":"partial","modes":["auto","hint","manual"],"emptyMode":"auto",
        "invoker":"button[popovertarget]","actions":["toggle","show","hide"],
        "state":":popover-open","scope":"literal attributes on independent div, text and button layout boxes",
        "lightDismiss":["auto","hint"],"events":["beforetoggle","toggle"],
        "cancelable":"opening beforetoggle only",
        "requiresStandardInput":["auto","hint","beforetoggle","toggle"],
        "standardInput":ruvue_build::STANDARD_INPUT,
        "focusClearRequires":"element-blur=1",
        "limitations":["one literal ID in the same view","viewport projection","no modal behavior"]
    });
    css["atomicLines"] = json!({
        "children":["inline-block","inline-flex","inline-grid"],
        "scope":"homogeneous in-flow children of blocks","defaultAtomic":["button","svg"],
        "parentFontStrut":true,"parentFontStrutFor":["button","svg","inline-flex","vertical-align:middle"],
        "autoMargins":"zero","flexSizing":false
    });
    css["textBackground"] = json!({
        "renderer":"software","target":"rectangular clipped text boxes",
        "values":"solid colors including alpha","inlineRuns":false,"visibleOverflow":false
    });
    css["boxAlignment"] = json!({
        "families":["align","justify","place"],"axes":["items","self","content"],
        "positionModifiers":["safe","unsafe"],"independentAxes":true,
        "keywords":["initial","inherit","unset"],"featureQueries":true,
        "limits":["no legacy alignment","no first or last baseline pair","no left or right positions"]
    });
    css["spacingKeywords"] = json!({
        "families":["margin","padding","inset","gap"],"logicalAliases":true,
        "values":["initial","inherit","unset"],
        "scope":"supported physical and logical edges, row and column gaps on panels"
    });
    css["dimensionKeywords"] = json!({
        "properties":["width","height","min-width","min-height","max-width","max-height"],
        "logicalAliases":true,"values":["initial","inherit","unset"],
        "scope":"non-root boxes with supported size declarations"
    });
    css["intrinsicSizes"] = json!({
        "widthAndFlexBasis":["min-content","max-content","fit-content","fit-content(px or %)","stretch"],
        "height":"stretch or intrinsic on flex and grid items",
        "gridTracks":["min-content","max-content","fit-content(px or %)"],
        "minMaxBounds":false
    });
    css["pseudoClassAliases"] = json!({":-moz-focusring":":focus-visible",":-moz-placeholder":":placeholder-shown",":-ms-input-placeholder":":placeholder-shown"});
    css["selectIndicator"] = json!({
        "selectors":["::picker-icon","::-ms-expand"],
        "display":["none","block","inline","initial","unset"],
        "limits":["single select indicator visibility only","appearance:none suppresses the indicator","no picker panel styling"]
    });
    css["visibility"] = json!({"requires":"visibility=1","values":["visible","hidden","initial","inherit","unset"],"inherited":true});
    css["textBackground"] = json!({"unclippedRequires":"text-background=1","inlineRuns":false});
    css["pointerEvents"] = json!({
        "requires":"pointer-events=1","values":["auto","none","initial","inherit","unset"],
        "inherited":true,"keyboardFocusUnaffected":true
    });
    css["scrollbarParts"] = json!({
        "selector":"::-webkit-scrollbar",
        "display":["none","block","initial","unset"],
        "limits":["only suppress or restore host overlay bars on scrollable panels","no track or thumb styling"]
    });
    css["progressParts"] = json!({
        "track":"::-webkit-progress-bar","value":["::-webkit-progress-value","::-moz-progress-bar","::-ms-fill"],
        "appearance":"none","range":"HTML value/max, including bindings",
        "limits":["horizontal","no indeterminate fill animation","no inline-size transition"]
    });
    css["gridKeywords"] = json!({
        "values":["initial","inherit","unset"],
        "families":["grid","grid-template","grid-auto-*","grid-area","grid-row","grid-column"],
        "placement":"explicit lines, including equal and reversed lines, remain separate from spans",
        "namedLinesAndAreas":["shared","compiled","rust-view","static-rust"]
    });
    css["gridShorthands"] = json!({
        "grid-template":"explicit rows / columns","grid":"explicit or one auto-flow axis"
    });
    css["conditions"] = json!({
        "orientation":["portrait","landscape"],
        "viewportRanges":{"features":["width","height","aspect-ratio","resolution"],"resolutionUnits":["dpi","dpcm","dppx","x"],"maxBreakpointsPerAxis":32,"maxCombinedBands":512},
        "width":{"fractional":true,"chained":true,"operators":["<","<=","=",">=",">"],"screen":true,"and":true,"nested":true,"maxBreakpoints":32},
        "supports":{"operators":["not","and","or"],"partial":true,"families":["gap","margin","padding","inset","color","background-color","appearance","display","overflow","box-sizing","flex-direction","flex-wrap","flex-flow","font","font-variant","text-wrap","text-wrap-mode"]}
    });
    css["cascade"] = json!({"rollback":["revert","revert-layer"],"exactProperty":true,"emptyCustomProperties":true});
    css["textTransform"] = json!(["none", "uppercase", "lowercase", "capitalize"]);
    css["itemBlockification"] = json!(["inline-block", "inline-grid", "inline-flex"]);
    css["edgeBorders"] = json!({
        "edges":["top","right","bottom","left","block","inline","block-start","block-end","inline-start","inline-end"],
        "style":["solid","none","hidden"],"parts":["width","style","color"],"writingMode":"horizontal-tb"
    });
    css["softwareComposite"] = json!({
        "tag":"div", "clipped":true,"maxGradientImages":15,"emptyImageSlots":true,"finalBackgroundColor":true,"doublePositionStops":"strictly increasing","gradientImages":["axis-aligned linear","corner keyword linear","radial","square conic"],"singleAlphaMask":["axis-aligned linear","corner keyword linear","radial","square conic"],"maxFilters":16, "maxBlurPx":128,
        "filter":["blur","brightness","contrast","invert","opacity","saturate","grayscale","sepia","hue-rotate","drop-shadow"],
        "backdropFilter":["blur"], "mixBlendMode":"normal through luminosity"
    });
    css["textWrapMode"] = json!(["wrap", "nowrap"]);
    css["logicalOverflow"] = json!({"inline":"x","block":"y"});
    css["outline"] = json!({"styles":["none","solid","auto (native focus)"],"width":["px","thin","medium","thick"],"defaultColor":"currentColor","textBox":true,"shorthandOrder":"any solid components"});
    css["mediaLogic"] =
        json!({"operators":["not","and","or"],"nested":true,"maxBranches":128,"maxDepth":32});
    css["outlineOffset"] = json!("signed-px");
    css["sceneTypography"] = json!([
        "letter-spacing",
        "font-feature-settings",
        "font-variation-settings",
        "font-kerning",
        "font-variant",
        "font-variant-alternates",
        "font-variant-east-asian",
        "font-variant-numeric",
        "font-variant-ligatures",
        "font-variant-caps"
    ]);
    let motion = json!([
        "opacity",
        "translate",
        "rotate",
        "scale",
        "transform",
        "transform-origin",
        "color",
        "background-color",
        "background-image",
        "border-color",
        "box-shadow",
        "border-radius",
        "width",
        "height",
        "left",
        "right",
        "top",
        "bottom",
        "margin",
        "padding",
        "column-gap",
        "row-gap",
        "d",
        "offset-distance"
    ]);
    css["animations"] = motion.clone();
    css["transitions"] = motion;
    css["translate3d"] = json!({
        "depth":"zero length", "requires":"Ruvis motion-translate3d-zero 1",
        "independentTranslate":true
    });
    css["motionTracks"] = json!({"revision":1,"requires":"Ruvis motion-tracks 1","registryDefault":true,"keyframes":"per-property","clock":"nanoseconds","multiple":true,"playState":true});
    css
}
