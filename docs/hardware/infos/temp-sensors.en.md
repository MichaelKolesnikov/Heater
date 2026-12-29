# Temperature probes — DS18B20, waterproof (≥ 2 pcs)

> Sources: the seller listing (AliExpress) and the datasheet; sheet 08 of the
> [connection-diagram](../../connection-diagram.pdf).
> Русская версия: [temp-sensors.md](temp-sensors.md)

## Listing data (AliExpress)

- Waterproof DS18B20 probe with a pluggable terminal; used for water/soil
  temperature control.
- Measuring range: −55…+125 °C; **the cable itself is rated only up to
  85 °C**.
- Resolution is programmable.
- The listing quotes a 3.0 V supply; the datasheet allows 3.0–5.5 V — this
  design powers the probes from 5 V.
- Probe wires: **yellow — DATA, red — VCC, black — GND** (adapter cables:
  DATA, VCC, BLK).

## Datasheet

<https://www.analog.com/media/en/technical-documentation/data-sheets/ds18b20.pdf>

## Status in the current build (single 36 V PSU)

Sheet 08: two probes on the shared **D4** line (`DQ_1W`); **one** **4.7 kΩ**
pull-up resistor on the shared line to +5 V; VDD to the Arduino 5 V
(externally powered, no parasite mode); supply and ground come from the
low-voltage section.

- Roles: the probe at the **tank outlet** regulates the heating; the inlet
  probe sits at the tank. **Both take part in protection** (the 50 °C
  software threshold does not replace it — see heater.en.md).
- Verify the ROM addresses: `uno-demo` prints the `OUT` and `IN` addresses;
  by default the first sensor found is treated as the outlet. Check by
  warming one probe by hand in IDLE, then fix the assignment in the config
  and rebuild the firmware before enabling the heater.

## Archived revision (thermal-loop-mos)

BT1 «DS18B20 · tank outlet», BT2 «DS18B20 · tank inlet»; symbol
`ThermalStand:DS18B20_Probe` (pin numbering as for a TO-92 DS18B20);
R1 4.7 kΩ pull-up on the shared DQ line — confirmed by calculation
(R2 4.7 kΩ in the same revision is the flow-sensor OUT pull-up on D2).
