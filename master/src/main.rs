#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec::Vec;
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, delay::Delay, rng::Rng, timer::timg::TimerGroup};
use esp_println::println;

#[derive(Clone, Copy, Debug)]
pub struct BeaconInfo {
    pub rssi: i8,
    pub source_mac: [u8; 6],
    pub bssid: [u8; 6],
    pub ssid: [u8; 32],
    pub ssid_len: usize,
    pub channel: u8,
}

impl BeaconInfo {
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 47 {
            return None;
        }

        let mut beacon = BeaconInfo {
            rssi: data[0] as i8,
            source_mac: [0; 6],
            bssid: [0; 6],
            ssid: [0; 32],
            ssid_len: data[45] as usize,
            channel: data[46],
        };

        beacon.source_mac.copy_from_slice(&data[1..7]);
        beacon.bssid.copy_from_slice(&data[7..13]);
        beacon.ssid.copy_from_slice(&data[13..45]);

        Some(beacon)
    }
}

#[esp_hal::main]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 72 * 1024);
    Delay::new().delay_millis(100);

    let timer_group = TimerGroup::new(peripherals.TIMG1);
    let rng = Rng::new(peripherals.RNG);

    let esp_wifi_ctrl = esp_wifi::init(timer_group.timer0, rng).unwrap();

    let (mut controller, mut interfaces) =
        esp_wifi::wifi::new(&esp_wifi_ctrl, peripherals.WIFI).unwrap();

    let mut esp_now = interfaces.esp_now;
    let wifi_config =
        esp_wifi::wifi::Configuration::Client(esp_wifi::wifi::ClientConfiguration::default());
    controller.set_configuration(&wifi_config).unwrap();

    println!("Starting Wi-Fi controller...");
    loop {
        if controller.start().is_ok() {
            println!("Wi-Fi controller started successfully.");
            break;
        }
        Delay::new().delay_millis(500);
    }

    println!("Master Node Initialized. Listening for ESP-NOW bursts...");

    let mut network_buffer: Vec<BeaconInfo> = Vec::new();

    loop {
        if let Some(packet) = esp_now.receive() {
            if let Some(beacon) = BeaconInfo::from_bytes(&packet.data()) {
                let mut exists = false;
                for frame in &network_buffer {
                    if frame.source_mac == beacon.source_mac {
                        exists = true;
                        break;
                    }
                }
                if !exists {
                    network_buffer.push(beacon);
                    println!(
                        "Received Beacon: RSSI: {}, Source MAC: {:02X?}, BSSID: {:02X?}, SSID: {}, Channel: {}",
                        beacon.rssi,
                        beacon.source_mac,
                        beacon.bssid,
                        core::str::from_utf8(&beacon.ssid[..beacon.ssid_len]).unwrap_or("Invalid UTF-8"),
                        beacon.channel
                    );
                }
            }

            Delay::new().delay_millis(1);
        }
    }
}
