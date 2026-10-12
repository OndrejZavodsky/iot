#![no_std]
#![no_main]

use core::cell::RefCell;
use critical_section::Mutex;
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::{
    wifi::{sniffer::RxPacket, WifiMode},
    EspWifiController,
};

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct TrafficData {
    pub rssi: i8,
    pub frame_type: u8,
}

static LATEST_PACKET: Mutex<RefCell<Option<TrafficData>>> = Mutex::new(RefCell::new(None));

#[esp_hal::entry]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 72 * 1024);

    let timer_group = TimerGroup::new(peripherals.TIMG1);
    let rng = esp_hal::rng::Rng::new(peripherals.RNG);
    let esp_wifi_ctrl = esp_wifi::init(timer_group.timer0, rng, peripherals.RADIO_CLK).unwrap();

    let (_wifi_interface, mut controller) =
        esp_wifi::wifi::new_with_mode(&esp_wifi_ctrl, peripherals.STA, WifiMode::Sta).unwrap();

    controller.start().unwrap();

    unsafe {
        esp_wifi::wifi::sniffer::set_promiscuous(true);
        esp_wifi::wifi::sniffer::set_promiscuous_rx_callback(Some(sniffer_callback));
    }

    println!("Sniffer initialized. Waiting for packets...");

    loop {
        let packet_to_print =
            critical_section::with(|cs| LATEST_PACKET.borrow(cs).borrow_mut().take());

        if let Some(data) = packet_to_print {
            println!("Captured Packet: {:?}", data);
        }

        esp_hal::delay::Delay::new().delay_millis(50);
    }
}

fn sniffer_callback(packet: &RxPacket) {
    let traffic_data = TrafficData {
        rssi: packet.rx_ctrl.rssi,
        frame_type: 0,
    };

    critical_section::with(|cs| {
        *LATEST_PACKET.borrow(cs).borrow_mut() = Some(traffic_data);
    });
}
