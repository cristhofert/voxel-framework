# HUD style that depends on a value

Request: #199. A HUD element's style (text, background and foreground
color, sizes) can change with a published value, or with a state the game
publishes, without replacing the element's definition.

## Today (0.14)

`HudElementDefinition` has one `HudStyleOverride`. To show a warning color
below a threshold, a game watches its own state, clones every affected
definition, edits the override and calls `HudRegistry::insert_or_replace`,
keeping a `Local` so that it does not do it every frame.

## Scope

- New `HudStyleCondition`: when a style rule applies.
  - `Flag(value)`: the published `Bool` value is `true` (a state the game
    sets).
  - `RatioBelow { value, ratio }` / `RatioAtLeast { value, ratio }`: the
    clamped ratio of the published `Scalar` value is below / at or above
    `ratio` (the value itself, the same ratio a bar draws).
- New `HudConditionalStyle { when, style }` and
  `HudElementDefinition::style_when(condition, style)`, which appends a rule.
  The element keeps its base `style(..)`; every rule whose condition holds is
  laid over it in declaration order, a later rule winning for the fields it
  sets. The theme fills what no override sets.
- A rule's style is validated like the base style; a non-finite ratio is
  rejected at registration.
- A rule whose value is missing or of another kind does not apply and is
  reported with a `HudDiagnostic` whose binding is the new
  `HudBindingKind::Style`, unless the element already reports another
  problem.
- `HudElementSnapshot` gains `conditional_styles`.

Out of scope: animation or transitions between styles, conditions combining
several values, conditions on text or count values, gameplay thresholds and
notifications (#198), the color representation of the style (#200; the rules
reuse `HudStyleOverride`, so they follow whatever it becomes).

## Affected modules

`src/ui/hud.rs`, `src/ui/mod.rs` and `src/prelude.rs` (exports),
`examples/hud.rs`, `docs/hud.md`, README, AGENTS.md, CHANGELOG.

## Consumer impact

Additive for games that build definitions with the builders. Breaking
(0.15.0) for code that builds `HudElementSnapshot` with a struct literal (one
new public field) or matches `HudBindingKind` / `HudDefinitionError`
exhaustively (one new variant each). Serialized snapshots without
`conditional_styles` still deserialize (`#[serde(default)]`).

A game with a restyling system replaces it with rules on its definitions:

```rust
let warning = HudStyleOverride { foreground_color: Some(WARN), text_color: Some(WARN), ..default() };
HudElementDefinition::new("oxygen.bar", HudPresentation::Bar(HudBar::new("oxygen")))
    .style_when(HudStyleCondition::ratio_below("oxygen", 0.2), warning.clone());
// An element bound to another value (a label) follows the same reserve:
HudElementDefinition::new("oxygen.label", HudPresentation::Text(HudText::new("oxygen.label")))
    .style_when(HudStyleCondition::ratio_below("oxygen", 0.2), warning);
```

## Rollback

No persistence format or trait is touched; reverting the commit removes the
new types and the snapshot field.
