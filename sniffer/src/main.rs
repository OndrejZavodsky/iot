#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::wifi::PromiscuousPkt;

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
}

#[esp_hal::main]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    esp_alloc::heap_allocator!(size: 72 * 1024);
    // because the wifi needs time to worm up else it panics
    esp_hal::delay::Delay::new().delay_millis(100);

    let timer_group = TimerGroup::new(peripherals.TIMG1);
    let rng = esp_hal::rng::Rng::new(peripherals.RNG);

    let esp_wifi_ctrl = esp_wifi::init(timer_group.timer0, rng).unwrap();

    let (mut controller, mut interfaces) =
        esp_wifi::wifi::new(&esp_wifi_ctrl, peripherals.WIFI).unwrap();

    let wifi_config =
        esp_wifi::wifi::Configuration::Client(esp_wifi::wifi::ClientConfiguration::default());
    controller.set_configuration(&wifi_config).unwrap();

    println!("Starting Wi-Fi controller...");
    loop {
        match controller.start() {
            Ok(()) => {
                println!("Wi-Fi controller started successfully.");
                break;
            }
            Err(e) => {
                println!(
                    "Wi-Fi controller not ready yet ({:?}). Retrying in 500ms...",
                    e
                );
                esp_hal::delay::Delay::new().delay_millis(500);
            }
        }
    }
    println!("Sniffer initialized. Waiting for packets...");

    interfaces.sniffer.set_receive_cb(sniffer_callback);
    _ = interfaces.sniffer.set_promiscuous_mode(true);
    println!("Sniffer initialized. Hopping channels...");

    let mut current_channel = 1;

    loop {
        let mut ap_config = esp_wifi::wifi::AccessPointConfiguration::default();
        ap_config.channel = current_channel;
        ap_config.ssid_hidden = true;

        let wifi_config = esp_wifi::wifi::Configuration::AccessPoint(ap_config);

        _ = controller.set_configuration(&wifi_config);

        current_channel += 1;
        if current_channel > 13 {
            current_channel = 1;
        }

        esp_hal::delay::Delay::new().delay_millis(250);
    }
}

fn sniffer_callback(packet: PromiscuousPkt<'_>) {
    if let Some(beacon) = BeaconInfo::parse(packet.rx_cntl.rssi as i8, packet.data) {
        let ssid_str = core::str::from_utf8(&beacon.ssid[..beacon.ssid_len]).unwrap_or("<hidden>");

        let mac = beacon.bssid;

        println!(
            "Beacon | RSSI: {:>3} | Ch: {:>2} | BSSID: {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X} | SSID: {}",
            beacon.rssi,
            beacon.channel,
            mac[0], mac[1], mac[2], mac[3], mac[4], mac[5],
            ssid_str
        );
    }
}
