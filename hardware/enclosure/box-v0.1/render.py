import trimesh, numpy as np, matplotlib
matplotlib.use('Agg')
import matplotlib.pyplot as plt
from mpl_toolkits.mplot3d.art3d import Poly3DCollection
import sys
D = sys.argv[1]
def load(n): return trimesh.load(f'{D}/{n}', force='mesh')
base, cover, board = load('base-aluminium.stl'), load('cover-pa12.stl'), load('board-preview.stl')
def shade(m, color, alpha=1.0, lift=0.0, ax=None, light=np.array([0.3, -0.5, 0.8])):
    v = m.vertices.copy(); v[:, 2] += lift
    tri = v[m.faces]
    n = m.face_normals
    k = np.clip(n @ (light / np.linalg.norm(light)), 0, 1) * 0.6 + 0.4
    c = np.array(matplotlib.colors.to_rgb(color))
    fc = np.clip(c[None, :] * k[:, None], 0, 1)
    pc = Poly3DCollection(tri, facecolors=np.c_[fc, np.full(len(fc), alpha)], edgecolors='none')
    ax.add_collection3d(pc)
def frame(ax, zmin, zmax, elev, azim):
    ax.set_xlim(-95, 95); ax.set_ylim(-70, 70); ax.set_zlim(zmin, zmax)
    ax.set_box_aspect((190, 140, zmax - zmin)); ax.view_init(elev=elev, azim=azim); ax.set_axis_off()
# 1. exploded view
fig = plt.figure(figsize=(12, 9), dpi=110); ax = fig.add_subplot(projection='3d')
shade(base, '#a8adb3', ax=ax); shade(board, '#2f7d4f', lift=18, ax=ax); shade(cover, '#e0dccf', alpha=0.85, lift=48, ax=ax)
frame(ax, -15, 75, 24, -60); ax.set_title('freewheel box v0.1: aluminium base (heat sink), board upside down, PA12 cover (exploded)', fontsize=11)
plt.tight_layout(); plt.savefig(f'{D}/exploded.png'); plt.close()
# 2. closed, front (USB-C side)
fig = plt.figure(figsize=(12, 7), dpi=110); ax = fig.add_subplot(projection='3d')
shade(base, '#a8adb3', ax=ax); shade(cover, '#e0dccf', ax=ax)
frame(ax, -15, 30, 18, -75); ax.set_title('Closed, front: 4 USB-C (2 battery inputs, mic, camera). 172 x 117 x 24 mm + 12 mm fins', fontsize=11)
plt.tight_layout(); plt.savefig(f'{D}/closed-front.png'); plt.close()
# 3. closed, rear (SMA, gland, vent)
fig = plt.figure(figsize=(12, 7), dpi=110); ax = fig.add_subplot(projection='3d')
shade(base, '#a8adb3', ax=ax, light=np.array([0.3, 0.6, 0.7])); shade(cover, '#e0dccf', ax=ax, light=np.array([0.3, 0.6, 0.7]))
frame(ax, -15, 30, 18, 105); ax.set_title('Closed, rear: 6 SMA antennas, cable gland (button pad), breather vent', fontsize=11)
plt.tight_layout(); plt.savefig(f'{D}/closed-rear.png'); plt.close()
# 4. section through the module (plane x = const)
sec_x = -129 + 82.5   # module centre in assembly coords (board flipped)
fig, ax = plt.subplots(figsize=(12, 4.2), dpi=110)
for m, col in ((base, '#8a9099'), (cover, '#c9c2ad'), (board, '#2f7d4f')):
    s = m.section(plane_origin=[sec_x, 0, 0], plane_normal=[1, 0, 0])
    if s is None: continue
    p2, _ = s.to_planar(to_2D=np.array([[0, 0, 1, -sec_x], [0, 1, 0, 0], [1, 0, 0, 0], [0, 0, 0, 1]]) @ np.eye(4))
    for poly in p2.polygons_full:
        xs, ys = poly.exterior.xy; ax.fill(xs, ys, color=col, lw=0)
        for i in poly.interiors:
            xs, ys = i.xy; ax.fill(xs, ys, color='white', lw=0)
ax.set_aspect('equal'); ax.set_title('Section through the module (side view): fins, base, thermal pedestal, board hanging upside down, cover', fontsize=10)
ax.set_xlabel('mm'); plt.tight_layout(); plt.savefig(f'{D}/section.png'); plt.close()
print('ok')
