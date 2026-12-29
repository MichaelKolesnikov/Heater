# thermal-loop-mos — предыдущая версия схемы KiCad

**Для стенда с двумя блоками питания (24 В и 12 В)** используйте [схему подключения в PDF](../../docs/connection-diagram.pdf), [интерактивную версию](../../docs/connection-diagram.html) или [редактируемый обзор draw.io](../../docs/heater-system.drawio).

- Блок 12 В питает нагреватель 50 Вт (D5) и один вентилятор Corsair A1225M12S 0,38 А (D10) через разные ключи. Итого около 4,55 А.
- Блок 24 В питает насос 19 Вт (D9) напрямую. Красная жила идёт на V+, чёрная на V− проверенного ключа с разрывом минуса.
- На новой схеме тахометр не задействован. До проверки ключей, разъёма вентилятора и независимой защиты нагрев оставьте отключённым.

Ниже описан прежний вариант с тремя источниками и тремя вентиляторами. Его соединения и номиналы защиты не применяйте к сборке с одним БП.

**ERC: 0 errors / 0 warnings** (kicad-cli via Konnect, after the 2026-12-17/18
revision). Schematic-only project: no PCB, no footprints — functional/
interface schematic of bench modules. The obsolete contactor scheme lives in `../thermal-loop-uno/`.

## Topology (matches docx §4.3 "Питание" + firmware contract)

Each load branch: **own LV supply → own fuse → own MOS-key module → load →
return through the key**. No contactor, no common power cutoff. All «0 V»
rails and the Uno GND meet at **one star point** at the PSU (mandatory for
non-isolated D4184-class modules); load current never flows through the Uno.

| Branch | Supply | Fuse | Key (SIG) | Load |
|---|---|---|---|---|
| Heat | PS1 `Supply_DC` (БП ТЭНа, TBD) | F1 TBD | U2 ← D5 `HEAT_CMD` | E1 `Load_DC` (ТЭН не идентифицирован) |
| Pump | PS2 `PSU_Brick_220V` (real brick, **rating TBD**) | F2 3 А | U3 ← D9 `PUMP_CMD` | M1 `Pump_DC24V` — 24 В, 19 Вт, 2 провода |
| FAN1 | PS3 (12 В) | F3 1 А | U4 ← D10 `FAN_CMD` | M2 `Fan_3pin_tach` — Corsair A1225M12S |
| FAN2 | PS3 (12 В) via `FAN_RAIL` | F4 2 А | U5 ← D10 | M3 `Fan_2wire` — DF1402512B2HN №1 |
| FAN3 | PS3 (12 В) via `FAN_RAIL` | F5 2 А | U6 ← D10 | M4 `Fan_2wire` — DF1402512B2HN №2 |

Keys are generic MOSFET-trigger modules (D4184/FR120N class, low-side: V+
internally tied to VIN, V− switched to GND, SIG active-high, COM→GND).

## Real parts & conditioning (from hw-info + web research, 2026-12-17)

- **Mains** J2 `Mains_Plug` → PS2 brick L/N/PE (`MAINS_L/N/PE`): PE → FG
  корпуса. Без исправного защитного заземления не включать. Защиту ввода
  подбирают по паспорту БП. Цепь PE не разрывать.
- **Pump**: ВКЛ/ВЫКЛ только — ШИМ-рубка 24 В запрещена (внутренний BLDC-драйвер).
  D1 SS54 у клемм насоса, C1 220 мкФ/50 В у ключа. Погружной: без воды не включать.
- **Fans**: ВКЛ/ВЫКЛ только. D2/D3/D4 SS14 у клемм, C2/C3/C4 220 мкФ/25 В у ключей.
- **Corsair tach** (open-collector, 2 имп/об): `FAN1_TACH` → D5 1N4148
  (катод к вентилятору) → `TACH_IN` → **D3/INT1**, подтяжка R3 4,7к к +5 В,
  фильтр C5 100 нФ. Читается только при включённом вентиляторе. Ключ —
  ВКЛ/ВЫКЛ (100 %/0 %): при ШИМ < 100 % низкосторонний ключ поднимает GND
  вентилятора и тахо/GND-цепи деградируют.
- **DS18B20** BT1/BT2: +5 В, общая DQ на D4, R1 4,7к — подтверждено расчётом.

## Uno pin map (vs `firmware-contract.md`) — matches

A0=`P1_ADC`, A1=`P2_ADC`, D2=`FLOW_HZ` (R2 4,7к), D4=`DQ_1W` (R1 4,7к),
D5=`HEAT_CMD`, D9=`PUMP_CMD`, D10=`FAN_CMD` (U4/U5/U6 параллельно),
D3=`TACH_IN` (INT1, свободен по контракту), D7/D8 — запас, помечены NC,
D13 не выведен. Питание датчиков — с Uno 5 В (USB).

## Open items (не решать молча)

1. **PSU brick rating** — снять шильдик. Если 12 В — переназначить на
   вентиляторную ветвь (F4/F5); насосу нужен БП 24 В ≥ 2 А.
2. **Heater identity** (E1, PS1, F1) — voltage/power TBD, независимая
   тепловая защита ТЭНа ещё не спроектирована (требование docx).
3. Solenoid EVI 7/9 — решено **не включать** в схему до выяснения роли
   (если понадобится: 12 В, 540 мА, flyback 1N4007, fuse T1A, D6/D7/D8).

## House notes (Konnect/KiCAD 10 quirks)

- Текстовые аннотации — **только в одну строку**: многострочный текст
  (перевод строки внутри строки) ломает загрузку схемы в kicad-cli 10
  ("Failed to load schematic").
- `add_junction` на середине провода **дублирует провод** вместо того чтобы
  резать его — после junction проверять файл на дубли (ERC: "Label connects
  more than one wire").
- Пин-запросы Konnect иногда называют нет именем value-строки компонента
  (`Arduino Uno R3`, `p1 · всасывание`…) — это артефакт запроса, вердикт — ERC.
- Embedded-копия символа в `.kicad_sch` не обновляется при правке библиотеки:
  если определение меняется — новое имя (`UnoR3_Interface_V2`) + пересоздание
  инстанса.

Exports: `tmp-files/hw-mos-export/thermal-loop-mos.pdf`,
`tmp-files/thermal-loop-mos.svg` ( regenerate: Konnect `export_schematic_pdf/svg`).
