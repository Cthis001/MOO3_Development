# Terraforming

Pass 100. Spending category 4 (see [`economy-turn.md`](economy-turn.md))
pays for terraforming: it moves a planet's climate toward its race's
ideal. Ported in `crates/moo3-sim/src/terraform.rs`.

## The climate

A planet keeps its own climate as two bytes, the temperature index at
`+0x79` and the atmosphere at `+0x7a` (see
[`star-system-generation.md`](star-system-generation.md)). Its body
(planet `+0x60`, so body `+0x20` is planet `+0x80`) also keeps the
climate as it is now, as two fixed values: temperature at planet `+0x80`
and atmosphere at `+0x88`. Climate classes (body slot 24, `0x6b1370`)
read the fixed pair: `(T − t)² + (A − a)²` for a race's ideal `T`, `A`,
truncated, against the `PlanetRings` limits (`0x6ca800`). The body caches
each species family's class at body `+0x40` (planet `+0xa0`, 21 entries;
slot 23, `0x6b1430`), refreshed whenever the climate moves for real.

The species ideal comes from `PlanetHabitability`, kept by `0x6c9c00` at
`+0x30` (temperature) and `+0x45` (atmosphere) of the table block
`0x9d91f0`; the ring limits are at `+0x498`. `0x6ca860` gives the class
of the planet's own climate (planet slot `0x1d8`, `0x694050`).

## The tables and the empire's levels

`TerraformCost` (`habitability.txt`, kept at block `+0x3f8`):

| Where | What |
|---|---|
| `+0x3f8` | `RingEquivDist`, first column: one price step of climate distance (8) |
| `+0x400` | `RingEquivDist`, second column / 100: the upkeep share (0.05) |
| `+0x408 + 16k` | row `k` (0 to 8), first column: the price multiplier per step |
| `+0x410 + 16k` | row `k`, second column: the first step's price |

The row is the empire's level, empire slot `0x358` (`0x676460`):
`TFormRin` adds, rounded, clamped to 0 to 7 (`0x92645c`, `0x926460`).
Empire slot `0x35c` (`0x676510`) is true when the `=` entries of
`TFormPar` (summed by `0x4181f0`, which takes `=` and `?` entries) round
above 0. The `Achieve` technologies from Sunlight Redirection to
Bio-Engineered Life each add 1 to `TFormRin`, and the last two set
`TFormPar = 1`. The population limit's class shift (`0x6b1e30`, see
[`population.md`](population.md)) is the same slot `0x358`.

Every price is scaled by `(regions + TFormCst adds) × TFormCst products`
(the planet's region count, `+0xfc`).

## Prices

Let `D` be how far the climate has been moved from the planet's own:
`sqrt(trunc((own t − t)² + (own a − a)²))` (body slot 24 with the own
bytes, then a fixed square root), `S` the step, `k = trunc(D / S)` and
`p(k) = first × multiplier^k`.

* **Worth** (planet slot `0x570`, `0x6952b0`): `p(0) + ... + p(k − 1) +
  (D − kS) / S × p(k)`, scaled.
* **Upkeep** (slot `0x574`, `0x6956d0`): worth × the upkeep share.
* **Cost of moving `x` more** (slot `0x568`, `0x694080`): with `r = S −
  (D − kS)` left in the current step, if `r < x` it costs `r / S × p(k)`
  and the rest `x − r` costs `(x − r) / S × p(k + 1)`, however many steps
  it spans; otherwise `x / S × p(k)`. Scaled. `x = 0` costs 0.

## Whether, and how far

**Possible** (slot `0x1ec`, `0x695770`), for the race with the most people
on the planet (slot `0x2a8`, `0x6958a0` reading the list of `0x695b60`):
not when the class now is 0 (Paradise), not when it is 1 (Sweet Spot)
without `TFormPar`, else when the planet's own class less its class now is
below the level.

**To finish** (slot `0x1e8`, `0x695070`): 0 when not possible. Otherwise
`n` classes to go: with the class now 1, 1 with `TFormPar` (else 0);
otherwise the own class (with `TFormPar`) or the own class − 1, at most the
level (an unsigned compare, so −1 also becomes the level). The target
class is `own − n`, and its limit `L` is the ring limit at that index (0
for index −1, `0x6c9bd0`). With `d²` the squared distance from the
planet's own climate to the ideal, when `d² > L` the answer is the cost of
moving `sqrt(d² − L)` (not `sqrt(d²) − sqrt(L)`), at least 0; else 0.

## Moving the climate

**Move** (slot `0x1e0`, `0x694c60`) `x` toward a target `(T, A)`: nothing
for `x = 0` or when the climate is already the target; otherwise the
climate moves `x` along the straight line, `t += (T − t) × x / len`, or
lands on the target when `x` is longer. When asked to apply, it tells the
body (body slot 2, the planet's pictures) and refreshes the cached
classes; the money estimate below asks without applying and puts the
climate back.

**Spend** (slot `0x56c`, `0x694510`) `money` toward a target: `m =
min(money, trunc(to finish))`; nothing when `m` is 0. The money left over
is `money − m`. Then, with `k`, `p` and `r` as above:

1. The rest of the step costs `c = r / S × p(k)`, scaled.
2. If `m < c`: move `m / c × r`.
3. Else, while `m ≥ c`: `m −= c`, move `r` (the same `r` every time, a
   quirk), and the next whole step costs `c = p(k + 1)`, then `p(k + 2)` ...
   scaled. Then move `m / c × S`.

It returns the money left over.

**Money estimate** (slot `0x1e4`, `0x6955b0`): saves the climate, spends
the upkeep toward the planet's own climate without applying, reads "to
finish", restores the climate, and returns `min(to finish, upkeep)` plus
slot `0x5d8`.

## In a turn

In planet slot 45 (`0x69be90`), after the build queues, the military and
clearing terraform specials (slot `0x5d8`, `0x6acb50`: what the planet's
specials cost to remove, at most a twentieth of slot `0x88`, paid by slot
`0x520`; see [`planet-specials.md`](planet-specials.md)), at `0x69c4f6`:

1. Upkeep: `u = trunc(upkeep)`; when not 0, spend `u` toward the planet's
   own climate, applied. Nothing pays for it: the climate drifts back.
   (When the fixed amount the player assigned to category 4, slot 251, is
   above what clearing specials took, `u` scaled by the money left is added to
   category 4's money. The port assigns no fixed amounts.)
2. With category 4's money above 0, when the class now less the own class
   is below the level (as written; it nearly always is), spend it toward
   the race's ideal, applied; what was used counts as spent. When the class
   changed, `0x6acf40` rolls for each of the planet's specials against
   its `Durable` (special slot `0x58`) and drops those that fail.

Category 4's money comes from the split (slot 363, `0x69a410`): its share
of the budget, capped at `trunc(to finish)`, and nothing at all when that
is 0; the rest is set aside.

## In the port

`terraform::Terraform` holds the table row, the level and `TFormPar`, and
the scale; `Body::terraformed` is the climate as it is now (`None` until it
first moves, so untouched planets hash as before); `population::climate`
and `climate_distance` read it. `homeworld::produce` passes "to finish" to
the spending as category 4's cap and runs the turn's step after the
research purchase, taking what was spent off the balance. Population
limits shift the class by the `TFormRin` level.

The ideal climate is that of the most numerous people on the planet (slot `0x2a8`,
`homeworld::terraform_of`, plan 9.7), the level and `TFormPar` the owner's. What a
computer planet wants for it goes by the same people since network protocol
137 (`ai::spending_split`; [`planet-governor.md`](planet-governor.md)).

Left out: the fixed amounts for category 4. Computer planets set category 4's share in their spending split
(pass 101, [`planet-governor.md`](planet-governor.md)).
