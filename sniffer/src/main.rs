#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{clock::CpuClock, peripherals::Peripherals, prelude::*, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::{
    EspWifiController,
    wifi::{self, WifiMode},
};

#[entry]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 72 * 1024);

    let timer_group = TimerGroup::new(peripherals.TIMG1);
    let rng = esp_hal::rng::Rng::new(peripherals.RNG);
    let esp_wifi_ctrl = esp_wifi::init(timer_group.timer0, rng, peripherals.RADIO_CLK).unwrap();
    let (_wifi_interface, mut controller) =
        esp_wifi::wifi::new_with_mode(&esp_wifi_ctrl, peripherals.STA, WifiMode::Sta).unwrap();
    println!("-> Wi-Fi Hardware Controller Initialized.");
    controller.start().unwrap();
    println!("-> Wi-Fi Driver Started successfully.");

    unsafe {
        esp_wifi::wifi::sniffer::set_promiscuous(true);
        esp_wifi::wifi::sniffer::set_promiscuous_rx_callback(Some(sniffer_callback));
    }

    println!("-> Promiscuous Sniffer active! Listening to wireless traffic...");
    loop {
        esp_hal::delay::Delay::new().delay_millis(1000);
    }
}
// Callback function to handle sniffed packets it will act asynchronously when a packet is received in promiscuous mode
extern "C" fn sniffer_callback(buf: *mut core::ffi::c_void, _status: u32) {
    unsafe {
        let pkt = &*(buf as *const wifi::sniffer::WifiPromiscuousPkt);

        let rssi = pkt.rx_ctrl.rssi;
        let length = pkt.rx_ctrl.sig_len;

        println!(
            "Sniffed Packet -> RSSI: {} dBm | Length: {} bytes",
            rssi, length
        );
    }
}
