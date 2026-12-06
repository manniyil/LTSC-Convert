# LTSC-Convert

<div align="center">

![LTSC-Convert](banner.png)

### Windows 11 IoT Enterprise LTSC Conversion Utility

**A lightweight, Rust-powered tool that prepares Windows 11 IoT Enterprise LTSC 2024 Evaluation for conversion to the full edition.**

[![Version](https://img.shields.io/badge/version-0.1.1-1688e8?style=for-the-badge)](https://github.com/manniyil/LTSC-Convert/releases)
[![Rust](https://img.shields.io/badge/Built_with-Rust-orange?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![GUI](https://img.shields.io/badge/GUI-egui%2Feframe-blue?style=for-the-badge)](https://github.com/emilk/egui)
[![License](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)](LICENSE)

[**Download**](https://github.com/manniyil/LTSC-Convert/releases/latest) · [**Report an Issue**](https://github.com/manniyil/LTSC-Convert/issues)

</div>

---

## Quick Start

1. Download `LTSC-Convert-v0.1.1-windows-x64.exe` from the [latest release](https://github.com/manniyil/LTSC-Convert/releases/latest).
2. Double-click it and click **Yes** on the administrator prompt.
3. Press **Start Conversion** and wait for **Preparation Done**.
4. Restart Windows.
5. Open **Settings > System > Activation > Change product key** and enter your own purchased key.

> Windows SmartScreen may warn because the file is not code-signed. Choose **More info > Run anyway**. The SHA-256 is on the release page.

**Your product key is never requested, accessed, stored or logged by this tool.** You enter it yourself in Windows.

> **Disclaimer:** Not affiliated with Microsoft. This tool does not activate Windows. Use it only with a valid license, and at your own risk.


## Features

| Feature | Description |
|---|---|
| Simple GUI | Clean, lightweight Windows desktop interface |
| Guided conversion | Six sequential steps with live progress |
| Edition check | Does nothing on a non-Evaluation edition |
| Self-contained | The 20 license files are embedded in the executable |
| Administrator elevation | Asks for the required privileges |
| Logging | Records each step, never a product key |

## How It Works

1. **Copy license files**: the 20 `.xrm-ms` files go to `C:\Windows\System32\spp\tokens\skus\IoTEnterpriseS\`
2. **Reinstall license tokens**: `slmgr /rilc`
3. **Remove evaluation licensing**: `slmgr /upk`, `slmgr /ckms`, `slmgr /cpky`
4. **Install the generic key**: Microsoft's public KMS client key for Windows 11 IoT Enterprise LTSC 2024, `KBN8V-HFGQ4-MGXVD-347P6-PDQGT`. It switches the edition and does not activate Windows.
5. **Start required services**: License Manager and Windows Update
6. **Verify the edition**: `DISM /Online /Get-CurrentEdition`, expected `IoTEnterpriseS`

If a step fails, the tool stops, shows which step and why, and you can safely run it again.

## System Requirements

| Requirement | Details |
|---|---|
| Operating system | Windows 11 IoT Enterprise LTSC 2024 Evaluation |
| Architecture | x64 |
| Permissions | Administrator |
| Internet | Needed for online activation, not for the conversion steps |

---

## For Developers

### Build from source

1. Install [Rust](https://rustup.rs) and add the target:
   ```bash
   rustup target add x86_64-pc-windows-gnu
   ```
   A MinGW-w64 GCC toolchain is needed for linking.
2. Place the `IoTEnterpriseS` folder (20 `.xrm-ms` files) in `assets/IoTEnterpriseS/`. These files are Microsoft's, so they are not included in this repository.
3. Build:
   ```bash
   cargo build --release --target x86_64-pc-windows-gnu
   ```
   The executable is in `target/x86_64-pc-windows-gnu/release/`.

`build.rs` embeds the license files at compile time and reports an error if they are missing. `res/` holds the UAC manifest (`requireAdministrator`), the icon and the resource files.

### Logs

Logs are written next to the executable, or to the temp folder if that is not writable. They contain no product keys.

## License

Source code: MIT, see [LICENSE](LICENSE).
The `.xrm-ms` license files are Microsoft property and must be supplied separately to build.
