import serial
import argparse
import sys

def main():
    parser = argparse.ArgumentParser(description="ESP32 Wi-Fi Sniffer Serial Monitor")
    parser.add_argument("-p", "--port", type=str, required=True, help="Serial port (e.g., /dev/ttyUSB0 or COM3)")
    parser.add_argument("-b", "--baud", type=int, default=115200, help="Baud rate (default: 115200)")
    parser.add_argument("-o", "--output", type=str, help="Optional: File path to save the incoming data")
    args = parser.parse_args()

    file_obj = None

    try:
        ser = serial.Serial()
        ser.port = args.port
        ser.baudrate = args.baud
        ser.timeout = 1

        ser.setDTR(False)
        ser.setRTS(False)

        ser.open()
        
        print(f"[*] Connected to {args.port} at {args.baud} baud.")
        
        if args.output:
            file_obj = open(args.output, "a", encoding="utf-8")
            print(f"[*] Data will be logged to: {args.output}")
            
        print("--- Waiting for Wi-Fi bursts ---\n")

        while True:
            if ser.in_waiting > 0:
                raw_line = ser.readline()
                line = raw_line.decode('utf-8', errors='replace').rstrip('\r\n')
                
                print(line)
                
                if file_obj:
                    file_obj.write(line + "\n")
                    file_obj.flush()

    except serial.SerialException as e:
        print(f"\n[!] Serial connection error: {e}")
    except KeyboardInterrupt:
        print("\n[*] Exiting monitor...")
    finally:
        if 'ser' in locals() and ser.is_open:
            ser.close()
        if file_obj:
            file_obj.close()

if __name__ == "__main__":
    main()
