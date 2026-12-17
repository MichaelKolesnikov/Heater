//! USB control for three separate active-high DC MOS modules.
//! D5 heater, D9 pump, D10 fan. D7 and D8 unused.
//! Both temperature probes and proven circulation are required for heat.
#![no_std]
#![no_main]
#![feature(abi_avr_interrupt)]

use arduino_hal::hal::wdt::{Timeout, Wdt};
use arduino_hal::simple_pwm::*;
use panic_halt as _;
use thermal_core::config::{P1_CAL, P2_CAL};
use thermal_core::ds18b20::{self, Temperatures};
use thermal_core::onewire::{OneWire, RomId};
use thermal_core::protocol::{self, Command, LineReader};
use thermal_core::supervisor::{CmdError, Inputs, Supervisor};
use thermal_core::{flow, mos, pressure, rx, time};

type Console = arduino_hal::hal::usart::Usart0<arduino_hal::DefaultClock>;

#[avr_device::interrupt(atmega328p)]
fn TIMER2_COMPA() {
    time::on_tick();
}

#[avr_device::interrupt(atmega328p)]
fn INT0() {
    flow::inc();
}

#[avr_device::interrupt(atmega328p)]
fn USART_RX() {
    rx::on_byte();
}

#[arduino_hal::entry]
fn main() -> ! {
    let dp = arduino_hal::Peripherals::take().unwrap();
    let pins = arduino_hal::pins!(dp);
    // Keep the low port latches behind all three PWM outputs. Do not
    // connect a timer until the corresponding command is nonzero.
    let timer0 = Timer0Pwm::new(dp.TC0, Prescaler::Prescale64);
    let timer1 = Timer1Pwm::new(dp.TC1, Prescaler::Prescale64);
    let mut heat = pins.d5.into_output().into_pwm(&timer0);
    let mut pump = pins.d9.into_output().into_pwm(&timer1);
    let mut fan = pins.d10.into_output().into_pwm(&timer1);
    mos::drive(&mut heat, 0);
    mos::drive(&mut pump, 0);
    mos::drive(&mut fan, 0);

    let mut serial = arduino_hal::default_serial!(dp, pins, 57600);
    serial.listen(arduino_hal::hal::usart::Event::RxComplete);
    let mut led = pins.d13.into_output();
    let mut adc = arduino_hal::Adc::new(dp.ADC, Default::default());
    let a0 = pins.a0.into_analog_input(&mut adc);
    let a1 = pins.a1.into_analog_input(&mut adc);
    let _flow_pin = pins.d2.into_floating_input();
    let mut bus = OneWire::new(pins.d4.into_opendrain_high());

    // Hardware PWM continues autonomously. Reset to IDLE if the main
    // loop stops servicing the outputs, or the millisecond clock stalls.
    let mut watchdog = Wdt::new(dp.WDT, dp.CPU.mcusr());
    watchdog.start(Timeout::Ms1000).unwrap();
    let mut last_feed = 0;
    time::init(dp.TC2);
    dp.EXINT.eicra().modify(|_, w| w.isc0().set(0x02));
    dp.EXINT.eimsk().modify(|_, w| w.int0().set_bit());
    unsafe { avr_device::interrupt::enable() };

    let mut lines = LineReader::new();
    let mut sup = Supervisor::new();
    let mut found = [RomId::ZERO; 4];
    let nfound = bus.search_all(&mut found);
    let (outlet, inlet) = ds18b20::assign_probes(&found[..nfound]);
    let _ = ufmt::uwrite!(&mut serial, "MOS ready. OFF. OUT=");
    print_rom(&mut serial, outlet);
    let _ = ufmt::uwrite!(&mut serial, " IN=");
    print_rom(&mut serial, inlet);
    let _ = ufmt::uwriteln!(&mut serial, " HELP");

    let mut temperatures = Temperatures::new(outlet, inlet);
    let mut next_telemetry = 0;

    loop {
        temperatures.poll(&mut bus);
        let inp = Inputs {
            now_ms: time::millis(),
            t_out_mc: temperatures.outlet_mc,
            t_in_mc: temperatures.inlet_mc,
            flow_pulses: flow::count(),
        };
        let previous = sup.state();
        // Evaluate new readings before accepting START/CLEAR, even if a
        // PC command happens to coincide with a sensor failure.
        sup.tick(&inp);
        let received = rx::pop();
        let cmd = match received {
            Ok(Some(b)) => lines.push(b).map(protocol::parse),
            Ok(None) => None,
            Err(()) => {
                lines = LineReader::new();
                sup.command_stop();
                None
            }
        };
        let result = if let Some(c) = cmd {
            let result = sup.apply(c, &inp);
            sup.tick(&inp);
            result
        } else {
            Ok(())
        };

        // No blocking serial writes between a stop/trip and the pin update.
        let out = sup.outputs();
        mos::drive(&mut heat, mos::duty(out.heat_pct));
        mos::drive(&mut pump, mos::duty(out.pump_pct));
        mos::drive(&mut fan, mos::duty(out.fan_pct));
        if inp.now_ms != last_feed {
            watchdog.feed();
            last_feed = inp.now_ms;
        }

        if received.is_err() {
            let _ = ufmt::uwriteln!(&mut serial, "ERR RX STOP");
        }
        if let Some(c) = cmd {
            reply(&mut serial, c, result);
        }
        if sup.state() != previous {
            let _ = ufmt::uwriteln!(
                &mut serial,
                "STATE {} fault={}",
                sup.state().name(),
                sup.fault().name()
            );
        }
        let periodic = time::reached(inp.now_ms, next_telemetry);
        if periodic {
            led.toggle();
            next_telemetry = inp.now_ms.wrapping_add(1000);
        }
        if periodic || cmd == Some(Command::Status) {
            print_status(
                &mut serial,
                &sup,
                &inp,
                adc.read_blocking(&a0),
                adc.read_blocking(&a1),
            );
        }
    }
}

fn print_rom(s: &mut Console, rom: Option<RomId>) {
    if let Some(id) = rom {
        for b in id.0 {
            let _ = ufmt::uwrite!(s, "{:02X}", b);
        }
    } else {
        let _ = ufmt::uwrite!(s, "ERR");
    }
}

fn print_target(s: &mut Console, mc: Option<i32>) {
    if let Some(value) = mc {
        let tenths = (value / 100) as u16;
        let _ = ufmt::uwrite!(s, "{}.{}", tenths / 10, tenths % 10);
    } else {
        let _ = ufmt::uwrite!(s, "OFF");
    }
}

fn reply(s: &mut Console, cmd: Command, result: Result<(), CmdError>) {
    if let Err(e) = result {
        let _ = ufmt::uwriteln!(
            s,
            "ERR {}",
            match e {
                CmdError::NotIdle => "NOT_IDLE",
                CmdError::FaultLatched => "FAULT_LATCHED",
                CmdError::SensorFault => "SENSOR_FAULT",
                CmdError::OverTemp => "OVER_TEMP",
                CmdError::PumpOff => "SET PUMP 1..100",
                CmdError::TargetRange => "TEMP 1..49 C",
            }
        );
        return;
    }
    match cmd {
        Command::Ping => {
            let _ = ufmt::uwriteln!(s, "PONG");
        }
        Command::Help => {
            let _ = ufmt::uwriteln!(
                s,
                "PING STATUS START STOP CLEAR\nSET PUMP|FAN|HEAT 0..100\nSET TEMP 1..49 C (e.g. SET TEMP 35.5) or SET TEMP OFF\nAUTO uses SET HEAT as ON duty (default 0)."
            );
        }
        Command::Start => {
            let _ = ufmt::uwriteln!(s, "OK START");
        }
        Command::Stop | Command::StopAll => {
            let _ = ufmt::uwriteln!(s, "OK STOP");
        }
        Command::ClearFault => {
            let _ = ufmt::uwriteln!(s, "OK CLEAR");
        }
        Command::SetHeat(v) => {
            let _ = ufmt::uwriteln!(s, "OK SET HEAT {}", v);
        }
        Command::SetPump(v) => {
            let _ = ufmt::uwriteln!(s, "OK SET PUMP {}", v);
        }
        Command::SetFan(v) => {
            let _ = ufmt::uwriteln!(s, "OK SET FAN {}", v);
        }
        Command::SetTemp(t) => {
            let _ = ufmt::uwrite!(s, "OK SET TEMP ");
            print_target(s, t);
            let _ = ufmt::uwriteln!(s, "");
        }
        Command::Status => {}
        Command::ParseError => {
            let _ = ufmt::uwriteln!(s, "ERR PARSE");
        }
        _ => {
            let _ = ufmt::uwriteln!(s, "ERR UNKNOWN (HELP)");
        }
    }
}

fn print_temp(s: &mut Console, v: Option<i32>) {
    if let Some(mc) = v {
        let _ = ufmt::uwrite!(s, "{}", mc);
    } else {
        let _ = ufmt::uwrite!(s, "ERR");
    }
}

fn print_celsius(s: &mut Console, reading: Option<i32>) {
    if let Some(mc) = reading {
        let v = mc.unsigned_abs();
        let _ = ufmt::uwrite!(
            s,
            "{}{}.{}{}{}",
            if mc < 0 { "-" } else { "" },
            v / 1000,
            v / 100 % 10,
            v / 10 % 10,
            v % 10
        );
    } else {
        let _ = ufmt::uwrite!(s, "ERR");
    }
}

fn print_status(s: &mut Console, sup: &Supervisor, inp: &Inputs, p1: u16, p2: u16) {
    let out = sup.outputs();
    let (sp_heat, sp_pump, sp_fan) = sup.setpoints();
    let mv1 = pressure::counts_to_mv(p1);
    let mv2 = pressure::counts_to_mv(p2);
    let hz = sup.flow_hz_x10();
    let _ = ufmt::uwrite!(
        s,
        "TLM state={} fault={} mode={} target_c=",
        sup.state().name(),
        sup.fault().name(),
        if sup.target_mc().is_some() {
            "AUTO"
        } else {
            "MANUAL"
        }
    );
    print_target(s, sup.target_mc());
    let _ = ufmt::uwrite!(s, " outlet_c=");
    print_celsius(s, inp.t_out_mc);
    let _ = ufmt::uwrite!(s, " inlet_c=");
    print_celsius(s, inp.t_in_mc);
    let _ = ufmt::uwrite!(s, " tout_mc=");
    print_temp(s, inp.t_out_mc);
    let _ = ufmt::uwrite!(s, " tin_mc=");
    print_temp(s, inp.t_in_mc);
    let _ = ufmt::uwriteln!(
        s,
        " p1_counts={} p1_mv={} p1_kpa_x10={} p2_counts={} p2_mv={} p2_kpa_x10={} dp_mv={} flow_hz_x10={} flow_lmin_x100={} flow_pulses={} heat_sp={} heat_out={} pump_sp={} pump_out={} fan_sp={} fan_out={}",
        p1,
        mv1,
        pressure::mv_to_kpa_x10(&P1_CAL, mv1),
        p2,
        mv2,
        pressure::mv_to_kpa_x10(&P2_CAL, mv2),
        mv2 as i32 - mv1 as i32,
        hz,
        flow::lmin_x100(hz),
        inp.flow_pulses,
        sp_heat,
        out.heat_pct,
        sp_pump,
        out.pump_pct,
        sp_fan,
        out.fan_pct
    );
}
