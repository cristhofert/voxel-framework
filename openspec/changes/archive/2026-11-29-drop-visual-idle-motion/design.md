# Design

## A child entity, only when there is motion

Today the default visual lives on the drop entity, and the accepted spec says
the plugin must not move drops. A bob is a translation, so it cannot be
applied to the drop without changing the position that attraction and pickup
read. The cube therefore goes on a child entity whose local transform is
animated.

That is done only when the configuration has motion. Moving the visual to a
child unconditionally would change the entity layout for every existing user of
the plugin (code that reads `Mesh3d` on the drop, the documented "replace the
mesh after the default was attached") for no benefit to them.

The choice is made once per drop, when its visual is attached. A drop marked
`HasDropVisualChild` (private) is not visited again, which is what stops a
second child from being spawned on later frames. Converting already rendered
static drops when the configuration changes was left out: drops live for
seconds, and it would mean moving components between entities.

## What is animated

`animate_drop_visuals` runs after `attach_visuals`, before transform
propagation, and writes rotation about local Y and a sine offset along local Y
from `Time::elapsed_secs()`. Each child stores a phase derived from its drop's
entity index with golden-ratio spacing, so drops spawned in the same frame do
not move in step. The transform is written only when it differs, so drops at
rest do not look changed every frame.

Local Y is the axis because the drop's transform is the only frame of
reference the plugin has; the framework has no global "up". A configurable
axis can be added if a game needs it.

## Configuration as plain public fields

`DropVisualConfig` follows the other UI/presentation configs in the crate:
public fields, `Default`, struct-update syntax. Values that cannot produce
motion (zero, non-finite, a bob without a positive period) are treated as "no
motion" instead of being rejected, so a bad value cannot produce NaN
transforms.

## Known limits

- Drops rendered before motion was enabled stay static.
- Not verified in a window: how the chosen values look is the game's concern,
  but the motion itself has only been checked through transforms in tests.
