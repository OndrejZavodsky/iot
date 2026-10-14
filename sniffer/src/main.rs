#![no_std]
#![no_main]

extern crate alloc;

use alloc::vec::Vec;
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, delay::Delay, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::wifi::PromiscuousPkt;

const RECEIVER_MAC: [u8; 6] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];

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
    pub fn parse(rssi: i8, data: &[u8]) -> Option<Self> {
        if data.len() < 36 {
            return None;
        }

        if data[0] != 0x80 {
            return None;
        }

        let mut beacon = BeaconInfo {
            rssi,
            source_mac: data[10..16].try_into().unwrap(),
            bssid: data[16..22].try_into().unwrap(),
            ssid: [0; 32],
            ssid_len: 0,
            channel: 0,
        };

        let mut offset = 36;
        while offset + 2 <= data.len() {
            let tag_id = data[offset];
            let tag_len = data[offset + 1] as usize;

            if offset + 2 + tag_len > data.len() {
                break;
            }

            match tag_id {
                0 => {
                    let len = core::cmp::min(tag_len, 32);
                    beacon.ssid[..len].copy_from_slice(&data[offset + 2..offset + 2 + len]);
                    beacon.ssid_len = len;
                }
                3 if tag_len == 1 => {
                    beacon.channel = data[offset + 2];
                }
                _ => {}
            }

            offset += 2 + tag_len;
        }

        Some(beacon)
    }

    pub fn to_bytes(&self) -> [u8; 47] {
        let mut buf = [0u8; 47];
        buf[0] = self.rssi as u8;
        buf[1..7].copy_from_slice(&self.source_mac);
        buf[7..13].copy_from_slice(&self.bssid);
        buf[13..45].copy_from_slice(&self.ssid);
        buf[45] = self.ssid_len as u8;
        buf[46] = self.channel;
        buf
    }
}

static BEACON_BUFFER: critical_section::Mutex<core::cell::RefCell<Vec<BeaconInfo>>> =
    critical_section::Mutex::new(core::cell::RefCell::new(Vec::new()));

#[esp_hal::main]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 72 * 1024);
    esp_hal::delay::Delay::new().delay_millis(100);

    let timer_group = TimerGroup::new(peripherals.TIMG1);
    let rng = esp_hal::rng::Rng::new(peripherals.RNG);

    let esp_wifi_ctrl = esp_wifi::init(timer_group.timer0, rng).unwrap();

    let (mut controller, mut interfaces) =
        esp_wifi::wifi::new(&esp_wifi_ctrl, peripherals.WIFI).unwrap();

    let mut esp_now = interfaces.esp_now;

    let mut ap_config = esp_wifi::wifi::AccessPointConfiguration::default();
    ap_config.channel = 1;
    ap_config.ssid_hidden = true;
    let wifi_config = esp_wifi::wifi::Configuration::AccessPoint(ap_config);
    controller.set_configuration(&wifi_config).unwrap();

    println!("Starting Wi-Fi controller...");
    loop {
        if controller.start().is_ok() {
            println!("Wi-Fi controller started successfully.");
            break;
        }
        esp_hal::delay::Delay::new().delay_millis(500);
    }

    if esp_now.peer_exists(&RECEIVER_MAC) {
        esp_now.remove_peer(&RECEIVER_MAC).unwrap();
    }

    esp_now
        .add_peer(esp_wifi::esp_now::PeerInfo {
            peer_address: RECEIVER_MAC,
            lmk: None,
            channel: Some(1),
            encrypt: false,
            interface: esp_wifi::esp_now::EspNowWifiInterface::Ap,
        })
        .unwrap();

    interfaces.sniffer.set_receive_cb(sniffer_callback);

    println!("Sniffer and ESP-NOW initialized. Starting Store-and-Forward sweep...");

    loop {
        _ = interfaces.sniffer.set_promiscuous_mode(true);

        for current_channel in 1..=13 {
            let mut ap_config = esp_wifi::wifi::AccessPointConfiguration::default();
            ap_config.channel = current_channel;
            ap_config.ssid_hidden = true;
            _ = controller
                .set_configuration(&esp_wifi::wifi::Configuration::AccessPoint(ap_config));

            esp_hal::delay::Delay::new().delay_millis(250);
        }

        _ = interfaces.sniffer.set_promiscuous_mode(false);

        let mut ap_config = esp_wifi::wifi::AccessPointConfiguration::default();
        ap_config.channel = 1;
        ap_config.ssid_hidden = true;
        _ = controller.set_configuration(&esp_wifi::wifi::Configuration::AccessPoint(ap_config));

        esp_hal::delay::Delay::new().delay_millis(50);

        let batch_to_send = critical_section::with(|cs| {
            let mut buffer = BEACON_BUFFER.borrow(cs).borrow_mut();
            core::mem::take(&mut *buffer)
        });

        println!(
            "Sweep complete. Bursting {} packets on Channel 1...",
            batch_to_send.len()
        );

        for beacon in batch_to_send {
            let payload = beacon.to_bytes();
            if let Err(e) = esp_now.send(&RECEIVER_MAC, &payload) {
                println!("ESP-NOW Burst Send Failed: {:?}", e);
            }
            esp_hal::delay::Delay::new().delay_millis(5);
        }
    }
}

fn sniffer_callback(packet: PromiscuousPkt<'_>) {
    if let Some(beacon) = BeaconInfo::parse(packet.rx_cntl.rssi as i8, packet.data) {
        critical_section::with(|cs| {
            let mut buffer = BEACON_BUFFER.borrow(cs).borrow_mut();
            if buffer.len() < 100 {
                buffer.push(beacon);
            }
        });
    }
}
