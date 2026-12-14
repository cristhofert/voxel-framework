# Lighting — delta for `plugin-dependency-direction`

Adds the world clock and moves the day cycle into `lighting`.

### Requirement: World clock
The Engine resource `WorldClock` MUST hold `time_of_day` in `[0, 1)`
(`0.0` midnight, `0.5` noon; default `0.35`) and `day_length_secs`
(default `600.0`). `WorldClockPlugin` MUST initialize it without replacing a
resource the game inserted, and MUST advance `time_of_day` by
`delta / day_length_secs` every `Update`, wrapping at `1.0`. A
non-positive or non-finite day length MUST freeze the clock.

#### Scenario: Advance and wrap
- GIVEN `time_of_day = 0.99` and `day_length_secs = 10`
- WHEN 0.2 seconds pass
- THEN `time_of_day` MUST be `0.01` within rounding

#### Scenario: Frozen
- GIVEN `day_length_secs = 0`
- WHEN time passes
- THEN `time_of_day` MUST NOT change

### Requirement: Day cycle reads the clock
`DayCyclePlugin`, `DayCycleConfig` and `SunLight` MUST be in the `lighting`
module. `DayCyclePlugin` MUST add `WorldClockPlugin` when it was not added,
and MUST set the sun, ambient light and sky from `WorldClock::time_of_day`
and the light parameters of `DayCycleConfig` (`max_illuminance`,
`day_ambient`, `night_ambient`), with the same values as before for the same
time of day.

#### Scenario: Noon
- GIVEN `DayCyclePlugin` and `WorldClock::time_of_day = 0.5` with a frozen clock
- WHEN a frame runs
- THEN the sun illuminance MUST be `DayCycleConfig::max_illuminance`
