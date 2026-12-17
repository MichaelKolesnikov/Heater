//! Interrupt-driven input: one status line takes longer than a whole PC
//! command. Losing a digit of a heat setting is not an acceptable fallback.
use arduino_hal::avr_device::interrupt;
use core::cell::RefCell;

const SIZE: usize = 128;

struct Rx {
    bytes: [u8; SIZE],
    head: u8,
    tail: u8,
    error: bool,
    discard: bool,
}

static RX: interrupt::Mutex<RefCell<Rx>> = interrupt::Mutex::new(RefCell::new(Rx {
    bytes: [0; SIZE],
    head: 0,
    tail: 0,
    error: false,
    discard: false,
}));

fn next(i: u8) -> u8 {
    (i + 1) & (SIZE as u8 - 1)
}

pub fn on_byte() {
    // The main loop uses the HAL only to transmit. This ISR is the sole
    // reader of UDR0. Read the UART flags before consuming the data byte.
    let uart = unsafe { &*arduino_hal::pac::USART0::ptr() };
    let flags = uart.ucsr0a().read();
    let b = uart.udr0().read().bits();
    interrupt::free(|cs| {
        let mut rx = RX.borrow(cs).borrow_mut();
        let head = rx.head;
        if flags.dor0().bit() || flags.fe0().bit() || flags.upe0().bit() || next(head) == rx.tail {
            rx.head = 0;
            rx.tail = 0;
            rx.error = true;
            rx.discard = true;
        } else if rx.discard {
            rx.discard = b != b'\r' && b != b'\n';
        } else {
            rx.bytes[head as usize] = b;
            rx.head = next(head);
        }
    });
}

pub fn pop() -> Result<Option<u8>, ()> {
    interrupt::free(|cs| {
        let mut rx = RX.borrow(cs).borrow_mut();
        if rx.error {
            rx.error = false;
            return Err(());
        }
        if rx.head == rx.tail {
            return Ok(None);
        }
        let b = rx.bytes[rx.tail as usize];
        rx.tail = next(rx.tail);
        Ok(Some(b))
    })
}
