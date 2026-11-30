# CRE header 0x84..0xA4: tracking target vs. PSTEE fields

## Decision

Decode CRE V1.0 header bytes `0x84..0xA4` according to `game_variant`, because the
same bytes mean different things in different games:

| Variant | Reading |
| --- | --- |
| `standard`, `iwd` | `tracking_target`: a 32-byte character array |
| `pst` | `current_thief_xp` (`0x84`, dword), `current_mage_xp` (`0x88`, dword), `good_increment`, `law_increment`, `lady_increment`, `faction`, `team`, `species`, `dialogue_activation_range`, `selection_circle_size` (`0x8C..0x93`, bytes), `shield_flags` (`0x94`), `field_of_vision` (`0x95`), `attribute_flags` (`0x96`, dword), `unused_0x9a` (`0x9A..0xA3`, raw bytes) |

Every one of these fields is always present in the JSON. A field is `null` on the
variants where it does not apply, never zero-filled or empty-string-filled.

## Reason

The parser used to decode both readings for every game. On BG/IWD, a long tracking
target produced flag bits made out of ASCII bytes. On PSTEE, the XP and faction
bytes produced a garbled `tracking_target`, and the ten PSTEE fields at
`0x84..0x93` were never exposed.

The first version of this fix filled in the readings that do not apply: `raw: 0`
flags on BG and `""` on PST. That had two problems. A zero looks like real data,
and the PSTEE block was dropped. Both break the rules to preserve raw values and
never invent semantics, so we use `null` instead.

Layout source: IESDP CRE V1.0. It places `0x84` (32 bytes) under "applies to BG1,
BG2 and BGEE", and `0x84..0x9A` under "apply only to PSTEE". IWD(EE) follows the BG
reading here.

`faction`, `team`, and `species` are left as raw IDS values (FACTION.IDS, TEAM.IDS,
RACE.IDS). Decoding them through the IDS resolver can come later. The increments
are exported unsigned, as IESDP gives them as plain bytes.

## Interface impact

This is an intentional pre-release correction:

- `tracking_target`, `shield_flags`, `field_of_vision`, and `attribute_flags` become
  nullable.
- Eleven fields are added.

The synthetic `cre.json` and `chr.json` goldens were regenerated. The per-variant
`*.cre.shape` goldens were edited by hand without a real-install run. Confirm them
with `UPDATE_SHAPE_GOLDENS=1` against BG2EE, IWDEE, and PSTEE, and check a known
PSTEE creature (e.g. `MORTE.CRE`) for plausible XP and faction values.
