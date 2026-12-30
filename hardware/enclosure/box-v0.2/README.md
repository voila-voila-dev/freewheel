# Box enclosure, concept v0.2 (2026-12-20)

v0.2: board layout taken from the placed PCB (rev 0.4). M.2 card heights corrected from the HOAUC drawings: the v0.1
pedestals were too low (SSD by about 2 mm, modems by about 1.7 mm), the thermal pads would not have touched.
Same day, board rev 0.5: Wi-Fi card underside corrected to 3.9 mm (was 3.2), board corner radius 4 mm. Base and cover unchanged.

Aluminium 6061 base (CNC) that doubles as the heat sink, carrier board hung upside down (component side facing
the base), PA12 cover (MJF, JLC3DP). Module, both modems and the SSD press on raised pedestals through 1 mm
thermal gap pads; fins outside. Cover: 4 USB-C openings at the front (TPU gasket around each receptacle, silicone
caps on free ports), rear strip without board for 6 SMA bulkheads, an M12 cable gland (button pad) and an M12
breather vent. Silicone O-ring cord (2 mm) in a groove of the base rim, 10 M3 screws from below into heat-set
inserts in the cover. Target: rain and splashes (IP65).

- Outer 172 × 117 × 24 mm, + 12 mm fins. Board 165 × 95 mm
- Base ~480 g (to lighten), cover ~80 g
- Placement rule from the model: no part deeper than 4.5 mm within 6.5 mm of the board edge
- `enclosure.py` (build123d 0.13): every dimension is a parameter at the top; it checks part / enclosure
  clearances and writes `report.json`, STEP (machining), STL (printing) and glTF (web viewer)

Open: one-sided vs M.2 cards under the board (~120 × 90 mm), 6 SMA vs one remote multi-band antenna,
printed gaskets vs IP67 panel USB-C extensions, bike mount (M5 in the fins).
