# Oblivion 1.1
Discord @sternenasche

Run Application/Oblivion.exe in a writable folder on Windows 11 x64 with OpenGL support. Click or press Escape to skip the four-second splash. The app starts disarmed.

- Choose Check cursor with the visible pointer away from screen edges. It requests one downward move of 24 pixels and checks for a position change. Physical movement can affect this check.
- Tap F8 or Start. Release the primary button, then make a fresh press outside Oblivion. Release to stop moving, press 8 to reverse Y, F8 to pause, or F12 to disarm. This affects ordinary desktop drags. Keys still reach the foreground app. Use only where permitted.
- Motion targets a visible Windows pointer. Hidden, confined and recentered cursors are unsupported. A failed move disarms the utility. The graph shows one second of planned travel in pixels. The six-pixel per-axis event limit and Windows scheduling can reduce actual travel.
- Click a binding and press A-Z, 0-9 or F1-F11. Escape cancels. Surprise me changes vertical speed and ramp, preserving direction and clearing horizontal motion. Save persists a choice beside the EXE.
- In JSON, set "tips" to false and choose Apply & save to hide rotating tips. Old device fields are discarded on migration. Only the prior toggle key is carried over from that section.

Raw Accel is separate. Its official project is https://github.com/RawAccelOfficial/rawaccel . No driver or acceleration component is bundled.

## Build and verification
Use Rust 1.88.0, MinGW-w64 GCC and x86_64-w64-mingw32-windres on Linux. Run cargo fmt --check, cargo clippy --all-targets --locked -- -D warnings, cargo test --release --locked and cargo build --release --locked --target x86_64-pc-windows-gnu. The Windows entry point is cross-compiled. Native input and drag smoothness still require Windows validation.

The EXE and SHA256SUMS have local self-signed signatures. They provide integrity checks with the supplied public certificate, without independent publisher validation or timestamping. Do not install the certificate as a trusted root. From the extracted archive root on Linux, verify with Bash and OpenSSL.

```bash
openssl dgst -sha256 -verify <(openssl x509 -in Source/Oblivion.pem -pubkey -noout) -signature Source/SHA256SUMS.sig Source/SHA256SUMS
sha256sum -c Source/SHA256SUMS
```

The native startup animation adapts the supplied Stivium boot design and Nawsome's Banter loader from Uiverse.io. The supplied logo and Inter font instances are embedded. See LICENSE, THIRD_PARTY.txt and fonts/OFL.txt.
