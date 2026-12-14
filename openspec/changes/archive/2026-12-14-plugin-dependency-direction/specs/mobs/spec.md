# Mobs — delta for `plugin-dependency-direction`

Modifies the time-window rule of the mob spawner: the time of day comes from
`WorldClock` instead of `DayCycleConfig`.

### Requirement: Spawn windows read the world clock
`Day`, `Night` and `Range` spawn rules and `despawn_outside_window` MUST read
`WorldClock::time_of_day`. Without a `WorldClock` resource only
`TimeWindow::Any` rules MUST apply and no mob MUST be despawned for its
window. The spawner MUST NOT need `DayCyclePlugin` or any lighting plugin.

#### Scenario: Night rule without lighting
- GIVEN `WorldClockPlugin`, a `Night` rule and `WorldClock::time_of_day = 0.0`, and no `DayCyclePlugin`
- WHEN the spawner evaluates
- THEN the rule MUST apply

#### Scenario: No clock
- GIVEN no `WorldClock`
- WHEN a `Night` rule is evaluated
- THEN it MUST NOT apply
