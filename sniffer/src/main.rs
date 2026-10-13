#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, timer::timg::TimerGroup};
use esp_println::println;
use esp_wifi::wifi::PromiscuousPkt;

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

    interfaces.sniffer.set_receive_cb(sniffer_callback);
    interfaces.sniffer.set_promiscuous_mode(true);
    controller.start().unwrap();

    println!("Sniffer initialized. Waiting for packets...");

    loop {
        esp_hal::delay::Delay::new().delay_millis(100);
    }
}

fn sniffer_callback(packet: PromiscuousPkt<'_>) {
    println!("Captured a promiscuous packet!");
}
