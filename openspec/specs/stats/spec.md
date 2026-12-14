# Stats Specification

## Purpose

Define the author-registered stats (`src/stats/`): their definitions, the values
held in a `StatSet`, and what a change reports.

Source of truth: this file. Last updated by archive of `stat-thresholds` on 2026-12-14.

## Requirements

### Requirement: Thresholds are part of a stat definition
`StatDefinition::threshold(value)` MUST add an absolute threshold to the definition. `thresholds()` MUST return the thresholds sorted ascending, without duplicates, clamped into the bounds, ignoring non-finite values. `StatDefinitionSnapshot::thresholds` MUST hold the same list. The framework MUST NOT give a threshold any meaning.

#### Scenario: Thresholds normalized
- GIVEN a definition with bounds `0..=100` and thresholds `50`, `15`, `150`, `15` and `NaN`
- WHEN `thresholds()` is read
- THEN it MUST be `[15, 50, 100]`

### Requirement: A change reports the bounds reached and the thresholds crossed
Every `StatChanged` sent by `set_stat`, `add_stat`, `drain_stat` or `fill_stat` MUST carry in `crossings` each bound the change reached and each registered threshold it crossed, in the order the value passed them, with its direction. Going down, a threshold `t` is crossed when `previous > t >= current`, and the minimum is reached when `previous > min >= current`; going up, when `previous < t <= current`, and the maximum when `previous < max <= current`. A helper call that does not change the value MUST NOT send a message.

#### Scenario: Minimum reached once
- GIVEN a stat with bounds `0..=100` at `10`
- WHEN it is drained by `25`, then drained by `25` again
- THEN exactly one `StatChanged` MUST be sent, and its `reached_min()` MUST be true

#### Scenario: Threshold crossed down and up
- GIVEN a stat with bounds `0..=100`, threshold `15`, at `20`
- WHEN it is set to `10`, then to `30`
- THEN the first message MUST report `crossed_down(15.0)` and the second `crossed_up(15.0)`

#### Scenario: Several marks in one change
- GIVEN a stat with bounds `0..=100`, thresholds `15` and `50`, at `60`
- WHEN it is drained by `100`
- THEN `crossings` MUST be threshold `50` down, threshold `15` down, minimum, in that order

### Requirement: Registered stats are present in every stat set
A `StatSet` inserted on an entity MUST hold every stat registered at that moment, at its default value. When `StatRegistry` changes, every `StatSet` component and the `StatSet` resource MUST receive the stats they lack before the next `Update`, in an app with `VoxelStatsPlugin` or `PlayerPlugin`. Values already stored MUST NOT change.

#### Scenario: Component inserted after registration
- GIVEN `oxygen` registered with default `100`
- WHEN an entity is spawned with `StatSet::new()`
- THEN its stat set MUST store `oxygen` at `100`

#### Scenario: Stat registered after the set exists
- GIVEN an entity with a stat set storing `health` at `5`
- WHEN the game registers `oxygen` and the next frame runs
- THEN the set MUST store `oxygen` at its default and `health` MUST still be `5`
