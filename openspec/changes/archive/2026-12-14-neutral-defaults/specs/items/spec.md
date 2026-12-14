# Items — delta for `neutral-defaults`

Adds a requirement on the built-in demo items. Existing requirements are
unchanged.

### Requirement: Neutral demo items
`DefaultItem` MUST hold only neutral demo items: the block items of the
default palette, coal, iron ingot, log, snowball and the wooden, stone and
iron pickaxes. It MUST NOT have asteroid items. Bytes 20, 21 and 22 MUST
decode to `DefaultItem::Empty`; every other byte keeps its meaning.

#### Scenario: Removed bytes
- GIVEN the bytes 20, 21 and 22
- WHEN each is decoded with `DefaultItem::from_byte`
- THEN each MUST give `DefaultItem::Empty`
