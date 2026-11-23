# RK3588J carrier board

The box's main board: a custom carrier for the **Forlinx FET3588J-C** module (RK3588J, 8 GB LPDDR4x, 64 GB eMMC, -40 to +85 °C). The module holds the CPU, RAM, eMMC and PMIC; this board holds everything else: power, modems, storage, camera, sensors, buttons.

Designed in KiCad, starting from Forlinx's reference carrier (OK3588J-C). Prototypes made and assembled by JLCPCB (fallback PCBWay).

## Status

- [ ] Get Forlinx design files (see below)
- [ ] Schematic, block by block (order below)
  - [x] Power sheet, rev 0.1 (`power.kicad_sch`): ERC clean, values from datasheets, parts to confirm against JLCPCB stock
- [ ] Placement against the enclosure
- [ ] Layout (6 layers, impedance-controlled)
- [ ] Review (DRC, JLCPCB DFM, a second pair of eyes)
- [ ] Order 5 boards, assembled

## Module facts (FET3588J-C product spec, 2026-03-31)

| | |
|---|---|
| CPU | RK3588J: 4× Cortex-A76 @ 1.6 GHz + 4× Cortex-A55 @ 1.3 GHz |
| Video | H.264 / H.265 encode up to 8K@30 (MPP) |
| Supply | **DC 5–13 V**, single input |
| Size | 50 × 68 mm, 4.92 mm high once mounted |
| Connectors | 4× 100-pin board-to-board, 0.4 mm pitch, 1.5 mm mated height |
| Flashing | USB OTG or SD card |
| OS | Linux 5.10.209 BSP, Forlinx Desktop 22.04 |
| Not on module | Wi-Fi, RTC battery, every connector |

## Interface allocation

| Function | Module interface | Notes |
|---|---|---|
| NVMe SSD (M.2 M-key 2230/2242) | PCIe 3.0, x4 (x2 is enough) | Industrial-temperature SSD; system + full-quality recording |
| Wi-Fi + BT (AW-CM276MA, Forlinx-supported) | PCIe 2.1 x1 (PIPE PHY0 or PHY1) + UART for BT | Chip-down module or M.2 E-key; u.FL antennas |
| Modem 1 (M.2 B-key, EM060K-GL) | USB 2.0 host 0 | USB 2.0 is plenty for LTE Cat 6 |
| Modem 2 (M.2 B-key) | USB 2.0 host 1 | |
| SIM 1, SIM 2 | Modem slots | One nano-SIM holder per slot, with card detect |
| Camera (Osmo Action, UVC webcam) | USB 3.1 host (USB3OTG_2, PIPE PHY2) | USB-C, 5 V VBUS with current limit |
| DJI Mic receiver | USB3OTG_1 (host mode) | USB-C; USB 2.0 speed is enough (UAC) |
| Service port (inside the box) | USB3OTG_0 (OTG) | Flashing (maskrom), adb/ssh over USB, recovery button next to it |
| Debug console | UART2 header | 3-pin, inside the box |
| Power monitoring | I2C | INA3221: input 1, input 2, system |
| RTC | I2C | HYM8563 / PCF8563 + CR1220 cell (to confirm the module's PMIC has none) |
| Temperatures | I2C + SoC TSADC | 2 sensors: board, near modems |
| Fan | PWM + tach GPIO | 5 V fan, MOSFET-driven |
| Handlebar button pad | UART + 5 V on a sealed connector | Small MCU on the pad, so new buttons are a software change |
| Power button | Module PMIC PWRON | |
| Status LED | GPIO | RGB, visible from outside |
| GNSS | Modem | No separate receiver |

Not used: HDMI, MIPI, Ethernet, SATA, audio codec. No output port (decision 2026-11-17).

## Power (`power.kicad_sch`)

```
USB-C in 1 ─ fuse 5 A ─ TVS SMAJ13A ─ CH224A (asks 12 V) ─ shunt 20 mΩ ─ Si4162DY + LM5050-1 (ideal diode) ─┐
USB-C in 2 ─ fuse 5 A ─ TVS SMAJ13A ─ CH224A (asks 12 V) ─ shunt 20 mΩ ─ Si4162DY + LM5050-1 (ideal diode) ─┴─ VOR ─ shunt 20 mΩ ─ VSYS
VSYS (9–12 V, 2× 100 µF) ─ module (5–13 V in)
VSYS ─ TPS566231P ─ +3V3, 6 A (modems, Wi-Fi, SSD, sensors)
VSYS ─ TPS563201  ─ +5V, 3 A (camera and mic VBUS, fan, button pad)
INA3221 @ 0x40: ch1 input 1, ch2 input 2, ch3 system
```

| Choice | Why |
|---|---|
| CH224A, not CH224K | Same pinout; the K's VBUS pin is rated 13.5 V max and WCH recommends the A (32 V). Rset 24 kΩ on CFG1 = 12 V. If the bank can't do 12 V the sink stays at 5 V |
| Ideal-diode OR (LM5050-1 + N-MOSFET) | Both banks feed VSYS; pulling one out is seamless, no switchover logic |
| 20 mΩ shunts | INA3221 full scale 163.8 mV → 8.2 A, 2 mA resolution |
| TPS566231P: 2.2 µH, 90.9 k / 20 k + 47 pF, 4× 22 µF | TI SLUSDQ7B table 7-2 for 3.3 V |
| TPS563201: 3.3 µH, 54.9 k / 10 k, 2× 22 µF | TI SLVSD90B table 7-2 for 5 V |

Open points:
- `PD_GOOD1_N`, `PD_GOOD2_N`, `PWR_WARN_N`, `PWR_CRIT_N`, `I2C_PWR_*` go to module GPIO / I2C once the pinout is in; the I2C pull-up voltage must match the RK3588 I/O domain
- `EN` of the 3.3 V buck is left open (enabled by internal pull-up); the modems get their own load switches on their sheet
- Pick JLCPCB parts (LCSC numbers) for every line, check stock, then fill the `LCSC` field
- Board-mounted USB-C for now; the final box may use sealed panel connectors cabled to the board

## Schematic order

1. Module connectors + power entry (PD sinks, mux, bucks) — the board must boot before anything else matters
2. Service USB + debug UART + power button + recovery: flash and get a shell
3. NVMe (PCIe 3.0)
4. Modems + SIMs
5. Camera + mic USB
6. Wi-Fi
7. Sensors, RTC, fan, LED, button pad connector

## PCB

- 6 layers, JLCPCB impedance-controlled stackup (JLC06161H-2116 or current equivalent)
- Impedances: USB 90 Ω differential, PCIe 85 Ω differential; follow Forlinx's hardware design guide for lengths and via rules
- The 4 mating connectors are machine-assembled by JLCPCB (0.4 mm pitch, not hand-solderable)

## Forlinx files to get

From the Forlinx Resource Center (account) or from the sales engineer:

- OK3588J-C carrier schematic (PDF, and sources if possible) and PCB
- FET3588J-C hardware design guide and pinout / PinMux table
- **Exact part number of the 4 mating connectors**, and their footprint
- Module mechanical drawing (connector positions, mounting holes)
- Linux BSP and the flashing tool
