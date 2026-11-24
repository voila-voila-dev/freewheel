# RK3588J carrier board

The box's main board: a custom carrier for the **Forlinx FET3588J-C** module (RK3588J, 8 GB LPDDR4x, 64 GB eMMC, -40 to +85 °C). The module holds the CPU, RAM, eMMC and PMIC; this board holds everything else: power, modems, storage, camera, sensors, buttons.

Designed in KiCad, starting from Forlinx's reference carrier (OK3588J-C). Prototypes made and assembled by JLCPCB (fallback PCBWay).

## Status

- [ ] Get Forlinx design files (see below)
- [ ] Schematic, block by block (order below)
  - [x] Power sheet, rev 0.1 (`power.kicad_sch`): ERC clean, values from datasheets, every part has its LCSC number (stock checked 2026-11-23)
  - [x] Modems sheet, rev 0.1 (`modems.kicad_sch`): ERC clean, values from Quectel's hardware design guide, every part has its LCSC number (checked 2026-11-24). Host-side nets (`Mx_USB_DP/DM`, `Mx_PWR_EN`, `Mx_ON`, `Mx_RST`) are global labels waiting for the module sheet
  - [x] NVMe, USB (camera + mic), Sensors and UI sheets, rev 0.1: ERC clean (only the 31 host-side labels wait for the module sheet), every pin checked in the netlist
- [x] Placement preview, rev 0.2 (`carrier-rk3588.kicad_pcb`): 150 × 100 mm placeholder outline, 6 layers, power, modem, NVMe, USB and sensor parts placed (238 footprints, 170 × 120 mm placeholder) (not routed), module area reserved, JLCPCB 6-layer rules (0.09 mm track/space, 0.15 mm drill) in the project file. DRC: 0 violations (unrouted)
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
VSYS ─ TPS568230  ─ +5V, 8 A (camera and mic VBUS, fan, button pad, status LED)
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
| 5 V: TPS568230 at 800 kHz Eco-mode (MODE 330 k / 15 k), 1.5 µH, 51 k + 22 k / 10 k (4.98 V), 47 pF, 3× 22 µF | Was a TPS563201 (3 A). The DJI checks (camera and Mic 3 receiver both charge from the box, 1.5 A each) push the 5 V load to ~3.5 A. Same part types as the 3.3 V rail: two Extended types (TPS563201, 3.3 µH) gone. TI table 3, 5 V row at 800 kHz |
| Basic parts wherever the value allows | 6 layers force Standard assembly, where every Extended part type costs a feeder-loading fee; Promotional Extended parts are free only in Economic assembly |

### Power parts (JLCPCB, stock checked 2026-11-23)

| Ref | Part | LCSC | Stock | Type |
|---|---|---|---|---|
| U1, U2 | WCH CH224A | C42459160 | 340, **pre-order** (min 27) | Extended |
| U3, U4 | TI LM5050MKX-1/NOPB | C473393 | 39 346 | Extended |
| Q1, Q2 | Vishay SI4162DY-T1-GE3 (30 V, 7.9 mΩ) | C727585 | 3 379 | Extended |
| U5 | TI INA3221AIRGVR | C181255 | 5 344 | Extended |
| U6 | TI TPS568230RJER | C2878938 | 2 869 | Extended |
| U7 | TI TPS568230RJER (5 V) | C2878938 | 2 869 | Extended (same as U6) |
| L1 | cjiang FXL0630-1R5-M (1.5 µH, 12 A) | C167217 | 26 768 | Extended |
| L2 | cjiang FXL0630-1R5-M (1.5 µH, 12 A) | C167217 | 26 768 | Extended (same as L1) |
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

## NVMe (`nvme.kicad_sch`)

M.2 Key M socket (HOAUC HYCW25M-05NGFF-230B, LCSC C41430851, footprint converted from JLCPCB, same geometry as the Key B one), 2230 or 2242 SSD, PCIe 3.0 x4 from the RK3588 PCIe3x4 controller. Host TX → card `PERx` through 220 nF AC caps (Basic C16772); card TX caps are on the SSD. 10k pull-ups on `CLKREQ#` and `PEWAKE#`. 3.3 V from the main rail, 2× 22 µF + 2× 100 nF. Unused: `SUSCLK`, `DEVSLP`, `LED1#`, `PEDET`.

## USB (`usb.kicad_sch`)

| Port | Design | Why |
|---|---|---|
| Camera (USB-C, USB 3.0) | TI HD3SS3220 in GPIO mode, DFP (`PORT` 10k to 5 V), 1.5 A advertised (`CURRENT_MODE` 2× 1M = 500k), 1M on `VBUS_DET` (TI: 900k), 200k on `DIR` | RK3588 USB3 host on the combo PHY has no Type-C lane swap: the HD3SS3220 reads CC and muxes the SuperSpeed pair |
| | VBUS: SY6280AAC (Ilim 6800 / 3.3k = 2.06 A typ., top of the SY6280 range, above the 1.5 A advertised), EN = HD3SS3220 `ID` inverted by a 2N7002 | VBUS only once a sink is attached (cold socket). A tighter limit (4.7k, 1.45 A typ., ±25 %) could trip below 1.5 A |
| | `CAM_CC_EN_N` host GPIO with 100k pull-up | TI: hold `ENn_CC` high until 5 V and 3.3 V are up |
| | ESD: 2× TPD4EUSB30 (0.3 pF) on the SuperSpeed lines, SRV05-4 on D+/D-/CC | < 0.3 pF needed at 5 Gbps |
| Mic receiver (USB-C, USB 2.0) | Rp 22k to 5 V on CC1/CC2 (1.5 A advertised), SY6280AAC Ilim 2.06 A, EN = `MIC_VBUS_EN` (100k pull-down), SRV05-4 | The Mic 3 receiver charges its battery from the host (DJI: 5 V / 2 A charger) |

Both ports: Molex 105450-0101 (C134092, KiCad footprint).

## Sensors (`sensors.kicad_sch`)

- I2C bus shared with the INA3221 (`I2C_PWR_*`, 2k2 on the power sheet): INA3221 0x40, LM75B 0x48 (near the module) and 0x49 (near the modems), PCF8563 0x51
- RTC: PCF8563T + 32.768 kHz 12.5 pF crystal, CR1220 (XDCR-1220-006, converted footprint) OR-ed with 3.3 V through a BAT54C, `RTC_INT_N` 10k pull-up. Holder polarity not marked on the drawing: pad 1 assumed +, a reversed cell is blocked by the BAT54C (backup lost, nothing damaged): check on the first board
- Fan (5 V, JST SH 4-pin): pin 1 switched ground (AO3400A, `FAN_EN`), pin 2 +5V, pin 3 tach (10k pull-up, 1k series to `FAN_TACH`), pin 4 open-drain PWM (2N7002, `FAN_PWM` inverted); B5819W flyback

### Checked against DJI's documents (2026-11-24)

| Device | What DJI says | Consequence for the board |
|---|---|---|
| Osmo Action 6 | Webcam mode over USB-C ("functions as a webcam input device", manual 3.5). USB version, webcam resolution and USB audio not documented. Fast charge needs PD 3.0 ≥ 30 W. Do not run it on external power without its battery. Battery 7.5 Wh, 240 min at 1080p | USB 3.0 wiring with the HD3SS3220 kept (harmless if the camera only talks USB 2.0). No PD on our port: 5 V / 1.5 A (7.5 W) is enough to run it and slowly charge it, with its battery inside. Test webcam mode (MJPG/H.264, Linux UVC) as soon as the box runs |
| DJI Mic 3 receiver | USB-C digital audio to computers (4-track over USB with some software), charge max 5 V, DJI charger 5 V / 2 A, -10 to 45 °C | Mic port advertises 1.5 A with a 2.06 A limit. The transmitters can also connect straight to the camera (Action 6 manual: up to two DJI transmitters): whether the camera then sends that audio over USB in webcam mode is not documented, so the mic port stays |
| Both | Consumer temperature ranges (-20 / -10 to 45 °C), unlike the board (-40 to 85 °C) | The cold limit of the rig is the camera and the mic, not the box |

Power budget with both ports charging: module 10–12 W, modems up to 2× 7 W peaks, SSD up to 8 W, 5 V loads up to ~17 W: ~50 W worst case, more than one 12 V / 3 A bank (36 W) behind the ideal-diode OR. Real loads are lower and peaks rarely coincide, but use 12 V / 3 A banks and measure on the first board (INA3221).

## UI (`ui.kicad_sch`)

- Status LED: XL-1615RGBC-RF (C965840), common anode on +5V, 470 Ω + 2N7002 per colour, host PWM GPIOs `LED_R/G/B` (100k pull-downs). Footprint drawn from the maker drawing (top view: 1 R, 2 anode, 3 G, 4 B): the EasyEDA footprint swaps G and B
- Button pad: JST GH 4-pin (C189895): 1 +5V through a SY6280AAC (2.06 A max, `PAD_PWR_EN`), 2 TX (box → pad), 3 RX (pad → box), 4 GND; 100 Ω series and SRV05-4 on the UART. 3.3 V UART levels: the pad MCU must run its I/O at 3.3 V

### New parts (JLCPCB, checked 2026-11-24)

| Part | LCSC | Type |
|---|---|---|
| HOAUC HYCW25M-05NGFF-230B (M.2 Key M) | C41430851 | Extended, 1 482 in stock |
| TI HD3SS3220IRNHR | C701817 | Extended, 762 in stock |
| Molex 1054500101 (USB-C 24P) ×2 | C134092 | Extended |
| TPD4EUSB30 ×2 | C558427 | Extended |
| SY6280AAC ×2 | C55136 | Extended |
| NXP PCF8563T/5 | C7440 | Extended |
| 32.768 kHz crystal SF32WK32768D31T002 | C271654 | Extended |
| BAT54C | C37704 | Extended |
| XDCR-1220-006 (CR1220 holder) | C7498147 | Extended |
| NXP LM75BD ×2 | C34565 | Extended |
| JST SM04B-SRSS-TB | C160404 | Extended |
| Xinglight XL-1615RGBC-RF (RGB LED) | C965840 | Extended |
| JST SM04B-GHS-TB | C189895 | Extended |
| AO3400A, 2N7002, B5819W, 220 nF, 47k, 1M, 200k, 4.7k, 100 Ω | C20917, C8545, C8598, C16772, C25792, C26083, C25764, C25900, C25076 | Basic |

Extended part types so far: 12 (power, after the 5 V swap) + 5 (modems) + 13 = 30, about 90 $ of feeder fees per order (paid once per order, not per board).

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
