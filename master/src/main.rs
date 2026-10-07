#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{clock::CpuClock, peripherals::Peripherals, prelude::*, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::{
    EspWifiController,
    esp_now::EspNow,
    wifi::{self, WifiMode},
};

#[repr(C, packed)]
#[derive(Clone, Copy, Debug)]
pub struct TrafficData {
    pub mac: [u8; 6],
    pub frame_type: u8,
    pub rssi: i8,
}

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

    println!("-> Node 2 Receiver Initialized.");
    controller.start().unwrap();

    let esp_now = EspNow::new(&esp_wifi_ctrl, &wifi_interface).unwrap();
    println!("-> ESP-NOW Receiver active. Waiting for traffic structs...");

    let mut tracked_devices: [Option<TrafficData>; 10] = [None; 10];

    loop {
        if let Some(packet) = esp_now.receive() {
            if packet.buf.len() == core::mem::size_of::<TrafficData>() {
                let data: TrafficData =
                    unsafe { core::ptr::read(packet.buf.as_ptr() as *const TrafficData) };

                let mut found = false;
                for entry in tracked_devices.iter_mut() {
                    if let Some(existing) = entry {
                        if existing.mac == data.mac {
                            existing.rssi = data.rssi;
                            existing.frame_type = data.frame_type;
                            found = true;
                            break;
                        }
                    }
                }

                if !found {
                    for entry in tracked_devices.iter_mut() {
                        if entry.is_none() {
                            *entry = Some(data);
                            break;
                        }
                    }
                }

                let len = tracked_devices.len();
                for i in 0..len {
                    for j in 0..len - 1 - i {
                        match (tracked_devices[j], tracked_devices[j + 1]) {
                            (Some(a), Some(b)) => {
                                if a.rssi < b.rssi {
                                    tracked_devices.swap(j, j + 1);
                                }
                            }
                            (None, Some(_)) => {
                                tracked_devices.swap(j, j + 1);
                            }
                            _ => {}
                        }
                    }
                }

                println!("\n--- LIVE SORTED TRAFFIC TABLE (RSSI ORDERED) ---");
                for (index, entry) in tracked_devices.iter().enumerate() {
                    if let Some(d) = entry {
                        println!(
                            "{}. MAC: {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X} | RSSI: {} dBm",
                            index + 1,
                            d.mac[0],
                            d.mac[1],
                            d.mac[2],
                            d.mac[3],
                            d.mac[4],
                            d.mac[5],
                            d.rssi
                        );
                    }
                }
            }
        }

        esp_hal::delay::Delay::new().delay_millis(50);
    }
}
