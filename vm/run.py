"""Boots esp/ in QEMU + OVMF and drives it through the QEMU monitor.

Usage: python vm/run.py OUTDIR STEP...
Steps run in order:
  wait:TEXT   wait until the serial log contains TEXT once more than before
  sleep:SEC   pause
  key:NAME    press a key (QEMU sendkey name, e.g. down, ret)
  shot        save OUTDIR/shotN.png
The serial console is written to OUTDIR/serial.log.

Environment: QEMU (qemu-system-x86_64 binary, default from PATH) and
OVMF_CODE (OVMF/edk2 x86_64 code firmware file, required).
"""
import os, socket, subprocess, sys, time
from pathlib import Path

QEMU = os.environ.get("QEMU", "qemu-system-x86_64")
OVMF_CODE = os.environ["OVMF_CODE"]
TIMEOUT = 60

out = Path(sys.argv[1])
out.mkdir(exist_ok=True)
log = out / "serial.log"
proc = subprocess.Popen([
    QEMU, "-m", "512", "-machine", "q35", "-net", "none",
    "-drive", f"if=pflash,format=raw,readonly=on,file={OVMF_CODE}",
    "-drive", "format=raw,file=fat:rw:esp",
    "-serial", f"file:{log}", "-display", "none",
    "-monitor", "tcp:127.0.0.1:4455,server,nowait",
])
seen = {}
shot = 0
try:
    time.sleep(1)
    mon = socket.create_connection(("127.0.0.1", 4455))
    for step in sys.argv[2:]:
        action, _, arg = step.partition(":")
        if action == "wait":
            want = seen.get(arg, 0) + 1
            deadline = time.time() + TIMEOUT
            while log.read_bytes().decode("latin-1").count(arg) < want:
                if time.time() > deadline:
                    sys.exit(f"timed out waiting for {arg!r}")
                time.sleep(0.2)
            seen[arg] = want
        elif action == "sleep":
            time.sleep(float(arg))
        elif action == "key":
            mon.sendall(f"sendkey {arg}\n".encode())
            time.sleep(0.3)
        elif action == "shot":
            ppm = out / f"shot{shot}.ppm"
            mon.sendall(f"screendump {ppm.as_posix()}\n".encode())
            time.sleep(0.5)
            subprocess.run(["magick", str(ppm), str(ppm.with_suffix(".png"))], check=True)
            ppm.unlink()
            shot += 1
    mon.sendall(b"quit\n")
    proc.wait(timeout=20)
finally:
    if proc.poll() is None:
        proc.kill()
