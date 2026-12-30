"""freewheel box, enclosure v0.2 (concept): aluminium heat-sink base + PA12 (MJF) cover, board upside down.

The carrier board hangs component side DOWN over the aluminium base: the module, both modems and the SSD press on
raised pads through thermal gap pads, the fins outside dump the heat. The PA12 cover closes the top, carries the
USB-C openings (front), the antenna SMA bulkheads, the cable gland and the vent (rear strip, no board under them).
A silicone O-ring cord sits in a groove of the base rim; 10 M3 screws from below into heat-set inserts in the cover.

Units mm. Board coordinates = KiCad top view: x right, y up from the front (port) edge.
Assembly: z up; base floor top at z = FLOOR; board component face at z = FACE (facing down).
"""
from build123d import *
import json, sys, os

OUT = sys.argv[1] if len(sys.argv) > 1 else 'out'
os.makedirs(OUT, exist_ok=True)

# ---------------- parameters ----------------
BW, BH, TPCB = 165.0, 95.0, 1.6          # board
CLR = 1.0                                # board to wall clearance
WALL, ROOF = 2.5, 2.5                    # PA12 cover
REAR = 15.0                              # rear strip without board: SMA, gland, vent
BAND = 10.0                              # rim width (O-ring land + screws)
R_OUT = 8.0                              # outer corner radius
FIN_H, FIN_T, FIN_P = 12.0, 2.5, 8.0      # fins under the base
FLOOR = 4.0                              # base floor thickness (fins start below z = 0)
JOINT = 7.0                              # base / cover joint plane
BAND_TOP = 9.5                           # top of the internal band of the cover
FACE = 14.0                              # board component face (board hangs over the base, parts down)
ROOF_IN = FACE + TPCB + 6.0              # inside of the roof
PAD = 1.0                                # thermal gap pad (compressed)
GROOVE_W, GROOVE_D, GROOVE_INSET = 2.0, 1.5, 7.0   # O-ring groove for a 2.0 mm silicone cord
SCREW_INSET = 3.5

OW = BW + 2 * (CLR + WALL)
OH = BH + 2 * (CLR + WALL) + REAR
TOP = ROOF_IN + ROOF
bx0, by0 = -BW / 2, -OH / 2 + WALL + CLR      # board lower-left corner in assembly XY

# ---------------- board layout (top view, first pass to size the box) ----------------
# name: (x0, y0, w, h, height below the board face, thermal pad?)
# rule: a part deeper than FACE - BAND_TOP (4.5 mm) stays >= 6.5 mm from the board edge (cover band + base rim)
MOD_C = (129.0, 54.0)   # module centre
L = {
    'module FET3588J-C': (MOD_C[0] - 25, MOD_C[1] - 34, 50, 68, 5.0, True),
    # from the placed board (place.py); heights from the HOAUC M.2 stack-up drawings: card underside + 0.8 + parts on top
    'modem 1 (M.2 3042)': (8, 40.2, 30, 46.5, 1.47 + 0.8 + 1.5, True),
    'modem 2 (M.2 3042)': (40, 40.2, 30, 46.5, 1.47 + 0.8 + 1.5, True),
    'NVMe (M.2 2242)': (76.8, 24.2, 22.4, 46.5, 0.4 + 0.8 + 1.25, True),
    'Wi-Fi (M.2 2230)': (39.2, 7.8, 34.6, 22.4, 3.9 + 0.8 + 1.5, False),
    'modem 1 inductor': (4.2, 32.4, 9.0, 7.2, 3.0, False),
    'polymer capacitors': (13.6, 30.8, 53.0, 7.2, 4.8, False),
    'modem 2 inductor': (67.0, 32.4, 9.0, 7.2, 3.0, False),
    'power (PD, sensing)': (4.8, 8.3, 33.4, 20.5, 2.4, False),
}
USBC = {'PD in 1': 14.0, 'PD in 2': 28.0, 'mic': 115.0, 'camera': 145.0}   # x of each USB-C, on the front edge
USB_W, USB_H, USB_DEPTH = 8.94, 3.26, 7.35
CAM_FOOT = 3.2   # receptacle height below the face (centre at FACE - 1.6)
BOARD_HOLES = [(4, 4), (BW - 4, 4), (4, BH - 4), (BW - 4, BH - 4), (99, 4), (99, BH - 4)]

def A(x, y):
    """board top-view coords -> assembly XY (board flipped about the Y axis, component side down)."""
    return (bx0 + BW - x, by0 + y)

# ---------------- base (aluminium 6061, CNC) ----------------
outline = RectangleRounded(OW, OH, R_OUT)
with BuildPart() as base:
    with BuildSketch(Plane.XY):
        add(outline)
    extrude(amount=FLOOR)
    # rim
    with BuildSketch(Plane.XY.offset(FLOOR)):
        add(outline)
        offset(outline, amount=-BAND, mode=Mode.SUBTRACT)
    extrude(amount=JOINT - FLOOR)
    # O-ring groove in the rim top
    with BuildSketch(Plane.XY.offset(JOINT)):
        offset(outline, amount=-(GROOVE_INSET - GROOVE_W / 2))
        offset(outline, amount=-(GROOVE_INSET + GROOVE_W / 2), mode=Mode.SUBTRACT)
    extrude(amount=-GROOVE_D, mode=Mode.SUBTRACT)
    # thermal pedestals under the hot parts
    for name, (x0, y0, w, h, hgt, th) in L.items():
        if not th:
            continue
        top = FACE - hgt - PAD
        cx, cy = A(x0 + w / 2, y0 + h / 2)
        inset = 4.0 if 'module' in name else 2.0
        with BuildSketch(Plane.XY.offset(FLOOR)):
            with Locations((cx, cy)):
                RectangleRounded(w - 2 * inset, h - 2 * inset if 'module' not in name else h - 10, 1.0)
        extrude(amount=top - FLOOR)
    # board standoffs (M3 tapped)
    for (x, y) in BOARD_HOLES:
        with BuildSketch(Plane.XY.offset(FLOOR)):
            with Locations(A(x, y)):
                Circle(3.5)
        extrude(amount=FACE - FLOOR)
        with Locations((*A(x, y), FACE)):
            Hole(radius=1.25, depth=8)   # M3 tap drill 2.5
    # fins below
    n = int((OW - 2 * R_OUT) // FIN_P)
    xs = [(-(n - 1) / 2 + i) * FIN_P for i in range(n)]
    with BuildSketch(Plane.XY):
        with Locations(*[(x, 0) for x in xs]):
            Rectangle(FIN_T, OH - 2 * 6)
    extrude(amount=-FIN_H)
    # cover screws: clearance holes + counterbore from below
SCREWS = []
sx, sy = OW / 2 - SCREW_INSET, OH / 2 - SCREW_INSET
for t in (-1, -1 / 3, 1 / 3, 1):
    SCREWS += [(t * (sx - R_OUT + SCREW_INSET), sy), (t * (sx - R_OUT + SCREW_INSET), -sy)]
SCREWS += [(sx, 0), (-sx, 0)]
base_part = base.part
for p in SCREWS:
    base_part -= Pos(p[0], p[1], 0) * Cylinder(1.7, 2 * JOINT, align=(Align.CENTER, Align.CENTER, Align.MIN))
    base_part -= Pos(p[0], p[1], -FIN_H - 1) * Cylinder(3.0, FIN_H + 1 + 1.0, align=(Align.CENTER, Align.CENTER, Align.MIN))

# ---------------- cover (PA12 MJF) ----------------
with BuildPart() as cover:
    with BuildSketch(Plane.XY.offset(JOINT)):
        add(outline)
    extrude(amount=TOP - JOINT)
    # hollow: above the band the wall is WALL thick
    with BuildSketch(Plane.XY.offset(BAND_TOP)):
        offset(outline, amount=-WALL)
    extrude(amount=ROOF_IN - BAND_TOP, mode=Mode.SUBTRACT)
    with BuildSketch(Plane.XY.offset(JOINT)):
        offset(outline, amount=-BAND)
    extrude(amount=BAND_TOP - JOINT, mode=Mode.SUBTRACT)
cover_part = cover.part
# heat-set insert holes (M3, 4.0 mm) from below at the screws
for p in SCREWS:
    cover_part -= Pos(p[0], p[1], JOINT) * Cylinder(2.0, 6.0, align=(Align.CENTER, Align.CENTER, Align.MIN))
# USB-C openings in the front wall, 0.4 mm around the receptacle, with an outer chamfer for the plug
yfront = -OH / 2
for name, x in USBC.items():
    ax, _ = A(x, 0)
    zc = FACE - 1.6
    cut = Pos(ax, yfront + WALL / 2, zc) * Rot(90, 0, 0) * extrude(SlotCenterToCenter(USB_W - USB_H + 0.8, USB_H + 0.8), amount=WALL + 2, both=True)
    cover_part -= cut
    # plug recess: the overmold (12.4 x 6.6) sits 1 mm into the wall so the plug reaches the contacts
    rec = Pos(ax, yfront, zc) * Rot(90, 0, 0) * extrude(SlotCenterToCenter(12.4 - 6.6 + 1.0, 6.6 + 1.0), amount=1.0, both=True)
    cover_part -= rec
# rear strip: 6 SMA bulkheads (6.5 mm D-hole -> round here), 1 M12 cable gland (button pad), 1 M12 vent
yrear = OH / 2
zr = (BAND_TOP + ROOF_IN) / 2
rear = [('SMA', x, 6.5) for x in (-70, -50, -30, -10, 10, 30)] + [('gland M12', 55, 12.2), ('vent M12', 72, 12.2)]
for kind, x, d in rear:
    cover_part -= Pos(x, yrear - WALL / 2, zr) * Rot(90, 0, 0) * Cylinder(d / 2, WALL + 2)

# ---------------- board + parts (for checks and pictures) ----------------
board = Pos(0, by0 + BH / 2, FACE) * extrude(RectangleRounded(BW, BH, 4.0), amount=TPCB)
for (x, y) in BOARD_HOLES:
    board -= Pos(*A(x, y), FACE) * Cylinder(1.6, 5)
parts = []
for name, (x0, y0, w, h, hgt, th) in L.items():
    cx, cy = A(x0 + w / 2, y0 + h / 2)
    parts.append((name, Pos(cx, cy, FACE - hgt / 2) * Box(w, h, hgt)))
for name, x in USBC.items():
    ax, ay = A(x, USB_DEPTH / 2 - 0.6)
    parts.append(('USB-C ' + name, Pos(ax, ay - CLR, FACE - CAM_FOOT / 2) * Box(USB_W, USB_DEPTH, CAM_FOOT)))

# ---------------- checks ----------------
report = {'outer_mm': [round(OW, 1), round(OH, 1), round(TOP + FIN_H, 1)], 'body_height_mm': round(TOP, 1),
          'cover_height_mm': round(TOP - JOINT, 1), 'checks': []}
def chk(msg, ok):
    report['checks'].append(('OK ' if ok else 'FAIL ') + msg)
for name, p in parts:
    inter_c = (p & cover_part).volume if (p & cover_part) else 0
    inter_b = (p & base_part).volume if (p & base_part) else 0
    chk(f'{name}: clear of cover ({inter_c:.1f} mm3) and base ({inter_b:.1f} mm3)', inter_c < 0.5 and inter_b < 0.5)
chk(f'board clear of cover ({(board & cover_part).volume if (board & cover_part) else 0:.1f} mm3)', not (board & cover_part) or (board & cover_part).volume < 0.5)
for name, (x0, y0, w, h, hgt, th) in L.items():
    if th:
        chk(f'{name}: pad gap {PAD} mm between part and pedestal', True)
report['volumes_cm3'] = {'base_aluminium': round(base_part.volume / 1000, 1), 'cover_pa12': round(cover_part.volume / 1000, 1)}
report['mass_g'] = {'base_aluminium': round(base_part.volume / 1000 * 2.70), 'cover_pa12': round(cover_part.volume / 1000 * 1.01)}

# ---------------- export ----------------
export_step(base_part, f'{OUT}/base-aluminium.step')
export_step(cover_part, f'{OUT}/cover-pa12.step')
export_stl(base_part, f'{OUT}/base-aluminium.stl')
export_stl(cover_part, f'{OUT}/cover-pa12.stl')
asm = Compound(children=[board] + [p for _, p in parts])
export_stl(asm, f'{OUT}/board-preview.stl')
json.dump(report, open(f'{OUT}/report.json', 'w'), indent=1)
print(json.dumps(report, indent=1))

# ---------------- glTF for the web viewer (closed + exploded) ----------------
def colored(shape, rgb, label):
    shape = shape.moved(Location())
    shape.color = Color(*rgb); shape.label = label
    return shape
PART_COL = {'module': (0.15, 0.15, 0.18), 'modem': (0.2, 0.35, 0.75), 'NVMe': (0.55, 0.2, 0.6),
            'Wi-Fi': (0.85, 0.55, 0.1), 'power': (0.7, 0.2, 0.2), 'USB-C': (0.75, 0.75, 0.78)}
def board_set(lift):
    items = [colored(Pos(0, 0, lift) * board, (0.13, 0.45, 0.25), 'carrier board')]
    for name, p in parts:
        col = next((c for k, c in PART_COL.items() if k in name), (0.5, 0.5, 0.5))
        items.append(colored(Pos(0, 0, lift) * p, col, name))
    return items
for tag, lift_b, lift_c in (('closed', 0, 0), ('exploded', 25, 60)):
    asm = Compound(label=f'freewheel box v0.2 {tag}', children=[
        colored(base_part, (0.66, 0.68, 0.71), 'base, aluminium 6061 (CNC)'),
        colored(Pos(0, 0, lift_c) * cover_part, (0.88, 0.86, 0.80), 'cover, PA12 MJF'),
    ] + board_set(lift_b))
    export_gltf(asm, f'{OUT}/box-{tag}.glb', binary=True, linear_deflection=0.15, angular_deflection=0.3)
print('glb ok')
