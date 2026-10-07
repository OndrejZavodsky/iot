#![no_std]
#![no_main]

use core::cell::RefCell;
use critical_section::Mutex;
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, peripherals::Peripherals, prelude::*, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::{
    EspWifiController,
    esp_now::EspNow,
    wifi::{self, WifiMode},
};

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct TrafficData {
    pub mac: [u8; 6],
    pub frame_type: u8,
    pub rssi: i8,
}

static LATEST_PACKET: Mutex<RefCell<Option<TrafficData>>> = Mutex::new(RefCell::new(None));

#[entry]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 72 * 1024);

    let timer_group = TimerGroup::new(peripherals.TIMG1);
    let rng = esp_hal::rng::Rng::new(peripherals.RNG);
    let esp_wifi_ctrl = esp_wifi::init(timer_group.timer0, rng, peripherals.RADIO_CLK).unwrap();
    let (wifi_interface, mut controller) =
        esp_wifi::wifi::new_with_mode(&esp_wifi_ctrl, peripherals.STA, WifiMode::Sta).unwrap();
    controller.start().unwrap();

    let mut esp_now = EspNow::new(&esp_wifi_ctrl, &wifi_interface).unwrap();

    unsafe {
        esp_wifi::wifi::sniffer::set_promiscuous(true);
        esp_wifi::wifi::sniffer::set_promiscuous_rx_callback(Some(sniffer_callback));
    }

    loop {
        let packet_to_send =
            critical_section::with(|cs| LATEST_PACKET.borrow(cs).borrow_mut().take());

        if let Some(data) = packet_to_send {
            let data_bytes = unsafe {
                core::slice::from_raw_parts(
                    &data as *const TrafficData as *const u8,
                    core::mem::size_of::<TrafficData>(),
                )
            };

            let broadcast_addr = [0xFF; 6];
            match esp_now.send(&broadcast_addr, data_bytes) {
                Ok(()) => println!("ESP-NOW: Sent Beacon TrafficData struct successfully!"),
                Err(e) => println!("ESP-NOW Send Error: {:?}", e),
            }
        }

        esp_hal::delay::Delay::new().delay_millis(50);
    }
}

// Callback function to handle sniffed packets asynchronously
extern "C" fn sniffer_callback(buf: *mut core::ffi::c_void, _status: u32) {
    unsafe {
        let pkt = &*(buf as *const wifi::sniffer::WifiPromiscuousPkt);

        if pkt.data.len() < 24 {
            return;
        }

        let frame_control = pkt.data[0];
        if frame_control != 0x80 {
            return;
        }

        let rssi = pkt.rx_ctrl.rssi;
        let frame_type = pkt.frame_type as u8;
        let mut sender_mac = [0u8; 6];

        sender_mac.copy_from_slice(&pkt.data[10..16]);

        let traffic_packet = TrafficData {
            mac: sender_mac,
            frame_type,
            rssi,
        };

        critical_section::with(|cs| {
            *LATEST_PACKET.borrow(cs).borrow_mut() = Some(traffic_packet);
        });
    }
}
