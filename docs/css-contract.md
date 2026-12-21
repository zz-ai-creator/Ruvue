# CSS contract

The frozen scope combines the CSS paint tree at `94c97af`, the HTML popover behavior tested at `e329e78` and the main Web API at `02c7a93`. Integration is under review. See the [current CSS scope](css-scope.md) and [generated reference](reference/css.md).

## How to read a capability

| Status | Required interpretation |
| --- | --- |
| standard | The stated behavior is verified for the declared domain. |
| partial | Only the specified values, elements, states and renderer capabilities are supported. |
| native | A Ruvue extension, outside CSS standard syntax or behavior. |
| unsupported | No support claim. Preserve diagnostics for unsupported input. |

Track parsing, cascade, layout, paint, interaction and browser comparison separately. A clean compile or a single accepted value proves none of the later stages. A comparison within tolerance does not imply pixel identity. A renderer capability is a prerequisite, never a substitute for a behavior test.

Use the same computed values and logical ancestry across Rust, JavaScript, TypeScript and both execution paths. A detached overlay retains its logical event target. Changes to a class, state or theme must remove stale effects. Host code and RVUI use the current contract only.

## Change policy

Keep authored HTML tags and external stylesheets intact. Preserve standard aliases and syntax recovery. Report invalid declarations through the appropriate strict or external stylesheet diagnostic path. Never special-case a library, fixture, selector name, coordinate or screenshot. Fix the shared rule or retain the measured discrepancy. Feature proposals stay outside this release.
