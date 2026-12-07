# STL fixtures

Parts made up for camcraft's tests, written by camcraft's own code. Nothing here
comes from anyone's part.

| file | units | triangles | size (mm) | what it exercises |
|---|---|---|---|---|
| `dish.stl` | mm | 1,800 | 45.1×45.2×12.0 | the 3D spiral (`fixtures/jobs/dish.camcraft`, a held job): a dish whose floor is no circle, an inside wall from 87° to 59°, a flat rim between two sharp edges, a slope outside and an upright skirt |
| `boss-pocket.stl` | mm | 1,440 | 50.0×30.0×12.0 | slot clearing (`fixtures/jobs/slotted.camcraft`, a held job): a boss, a rounded box, with an oval pocket 32×16 and 8 deep in its top; the tool kept to a band round it, so the channel round it and the pocket are each closed |
| `vise-jaws.stl` | mm | 24 | 150.0×100.0×10.0 | a model fixture (`fixtures/jobs/clamped.camcraft`, a held job): a vise's two jaws, each a block 15×100×10, holding a stock 120 wide between them |

## How `dish.stl` is made

It is the made-up bowl of `crates/camcraft-core/src/run/tests_bowl.rs` (`bowl()`),
written as binary STL: an 80-byte header of noughts, the count of triangles, and
each triangle with a normal of noughts (readers work it out), its three corners as
single floats, and no attribute bytes.

The bowl is five rings of 180 points round the origin, out from a point in the
middle of its floor, joined ring to ring, and closed underneath. At an angle θ from
+X, its rings are:

- the floor's edge, at Z2, `12 + 3 cos θ + 1.5 sin 2θ` from the middle;
- the top of the inside wall, at Z12, `0.6 + 2.7 (1 + sin θ)` further out;
- the outside of the rim, at Z12, 3 further out: the rim is flat;
- the top of the skirt, at Z4, 4 further out, down a slope;
- and its foot, at Z0, straight below: the skirt is upright.

`cargo test -p camcraft-core --lib run::tests_spiral_3d::the_dish_fixture_is_this_bowl`
holds the file to the bowl byte for byte, and with `CAMCRAFT_FIXTURE=write` set it
writes the file again.

## How `boss-pocket.stl` is made

It is the boss of `crates/camcraft-core/src/run/tests_slotted.rs` (`boss()`), made of
rings as the bowl is and written the same way. At an angle θ from +X its rings are:

- the pocket's floor edge, at Z4, on the oval `(x/16)² + (y/8)² = 1`;
- the top of the pocket's wall, at Z12, straight above;
- the boss's top edge, at Z12, on the rounded box `(x/25)⁴ + (y/15)⁴ = 1`;
- and its foot, at Z0, straight below.

`cargo test -p camcraft-core --lib run::tests_slotted::the_boss_fixture_is_this_boss`
holds the file to the boss byte for byte, and with `CAMCRAFT_FIXTURE=write` set it
writes the file again.

## How `vise-jaws.stl` is made

It is two boxes, X 60 to 75 and X -75 to -60, each Y -50 to 50 and Z 0 to 10
(`crates/camcraft-session/src/fixtures_clamped.rs`, `jaws()`), written as the
bowl is.

`cargo test -p camcraft-session --lib fixtures_clamped::the_vise_fixture_is_these_jaws`
holds the file to the jaws byte for byte, and with `CAMCRAFT_FIXTURE=write` set it
writes the file again.
