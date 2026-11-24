# RK3588J carrier board

The box's main board: a custom carrier for the **Forlinx FET3588J-C** module (RK3588J, 8 GB LPDDR4x, 64 GB eMMC, -40 to +85 °C). The module holds the CPU, RAM, eMMC and PMIC; this board holds everything else: power, modems, storage, camera, sensors, buttons.

Designed in KiCad, starting from Forlinx's reference carrier (OK3588J-C). Prototypes made and assembled by JLCPCB (fallback PCBWay).

## Status

- [ ] Get Forlinx design files (see below)
- [ ] Schematic, block by block (order below)
  - [x] Power sheet, rev 0.1 (`power.kicad_sch`): ERC clean, values from datasheets, every part has its LCSC number (stock checked 2026-11-23)
  - [x] Modems sheet, rev 0.1 (`modems.kicad_sch`): ERC clean, values from Quectel's hardware design guide, every part has its LCSC number (checked 2026-11-24). Host-side nets (`Mx_USB_DP/DM`, `Mx_PWR_EN`, `Mx_ON`, `Mx_RST`) are global labels waiting for the module sheet
- [x] Placement preview, rev 0.2 (`carrier-rk3588.kicad_pcb`): 150 × 100 mm placeholder outline, 6 layers, power and modem parts placed (not routed), module area reserved, JLCPCB 6-layer rules (0.09 mm track/space, 0.15 mm drill) in the project file. DRC: 0 violations (unrouted)
- [ ] Placement against the enclosure
- [ ] Layout (6 layers, impedance-controlled)
- [ ] Review (DRC, JLCPCB DFM, a second pair of eyes)
- [ ] Order 5 boards, assembled

## Module facts (FET3588J-C product spec, 2026-03-31)

| | |
|---|---|
| CPU | RK3588J: 4× Cortex-A76 @ 1.6 GHz + 4× Cortex-A55 @ 1.3 GHz |
| Video | H.264 / H.265 encode up to 8K@30 (MPP) |
| Supply | Standard version 12 V; **wide-range 5–13 V version on request** (ordering this one) |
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
| RTC | I2C | PCF8563 + CR1220 cell: the module has no RTC (Forlinx, 2026-11-24), their carrier uses a PCF8563 |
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
VSYS (9–12 V, 4× 22 µF) ─ module (5–13 V in)
VSYS ─ TPS568230  ─ +3V3, 8 A (Wi-Fi, SSD, sensors)
VSYS ─ TPS568230 ×2 ─ M1_VCC, M2_VCC, 3.66 V (one per modem, see Modems)
VSYS ─ TPS563201  ─ +5V, 3 A (camera and mic VBUS, fan, button pad)
INA3221 @ 0x40: ch1 input 1, ch2 input 2, ch3 system
```

| Choice | Why |
|---|---|
| CH224A, not CH224K | Same pinout; the K's VBUS pin is rated 13.5 V max and WCH recommends the A (32 V). Rset 24 kΩ on CFG1 = 12 V. If the bank can't do 12 V the sink stays at 5 V |
| Ideal-diode OR (LM5050-1 + N-MOSFET) | Both banks feed VSYS; pulling one out is seamless, no switchover logic |
| 20 mΩ shunts | INA3221 full scale 163.8 mV → 8.2 A, 2 mA resolution |
| Ceramic bulk on VSYS (4× 22 µF), no tantalum | No 100 µF / 25 V tantalum in JLCPCB stock; the ideal-diode OR needs no hold-up energy |
| TPS568230 (8 A) instead of TPS566231P | The TPS566231 footprint is missing from KiCad 10's library; the TPS568230 has one, more current for modem peaks, in stock |
| TPS568230: 600 kHz Eco-mode (MODE 330 k / 5.1 k), 1.5 µH, 100 k / 22 k (3.33 V, Basic parts) + 47 pF, 6× 22 µF, EN = VCC/2 | TI SLVSEY5C tables 1 and 3; EN is rated 4 V max, so it is fed from VCC (5 V) through 100 k / 100 k |
| TPS563201: 3.3 µH, 51 k + 5.1 k / 10 k (5.08 V, Basic parts), 2× 22 µF | TI SLVSD90B table 7-2 for 5 V |
| Basic parts wherever the value allows | 6 layers force Standard assembly, where every Extended part type costs a feeder-loading fee; Promotional Extended parts are free only in Economic assembly |

### Power parts (JLCPCB, stock checked 2026-11-23)

| Ref | Part | LCSC | Stock | Type |
|---|---|---|---|---|
| U1, U2 | WCH CH224A | C42459160 | 340, **pre-order** (min 27) | Extended |
| U3, U4 | TI LM5050MKX-1/NOPB | C473393 | 39 346 | Extended |
| Q1, Q2 | Vishay SI4162DY-T1-GE3 (30 V, 7.9 mΩ) | C727585 | 3 379 | Extended |
| U5 | TI INA3221AIRGVR | C181255 | 5 344 | Extended |
| U6 | TI TPS568230RJER | C2878938 | 2 869 | Extended |
| U7 | TI TPS563201DDCR | C116592 | 111 295 | Extended |
| L1 | cjiang FXL0630-1R5-M (1.5 µH, 12 A) | C167217 | 26 768 | Extended |
| L2 | cjiang FXL0630-3R3-M (3.3 µH, 8.5 A) | C167219 | 96 734 | Extended |
| J1, J2 | GCT USB4125-GF-A-0190 (USB-C 6P) | C5246813 | 1 663 | Extended |
| F1, F2 | Littelfuse 0466005.NRHF (5 A, 32 V, 1206) | C57525 | 21 412 | Extended |
| D1, D2 | Littelfuse SMAJ13A | C148214 | 8 613 | Extended |
| RS1–RS3 | FOJAN FRM252WFR020TN (20 mΩ 1 % 2 W, 2512) | C7420049 | 48 641 | Extended |
| 22 µF 25 V 0805 ×12 | Samsung CL21A226MAQNNNE | C45783 | 4.7 M | Basic |
| 10 µF 25 V 0805 ×3 | Samsung CL21A106KAYNNNE | C15850 | 9.5 M | Basic |
| 1 µF 50 V 0603 ×2 | Samsung CL10A105KB8NNNC | C15849 | 12 M | Basic |
| 1 µF 25 V 0402 | Samsung CL05A105KA5NQNC | C52923 | 13 M | Basic |
| 100 nF 50 V 0402 ×2 | Samsung CL05B104KB54PNC | C307331 | 20 M | Basic |
| 100 nF 16 V 0402 ×8 | Samsung CL05B104KO5NNNC | C1525 | 33 M | Basic |
| 47 pF C0G 0402 | FH 0402CG470J500NT | C1567 | 740 729 | Basic |
| Resistors 0402 1 % | UniOhm 0402WGF… (10k C25744, 2k2 C25879, 100k C25741, 20k C25765: Basic; 5.1k C25905: Basic; 24k C25769, 90.9k C26989, 54.9k C11626, 330k C25778: Extended) | | > 390 k each | |

Risks: the CH224A is a pre-order part (340 units, minimum 27), order it early or consign it. Values and LCSC numbers live in each symbol's `LCSC` and `MPN` fields; export the JLCPCB BOM from KiCad.

Open points:
- `PD_GOOD1_N`, `PD_GOOD2_N`, `PWR_WARN_N`, `PWR_CRIT_N`, `I2C_PWR_*` go to module GPIO / I2C once the pinout is in; the I2C pull-up voltage must match the RK3588 I/O domain
- The modems get their own 3.7 V bucks on their sheet (done), so +3V3 only feeds Wi-Fi, SSD and sensors
- Board-mounted USB-C for now; the final box may use sealed panel connectors cabled to the board

## Modems (`modems.kicad_sch`)

Two Quectel EM060K-GL (LTE Cat 6, M.2 3042 Key B) on USB 2.0. Source: Quectel EM060K Series & EM120K-GL Hardware Design V1.2.

| Choice | Why |
|---|---|
| One TPS568230 per modem, 3.66 V (51k / 10k), 1.5 µH, 47 pF, Eco-mode | Quectel: 3.135–4.4 V, typ. 3.7 V, 2 A continuous / 3 A peak; 3.3 V minus drops is too close to 3.135 V. Same part types as the 3.3 V rail: no new feeder fee |
| EN = host GPIO `Mx_PWR_EN`, 100k pull-down | Modem off at boot; the host can power-cycle a stuck modem. Power-off order: `Mx_ON` low, wait > 6.6 s, then `Mx_PWR_EN` low (Quectel 3.3) |
| 2× 220 µF polymer + 1 µF / 100 nF / 33 pF / 10 pF per VCC group, SMAJ5.0A | Quectel figure 8 (burst transmission). Total COUT 484 µF, under TI's 500 µF max |
| `FULL_CARD_POWER_OFF#` driven directly by `Mx_ON` | 3.3 V tolerant, 100k pull-down inside the modem |
| `RESET#` through a 2N7002 (`Mx_RST` active high) | Open drain required; 200–600 ms pulse |
| USB 2.0 through 0 Ω near the socket, no ESD | Quectel figure 17; internal link, no external connector |
| nano-SIM hinged lid with card detect (SMN-305-ARP7) | Hinged lid holds the card on a vibrating bike; detect handled by the modem (`AT+QSIMDET`) |
| SIM: 22 Ω series, 20k pull-up on DATA, 33 pF, 100 nF, SRV05-4 | Quectel figures 14–15; no pull-up on `SIM_DET` |
| Left open: W_DISABLE1/2#, DPR, WAKE_ON_WAN#, WWAN_LED#, CONFIG_x, USB 3.0, PCIe, SIM2 | Airplane mode, GNSS and status through AT commands; no Extended LED part |

### Modem parts (JLCPCB, checked 2026-11-24)

| Ref | Part | LCSC | Type |
|---|---|---|---|
| J101, J201 | HOAUC HYCW11B-05NGFF-320B (M.2 Key B, 67P, 3.05 mm, with post) | C41430834 | Extended, 852 in stock |
| J102, J202 | SMN-305-ARP7 (nano-SIM, hinged lid, card detect) | C720512 | Extended |
| U101, U201 | TI TPS568230RJER | C2878938 | Extended (already used) |
| L101, L201 | cjiang FXL0630-1R5-M | C167217 | Extended (already used) |
| U102, U202 | SRV05-4 (4-line ESD, 0.8 pF) | C2985619 | Extended |
| D101, D201 | SMAJ5.0A | C50087759 | Extended |
| 220 µF ×4 | Lelon OVZ221M0JTR-0604 (polymer, 6.3 V) | C250096 | Extended |
| Q101, Q201 | CJ 2N7002 | C8545 | Basic |
| 22 Ω, 0 Ω, 20k, 33 pF, 10 pF, and the power sheet values | | C25092, C17168, C25765, C1562, C32949 | Basic |

Footprints (`freewheel.pretty`, not in KiCad's library): converted from the JLCPCB/EasyEDA footprints with `easyeda_fp.py`, coordinates rounded to 0.01 mm, then checked against the maker drawings. M.2: the maker drawing is a bottom view (posts and pins drawn solid), so it is the mirror of the top-view footprint; pin 1 on the small-post side, even row on the post side, card extends towards +Y; mounting pads 76/77 to tie to GND when routing. SIM: pad 8 = S/W (normally open, closes to C5 with a card), pads 9–11 = shell.

Still to do: M.2 standoff (SMT M2 nut, e.g. SMTSO2020CTJ C2915626, height to match the socket), the modem antenna cable route in the enclosure.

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
- ~~Exact part number of the 4 mating connectors~~: **Hirose DF40C-100DP-0.4V(51)** (male, 100 pins, 0.4 mm), LCSC C531031, in JLCPCB stock (3 586 on 2026-11-24). Footprint still to check against Forlinx's drawing
- Module mechanical drawing (connector positions, mounting holes)
- Linux BSP and the flashing tool
