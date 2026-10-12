import sys
import serial
import serial.tools.list_ports




def find_esp32_port():
    """Automatically scans available ports to find the ESP32 connection."""
    ports = serial.tools.list_ports.comports()
    for port in ports:
        if any(
            keyword in port.description.lower()
            for keyword in ["usb", "uart", "cp210", "ch340", "esp32", "jtag"]
        ):
            return port.device
    return None


def main():
    port_name = find_esp32_port()

    if not port_name:
        print(
            "[-] No ESP32 serial port automatically detected. Please check your USB"
            " cable."
        )
        print("Available ports:")
        for p in serial.tools.list_ports.comports():
            print(f"  - {p.device}: {p.description}")
        sys.exit(1)

    baud_rate = 115200
    print(f"[+] Connecting to ESP32 on {port_name} at {baud_rate} baud...")

    try:
        with serial.Serial(port_name, baud_rate, timeout=1) as ser:
            print(
                "[+] Successfully connected! Listening for incoming data (Press"
                " Ctrl+C to exit)...\n"
            )
            while True:
                if ser.in_waiting > 0:
                    line = ser.readline().decode("utf-8", errors="ignore").strip()
                    if line:
                        print(f"[ESP32 Data] {line}")
    except serial.SerialException as e:
        print(f"[-] Serial communication error: {e}")
    except KeyboardInterrupt:
        print("\n[+] Exiting program. Closing serial connection.")


if __name__ == "__main__":
    main()
