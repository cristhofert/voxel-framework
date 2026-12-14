# HUD — delta for `hud-conditional-style`

Adds a requirement for value-dependent style to the `hud` capability.
Existing requirements are unchanged; the requirement "Placement and theme"
keeps its narrow overrides, which the new rules reuse.

### Requirement: Conditional style

A definition MAY carry ordered style rules, each a `HudStyleOverride` and a
`HudStyleCondition`. A `Flag` condition MUST hold while its published `Bool`
value is `true`. A `RatioBelow` condition MUST hold while the clamped ratio
of its published `Scalar` value is strictly below the threshold, and a
`RatioAtLeast` condition while it is at or above it. The resolved style MUST
be the theme, overlaid by the base override, overlaid by every holding rule
in declaration order. Rule changes MUST follow published values without
replacing the definition, rebuilding the element tree or changing its
identity. A rule whose value is missing or of another kind MUST NOT apply,
MUST NOT panic and SHOULD produce a diagnostic with binding `Style`. A rule
with an invalid style or a non-finite threshold MUST be rejected at
registration.

#### Scenario: Warning color below a threshold
- GIVEN a bar bound to a scalar with a `RatioBelow` 0.2 rule that sets the foreground color
- WHEN the published ratio goes from 0.5 to 0.1 and back to 0.5
- THEN the bar fill MUST use the theme color, then the rule color, then the theme color, with the same entities

#### Scenario: State set by the game
- GIVEN a text element with a `Flag` rule that sets the text color
- WHEN the game publishes the flag `true` and then `false`
- THEN the text MUST use the rule color, then the base color

#### Scenario: Several rules
- GIVEN a base override and two holding rules that set the same field and different fields
- WHEN the style is resolved
- THEN the later rule MUST win for the shared field and each rule MUST keep its other fields

#### Scenario: Missing condition value
- GIVEN a rule whose value is not published, or is published with another kind
- WHEN the element is resolved
- THEN the element MUST be drawn with its base style and one diagnostic with binding `Style` MUST be emitted

#### Scenario: Invalid rule
- GIVEN a rule with a non-finite threshold or a negative size
- WHEN it is registered
- THEN registration MUST fail with an invalid-definition error
