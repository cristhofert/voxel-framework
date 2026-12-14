# Design — HUD style that depends on a value

## Data

```rust
#[non_exhaustive]
pub enum HudStyleCondition {
    Flag(HudValueId),
    RatioBelow { value: HudValueId, ratio: f32 },
    RatioAtLeast { value: HudValueId, ratio: f32 },
}

pub struct HudConditionalStyle {
    pub when: HudStyleCondition,
    pub style: HudStyleOverride,
}
```

`HudElementDefinition` gets a private `conditional_styles: Vec<..>`
(`#[serde(default)]`), the builder `style_when` and the reader
`conditional_styles()`. `HudElementSnapshot` gets the same list as a public
field, so a rule change is a definition change: the registry revision moves
and the structural fingerprint sees it.

### Why rules on the definition, not a style per published state

- The condition reads published values, the same way `visible_when` does, so
  the framework still gives no meaning to ids: the game decides which value
  and which threshold.
- `Flag` covers any state the game computes (several values, hysteresis); the
  ratio conditions cover the common case of a single reserve without a
  publisher of its own. The ratio is `HudScalar::clamped_ratio`, the
  quantity a bar already draws, so a threshold reads the same on a bar and
  on a label bound to another value.
- `#[non_exhaustive]` lets later conditions (text equality, counts) come
  without another breaking change.

### Why layering, in declaration order

A rule usually changes one or two fields (a color); layering keeps the base
sizes and the theme for the rest. Declaration order is the simplest
deterministic tie-break and matches how `HudStyleOverride` already overlays
`HudTheme`.

## Resolution

`resolve_style(theme, base)` becomes `resolve_style(theme, &effective)`
where `effective` is computed by a new `effective_style_override(definition,
values) -> (HudStyleOverride, Option<HudDiagnosticKind>)`: start from the
base override, and for each rule whose condition holds, overlay each `Some`
field. The first rule whose value is missing or mismatched yields the
diagnostic (`MissingValue` / `MismatchedValue` with
`HudBindingKind::Style`); that rule is skipped and later rules are still
evaluated.

The style diagnostic has the lowest priority: the tracker keeps one active
problem per element, so an invalid style, a visibility failure or a
presentation failure is reported instead when present. It is reported for a
visible element and for one hidden by `visible_when = false`.

## Rendering and system order

No system or schedule changes. `render_hud_entities` already re-resolves
every element when the `HudValueSet` revision changes; the resolved style is
part of `ResolvedHudElement`, whose fingerprint decides which roots and
children are updated. A rule switching on or off therefore mutates the
existing `TextColor` / `BackgroundColor` / `Node` components in the same
`Render` pass, without despawning anything.

## Validation

`validate_definition` validates every rule style with `validate_style` and
rejects a non-finite ratio with the new
`HudDefinitionError::NonFiniteStyleThreshold`. A ratio outside `0..=1` is
allowed: it simply always or never holds.

## Generics

None: the HUD is not generic.
