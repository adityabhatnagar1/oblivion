# Oblivion 1.2.1
Discord @sternenasche

Run Application/Oblivion.exe in a writable folder on Windows 11 x64 with OpenGL support. Click or press Escape to skip the four-second splash. The app starts disarmed.

- Choose Check cursor with the visible pointer away from screen edges. Keep your mouse still. It sends one downward request of 24 relative units using the live sender and reads desktop travel after about 160 ms. Pointer speed, acceleration, edges and physical input can affect this check.
- Tap F8 or Start. Release the primary button, then make a fresh press outside Oblivion. Release to stop moving, press 8 to reverse Y, F8 to pause, or F12 to disarm. This affects ordinary desktop drags. Keys still reach the foreground app. Use only where permitted.
- This version restores the attached Deadshot relative SendInput sender. Movement can continue while the primary button is held even if the desktop cursor disappears or reaches a boundary. Release the button or press F12 to stop. A focus change cancels that press. A rejected Windows call disarms output. No automatic retry. The chart reports requested units, not measured pixels. Windows accepting a request does not guarantee an application will respond. No game-specific integration.
- A red light sweeps up the right side of the active monitor when enabled and down when disarmed. Routine Windows pop-ups are removed. Set "edge_light" to false in JSON to disable the swipe. The app must remain running. An exclusive full-screen window can obscure the indicator.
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
